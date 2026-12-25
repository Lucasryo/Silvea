//! Quem perguntou e ainda não é paciente. A pessoa decide duas coisas: se está conversando e se desistiu. Marcar e
//! comparecer vêm da agenda, então o cartão anda sozinho e volta sozinho quando a recepção desfaz.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::tipos::{Dia, Hora, Lista, NomeDoBanco, Versao, exige, registra, telefone, texto, traduz};

pub const PASSOS: [&str; 5] = ["novo", "conversa", "marcou", "veio", "perdido"];
const POR_COLUNA: i64 = 30;
const PAGINA: usize = 50;

#[derive(Serialize, FromRow)]
pub struct Contato {
    id: Uuid,
    nome: String,
    telefone: Option<String>,
    email: Option<String>,
    origem: NomeDoBanco,
    indicado_por: NomeDoBanco,
    interesse: Option<String>,
    valor: Option<i64>,
    /// Onde o cartão está: `novo`, `conversa`, `marcou`, `veio` ou `perdido`.
    passo: String,
    /// O que uma pessoa decidiu, sem olhar a agenda.
    etapa: String,
    motivo: Option<String>,
    chamar_em: Option<Dia>,
    responsavel: NomeDoBanco,
    paciente: NomeDoBanco,
    compromisso_id: Option<Uuid>,
    marcado_para: Option<Hora>,
    criado_em: Hora,
    mudou_em: Hora,
    versao: i32,
}

/// Colunas de um contato, lidas de `v`, que tem as colunas de `contatos_vivos`.
macro_rules! contato {
    () => {
        "v.id, v.nome, v.telefone, v.email, v.interesse, v.valor, v.passo, v.etapa, v.motivo, v.chamar_em, \
         v.compromisso_id, v.marcado_para, v.criado_em, v.mudou_em, v.versao, \
         (select jsonb_build_object('id', o.id, 'nome', o.nome) from origens o where o.id = v.origem_id) as origem, \
         (select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) from pacientes p \
            where p.id = v.indicado_por) as indicado_por, \
         (select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) from pacientes p \
            where p.id = v.paciente_id) as paciente, \
         (select jsonb_build_object('id', u.id, 'nome', u.nome) from usuarios u where u.id = v.responsavel) as responsavel"
    };
}

async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::GerenciarCampanhas)?;
    app.exige_modulo(s, "novos_contatos").await
}

#[derive(FromRow)]
struct DoQuadro {
    quantos: i64,
    soma: i64,
    #[sqlx(flatten)]
    contato: Contato,
}

/// As cinco colunas, com quantos e quanto valem. Quem veio ou desistiu sai do quadro depois de 30 dias.
pub async fn quadro(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<DoQuadro> = sqlx::query_as(concat!(
        "with x as materialized (select * from contatos_vivos where passo in ('novo', 'conversa', 'marcou') \
                                   or mudou_em > now() - interval '30 days'), \
              v as (select x.*, row_number() over (partition by passo order by chamar_em nulls last, criado_em desc, id desc) as n, \
                           count(*) over (partition by passo) as quantos, \
                           coalesce(sum(valor) over (partition by passo), 0)::bigint as soma from x) \
         select v.quantos, v.soma, ",
        contato!(),
        " from v where v.n <= $1 order by v.n"
    ))
    .bind(POR_COLUNA)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut colunas: Vec<(i64, i64, Vec<Contato>)> = PASSOS.iter().map(|_| (0, 0, Vec::new())).collect();
    for d in l {
        if let Some(c) = PASSOS.iter().position(|p| *p == d.contato.passo).and_then(|i| colunas.get_mut(i)) {
            (c.0, c.1) = (d.quantos, d.soma);
            c.2.push(d.contato);
        }
    }
    let colunas: Vec<Value> = PASSOS
        .iter()
        .zip(colunas)
        .map(|(p, (quantos, valor, itens))| json!({ "passo": p, "quantos": quantos, "valor": valor, "itens": itens }))
        .collect();
    Ok(Json(json!({ "colunas": colunas })))
}

