//! A cirurgia, do preparo ao fim: a lista de conferência, a linha da anestesia e a ficha em papel. Quem anestesia anota
//! com uma mão só e pressa: o ponto entra com o relógio daqui, repete sem duplicar e não espera quem está escrevendo.

use assinatura::{Casa, dados, papeis};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use nucleo::{
    App, Erro,
    Permissao::{EditarProntuario, VerProntuario},
    Resposta, Sessao, auditoria,
    banco::Tx,
    bicho::{self, Medido},
    erro::{Busca, Caminho, Corpo},
    eventos, novo_id,
    sessao::Quem,
};
use papel::{Formato, Peca};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    anestesia,
    tipos::{Dia, Hora, cuida, entra, leu, talvez, texto, veio},
};

const MODULO: &str = "cirurgia_animal";
const PAPEIS: [&str; 5] = ["cirurgia", "anestesia", "auxiliar", "instrumentacao", "apoio"];

/// Uma parada do roteiro. Os ids ficam gravados nas cirurgias: mudar o texto pode, trocar o id não.
#[derive(Serialize)]
pub struct Etapa {
    pub id: &'static str,
    pub titulo: &'static str,
    quando: &'static str,
    pub itens: &'static [Item],
}
#[derive(Serialize)]
pub struct Item {
    pub id: &'static str,
    pub texto: &'static str,
}
const fn i(id: &'static str, texto: &'static str) -> Item {
    Item { id, texto }
}

/// Inspirado nas três paradas da lista de cirurgia segura da Organização Mundial da Saúde, com as nossas palavras e o
/// que muda quando o paciente é um animal.
pub const ROTEIRO: [Etapa; 3] = [
    Etapa {
        id: "antes",
        titulo: "Antes da anestesia",
        quando: "Com o animal ainda acordado",
        itens: &[
            i("certo", "É este animal, e é este procedimento"),
            i("autorizacao", "O tutor autorizou por escrito"),
            i("jejum", "O jejum foi conferido com o tutor"),
            i("peso", "Foi pesado hoje, e as doses usam esse peso"),
            i("alergias", "As alergias foram ditas em voz alta"),
            i("aparelhos", "Oxigênio, aparelho e monitor testados"),
            i("emergencia", "Tubo, acesso e remédio de emergência à mão"),
        ],
    },
    Etapa {
        id: "pausa",
        titulo: "Pausa antes do corte",
        quando: "Todo mundo para e escuta",
        itens: &[
            i("equipe", "Cada um disse o nome e o que vai fazer"),
            i("lugar", "O lugar e o lado do corte estão confirmados"),
            i("antibiotico", "Antibiótico dado na hora certa, ou não é o caso"),
            i("material", "Material estéril, dentro da validade e contado"),
            i("riscos", "O que pode complicar foi dito, e o que fazer também"),
        ],
    },
    Etapa {
        id: "fim",
        titulo: "Antes de sair da sala",
        quando: "Com a equipe ainda junta",
        itens: &[
            i("contagem", "Gaze, agulha e instrumento contados de novo"),
            i("amostras", "Amostra com o nome do animal, quando há"),
            i("dor", "O cuidado com a dor está combinado"),
            i("aquecido", "O animal está aquecido e com a via livre"),
            i("vigia", "Quem fica de olho até ele acordar está escolhido"),
        ],
    },
];

