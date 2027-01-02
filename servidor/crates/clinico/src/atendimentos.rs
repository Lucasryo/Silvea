//! Atendimento: abrir, ler, salvar o rascunho, encerrar e emendar.

use std::sync::Arc;

use assinatura::{Caneta, papeis};
use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    avisos::{Item, marca_desconhecidas},
    catalogo::{self, Catalogo},
    jeito, leitura,
    papel::Registro,
    passado::{Escrita, Negou, Passado},
    receitas,
    resumo::{self, Dono},
    texto::{aceita, aceita_json, tem_texto},
    trechos,
};

const TEXTO_MAX: usize = 50_000;

#[derive(Serialize, sqlx::FromRow)]
pub struct Atendimento {
    id: Uuid,
    situacao: String,
    paciente: Value,
    alergias: Value,
    alergia_perguntada: Option<Value>,
    /// O que a pessoa contou pelo celular e ainda não está na ficha.
    alergias_contadas: Value,
    /// O que outro texto da pessoa diz e não está na ficha, e o dia em que um texto disse que não há nenhuma.
    #[sqlx(skip)]
    alergias_escritas: Vec<Escrita>,
    #[sqlx(skip)]
    alergia_negada_no_texto: Option<Negou>,
    profissional: Value,
    compromisso_id: Option<Uuid>,
    texto: String,
    marcas: Value,
    exame: Value,
    #[serde(with = "rfc3339")]
    comecou_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    encerrado_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    /// O que a IA ajudou a escrever e a pessoa conferiu. Quem grava é `ia/src/ajuda.rs`.
    ajuda_ia: Value,
    #[serde(with = "rfc3339::option")]
    ajuda_ia_contada_em: Option<OffsetDateTime>,
    /// Escrito no prontuário errado: continua legível, com a marca, e fora da linha do paciente.
    #[serde(with = "rfc3339::option")]
    enganado_em: Option<OffsetDateTime>,
    enganado_motivo: Option<String>,
    adendos: Value,
    receitas: Value,
    versao: i32,
}

/// A tela inteira numa consulta. `$2` pede a anotação de quem leu (`$3`) no histórico.
macro_rules! tela {
    ($onde:literal) => {
        concat!(
            "select a.id, a.situacao, a.compromisso_id, a.texto, a.marcas, a.exame, a.comecou_em, a.encerrado_em, \
                encode(a.resumo_hash, 'hex') as resumo_hash, a.ajuda_ia, a.ajuda_ia_contada_em, a.enganado_em, a.enganado_motivo, a.versao, \
                jsonb_build_object('id', p.id, 'nome', p.nome, 'nome_social', p.nome_social, \
                    'nascimento', p.nascimento, 'convenio', p.convenio) as paciente, \
                jsonb_build_object('id', f.id, 'nome', f.nome) as profissional, \
                (select coalesce(jsonb_agg(jsonb_build_object('id', l.id, 'substancia', l.substancia, \
                        'reacao', l.reacao, 'gravidade', l.gravidade, 'trazida', l.trazida_de is not null, \
                        'conferida', l.conferida_em is not null) order by l.registrada_em), '[]') \
                    from alergias l where l.paciente_id = a.paciente_id and l.retirada_em is null) as alergias, ",
            crate::avisos::perguntou_de!(),
            " as alergia_perguntada, ",
            crate::avisos::contadas_de!("a.paciente_id"),
            " as alergias_contadas, \
                (select coalesce(jsonb_agg(jsonb_build_object('id', d.id, 'texto', d.texto, 'autor', coalesce(d.assinou, u.nome), \
                        'criado_em', d.criado_em) order by d.criado_em, d.id), '[]') \
                    from adendos d left join usuarios u on u.id = d.usuario_id where d.atendimento_id = a.id) as adendos, \
                (select coalesce(jsonb_agg(jsonb_build_object('id', r.id, 'situacao', r.situacao, 'cuidado', r.cuidado, 'itens', r.itens) \
                        order by r.criada_em, r.id), '[]') \
                    from receitas r where r.atendimento_id = a.id) as receitas, \
                case when $2 then anota_leitura($3, a.paciente_id) end as anotou \
             from atendimentos a join pacientes p on p.id = a.paciente_id join profissionais f on f.id = a.profissional_id \
             where ",
            $onde
        )
    };
}

