//! A tela Ligar aparelhos, da gerência: parear a Ponte, dizer sim ou não a cada aparelho, os PACS, as pastas e o Testar.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro,
    Permissao::GerenciarLigacoes,
    Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos, novo_id,
    sessao::{Quem, resume},
};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::comum::{MODULO, anota, entra, exige, modalidade, texto};

/// A tela inteira numa ida. São poucas linhas em cada lista.
async fn tudo(tx: &mut Tx) -> Resposta<Value> {
    Ok(sqlx::query_scalar(
        "select jsonb_build_object( \
           'agora', to_jsonb(now()), \
           'ajustes', (select jsonb_build_object('ae', coalesce(j.ae, 'SILVEA'), 'porta', coalesce(j.porta, 11112), 'guarda_dias', coalesce(j.guarda_dias, 30), \
               'versao', coalesce(j.versao, 0)) from (select 1) um left join imagem_ajustes j on true), \
           'pontes', (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'maquina', p.maquina, 'programa', p.programa, 'pareada_em', to_jsonb(p.pareada_em), \
               'vista_em', to_jsonb(p.vista_em), 'fila', p.fila, 'mais_velha_em', to_jsonb(p.mais_velha_em), 'escuta', p.escuta, 'por', u.nome) order by p.id), '[]') \
               from pontes p join usuarios u on u.clinica_id = p.clinica_id and u.id = p.pareada_por where p.cortada_em is null), \
           'aparelhos', (select coalesce(jsonb_agg(jsonb_build_object('id', a.id, 'ae', a.ae, 'ip', a.ip, 'nome', a.nome, 'modalidade', a.modalidade, \
               'sala_id', a.sala_id, 'situacao', a.situacao, 'visto_em', to_jsonb(a.visto_em), 'visto_ip', a.visto_ip, 'recebidos', a.recebidos, 'erro', a.erro, \
               'versao', a.versao, 'teste', (select jsonb_build_object('pedido_em', to_jsonb(t.pedido_em), 'certo', t.certo, 'texto', t.texto) from ponte_pedidos t \
                   where t.clinica_id = a.clinica_id and t.alvo_id = a.id order by t.pedido_em desc limit 1)) order by a.situacao = 'esperando' desc, a.nome, a.id), '[]') \
               from imagem_aparelhos a), \
           'pacs', (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'nome', p.nome, 'ae', p.ae, 'endereco', p.endereco, 'porta', p.porta, 'certo', p.certo, \
               'erro', p.erro, 'visto_em', to_jsonb(p.visto_em), 'versao', p.versao, 'teste', (select jsonb_build_object('pedido_em', to_jsonb(t.pedido_em), \
                   'certo', t.certo, 'texto', t.texto) from ponte_pedidos t where t.clinica_id = p.clinica_id and t.alvo_id = p.id order by t.pedido_em desc limit 1)) \
               order by p.nome, p.id), '[]') from imagem_pacs p), \
           'pastas', (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'caminho', p.caminho, 'modalidade', p.modalidade, 'versao', p.versao) order by p.id), '[]') \
               from imagem_pastas p), \
           'sem_dono', (select count(*) from estudos e where e.paciente_id is null and e.tirado_em is null))",
    )
    .fetch_one(&mut **tx)
    .await?)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let v = tudo(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct ComPin {
    pin: String,
}

/// Oito letras que não se confundem na tela nem no telefone. Vinte e três elevado a oito, dez minutos e dez tentativas.
fn novo_codigo() -> Resposta<String> {
    const L: &[u8; 23] = b"ABCDEFGHJKMNPQRSTUVWXYZ";
    let mut c = String::with_capacity(8);
    while c.len() < 8 {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
        let falta = 8 - c.len();
        c.extend(b.iter().filter(|b| **b < 230).take(falta).map(|b| char::from(L[usize::from(b % 23)])));
    }
    Ok(c)
}

pub async fn codigo(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<ComPin>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(GerenciarLigacoes)?;
    app.exige_modulo(&s, MODULO).await?;
    app.exige_pin(&s, &c.pin).await?;
    let codigo = novo_codigo()?;
    let id = novo_id();
    let mut tx = app.tx(&s).await?;
    // Um código por vez: o novo derruba o que ainda não foi usado.
    sqlx::query("update ponte_codigos set expira_em = now() where usado_em is null and expira_em > now()")
        .execute(&mut *tx)
        .await?;
    let ate: crate::comum::Hora = sqlx::query_scalar(
        "insert into ponte_codigos (clinica_id, id, resumo, criado_por, expira_em) values ($1, $2, $3, $4, now() + interval '10 minutes') returning expira_em",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(resume(&codigo).as_slice())
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "gerou_codigo", "ponte", Some(id), None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "codigo": codigo, "expira_em": ate }))))
}