macro_rules! cirurgia {
    ($resto:literal) => {
        concat!(
            "select jsonb_build_object('id', c.id, 'atendimento_id', c.atendimento_id, 'procedimento', c.procedimento, 'situacao', c.situacao, \
                 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome), 'especie', a.especie, 'raca', a.raca, \
                     'tutor', case when t.id is not null then jsonb_build_object('id', t.id, 'nome', t.nome, 'telefone', t.telefone) end, \
                     'peso', peso_do_animal(p.id), \
                     'alergias', (select coalesce(jsonb_agg(l.substancia order by l.substancia), '[]') from alergias l \
                         where l.clinica_id = c.clinica_id and l.paciente_id = c.paciente_id and l.retirada_em is null)), \
                 'marcada_para', to_jsonb(c.marcada_para), 'jejum_desde', to_jsonb(c.jejum_desde), 'risco', c.risco, 'equipe', c.equipe, \
                 'checagem', c.checagem, 'comecou_em', to_jsonb(c.comecou_em), 'terminou_em', to_jsonb(c.terminou_em), 'descricao', c.descricao, \
                 'encerrada', case when c.encerrada_em is not null then (select jsonb_build_object('quando', to_jsonb(c.encerrada_em), \
                     'por', f.nome, 'conselho', f.conselho) from profissionais f where f.clinica_id = c.clinica_id and f.id = c.profissional_id) end, \
                 'pontos', (select count(*) from cirurgia_linha l where l.clinica_id = c.clinica_id and l.cirurgia_id = c.id), 'versao', c.versao) \
             from cirurgias c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
                 left join animais a on a.clinica_id = c.clinica_id and a.paciente_id = c.paciente_id \
                 left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
             where c.clinica_id = $1 ",
            $resto
        )
    };
}

macro_rules! ponto {
    () => {
        "jsonb_build_object('id', l.id, 'quando', to_jsonb(l.quando), 'chegou_em', to_jsonb(l.chegou_em), 'tipo', l.tipo, 'fc', l.fc, 'fr', l.fr, 'spo2', l.spo2, \
             'temp', l.temp::float8, 'pas', l.pas, 'etco2', l.etco2, 'nota', l.nota, 'remedio', l.remedio, 'dose', l.dose, \
             'por', (select u.nome from usuarios u where u.clinica_id = l.clinica_id and u.id = l.por), \
             'pode_tirar', l.por = $1 and l.chegou_em > now() - interval '15 minutes' and c.situacao <> 'encerrada')"
    };
}

/// Inteira: com a linha e o roteiro.
async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let mut c: Value = sqlx::query_scalar(cirurgia!("and c.id = $2"))
        .bind(s.clinica.id)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    c["linha"] = sqlx::query_scalar(concat!(
        "select coalesce(jsonb_agg(",
        ponto!(),
        " order by l.quando, l.id), '[]') from cirurgia_linha l join cirurgias c on c.clinica_id = l.clinica_id and c.id = l.cirurgia_id \
          where l.cirurgia_id = $2"
    ))
    .bind(s.usuario)
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    c["roteiro"] = json!(ROTEIRO);
    // Com elas a tela pergunta na hora, mesmo sem internet.
    c["faixas"] = json!(c["paciente"]["especie"].as_str().and_then(bicho::faixas));
    Ok(c)
}

#[derive(Deserialize)]
pub struct Quais {
    dia: Option<Dia>,
    situacao: Option<String>,
}

/// Sem dia, o que está aberto e o que é de hoje. Mostra texto do prontuário de cada um: a leitura fica no histórico.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    if q.situacao.as_deref().is_some_and(|t| !["preparo", "andando", "recuperacao", "encerrada"].contains(&t))
    {
        return Err(Erro::invalido("situacao_invalida", "Escolha a situação na lista."));
    }
    let itens: Vec<Value> = sqlx::query_scalar(cirurgia!(
        "and ($4::text is null or c.situacao = $4) \
         and (($2::date is null and c.situacao <> 'encerrada') \
              or (coalesce(c.comecou_em, c.marcada_para, c.criada_em) >= coalesce($2, (now() at time zone $3)::date)::timestamp at time zone $3 \
                  and coalesce(c.comecou_em, c.marcada_para, c.criada_em) < (coalesce($2, (now() at time zone $3)::date) + 1)::timestamp at time zone $3)) \
         order by coalesce(c.comecou_em, c.marcada_para, c.criada_em), c.id limit 200"
    ))
    .bind(s.clinica.id)
    .bind(q.dia)
    .bind(&s.clinica.fuso)
    .bind(&q.situacao)
    .fetch_all(&mut *tx)
    .await?;
    let ids: Vec<Uuid> =
        itens.iter().filter_map(|c| c["paciente"]["id"].as_str()).filter_map(|i| i.parse().ok()).collect();
    let agora: Hora = sqlx::query_scalar("select now()").fetch_one(&mut *tx).await?;
    sqlx::query("select anota_leitura($1, p) from unnest($2::uuid[]) p")
        .bind(s.usuario)
        .bind(ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "agora": agora, "itens": itens })))
}