#[derive(Deserialize)]
pub struct Filtro {
    passo: Option<String>,
    busca: Option<String>,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Contato>>> {
    entra(&app, &s).await?;
    if f.passo.as_deref().is_some_and(|p| !PASSOS.contains(&p)) {
        return Err(Erro::invalido("passo_desconhecido", "Escolha um passo da lista."));
    }
    let busca = f.busca.map(|b| b.trim().to_lowercase()).filter(|b| !b.is_empty());
    let mut tx = app.tx(&s).await?;
    let l: Vec<Contato> = sqlx::query_as(concat!(
        "select ",
        contato!(),
        " from contatos_vivos v where ($1::text is null or v.passo = $1) \
            and ($2::text is null or strpos(lower(v.nome), $2) > 0 or strpos(v.telefone, $2) > 0) \
            and ($3::uuid is null or (v.criado_em, v.id) < (select criado_em, id from contatos where id = $3)) \
          order by v.criado_em desc, v.id desc limit $4"
    ))
    .bind(f.passo)
    .bind(busca)
    .bind(f.cursor)
    .bind(PAGINA as i64 + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(l, PAGINA, |c| c.id)))
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Contato> {
    sqlx::query_as(concat!("select ", contato!(), " from contatos_vivos v where v.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

#[derive(Serialize, FromRow)]
struct Passo {
    id: Uuid,
    tipo: String,
    texto: Option<String>,
    por: String,
    quando: Hora,
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    let passos: Vec<Passo> = sqlx::query_as(
        "select x.id, x.tipo, x.texto, u.nome as por, x.quando from contato_passos x \
         join usuarios u on u.clinica_id = x.clinica_id and u.id = x.por \
         where x.contato_id = $1 order by x.quando desc, x.id desc limit 100",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "contato": c, "passos": passos })))
}

#[derive(Deserialize)]
pub struct Telefone {
    telefone: String,
}

/// Quem já existe com este telefone. A tela pergunta enquanto a pessoa digita, para ninguém cadastrar duas vezes.
pub async fn parecidos(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(t): Busca<Telefone>,
) -> Resposta<Json<Value>> {
    entra(&app, &s).await?;
    let numero = telefone(Some(t.telefone))?.ok_or(Erro::NaoEncontrado)?;
    // Com ou sem o 55 na frente, é o mesmo telefone.
    let fim = if numero.len() > 11 { numero.strip_prefix("55").unwrap_or(&numero) } else { &numero };
    let mut tx = app.tx(&s).await?;
    let contatos: Vec<Contato> = sqlx::query_as(concat!(
        "select ",
        contato!(),
        " from contatos_vivos v where v.telefone = any (array[$1, '55' || $1]) order by v.criado_em desc limit 5"
    ))
    .bind(fim)
    .fetch_all(&mut *tx)
    .await?;
    let pacientes: Vec<Value> = if s.permissoes.tem(Permissao::VerFichaPaciente) {
        sqlx::query_scalar(
            "select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) from pacientes p \
             where p.id in (select paciente_id from paciente_palavras where palavra = $1) \
               and right(regexp_replace(p.telefone, '\\D', '', 'g'), length($1)) = $1 limit 5",
        )
        .bind(fim)
        .fetch_all(&mut *tx)
        .await?
    } else {
        Vec::new()
    };
    tx.commit().await?;
    Ok(Json(json!({ "contatos": contatos, "pacientes": pacientes })))
}

#[derive(Deserialize)]
pub struct Ficha {
    id: Option<Uuid>,
    versao: Option<i32>,
    nome: String,
    telefone: Option<String>,
    email: Option<String>,
    origem_id: Option<Uuid>,
    indicado_por: Option<Uuid>,
    interesse: Option<String>,
    valor: Option<i64>,
    chamar_em: Option<Dia>,
    responsavel: Option<Uuid>,
}

impl Ficha {
    fn confere(mut self) -> Resposta<Self> {
        self.nome = exige(Some(self.nome), 160, "Nome")?;
        self.telefone = telefone(self.telefone)?;
        self.email = texto(self.email, 160, "E-mail")?;
        self.interesse = texto(self.interesse, 200, "O que procura")?;
        if self.email.as_ref().is_some_and(|e| e.len() < 5 || !e.contains('@')) {
            return Err(Erro::invalido("email_invalido", "Confira o e-mail."));
        }
        if self.valor.is_some_and(|v| !(0..=100_000_000_000).contains(&v)) {
            return Err(Erro::invalido("valor_invalido", "Confira o valor."));
        }
        Ok(self)
    }
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(f): Corpo<Ficha>,
) -> Resposta<(StatusCode, Json<Contato>)> {
    entra(&app, &s).await?;
    let f = f.confere()?;
    let id = f.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let novo = sqlx::query(
        "insert into contatos (clinica_id, id, nome, telefone, email, origem_id, indicado_por, interesse, valor, chamar_em, \
                               responsavel, criado_por) \
         select $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, coalesce($11, $12), $12 \
         where $11::uuid is null or exists (select 1 from usuarios where id = $11 and ativo) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&f.nome)
    .bind(&f.telefone)
    .bind(&f.email)
    .bind(f.origem_id)
    .bind(f.indicado_por)
    .bind(&f.interesse)
    .bind(f.valor)
    .bind(f.chamar_em)
    .bind(f.responsavel)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    let c = le(&mut tx, id).await?;
    if novo > 0 {
        registra(&mut tx, &s, "criou", ("contato", id, 1), json!({ "origem_id": f.origem_id })).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(c)))
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(f): Corpo<Ficha>,
) -> Resposta<Json<Contato>> {
    entra(&app, &s).await?;
    let f = f.confere()?;
    let versao = f.versao.ok_or(Erro::VersaoAntiga)?;
    let mut tx = app.tx(&s).await?;
    le(&mut tx, id).await?;
    let mudou = sqlx::query(
        "update contatos set nome = $3, telefone = $4, email = $5, origem_id = $6, indicado_por = $7, interesse = $8, \
                valor = $9, chamar_em = $10, responsavel = $11, mudou_em = now(), versao = versao + 1 \
         where id = $1 and versao = $2 and apagado_em is null \
           and ($11::uuid is null or $11 = responsavel or exists (select 1 from usuarios where id = $11 and ativo))",
    )
    .bind(id)
    .bind(versao)
    .bind(&f.nome)
    .bind(&f.telefone)
    .bind(&f.email)
    .bind(f.origem_id)
    .bind(f.indicado_por)
    .bind(&f.interesse)
    .bind(f.valor)
    .bind(f.chamar_em)
    .bind(f.responsavel)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    registra(&mut tx, &s, "mudou", ("contato", id, versao + 1), json!({})).await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

async fn passo(tx: &mut Tx, s: &Sessao, id: Uuid, tipo: &'static str, texto: Option<&str>) -> Resposta<()> {
    sqlx::query("insert into contato_passos (clinica_id, id, contato_id, tipo, texto, por) values ($1, $2, $3, $4, $5, $6)")
        .bind(s.clinica.id)
        .bind(novo_id())
        .bind(id)
        .bind(tipo)
        .bind(texto)
        .bind(s.usuario)
        .execute(&mut **tx)
        .await
        .map_err(traduz)?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Etapa {
    versao: i32,
    etapa: String,
    motivo: Option<String>,
}

/// Vai e volta à vontade: `perdido` pede motivo, e sair dele limpa o motivo.
pub async fn etapa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Etapa>,
) -> Resposta<Json<Contato>> {
    entra(&app, &s).await?;
    if !matches!(e.etapa.as_str(), "novo" | "conversa" | "perdido") {
        return Err(Erro::invalido(
            "etapa_da_agenda",
            "Marcou e veio saem da agenda: marque o horário da pessoa.",
        ));
    }
    let motivo = if e.etapa == "perdido" { Some(exige(e.motivo, 200, "Motivo")?) } else { None };
    let mut tx = app.tx(&s).await?;
    let antes = le(&mut tx, id).await?;
    if antes.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    if antes.etapa == e.etapa && antes.motivo == motivo {
        return Ok(Json(antes));
    }
    sqlx::query(
        "update contatos set etapa = $3, motivo = $4, mudou_em = now(), versao = versao + 1 where id = $1 and versao = $2 returning id",
    )
    .bind(id)
    .bind(e.versao)
    .bind(&e.etapa)
    .bind(&motivo)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let conta = motivo
        .as_ref()
        .map_or_else(|| format!("{} para {}", antes.etapa, e.etapa), |m| format!("perdido: {m}"));
    passo(&mut tx, &s, id, "etapa", Some(&conta)).await?;
    registra(
        &mut tx,
        &s,
        "mudou_etapa",
        ("contato", id, e.versao + 1),
        json!({ "de": antes.etapa, "para": e.etapa }),
    )
    .await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Anotar {
    versao: i32,
    tipo: String,
    texto: Option<String>,
    /// Quando falar de novo. Nulo tira o lembrete.
    chamar_em: Option<Dia>,
}

/// O que foi falado e quando chamar de novo. Falar com quem é novo já conta como conversa.
pub async fn anota(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Anotar>,
) -> Resposta<Json<Contato>> {
    entra(&app, &s).await?;
    let tipo = match a.tipo.as_str() {
        "anotacao" => "anotacao",
        "ligacao" => "ligacao",
        "mensagem" => "mensagem",
        _ => return Err(Erro::invalido("tipo_desconhecido", "Diga se foi anotação, ligação ou mensagem.")),
    };
    let escrito = texto(a.texto, 1000, "Anotação")?;
    if tipo == "anotacao" && escrito.is_none() {
        return Err(Erro::invalido("falta_texto", "Anotação: escreva para continuar."));
    }
    let mut tx = app.tx(&s).await?;
    le(&mut tx, id).await?;
    let versao: i32 = sqlx::query_scalar(
        "update contatos set chamar_em = $3, mudou_em = now(), versao = versao + 1, \
                etapa = case when etapa = 'novo' and $4 then 'conversa' else etapa end \
         where id = $1 and versao = $2 and apagado_em is null returning versao",
    )
    .bind(id)
    .bind(a.versao)
    .bind(a.chamar_em)
    .bind(tipo != "anotacao")
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    passo(&mut tx, &s, id, tipo, escrito.as_deref()).await?;
    registra(&mut tx, &s, "anotou", ("contato", id, versao), json!({ "tipo": tipo })).await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Virar {
    versao: i32,
    /// Ficha que já existe. Sem ela, nasce uma com o nome e o telefone do contato.
    paciente_id: Option<Uuid>,
}

pub async fn vira_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Virar>,
) -> Resposta<Json<Contato>> {
    entra(&app, &s).await?;
    s.exige(Permissao::EditarPaciente)?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?;
    if c.versao != v.versao {
        return Err(Erro::VersaoAntiga);
    }
    if c.paciente.is_some() {
        return Err(Erro::conflito("ja_e_paciente", "Este contato já tem ficha de paciente."));
    }
    let novo = v.paciente_id.is_none();
    let paciente = v.paciente_id.unwrap_or_else(novo_id);
    if novo {
        sqlx::query(
            "insert into pacientes (clinica_id, id, nome, telefone, email) values ($1, $2, $3, $4, $5)",
        )
        .bind(s.clinica.id)
        .bind(paciente)
        .bind(&c.nome)
        .bind(&c.telefone)
        .bind(&c.email)
        .execute(&mut *tx)
        .await?;
        registra(&mut tx, &s, "criou", ("paciente", paciente, 1), json!({ "contato_id": id })).await?;
    }
    // Quem tinha desistido e voltou está conversando de novo.
    sqlx::query(
        "update contatos set paciente_id = $3, mudou_em = now(), versao = versao + 1, motivo = null, \
                etapa = case when etapa = 'perdido' then 'conversa' else etapa end \
         where id = $1 and versao = $2 returning id",
    )
    .bind(id)
    .bind(v.versao)
    .bind(paciente)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?
    .ok_or(Erro::VersaoAntiga)?;
    passo(&mut tx, &s, id, "ligou_paciente", None).await?;
    registra(
        &mut tx,
        &s,
        "virou_paciente",
        ("contato", id, v.versao + 1),
        json!({ "paciente_id": paciente, "novo": novo }),
    )
    .await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

/// Desfaz a ligação com a ficha. A ficha fica: pode já ter horário e conversa nela.
pub async fn solta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Contato>> {
    entra(&app, &s).await?;
    s.exige(Permissao::EditarPaciente)?;
    let mut tx = app.tx(&s).await?;
    let antes = le(&mut tx, id).await?;
    if antes.versao != v.versao {
        return Err(Erro::VersaoAntiga);
    }
    if antes.paciente.is_none() {
        return Ok(Json(antes));
    }
    sqlx::query("update contatos set paciente_id = null, mudou_em = now(), versao = versao + 1 where id = $1 and versao = $2 returning id")
        .bind(id)
        .bind(v.versao)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    passo(&mut tx, &s, id, "soltou_paciente", None).await?;
    registra(&mut tx, &s, "soltou_paciente", ("contato", id, v.versao + 1), json!({})).await?;
    let c = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Apagar {
    versao: i32,
    pin: String,
    motivo: String,
}

/// A pessoa pediu para sair. Nome, telefone e anotações somem de vez; fica só a contagem da origem.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Apagar>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let motivo = exige(Some(a.motivo), 200, "Motivo")?;
    app.exige_pin(&s, &a.pin).await?;
    let mut tx = app.tx(&s).await?;
    le(&mut tx, id).await?;
    sqlx::query(
        "update contatos set nome = 'Contato apagado', telefone = null, email = null, interesse = null, indicado_por = null, \
                motivo = case when etapa = 'perdido' then 'apagado' end, chamar_em = null, apagado_em = now(), \
                mudou_em = now(), versao = versao + 1 where id = $1 and versao = $2 returning id",
    )
    .bind(id)
    .bind(a.versao)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    sqlx::query("delete from contato_passos where contato_id = $1").bind(id).execute(&mut *tx).await?;
    registra(&mut tx, &s, "apagou", ("contato", id, a.versao + 1), json!({ "motivo": motivo })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