#[derive(Deserialize)]
pub struct ComMotivo {
    motivo: String,
}

/// Vale no pedido seguinte. A Ponte recebe 401, para de mandar e guarda o que ainda não foi.
pub async fn corta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<ComMotivo>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let motivo = exige(&c.motivo, 3, 300, "Motivo")?;
    let cortou: Option<bool> = sqlx::query_scalar(
        "with x as (update pontes set cortada_em = now(), cortada_por = $2 where id = $1 and cortada_em is null returning id) \
         select exists (select 1 from x) from pontes where id = $1",
    )
    .bind(id)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    if cortou.ok_or(Erro::NaoEncontrado)? {
        anota(&mut tx, &s, ("ponte", "cortou"), id, json!({ "motivo": motivo }), ("aparelho", id)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `null` apaga o campo e a falta dele não mexe.
#[allow(clippy::option_option)]
fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// O nome do aparelho na rede, como o DICOM manda: até 16 letras, sem barra.
fn ae(t: &str) -> Resposta<String> {
    let t = t.trim();
    if (1..=16).contains(&t.len()) && t.bytes().all(|b| (0x20..0x7F).contains(&b) && b != b'\\') {
        Ok(t.into())
    } else {
        Err(Erro::invalido("ae_invalido", "O nome na rede (AE) tem até 16 letras, sem acento."))
    }
}
fn porta(p: i32) -> Resposta<i32> {
    if (1..=65_535).contains(&p) {
        Ok(p)
    } else {
        Err(Erro::invalido("porta_invalida", "A porta vai de 1 a 65535."))
    }
}
fn ip(t: Option<&str>) -> Resposta<Option<String>> {
    let t = texto(t, 45, "Endereço")?;
    if t.as_ref().is_some_and(|t| t.parse::<std::net::IpAddr>().is_err()) {
        return Err(Erro::invalido("ip_invalido", "O endereço é assim: 192.168.0.20."));
    }
    Ok(t)
}

#[derive(Deserialize)]
pub struct NovoAparelho {
    id: Option<Uuid>,
    ae: String,
    ip: Option<String>,
    nome: String,
    modalidade: Option<String>,
    sala_id: Option<Uuid>,
    #[serde(default)]
    qualquer_endereco: bool,
}

/// O nome na rede qualquer máquina pode copiar. Sem endereço, só entra se alguém disser que é isso mesmo.
fn sem_endereco() -> Erro {
    Erro::invalido(
        "sem_endereco",
        "Diga o endereço do aparelho na rede. Sem ele, qualquer máquina com este nome entraria.",
    )
}

async fn volta(tx: Tx, status: StatusCode) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = tx;
    let v = tudo(&mut tx).await?;
    tx.commit().await?;
    Ok((status, Json(v)))
}

pub async fn cria_aparelho(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<NovoAparelho>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let endereco = ip(n.ip.as_deref())?;
    if endereco.is_none() && !n.qualquer_endereco {
        return Err(sem_endereco());
    }
    let novo = sqlx::query(
        "insert into imagem_aparelhos (clinica_id, id, ae, ip, nome, modalidade, sala_id, situacao) values ($1, $2, $3, $4, $5, $6, $7, 'aceito') \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(ae(&n.ae)?)
    .bind(endereco)
    .bind(exige(&n.nome, 2, 60, "Nome")?)
    .bind(modalidade(n.modalidade.as_deref())?)
    .bind(n.sala_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| do_banco(e.into()))?
    .rows_affected()
        > 0;
    if novo {
        anota(&mut tx, &s, ("aparelho_de_imagem", "cadastrou"), id, json!({}), ("aparelho", id)).await?;
    }
    volta(tx, if novo { StatusCode::CREATED } else { StatusCode::OK }).await
}

fn do_banco(e: Erro) -> Erro {
    match e.regra() {
        Some("aparelho_pelo_ae") => Erro::conflito("ja_existe", "Já há um aparelho com este nome na rede."),
        _ => e,
    }
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct MudaAparelho {
    versao: i32,
    situacao: Option<String>,
    nome: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    ip: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    modalidade: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    sala_id: Option<Option<Uuid>>,
    #[serde(default)]
    qualquer_endereco: bool,
}

/// Aceitar, recusar, dar nome, dizer a sala. Nada passa do aparelho enquanto ninguém aceita, e aceitar prende o
/// aparelho ao endereço de onde ele falou: outra máquina com o mesmo nome não entra no lugar dele.
pub async fn muda_aparelho(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<MudaAparelho>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    if m.situacao.as_deref().is_some_and(|x| !["aceito", "recusado"].contains(&x)) {
        return Err(Erro::invalido("situacao_invalida", "O aparelho é aceito ou recusado."));
    }
    let nome = m.nome.as_deref().map(|n| exige(n, 2, 60, "Nome")).transpose()?;
    let endereco = m.ip.as_ref().map(|i| ip(i.as_deref())).transpose()?;
    let tipo = m.modalidade.as_ref().map(|t| modalidade(t.as_deref())).transpose()?;
    let foi: Option<(String, Option<String>)> = sqlx::query_as(
        "update imagem_aparelhos set situacao = coalesce($3, situacao), nome = coalesce($4, nome), ip = coalesce(case when $5 then $6 else ip end, case when $3 = 'aceito' and not $11 then visto_ip end), \
             modalidade = case when $7 then $8 else modalidade end, sala_id = case when $9 then $10 else sala_id end, versao = versao + 1 \
         where id = $1 and versao = $2 returning situacao, ip",
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.situacao.as_deref())
    .bind(nome)
    .bind(endereco.is_some())
    .bind(endereco.flatten())
    .bind(tipo.is_some())
    .bind(tipo.flatten())
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.qualquer_endereco)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((situacao, preso)) = foi else {
        return Err(velho(&mut tx, "select 1 from imagem_aparelhos where id = $1", id).await?);
    };
    // Só cobra de quem está abrindo a porta agora: dar nome a um aparelho antigo não pede o endereço de novo.
    let abre = m.situacao.is_some() || m.ip.is_some();
    if situacao == "aceito" && preso.is_none() && abre && !m.qualquer_endereco {
        return Err(sem_endereco());
    }
    let acao = match m.situacao.as_deref() {
        Some("aceito") => "aceitou",
        Some(_) => "recusou",
        None => "mudou",
    };
    anota(&mut tx, &s, ("aparelho_de_imagem", acao), id, json!({}), ("aparelho", id)).await?;
    volta(tx, StatusCode::OK).await
}

async fn velho(tx: &mut Tx, sql: &'static str, id: Uuid) -> Resposta<Erro> {
    let ha: Option<i32> = sqlx::query_scalar(sql).bind(id).fetch_optional(&mut **tx).await?;
    Ok(if ha.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado })
}

/// O que apaga e devolve a lista. Tirar é uma linha só em cada tabela.
async fn tira(
    app: &App,
    s: &Sessao,
    sql: &'static str,
    alvo: &'static str,
    id: Uuid,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(app, s, GerenciarLigacoes).await?;
    if sqlx::query(sql).bind(id).execute(&mut *tx).await?.rows_affected() == 0 {
        return Err(Erro::NaoEncontrado);
    }
    anota(&mut tx, s, (alvo, "tirou"), id, json!({}), ("aparelho", id)).await?;
    volta(tx, StatusCode::OK).await
}
pub async fn tira_aparelho(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<(StatusCode, Json<Value>)> {
    tira(&app, &s, "delete from imagem_aparelhos where id = $1", "aparelho_de_imagem", id).await
}
pub async fn tira_pacs(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<(StatusCode, Json<Value>)> {
    tira(&app, &s, "delete from imagem_pacs where id = $1", "pacs", id).await
}
pub async fn tira_pasta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<(StatusCode, Json<Value>)> {
    tira(&app, &s, "delete from imagem_pastas where id = $1", "pasta", id).await
}

#[derive(Deserialize)]
pub struct Pacs {
    /// Zero no que ainda não existe.
    #[serde(default)]
    versao: i32,
    nome: String,
    ae: String,
    endereco: String,
    porta: i32,
}

pub async fn guarda_pacs(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pacs>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let endereco = exige(&p.endereco, 1, 253, "Endereço")?;
    if !endereco.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:_".contains(&b)) {
        return Err(Erro::invalido(
            "endereco_invalido",
            "Só o nome ou o número do servidor, sem http e sem barra.",
        ));
    }
    let foi = sqlx::query(
        "insert into imagem_pacs as x (clinica_id, id, nome, ae, endereco, porta) values ($1, $2, $3, $4, $5, $6) \
         on conflict (clinica_id, id) do update set nome = $3, ae = $4, endereco = $5, porta = $6, certo = null, erro = null, versao = x.versao + 1 \
             where x.versao = $7",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(exige(&p.nome, 2, 60, "Nome")?)
    .bind(ae(&p.ae)?)
    .bind(endereco)
    .bind(porta(p.porta)?)
    .bind(p.versao)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if foi == 0 {
        return Err(Erro::VersaoAntiga);
    }
    anota(&mut tx, &s, ("pacs", "guardou"), id, json!({}), ("aparelho", id)).await?;
    volta(tx, StatusCode::OK).await
}

#[derive(Deserialize)]
pub struct Pasta {
    #[serde(default)]
    versao: i32,
    caminho: String,
    modalidade: Option<String>,
}

pub async fn guarda_pasta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pasta>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let foi = sqlx::query(
        "insert into imagem_pastas as x (clinica_id, id, caminho, modalidade) values ($1, $2, $3, $4) \
         on conflict (clinica_id, id) do update set caminho = $3, modalidade = $4, versao = x.versao + 1 where x.versao = $5",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(exige(&p.caminho, 2, 400, "Pasta")?)
    .bind(modalidade(p.modalidade.as_deref())?)
    .bind(p.versao)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if foi == 0 {
        return Err(Erro::VersaoAntiga);
    }
    anota(&mut tx, &s, ("pasta", "guardou"), id, json!({}), ("aparelho", id)).await?;
    volta(tx, StatusCode::OK).await
}

#[derive(Deserialize)]
pub struct Ajustes {
    versao: i32,
    ae: String,
    porta: i32,
    guarda_dias: i32,
}

pub async fn ajusta(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(a): Corpo<Ajustes>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let nome = ae(&a.ae)?.to_ascii_uppercase();
    if !nome.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return Err(Erro::invalido("ae_invalido", "O nome na rede (AE) só leva letras, números e traço."));
    }
    if !(0..=3650).contains(&a.guarda_dias) {
        return Err(Erro::invalido("dias_invalidos", "Guarde de zero dias a 10 anos."));
    }
    let foi = sqlx::query(
        "insert into imagem_ajustes as x (clinica_id, ae, porta, guarda_dias) values ($1, $2, $3, $4) \
         on conflict (clinica_id) do update set ae = $2, porta = $3, guarda_dias = $4, versao = x.versao + 1 where x.versao = $5",
    )
    .bind(s.clinica.id)
    .bind(nome)
    .bind(porta(a.porta)?)
    .bind(a.guarda_dias)
    .bind(a.versao)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if foi == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let id = s.clinica.id;
    anota(&mut tx, &s, ("ponte", "ajustou"), id, json!({}), ("aparelho", id)).await?;
    volta(tx, StatusCode::OK).await
}

#[derive(Deserialize)]
pub struct Teste {
    tipo: String,
    alvo_id: Uuid,
}

/// O pedido vai na batida seguinte, e a resposta volta em palavras. Pedir duas vezes seguidas é o mesmo pedido.
pub async fn testa(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(t): Corpo<Teste>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, GerenciarLigacoes).await?;
    let (tipo, sql) = match t.tipo.as_str() {
        "aparelho" => ("testar_aparelho", "select 1 from imagem_aparelhos where id = $1"),
        "pacs" => ("testar_pacs", "select 1 from imagem_pacs where id = $1"),
        _ => return Err(Erro::invalido("teste_invalido", "Só se testa aparelho e PACS.")),
    };
    sqlx::query(sql).bind(t.alvo_id).fetch_optional(&mut *tx).await?.ok_or(Erro::NaoEncontrado)?;
    let no_ar: bool = sqlx::query_scalar(
        "select exists (select 1 from pontes where cortada_em is null and vista_em > now() - interval '2 minutes')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if !no_ar {
        return Err(Erro::conflito(
            "ponte_fora",
            "A Ponte não está no ar. Ligue o computador onde ela está e tente de novo.",
        ));
    }
    let id = novo_id();
    sqlx::query("delete from ponte_pedidos where pedido_em < now() - interval '7 days'")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into ponte_pedidos (clinica_id, id, tipo, alvo_id, pedido_por) select $1, $2, $3, $4, $5 \
         where not exists (select 1 from ponte_pedidos where alvo_id = $4 and respondido_em is null and pedido_em > now() - interval '1 minute')",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(tipo)
    .bind(t.alvo_id)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    eventos::publica(&mut tx, s.clinica.id, "aparelho", t.alvo_id, 0).await?;
    volta(tx, StatusCode::ACCEPTED).await
}