/// O que a clínica mais anota em seis meses, para a tela pôr a um toque. Só o nome: sem dose e sem paciente, e por isso
/// não conta como leitura de prontuário. O evento é texto livre: só entra o curto que se repete em mais de uma cirurgia.
pub async fn usados(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    let v: Value = sqlx::query_scalar(
        "with g as (select tipo, (array_agg(t order by chegou_em desc))[1] as nome, count(*) as n, max(chegou_em) as em, \
                count(distinct cirurgia_id) as cirurgias \
             from (select tipo, cirurgia_id, chegou_em, coalesce(remedio, nota) as t from cirurgia_linha \
                 where tipo <> 'medida' and chegou_em > now() - interval '6 months') l \
             where tipo = 'remedio' or length(t) <= 60 group by tipo, sem_acento(t)), \
         o as (select tipo, nome, row_number() over (partition by tipo order by n desc, em desc, nome) as ordem from g \
             where tipo = 'remedio' or cirurgias > 1) \
         select jsonb_build_object( \
             'remedios', coalesce(jsonb_agg(nome order by ordem) filter (where tipo = 'remedio'), '[]'), \
             'eventos', coalesce(jsonb_agg(nome order by ordem) filter (where tipo = 'evento'), '[]')) from o where ordem <= 12",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(v))
}

pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    leu(&mut tx, &s, paciente).await?;
    let itens: Vec<Value> = sqlx::query_scalar(cirurgia!(
        "and c.paciente_id = $2 and not exists (select from atendimentos t where t.clinica_id = c.clinica_id and t.id = c.atendimento_id \
             and t.enganado_em is not null) order by coalesce(c.comecou_em, c.marcada_para, c.criada_em) desc, c.id desc limit 100"
    ))
    .bind(s.clinica.id)
    .bind(paciente)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    let c = le(&mut tx, &s, id).await?;
    sqlx::query("select anota_leitura($1, paciente_id) from cirurgias where id = $2")
        .bind(s.usuario)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Serialize, Deserialize)]
pub struct Pessoa {
    papel: String,
    nome: String,
}

fn equipe(l: Vec<Pessoa>) -> Resposta<Jsonb<Vec<Pessoa>>> {
    let erro = |t: &str| Erro::invalido("equipe_invalida", t);
    if l.len() > 20 {
        return Err(erro("Cabem até 20 pessoas na equipe."));
    }
    let l = l.into_iter().map(|p| {
        if !PAPEIS.contains(&p.papel.as_str()) {
            return Err(erro("Escolha o que a pessoa faz na lista."));
        }
        let nome = talvez(Some(&p.nome), "o nome", 2, 120)?
            .ok_or_else(|| erro("Escreva o nome de cada pessoa da equipe."))?;
        Ok(Pessoa { papel: p.papel, nome })
    });
    Ok(Jsonb(l.collect::<Resposta<_>>()?))
}