impl Atendimento {
    /// A alergia que a Silvea não reconhece volta marcada, para a tela pedir que a pessoa confira. A receita
    /// leva a frase do papel.
    async fn arruma(
        &mut self,
        tx: &mut Tx,
        s: &Sessao,
        c: &Arc<Catalogo>,
        outra: &areas::DeOutra,
    ) -> Resposta<()> {
        let paciente =
            (self.paciente["id"].as_str().and_then(|p| p.parse().ok())).ok_or(Erro::NaoEncontrado)?;
        let p = Passado::le(tx, s, c, paciente, Some(self.id), outra).await?;
        (self.alergias_escritas, self.alergia_negada_no_texto) = (p.escritas, p.nega);
        marca_desconhecidas(&mut self.alergias, c);
        for r in self.receitas.as_array_mut().into_iter().flatten().filter(|r| r["cuidado"] != true) {
            crate::papel::frases_de(&mut r["itens"], false);
        }
        Ok(())
    }
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Atendimento>> {
    s.exige(Permissao::VerProntuario)?;
    let leitura = leitura::comeca(&s, id).await;
    let c = catalogo::do_banco(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let mut a =
        sqlx::query_as::<_, Atendimento>(tela!("a.id = $1 and (a.profissional_id = any($4)) is not true"))
            .bind(id)
            .bind(leitura.nova)
            .bind(s.usuario)
            .bind(&outra.profissionais)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    a.arruma(&mut tx, &s, &c, &outra).await?;
    leitura.fecha(tx).await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Abertura {
    id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    paciente_id: Option<Uuid>,
    /// A tela sabe perguntar: quem já foi atendido hoje ou está com um colega volta como dúvida, e nada abre sozinho.
    #[serde(default)]
    pergunta: bool,
}

pub async fn abre(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Abertura>,
) -> Resposta<(StatusCode, Json<Atendimento>)> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    let id = e.id.unwrap_or_else(novo_id);
    let catalogo = catalogo::do_banco(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let compromisso = match (e.compromisso_id, e.paciente_id) {
        (None, Some(p)) => o_de_hoje(&mut tx, &s, p, profissional).await?,
        (c, _) => c,
    };
    if e.pergunta {
        duvida(&mut tx, &s, compromisso, e.paciente_id, profissional).await?;
    }
    let paciente = if compromisso.is_some() && e.compromisso_id.is_none() { None } else { e.paciente_id };
    // Dois comandos de propósito: quem perdeu a corrida só enxerga o que o outro abriu num comando novo.
    let (abriu, mut a) = match (compromisso, paciente) {
        (Some(c), None) => {
            let (abriu, recusa) = abre_compromisso(&mut tx, &s, c, id, profissional).await?;
            let a = sqlx::query_as::<_, Atendimento>(tela!(
                "a.compromisso_id = $1 and a.profissional_id = $4 and a.enganado_em is null"
            ))
            .bind(c)
            .bind(!abriu)
            .bind(s.usuario)
            .bind(profissional)
            .fetch_optional(&mut *tx)
            .await?;
            (abriu, a.ok_or(recusa)?)
        }
        (None, Some(p)) => {
            let abriu = abre_avulso(&mut tx, &s, p, id, profissional).await?;
            let a = sqlx::query_as::<_, Atendimento>(tela!(
                "a.id = (select x.id from atendimentos x where x.paciente_id = $1 and x.profissional_id = $4 \
                 and x.situacao = 'aberto' order by x.comecou_em desc limit 1)"
            ))
            .bind(p)
            .bind(!abriu)
            .bind(s.usuario)
            .bind(profissional)
            .fetch_optional(&mut *tx)
            .await?;
            (abriu, a.ok_or_else(id_repetido)?)
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Diga o horário ou o paciente.")),
    };
    let outra = areas::de_outra(&mut tx, &s).await?;
    a.arruma(&mut tx, &s, &catalogo, &outra).await?;
    tx.commit().await?;
    Ok((if abriu { StatusCode::CREATED } else { StatusCode::OK }, Json(a)))
}

/// Quem abre pela ficha abre o horário de hoje da pessoa com ele, se houver: quem está na sala primeiro, depois o mais
/// perto de agora. Com um atendimento já aberto, é ele que continua.
async fn o_de_hoje(tx: &mut Tx, s: &Sessao, paciente: Uuid, profissional: Uuid) -> Resposta<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "select c.id from compromissos c where c.paciente_id = $1 and c.profissional_id = $2 \
             and c.situacao in ('marcado', 'confirmado', 'chegou', 'atendimento') \
             and c.inicio >= date_trunc('day', now() at time zone $3) at time zone $3 \
             and c.inicio < (date_trunc('day', now() at time zone $3) + interval '1 day') at time zone $3 \
             and not exists (select from atendimentos x where x.paciente_id = $1 and x.profissional_id = $2 and x.situacao = 'aberto') \
             and not exists (select from atendimentos x where x.compromisso_id = c.id and x.enganado_em is null) \
         order by (c.situacao in ('chegou', 'atendimento')) desc, abs(extract(epoch from c.inicio - now())) limit 1",
    )
    .bind(paciente)
    .bind(profissional)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O que merece uma pergunta antes de nascer outra folha: a pessoa já foi atendida hoje fora deste horário, ou está
/// agora com um colega. Continuar o que está aberto nunca pergunta.
async fn duvida(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Option<Uuid>,
    paciente: Option<Uuid>,
    profissional: Uuid,
) -> Resposta<()> {
    type Achado = (String, Option<String>, Option<String>, bool);
    let Some((nome, hora, colega, marcado)): Option<Achado> = sqlx::query_as(
        "select coalesce(p.nome_social, p.nome), \
             (select to_char(a.comecou_em at time zone $4, 'HH24:MI') from atendimentos a where a.paciente_id = p.id \
                 and a.profissional_id = $3 and a.situacao = 'encerrado' and a.enganado_em is null \
                 and ($1::uuid is null or a.compromisso_id is null \
                      or exists (select from compromissos k where k.id = a.compromisso_id and k.pelo_atendimento)) \
                 and (a.comecou_em at time zone $4)::date = (now() at time zone $4)::date order by a.comecou_em desc limit 1), \
             (select f.nome from atendimentos a join profissionais f on f.id = a.profissional_id where a.paciente_id = p.id \
                 and a.profissional_id <> $3 and a.situacao = 'aberto' \
                 and (a.comecou_em at time zone $4)::date = (now() at time zone $4)::date order by a.comecou_em desc limit 1), \
             $1::uuid is not null \
         from pacientes p where p.id = coalesce($2, (select c.paciente_id from compromissos c where c.id = $1)) \
             and not exists (select from atendimentos a where a.paciente_id = p.id and a.profissional_id = $3 \
                 and a.situacao = 'aberto' and ($1::uuid is null or a.compromisso_id = $1))",
    )
    .bind(compromisso)
    .bind(paciente)
    .bind(profissional)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(());
    };
    match (hora, colega) {
        (Some(h), _) => {
            Err(Erro::conflito("ja_atendeu_hoje", format!("Você já atendeu {nome} hoje, às {h}.")))
        }
        // Com horário marcado também com você, a pessoa só troca de sala: não há o que perguntar.
        (None, Some(c)) if !marcado => {
            Err(Erro::conflito("com_colega", format!("{nome} está agora com {c}.")))
        }
        _ => Ok(()),
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct EmAberto {
    id: Uuid,
    paciente_id: Uuid,
    paciente: String,
    compromisso_id: Option<Uuid>,
    #[serde(with = "rfc3339")]
    comecou_em: OffsetDateTime,
}

/// O que quem atende começou e ainda não encerrou, com horário ou sem, de hoje ou de antes.
pub async fn abertos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as::<_, EmAberto>(
        "select a.id, a.paciente_id, coalesce(p.nome_social, p.nome) as paciente, a.compromisso_id, a.comecou_em \
         from atendimentos a join pacientes p on p.id = a.paciente_id \
         where a.profissional_id = $1 and a.situacao = 'aberto' order by a.comecou_em desc, a.id limit 50",
    )
    .bind(profissional)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

pub fn id_repetido() -> Erro {
    Erro::conflito("id_repetido", "Este registro já existe em outro lugar. Tente de novo.")
}

/// Devolve se abriu agora e o motivo da recusa, para quando não há atendimento desta pessoa neste horário.
async fn abre_compromisso(
    tx: &mut Tx,
    s: &Sessao,
    compromisso: Uuid,
    id: Uuid,
    profissional: Uuid,
) -> Resposta<(bool, Erro)> {
    // O `for update` põe os cliques em fila; o índice único garante mesmo que alguém fure a fila.
    type Aberto = (bool, String, bool, bool, Option<i32>, Option<i32>);
    let (abriu, situacao, meu, outro_dia, _, _): Aberto = sqlx::query_as(
        "with c as materialized ( \
             select id, paciente_id, profissional_id, situacao, \
                 (inicio at time zone $7)::date > (now() at time zone $7)::date as outro_dia \
             from compromissos where id = $2 for update), \
         novo as ( \
             insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id) \
             select $1, $3, c.paciente_id, c.profissional_id, c.id from c \
             where c.profissional_id = $4 and not c.outro_dia and c.situacao in ('marcado', 'confirmado', 'chegou', 'atendimento') \
             on conflict do nothing returning id, versao), \
         comp as ( \
             update compromissos k set situacao = 'atendimento', chegou_em = coalesce(k.chegou_em, now()), \
                 comecou_em = coalesce(k.comecou_em, now()), versao = k.versao + 1 \
             from novo where k.id = $2 and k.situacao <> 'atendimento' returning k.id, k.versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $5, $6, 'abriu_atendimento', 'atendimento', novo.id from novo) \
         select exists (select from novo), c.situacao, c.profissional_id = $4, c.outro_dia, \
             (select avisa('atendimento', id, versao) from novo), \
             (select avisa('compromisso', id, versao) from comp) \
         from c",
    )
    .bind(s.clinica.id)
    .bind(compromisso)
    .bind(id)
    .bind(profissional)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let recusa = if !meu {
        Erro::conflito("outro_profissional", "Este horário é de outro profissional.")
    } else if matches!(situacao.as_str(), "cancelado" | "faltou" | "finalizado") {
        Erro::conflito(
            "nao_abre",
            "Este horário já foi fechado. Se o paciente está aí, abra pela ficha dele.",
        )
    } else if outro_dia {
        Erro::conflito(
            "ainda_nao",
            "Este horário é de um dia que ainda não veio. Se o paciente está aí, abra pela ficha dele.",
        )
    } else {
        id_repetido()
    };
    Ok((abriu, recusa))
}

async fn abre_avulso(
    tx: &mut Tx,
    s: &Sessao,
    paciente: Uuid,
    id: Uuid,
    profissional: Uuid,
) -> Resposta<bool> {
    let (abriu, _): (bool, Option<i32>) = sqlx::query_as(
        "with novo as ( \
             insert into atendimentos (clinica_id, id, paciente_id, profissional_id) \
             select $1, $3, p.id, $4 from pacientes p where p.id = $2 and not exists ( \
                 select from atendimentos x where x.paciente_id = $2 and x.profissional_id = $4 and x.situacao = 'aberto') \
             on conflict do nothing returning id, versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $5, $6, 'abriu_atendimento', 'atendimento', novo.id from novo) \
         select exists (select from novo), (select avisa('atendimento', id, versao) from novo) \
         from pacientes p where p.id = $2",
    )
    .bind(s.clinica.id)
    .bind(paciente)
    .bind(id)
    .bind(profissional)
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    Ok(abriu)
}

#[derive(Deserialize)]
pub struct Rascunho {
    versao: i32,
    texto: Option<String>,
    marcas: Option<Value>,
    exame: Option<Value>,
}

#[derive(sqlx::FromRow)]
struct Gravado {
    nova: Option<i32>,
    repetido: bool,
    versao: i32,
    situacao: String,
    meu: bool,
}

/// A escrita mais frequente do sistema: um comando só, sem histórico e sem evento. O `NOTIFY` põe em fila o
/// fechamento de todas as transações do banco, e aqui ninguém está esperando a novidade.
pub async fn rascunho(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Rascunho>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    let desenho = || Erro::invalido("desenho_invalido", "As marcas vieram fora do formato.");
    if let Some(m) = &e.marcas {
        let l = m.as_array().ok_or_else(desenho)?;
        if l.len() > 200 || l.iter().any(|m| !m.is_object()) {
            return Err(desenho());
        }
        aceita_json(m)?;
    }
    if let Some(x) = &e.exame {
        x.as_object().ok_or_else(desenho)?;
        aceita_json(x)?;
    }
    let texto = e.texto.map(|t| aceita(t, TEXTO_MAX)).transpose()?;
    let partes =
        i16::from(texto.is_some()) + 2 * i16::from(e.marcas.is_some()) + 4 * i16::from(e.exame.is_some());
    if partes == 0 {
        return Err(Erro::invalido("pedido_invalido", "Nada para salvar."));
    }
    let mut tx = app.tx(&s).await?;
    // `repetido`: a rede caiu depois de gravar e a tela mandou de novo. As mesmas partes, com o mesmo conteúdo, e
    // só uma versão à frente: é o mesmo envio, não um choque.
    let g = sqlx::query_as::<_, Gravado>(
        "with muda as ( \
             update atendimentos set texto = coalesce($3, texto), marcas = coalesce($4, marcas), \
                 exame = coalesce($5, exame), partes = $6, versao = versao + 1 \
             where id = $1 and versao = $2 and profissional_id = $7 and situacao = 'aberto' returning versao) \
         select (select versao from muda) as nova, a.versao, a.situacao, a.profissional_id = $7 as meu, \
             case when a.versao - 1 = $2 and a.partes = $6 then \
                 ($3 is null or a.texto = $3) and ($4 is null or a.marcas = $4) and ($5 is null or a.exame = $5) \
             else false end as repetido \
         from atendimentos a where a.id = $1",
    )
    .bind(id)
    .bind(e.versao)
    .bind(texto)
    .bind(e.marcas)
    .bind(e.exame)
    .bind(partes)
    .bind(profissional)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    match g {
        Gravado { nova: Some(v), .. } => Ok(Json(json!({ "versao": v }))),
        Gravado { meu: false, .. } => Err(Erro::SemAcesso),
        Gravado { situacao, .. } if situacao != "aberto" => Err(encerrado()),
        Gravado { repetido: true, versao, .. } => Ok(Json(json!({ "versao": versao }))),
        _ => Err(Erro::VersaoAntiga),
    }
}

fn encerrado() -> Erro {
    Erro::conflito("encerrado", "Este atendimento já foi encerrado. Para corrigir, escreva um complemento.")
}

#[derive(Deserialize)]
pub struct Encerramento {
    versao: i32,
    pin: String,
    /// O que foi feito, quando a consulta começou sem horário marcado.
    tipo_id: Option<Uuid>,
    /// Viu que a receita já assinada diz outra coisa que o texto de agora, e ela vale assim.
    #[serde(default)]
    receitas_vistas: bool,
}

#[derive(sqlx::FromRow)]
struct Fechando {
    paciente_id: Uuid,
    profissional_id: Uuid,
    compromisso_id: Option<Uuid>,
    situacao: String,
    texto: String,
    marcas: Value,
    exame: Value,
    ajuda_ia: Value,
    ajuda_ia_contada_em: Option<OffsetDateTime>,
    versao: i32,
    agora: OffsetDateTime,
}

impl Fechando {
    /// Nada do que o papel mostra mudou. A ajuda da IA contada ao paciente não mexe na versão.
    fn mesmo_texto(&self, o: &Self) -> bool {
        (self.paciente_id, self.ajuda_ia_contada_em, &self.texto)
            == (o.paciente_id, o.ajuda_ia_contada_em, &o.texto)
            && (&self.marcas, &self.exame, &self.ajuda_ia) == (&o.marcas, &o.exame, &o.ajuda_ia)
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Servico {
    id: Uuid,
    nome: String,
    duracao_min: i16,
    especialidade: Option<String>,
}

/// O que pode ter sido feito nesta consulta: o que quem atende faz. De quem ninguém disse o que faz, o que a clínica faz.
async fn servicos_dela(tx: &mut Tx, id: Uuid) -> Resposta<Vec<Servico>> {
    Ok(sqlx::query_as(
        "select t.id, t.nome, coalesce(pt.duracao_min, t.duracao_min) as duracao_min, t.especialidade \
         from atendimentos a join tipos_atendimento t on t.ativo \
         left join profissional_tipos pt on pt.profissional_id = a.profissional_id and pt.tipo_id = t.id \
         where a.id = $1 and (pt.tipo_id is not null or not exists (select from profissional_tipos f \
             join tipos_atendimento y on y.id = f.tipo_id and y.ativo where f.profissional_id = a.profissional_id)) \
         order by t.ordem, t.nome, t.id",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?)
}

/// O horário que a recepção marcou com a pessoa já na sala.
#[derive(Serialize, sqlx::FromRow)]
pub struct Marcado {
    #[serde(skip)]
    id: Uuid,
    #[serde(skip)]
    situacao: String,
    tipo_id: Uuid,
    nome: String,
    duracao_min: i16,
    especialidade: Option<String>,
    /// A recepção já finalizou ou já pôs numa conta: o serviço não muda mais por aqui.
    fechado: bool,
}

/// O que ainda nem começou fica para a hora dele. O que a recepção já finalizou com a pessoa na sala é este mesmo.
macro_rules! marcado {
    ($fim:literal) => {
        concat!(
            "select c.id, c.situacao, c.tipo_id, t.nome, t.duracao_min, t.especialidade, c.situacao = 'finalizado' \
                 or exists (select from lancamentos l where l.compromisso_id = c.id and l.situacao <> 'cancelado') \
                 or exists (select from pacote_usos u where u.compromisso_id = c.id and u.vale) as fechado \
             from atendimentos a join compromissos c on c.paciente_id = a.paciente_id and c.profissional_id = a.profissional_id \
                 and (c.inicio at time zone $2)::date = (a.comecou_em at time zone $2)::date \
                 join tipos_atendimento t on t.id = c.tipo_id \
             where a.id = $1 and not exists (select from atendimentos x where x.compromisso_id = c.id and x.enganado_em is null) \
                 and (c.situacao in ('atendimento', 'chegou') or c.situacao in ('marcado', 'confirmado') and c.inicio <= now() \
                     or c.situacao = 'finalizado' and coalesce(c.terminou_em, now()) >= a.comecou_em) \
             order by array_position(array['atendimento', 'chegou', 'confirmado', 'marcado', 'finalizado'], c.situacao), c.inicio desc \
             limit 1",
            $fim
        )
    };
}

/// O que a tela pergunta antes do PIN quando a consulta começou sem horário. Sai daqui, e não da agenda: quem atende sem
/// ver a agenda também precisa encerrar. Só quem atende lê, e só da própria consulta.
pub async fn servicos(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    let (dono, compromisso): (Uuid, Option<Uuid>) =
        sqlx::query_as("select profissional_id, compromisso_id from atendimentos where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if dono != profissional {
        return Err(Erro::SemAcesso);
    }
    let (itens, marcado) = if compromisso.is_some() {
        (Vec::new(), None)
    } else {
        let m: Option<Marcado> =
            sqlx::query_as(marcado!("")).bind(id).bind(&s.clinica.fuso).fetch_optional(&mut *tx).await?;
        (servicos_dela(&mut tx, id).await?, m)
    };
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens, "marcado": marcado })))
}

fn servico_de_outro() -> Erro {
    Erro::invalido("servico_de_outro", "Escolha um serviço que você faz.")
}

/// O horário da consulta que começou sem nenhum. Se a recepção marcou a pessoa enquanto ela estava na sala, é aquele.
/// Senão nasce um encaixe na hora em que começou: é da agenda que o dia, a produção e o que falta receber partem. Só
/// fica sem horário na clínica que não tem serviço nenhum. Junto vem o nome do serviço da recepção, quando ele valeu no
/// lugar do que quem atendeu disse.
async fn horario_da_consulta(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    tipo: Option<Uuid>,
) -> Resposta<(Option<Uuid>, Option<String>)> {
    let marcado: Option<Marcado> = sqlx::query_as(marcado!(" for update of c"))
        .bind(id)
        .bind(&s.clinica.fuso)
        .fetch_optional(&mut **tx)
        .await?;
    let muda = tipo.filter(|t| marcado.as_ref().is_none_or(|m| m.tipo_id != *t));
    if let Some(m) = marcado {
        if m.situacao == "finalizado" {
            return Ok((Some(m.id), muda.map(|_| m.nome)));
        }
        // Vale o que quem atendeu disse que fez. Com dinheiro já ligado ao horário, vale o que foi cobrado, e a tela conta.
        let troca = muda.filter(|_| !m.fechado);
        if let Some(t) = troca
            && !servicos_dela(tx, id).await?.iter().any(|x| x.id == t)
        {
            return Err(servico_de_outro());
        }
        sqlx::query(
            "update compromissos c set situacao = 'atendimento', chegou_em = coalesce(c.chegou_em, a.comecou_em), \
                 comecou_em = coalesce(c.comecou_em, a.comecou_em), tipo_id = coalesce($3, c.tipo_id) \
             from atendimentos a where a.id = $1 and c.id = $2",
        )
        .bind(id)
        .bind(m.id)
        .bind(troca)
        .execute(&mut **tx)
        .await?;
        return Ok((Some(m.id), muda.filter(|_| m.fechado).map(|_| m.nome)));
    }
    // Daqui sai o que falta receber: com mais de um serviço possível, ninguém escolhe por quem atendeu.
    let pode = servicos_dela(tx, id).await?;
    let feito = match (tipo, pode.as_slice()) {
        (Some(t), v) if v.iter().any(|x| x.id == t) => t,
        (Some(_), _) => return Err(servico_de_outro()),
        (None, []) => return Ok((None, None)),
        (None, [um]) => um.id,
        (None, _) => {
            return Err(Erro::invalido(
                "falta_servico",
                "Diga o que foi feito antes de encerrar. Se a lista não aparecer, atualize a página: o texto está guardado.",
            ));
        }
    };
    // Entra em atendimento, e quem encerra finaliza logo depois: é nessa passagem que nascem a produção e a sessão do pacote.
    let novo = novo_id();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, \
             encaixe, pelo_atendimento, chegou_em, comecou_em, por_video, criado_por) \
         select a.clinica_id, $2, a.paciente_id, d.id, d.sala_id, t.id, a.comecou_em, \
             a.comecou_em + make_interval(mins => coalesce(pt.duracao_min, t.duracao_min)), 'atendimento', \
             true, true, a.comecou_em, a.comecou_em, null, $4 \
         from atendimentos a join profissionais d on d.id = a.profissional_id join tipos_atendimento t on t.id = $3 \
         left join profissional_tipos pt on pt.profissional_id = d.id and pt.tipo_id = t.id where a.id = $1",
    )
    .bind(id)
    .bind(novo)
    .bind(feito)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await?;
    Ok((Some(novo), None))
}

/// O que se vai fechar, travado, com tudo o que precisa estar certo para isso.
async fn fechando(
    tx: &mut Tx,
    id: Uuid,
    profissional: Uuid,
    versao: i32,
    vistas: bool,
) -> Resposta<Fechando> {
    let a = sqlx::query_as::<_, Fechando>(
        "select paciente_id, profissional_id, compromisso_id, situacao, texto, marcas, exame, ajuda_ia, ajuda_ia_contada_em, versao, now() as agora \
         from atendimentos where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if a.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if a.situacao != "aberto" {
        return Err(encerrado());
    }
    if a.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    if !tem_texto(&a.texto) {
        return Err(Erro::invalido("falta_evolucao", "Escreva a evolução antes de encerrar."));
    }
    receitas_do_texto(tx, id, &a.texto, vistas).await?;
    Ok(a)
}

/// O texto que se vai trancar e a receita que saiu dele dizem a mesma coisa? Rascunho que mudou não deixa encerrar. A
/// assinada não muda mais: encerra quem viu as duas frases e disse que ela vale assim (`vistas`), ou cancela.
async fn receitas_do_texto(tx: &mut Tx, id: Uuid, texto: &str, vistas: bool) -> Resposta<()> {
    let receitas: Vec<(String, Jsonb<Vec<Item>>)> = sqlx::query_as(
        "select situacao, itens from receitas where atendimento_id = $1 and situacao <> 'cancelada' and not cuidado",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    for (situacao, itens) in receitas {
        if let Some(n) = jeito::soltos(&itens, texto).first().filter(|_| !(vistas && situacao == "assinada"))
        {
            return Err(jeito::solta(&itens[*n].nome));
        }
    }
    Ok(())
}

/// O pedaço do texto que fala de remédio precisa de resposta antes de trancar. Só para quem receita remédio.
async fn trechos_respondidos(
    tx: &mut Tx,
    s: &Sessao,
    c: &Catalogo,
    id: Uuid,
    profissional: Uuid,
) -> Resposta<()> {
    if !s.permissoes.tem(Permissao::Prescrever) {
        return Ok(());
    }
    match receitas::prescreve_cuidado(tx, profissional).await {
        Ok(false) => trechos::confere(tx, id, c).await,
        Ok(true) | Err(Erro::Conflito { .. }) => Ok(()),
        Err(e) => Err(e),
    }
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Encerramento>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let profissional = s.exige_profissional()?;
    app.exige_pin(&s, &e.pin).await?;
    let mut caneta = Caneta::da_pessoa(&app, &s, &e.pin).await?;
    let catalogo = catalogo::do_banco(&app, &s).await?;
    // Com certificado, o papel se desenha e se assina sem transação aberta. Depois tudo se confere de novo, travado.
    let mut pronto = None;
    if caneta.digital() {
        let mut tx = app.tx(&s).await?;
        let a = fechando(&mut tx, id, profissional, e.versao, e.receitas_vistas).await?;
        trechos_respondidos(&mut tx, &s, &catalogo, id, profissional).await?;
        let registro = Registro::busca(&mut tx, &app, &s, id, false).await?;
        tx.commit().await?;
        let (casa, rascunho) = registro.rascunho(id, &caneta);
        match papeis::prepara(&casa, &caneta, vec![rascunho]).await {
            Ok(p) => pronto = Some((a, casa.agora, p)),
            // Papel que não sai não segura o prontuário: encerra, e fica para assinar à mão.
            Err(Erro::Invalido { .. }) => {
                caneta = Caneta::de_tinta();
                caneta.aviso = Some("papel_nao_saiu");
            }
            Err(e) => return Err(e),
        }
    }
    let mut tx = app.tx(&s).await?;
    let mut a = fechando(&mut tx, id, profissional, e.versao, e.receitas_vistas).await?;
    trechos_respondidos(&mut tx, &s, &catalogo, id, profissional).await?;
    if let Some((antes, quando, _)) = &pronto {
        if !a.mesmo_texto(antes) {
            return Err(Erro::VersaoAntiga);
        }
        // A hora que está no papel é a que fica no registro e no selo.
        a.agora = *quando;
    }
    let assinou = serde_json::to_value(Registro::busca(&mut tx, &app, &s, id, false).await?.assina())
        .map_err(|e| Erro::Interno(e.to_string()))?;
    let dono = Dono { clinica: s.clinica.id, id, paciente: a.paciente_id, profissional, quando: a.agora };
    let ajuda = (&a.ajuda_ia, a.ajuda_ia_contada_em);
    let r = resumo::de_atendimento(&dono, &a.texto, &a.marcas, &a.exame, ajuda, Some(&assinou));
    let (horario, valeu) = match a.compromisso_id {
        None => horario_da_consulta(&mut tx, &s, id, e.tipo_id).await?,
        ja => (ja, None),
    };
    let (versao, _, _): (i32, Option<i32>, Option<i32>) = sqlx::query_as(
        "with fecha as ( \
             update atendimentos set situacao = 'encerrado', encerrado_em = $3, encerrado_por = $4, \
                 resumo_hash = $5, compromisso_id = $8, assinou = $9, versao = versao + 1 where id = $2 returning id, versao, compromisso_id), \
         comp as ( \
             update compromissos k set situacao = 'finalizado', terminou_em = $3, versao = k.versao + 1, \
                 retorno_em = coalesce(k.retorno_em, ($3 at time zone $7)::date + \
                     (select t.retorno_dias from tipos_atendimento t where t.id = k.tipo_id)) \
             from fecha where k.id = fecha.compromisso_id and k.situacao not in ('finalizado', 'cancelado', 'faltou') \
             returning k.id, k.versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             values ($1, $6, $4, 'encerrou_atendimento', 'atendimento', $2)) \
         select versao, avisa('atendimento', id, versao), (select avisa('compromisso', id, versao) from comp) \
         from fecha",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(a.agora)
    .bind(s.usuario)
    .bind(r.as_slice())
    .bind(novo_id())
    .bind(&s.clinica.fuso)
    .bind(horario)
    .bind(&assinou)
    .fetch_one(&mut *tx)
    .await?;
    let digital = pronto.is_some();
    if let Some((_, _, prontos)) = &pronto {
        papeis::grava(&mut tx, &s, prontos).await?;
    }
    tx.commit().await?;
    let quando = a.agora.format(&time::format_description::well_known::Rfc3339);
    Ok(Json(
        json!({ "versao": versao, "encerrado_em": quando.ok(), "resumo_hash": resumo::hexa(&r), "valeu_o_marcado": valeu,
            "digital": digital, "aviso_certificado": caneta.aviso }),
    ))
}

#[derive(Deserialize)]
pub struct NovoAdendo {
    id: Option<Uuid>,
    texto: String,
    pin: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Adendo {
    id: Uuid,
    texto: String,
    autor: String,
    #[serde(with = "rfc3339")]
    criado_em: OffsetDateTime,
}

pub async fn adendo(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<NovoAdendo>,
) -> Resposta<(StatusCode, Json<Adendo>)> {
    s.exige(Permissao::EditarProntuario)?;
    s.exige_profissional()?;
    let texto = aceita(e.texto, 10_000)?.trim().to_owned();
    if texto.is_empty() {
        return Err(Erro::invalido("pedido_invalido", "Escreva o complemento."));
    }
    app.exige_pin(&s, &e.pin).await?;
    let novo = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let (situacao, criado_em, _): (String, Option<OffsetDateTime>, Option<i32>) = sqlx::query_as(
        "with novo as ( \
             insert into adendos (clinica_id, id, atendimento_id, texto, usuario_id, assinou) \
             select $1, $3, a.id, $4, $5, $8 from atendimentos a where a.id = $2 and a.situacao = 'encerrado' \
                 and (a.profissional_id = any($7)) is not true \
             on conflict do nothing returning criado_em), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, $6, $5, 'emendou_atendimento', 'atendimento', $2, jsonb_build_object('adendo', $3) from novo) \
         select a.situacao, (select criado_em from novo), \
             (select avisa('atendimento', a.id, a.versao) from novo) \
         from atendimentos a where a.id = $2 and (a.profissional_id = any($7)) is not true",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(novo)
    .bind(&texto)
    .bind(s.usuario)
    .bind(novo_id())
    .bind(outra.profissionais)
    .bind(&s.nome)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if situacao == "aberto" {
        return Err(Erro::conflito("aberto", "O atendimento ainda está aberto. Escreva direto nele."));
    }
    let a = if let Some(criado_em) = criado_em {
        Adendo { id: novo, texto, autor: s.nome.clone(), criado_em }
    } else {
        // O mesmo adendo mandado de novo: devolve o que já está gravado.
        sqlx::query_as::<_, Adendo>(
            "select d.id, d.texto, coalesce(d.assinou, u.nome) as autor, d.criado_em from adendos d join usuarios u on u.id = d.usuario_id \
             where d.id = $1 and d.atendimento_id = $2 and d.usuario_id = $3",
        )
        .bind(novo)
        .bind(id)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(id_repetido)?
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}