fn risco(r: Option<i16>) -> Resposta<Option<i16>> {
    if r.is_some_and(|r| !(1..=5).contains(&r)) {
        return Err(Erro::invalido("risco_invalido", "O risco vai de 1 a 5."));
    }
    Ok(r)
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Checagem {
    antes: Vec<String>,
    pausa: Vec<String>,
    fim: Vec<String>,
}

/// Guarda na ordem do roteiro, sem repetir.
fn checagem(c: &Checagem) -> Resposta<Value> {
    let mut v = json!({});
    for (e, l) in ROTEIRO.iter().zip([&c.antes, &c.pausa, &c.fim]) {
        if l.iter().any(|x| !e.itens.iter().any(|i| i.id == x)) {
            return Err(Erro::invalido("checagem_invalida", "Um item não é desta lista. Recarregue a tela."));
        }
        v[e.id] = e.itens.iter().map(|i| i.id).filter(|i| l.iter().any(|x| x == i)).collect();
    }
    Ok(v)
}

fn procedimento(t: &str) -> Resposta<String> {
    texto(&t.split_whitespace().collect::<Vec<_>>().join(" "), "o procedimento", 2, 200)
}

/// O atendimento é deste paciente. O de outro, para quem pergunta, não existe.
async fn do_atendimento(tx: &mut Tx, atendimento: Option<Uuid>, paciente: Uuid) -> Resposta<()> {
    if atendimento.is_some() {
        sqlx::query("select 1 from atendimentos where id = $1 and paciente_id = $2")
            .bind(atendimento)
            .bind(paciente)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    }
    Ok(())
}

async fn fecha(mut tx: Tx, s: &Sessao, acao: &'static str, id: Uuid, versao: i32) -> Resposta<Json<Value>> {
    auditoria::registra(&mut tx, s, acao, "cirurgia", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "cirurgia", id, versao).await?;
    let c = le(&mut tx, s, id).await?;
    tx.commit().await?;
    Ok(Json(c))
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    procedimento: String,
    atendimento_id: Option<Uuid>,
    marcada_para: Option<Hora>,
    jejum_desde: Option<Hora>,
    risco: Option<i16>,
    #[serde(default)]
    equipe: Vec<Pessoa>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    let id = n.id.unwrap_or_else(novo_id);
    let ja: Option<Uuid> = sqlx::query_scalar("select paciente_id from cirurgias where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if let Some(dono) = ja {
        // O mesmo envio de novo.
        if dono != paciente {
            return Err(Erro::NaoEncontrado);
        }
        let c = le(&mut tx, &s, id).await?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(c)));
    }
    do_atendimento(&mut tx, n.atendimento_id, paciente).await?;
    let entrou = sqlx::query(
        "insert into cirurgias (clinica_id, id, paciente_id, atendimento_id, procedimento, marcada_para, jejum_desde, risco, equipe, criada_por) \
         select $1, $2, p.id, $4, $5, $6, $7, $8, $9, $10 from pacientes p where p.id = $3",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(n.atendimento_id)
    .bind(procedimento(&n.procedimento)?)
    .bind(n.marcada_para)
    .bind(n.jejum_desde)
    .bind(risco(n.risco)?)
    .bind(equipe(n.equipe)?)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if entrou == 0 {
        return Err(Erro::NaoEncontrado);
    }
    Ok((StatusCode::CREATED, fecha(tx, &s, "criou_cirurgia", id, 1).await?))
}

fn encerrada() -> Erro {
    Erro::conflito("cirurgia_encerrada", "Esta cirurgia já foi encerrada e não muda mais.")
}

#[derive(sqlx::FromRow)]
struct Presa {
    paciente_id: Uuid,
    situacao: String,
    descricao: Option<String>,
    checagem: Jsonb<Checagem>,
    versao: i32,
}

/// "Foi pesado hoje" só se marca com o peso na ficha: é dele que sai a dose.
async fn pesado_hoje(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<()> {
    let tem: bool = sqlx::query_scalar(
        "select coalesce(t.em > now() - interval '24 hours' or (t.em at time zone $2)::date = (now() at time zone $2)::date, false) \
         from (select (peso_do_animal($1) ->> 'em')::timestamptz as em) t",
    )
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .fetch_one(&mut **tx)
    .await?;
    if tem {
        return Ok(());
    }
    Err(Erro::conflito(
        "falta_o_peso",
        "O peso de hoje não está na ficha. Escreva o peso, e o item se marca.",
    ))
}

/// Trava a cirurgia aberta: ninguém encerra no meio de uma anotação.
async fn trava(tx: &mut Tx, id: Uuid) -> Resposta<Presa> {
    let p: Presa = sqlx::query_as(
        "select paciente_id, situacao, descricao, checagem, versao from cirurgias where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if p.situacao == "encerrada" { Err(encerrada()) } else { Ok(p) }
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    procedimento: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    atendimento_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    marcada_para: Option<Option<Hora>>,
    #[serde(default, deserialize_with = "veio")]
    risco: Option<Option<i16>>,
    #[serde(default, deserialize_with = "veio")]
    descricao: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    jejum_desde: Option<Option<Hora>>,
    equipe: Option<Vec<Pessoa>>,
    checagem: Option<Checagem>,
    situacao: Option<String>,
}

/// Um passo de cada vez, para a frente ou para trás.
fn anda(de: &str, para: &str) -> Resposta<()> {
    let ordem = ["preparo", "andando", "recuperacao"];
    let lugar = |t: &str| ordem.iter().position(|o| *o == t);
    let (Some(a), Some(b)) = (lugar(de), lugar(para)) else {
        return Err(Erro::invalido("situacao_invalida", "Escolha preparo, andando ou recuperação."));
    };
    if a.abs_diff(b) > 1 {
        return Err(Erro::conflito(
            "fora_de_ordem",
            "A cirurgia anda um passo de cada vez: preparo, andando e recuperação.",
        ));
    }
    Ok(())
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    // O que é do prontuário só quem atende escreve. O andamento, a enfermagem também.
    let clinico = m.procedimento.is_some()
        || m.atendimento_id.is_some()
        || m.marcada_para.is_some()
        || m.risco.is_some()
        || m.descricao.is_some();
    let mut tx = entra(&app, &s, if clinico { EditarProntuario } else { cuida(&s) }, MODULO).await?;
    let p = trava(&mut tx, id).await?;
    if p.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    if let Some(para) = &m.situacao {
        anda(&p.situacao, para)?;
    }
    do_atendimento(&mut tx, m.atendimento_id.flatten(), p.paciente_id).await?;
    if m.checagem.as_ref().is_some_and(|c| c.antes.iter().any(|i| i == "peso"))
        && !p.checagem.0.antes.iter().any(|i| i == "peso")
        // Sem as fichas ligadas não há onde escrever o peso, e o item vale pela palavra de quem marca.
        && app.modulo_ligado(&s, "modelos_especialidade").await?
    {
        pesado_hoje(&mut tx, &s, p.paciente_id).await?;
    }
    let descricao = m.descricao.as_ref().and_then(|t| t.as_deref());
    let descricao = descricao.map(|t| texto(t, "a descrição", 0, 20_000)).transpose()?;
    let versao: i32 = sqlx::query_scalar(
        "update cirurgias set procedimento = coalesce($2, procedimento), \
             atendimento_id = case when $3 then $4 else atendimento_id end, marcada_para = case when $5 then $6 else marcada_para end, \
             risco = case when $7 then $8 else risco end, descricao = case when $9 then nullif($10, '') else descricao end, \
             jejum_desde = case when $11 then $12 else jejum_desde end, equipe = coalesce($13, equipe), checagem = coalesce($14, checagem), \
             situacao = coalesce($15, situacao), \
             comecou_em = case $15 when 'preparo' then null when 'andando' then coalesce(comecou_em, now()) else comecou_em end, \
             terminou_em = case $15 when 'recuperacao' then coalesce(terminou_em, now()) when 'andando' then null when 'preparo' then null \
                 else terminou_em end, \
             versao = versao + 1 where id = $1 returning versao",
    )
    .bind(id)
    .bind(m.procedimento.as_deref().map(procedimento).transpose()?)
    .bind(m.atendimento_id.is_some())
    .bind(m.atendimento_id.flatten())
    .bind(m.marcada_para.is_some())
    .bind(m.marcada_para.flatten())
    .bind(m.risco.is_some())
    .bind(risco(m.risco.flatten())?)
    .bind(m.descricao.is_some())
    .bind(descricao)
    .bind(m.jejum_desde.is_some())
    .bind(m.jejum_desde.flatten())
    .bind(m.equipe.map(equipe).transpose()?)
    .bind(m.checagem.as_ref().map(checagem).transpose()?)
    .bind(&m.situacao)
    .fetch_one(&mut *tx)
    .await?;
    fecha(tx, &s, "mudou_cirurgia", id, versao).await
}

#[derive(Default, Deserialize)]
pub struct Ponto {
    id: Option<Uuid>,
    tipo: String,
    fc: Option<i16>,
    fr: Option<i16>,
    spo2: Option<i16>,
    temp: Option<f64>,
    pas: Option<i16>,
    etco2: Option<i16>,
    nota: Option<String>,
    remedio: Option<String>,
    dose: Option<String>,
    /// Há quantos segundos foi medido, contados pelo relógio do aparelho que não anda para trás. Vale para o ponto
    /// que esperou a internet voltar.
    ha_s: Option<i64>,
    /// A pessoa olhou de novo o número que a Silvea estranhou.
    #[serde(default)]
    conferido: bool,
}

/// Duas horas. Mais do que isso não é espera, é outra ficha.
const ESPERA: i64 = 7200;

impl Ponto {
    fn confere(&mut self) -> Resposta<()> {
        if self.ha_s.is_some_and(|h| !(0..=ESPERA).contains(&h)) {
            return Err(Erro::invalido(
                "fora_da_faixa",
                "Este ponto foi medido há mais de duas horas. Anote um evento com a hora e o que foi visto.",
            ));
        }
        let vazio = |t: &str| Err(Erro::invalido("ponto_vazio", t));
        let texto_ = |t: &Option<String>, campo, de, ate| talvez(t.as_deref(), campo, de, ate);
        self.nota = texto_(&self.nota, "a nota", 1, 1000)?;
        self.remedio = texto_(&self.remedio, "o remédio", 2, 120)?;
        self.dose = texto_(&self.dose, "a dose", 1, 80)?;
        let faixas = [
            (self.fc.map(f64::from), 0.0, 1000.0, "A frequência do coração"),
            (self.fr.map(f64::from), 0.0, 400.0, "A respiração"),
            (self.spo2.map(f64::from), 0.0, 100.0, "A saturação"),
            (self.temp, 15.0, 50.0, "A temperatura"),
            (self.pas.map(f64::from), 0.0, 400.0, "A pressão"),
            (self.etco2.map(f64::from), 0.0, 200.0, "O gás carbônico"),
        ];
        for (v, de, ate, nome) in faixas {
            if v.is_some_and(|v| !(de..=ate).contains(&v)) {
                return Err(Erro::invalido(
                    "medida_invalida",
                    format!("{nome} vai de {de} a {ate}. Confira o número."),
                ));
            }
        }
        let mediu = faixas.iter().any(|f| f.0.is_some());
        let deu = self.remedio.is_some() || self.dose.is_some();
        match self.tipo.as_str() {
            "medida" if deu => vazio("Anote a medida e o remédio em dois pontos."),
            "medida" if !mediu => vazio("Anote pelo menos uma medida."),
            "remedio" if mediu => vazio("Anote a medida e o remédio em dois pontos."),
            "remedio" if self.remedio.is_none() => vazio("Diga qual foi o remédio."),
            "evento" if mediu || deu => {
                vazio("O evento é só texto. Anote a medida e o remédio em outro ponto.")
            }
            "evento" if self.nota.is_none() => vazio("Escreva o que aconteceu."),
            "medida" | "remedio" | "evento" => Ok(()),
            _ => vazio("Escolha medida, remédio ou evento."),
        }
    }
}

pub async fn anota(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut p): Corpo<Ponto>,
) -> Resposta<(StatusCode, Json<Value>)> {
    p.confere()?;
    let mut tx = entra(&app, &s, cuida(&s), MODULO).await?;
    let ponto = p.id.unwrap_or_else(novo_id);
    let um = |id: Uuid, ponto: Uuid| {
        sqlx::query_as::<_, (Value, i32)>(concat!(
            "select ",
            ponto!(),
            ", c.versao from cirurgia_linha l join cirurgias c on c.clinica_id = l.clinica_id and c.id = l.cirurgia_id \
              where l.cirurgia_id = $2 and l.id = $3"
        ))
        .bind(s.usuario)
        .bind(id)
        .bind(ponto)
    };
    // O mesmo toque que chegou duas vezes conta uma, mesmo que tenham encerrado no meio.
    if let Some((v, versao)) = um(id, ponto).fetch_optional(&mut *tx).await? {
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(json!({ "ponto": v, "versao": versao }))));
    }
    let presa = trava(&mut tx, id).await?;
    let especie: Option<String> = sqlx::query_scalar("select especie from animais where paciente_id = $1")
        .bind(presa.paciente_id)
        .fetch_optional(&mut *tx)
        .await?;
    let m = Medido { peso: None, fc: p.fc.map(f64::from), fr: p.fr.map(f64::from), temp: p.temp };
    bicho::confere(especie.as_deref(), &m, None, p.conferido)?;
    let novo = sqlx::query(
        // Nunca antes de a cirurgia começar, ou de ser aberta, enquanto está no preparo.
        "insert into cirurgia_linha (clinica_id, id, cirurgia_id, tipo, fc, fr, spo2, temp, pas, etco2, nota, remedio, dose, por, quando) \
         select $1, $2, c.id, $4, $5, $6, $7, round($8::numeric, 1), $9, $10, $11, $12, $13, $14, \
             least(now(), greatest(now() - make_interval(secs => $15), coalesce(c.comecou_em, c.criada_em))) \
         from cirurgias c where c.id = $3 on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(ponto)
    .bind(id)
    .bind(&p.tipo)
    .bind(p.fc)
    .bind(p.fr)
    .bind(p.spo2)
    .bind(p.temp)
    .bind(p.pas)
    .bind(p.etco2)
    .bind(&p.nota)
    .bind(&p.remedio)
    .bind(&p.dose)
    .bind(s.usuario)
    .bind(p.ha_s.unwrap_or(0) as f64)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    // Repetiu junto com o primeiro, ou o id é de um ponto de outra cirurgia, que daqui não se vê.
    let (v, versao) = um(id, ponto).fetch_optional(&mut *tx).await?.ok_or(Erro::NaoEncontrado)?;
    if novo {
        auditoria::registra(&mut tx, &s, "anotou_cirurgia", "cirurgia", Some(id), None).await?;
        eventos::publica(&mut tx, s.clinica.id, "cirurgia", id, versao).await?;
    }
    tx.commit().await?;
    let st = if novo { StatusCode::CREATED } else { StatusCode::OK };
    Ok((st, Json(json!({ "ponto": v, "versao": versao }))))
}

pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, ponto)): Caminho<(Uuid, Uuid)>,
) -> Resposta<StatusCode> {
    let mut tx = entra(&app, &s, cuida(&s), MODULO).await?;
    let versao = trava(&mut tx, id).await?.versao;
    let (minha, recente): (bool, bool) = sqlx::query_as(
        "select por = $3, chegou_em > now() - interval '15 minutes' from cirurgia_linha where cirurgia_id = $1 and id = $2",
    )
    .bind(id)
    .bind(ponto)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if !minha {
        return Err(Erro::conflito("ponto_de_outro", "Só quem anotou pode tirar este ponto."));
    }
    if !recente {
        return Err(Erro::conflito(
            "ponto_antigo",
            "Passaram 15 minutos, e o ponto já faz parte da ficha. Anote um evento dizendo o que estava errado.",
        ));
    }
    sqlx::query("delete from cirurgia_linha where cirurgia_id = $1 and id = $2")
        .bind(id)
        .bind(ponto)
        .execute(&mut *tx)
        .await?;
    auditoria::registra(&mut tx, &s, "tirou_ponto_da_cirurgia", "cirurgia", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "cirurgia", id, versao).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Encerrar {
    versao: i32,
    descricao: Option<String>,
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Encerrar>,
) -> Resposta<Json<Value>> {
    let mut tx = entra(&app, &s, EditarProntuario, MODULO).await?;
    let p = trava(&mut tx, id).await?;
    let sem = || {
        Erro::conflito(
            "sem_conselho",
            "Só quem tem registro no conselho encerra a cirurgia. Peça a quem operou, ou preencha o registro na ficha da equipe.",
        )
    };
    let profissional = s.profissional.ok_or_else(sem)?;
    let quem = dados::profissional(&mut tx, profissional).await?;
    if quem.papel.conselho.is_none_or(|c| c.trim().is_empty()) {
        return Err(sem());
    }
    if p.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let nova = e.descricao.as_deref().map(|t| texto(t, "a descrição", 0, 20_000)).transpose()?;
    let descricao = nova.filter(|t| !t.is_empty()).or(p.descricao).ok_or_else(|| {
        Erro::invalido("falta_descricao", "Escreva o que foi feito. Se não aconteceu, diga por quê.")
    })?;
    let versao: i32 = sqlx::query_scalar(
        "update cirurgias set situacao = 'encerrada', descricao = $2, encerrada_em = now(), encerrada_por = $3, profissional_id = $4, \
             terminou_em = case when comecou_em is not null then coalesce(terminou_em, now()) end, versao = versao + 1 \
         where id = $1 returning versao",
    )
    .bind(id)
    .bind(descricao)
    .bind(s.usuario)
    .bind(profissional)
    .fetch_one(&mut *tx)
    .await?;
    fecha(tx, &s, "encerrou_cirurgia", id, versao).await
}

/// A ficha anestésica. Antes de encerrar sai como rascunho, sem lugar para assinar.
pub async fn papel(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    let mut tx = entra(&app, &s, VerProntuario, MODULO).await?;
    let ficha = anestesia::le(&mut tx, &s, id).await?;
    leu(&mut tx, &s, ficha.paciente_id).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    let assina = match ficha.profissional_id {
        Some(p) => Some(dados::profissional(&mut tx, p).await?.papel),
        None => None,
    };
    let detalhe = json!({ "modelo": "ficha_anestesica" });
    auditoria::registra(&mut tx, &s, "imprimiu", "paciente", Some(ficha.paciente_id), Some(detalhe)).await?;
    tx.commit().await?;
    let marca = assina.is_none().then_some("rascunho");
    let nome = format!("ficha anestesica {}", ficha.nome);
    let pdf = casa.imprime_com(marca, Peca::Anestesia(ficha.desenha(assina))).await?;
    Ok(papeis::resposta(pdf, &nome))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn anda_um_passo_por_vez() {
        for (de, para, vale) in [
            ("preparo", "andando", true),
            ("andando", "preparo", true),
            ("andando", "andando", true),
            ("preparo", "recuperacao", false),
            ("recuperacao", "preparo", false),
            ("andando", "encerrada", false),
        ] {
            assert_eq!(anda(de, para).is_ok(), vale, "{de} {para}");
        }
    }

    #[test]
    fn checagem_fica_na_ordem_e_recusa_o_que_nao_conhece() {
        let l = |t: &[&str]| t.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        let c = checagem(&Checagem { antes: l(&["jejum", "certo", "jejum"]), pausa: vec![], fim: vec![] });
        assert_eq!(c.unwrap(), json!({ "antes": ["certo", "jejum"], "pausa": [], "fim": [] }));
        assert!(checagem(&Checagem { fim: l(&["certo"]), ..Checagem::default() }).is_err());
    }

    #[test]
    fn roteiro_sem_id_repetido_nem_travessao() {
        for e in &ROTEIRO {
            let mut ids: Vec<_> = e.itens.iter().map(|i| i.id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), e.itens.len(), "{}", e.id);
            assert!(e.itens.iter().all(|i| !i.texto.contains(['—', '–', '!'])));
        }
    }

    #[test]
    fn ponto_diz_o_que_falta() {
        let ponto = |tipo: &str| Ponto { tipo: tipo.into(), ..Ponto::default() };
        for t in ["medida", "remedio", "evento", "outro"] {
            assert!(ponto(t).confere().is_err(), "{t}");
        }
        assert!(Ponto { fc: Some(0), ..ponto("medida") }.confere().is_ok(), "parada também se anota");
        assert!(Ponto { temp: Some(60.0), ..ponto("medida") }.confere().is_err());
        assert!(
            Ponto { fc: Some(90), remedio: Some("Exemplo".into()), ..ponto("medida") }.confere().is_err()
        );
        assert!(Ponto { remedio: Some("Exemplo".into()), ..ponto("remedio") }.confere().is_ok());
        assert!(Ponto { nota: Some("  ".into()), ..ponto("evento") }.confere().is_err());
    }
}
