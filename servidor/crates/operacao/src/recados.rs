//! Conversas da equipe. Só quem está no canal lê, e isso vale também para a gerência: para ler, ela entra no
//! canal, e todos veem que entrou.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::tipos::{Citado, Hora, Lista, Mudanca, Pessoa, exige_texto, registra, traduz};

const PAGINA: usize = 50;
const PESSOAS: usize = 200;

pub async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    app.exige_modulo(s, "recados").await
}

#[derive(Serialize, FromRow)]
pub struct Canal {
    id: Uuid,
    nome: Option<String>,
    direta: bool,
    pessoas: Jsonb<Vec<Pessoa>>,
    versao: i32,
}

#[derive(Serialize, FromRow)]
pub struct NaLista {
    #[serde(flatten)]
    #[sqlx(flatten)]
    canal: Canal,
    /// Até 100, que quer dizer 100 ou mais.
    novos: i64,
    ultimo: Option<Jsonb<Ultimo>>,
}

#[derive(Serialize, Deserialize)]
struct Ultimo {
    de: Uuid,
    texto: String,
    enviado_em: Hora,
}

/// O canal `c` com quem está nele.
macro_rules! canal {
    () => {
        "c.id, c.nome, c.direta, c.versao, \
         (select coalesce(jsonb_agg(jsonb_build_object('id', u.id, 'nome', u.nome) order by u.nome), '[]') \
          from canal_pessoas x join usuarios u on u.clinica_id = x.clinica_id and u.id = x.usuario_id \
          where x.canal_id = c.id) as pessoas"
    };
}

pub async fn canais(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Lista<NaLista>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as(concat!(
        "select ",
        canal!(),
        ", (select count(*) from (select 1 from recados r where r.canal_id = c.id and r.enviado_em > eu.lido_ate \
                                    and r.de <> $1 and r.apagado_em is null limit 100) n) as novos, \
           (select jsonb_build_object('de', r.de, 'texto', case when r.apagado_em is null then left(r.texto, 140) else '' end, 'enviado_em', r.enviado_em) \
            from recados r where r.canal_id = c.id order by r.enviado_em desc, r.id desc limit 1) as ultimo \
         from canal_pessoas eu join canais c on c.clinica_id = eu.clinica_id and c.id = eu.canal_id \
         where eu.usuario_id = $1 order by c.direta, c.nome, c.criado_em limit 200"
    ))
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista { itens, cursor: None }))
}

async fn um_canal(tx: &mut Tx, id: Uuid) -> Resposta<Option<Canal>> {
    Ok(sqlx::query_as(concat!("select ", canal!(), " from canais c where c.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

#[derive(Deserialize)]
pub struct NovoCanal {
    id: Option<Uuid>,
    nome: String,
    pessoas: Vec<Uuid>,
}

fn gente(p: &[Uuid]) -> Resposta<()> {
    if p.is_empty() || p.len() > PESSOAS {
        return Err(Erro::invalido("faltam_pessoas", format!("Escolha de 1 a {PESSOAS} pessoas.")));
    }
    Ok(())
}

pub async fn cria_canal(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<NovoCanal>,
) -> Resposta<(StatusCode, Json<Canal>)> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    let nome = exige_texto(c.nome, 2, 60, "Nome")?;
    gente(&c.pessoas)?;
    let id = c.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with c as (insert into canais (clinica_id, id, nome) values ($1, $2, $3) \
                    on conflict (clinica_id, id) do nothing returning id), \
              p as (insert into canal_pessoas (clinica_id, canal_id, usuario_id) \
                    select distinct $1, c.id, x from c, unnest($4::uuid[]) x), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select $1, id_em_ordem(), $5, 'criou', 'canal', id, jsonb_build_object('pessoas', $4) from c) \
         select avisa('recado', id, 1) from c",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(&c.pessoas)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let canal = um_canal(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    if canal.nome.as_ref() != Some(&nome) {
        return Err(Erro::conflito("id_repetido", "Este cadastro já foi usado para outro canal."));
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(canal)))
}

#[derive(Deserialize)]
pub struct MudaCanal {
    versao: i32,
    nome: Option<String>,
    /// A lista inteira de quem fica.
    pessoas: Option<Vec<Uuid>>,
}

pub async fn muda_canal(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<MudaCanal>,
) -> Resposta<Json<Canal>> {
    s.exige(Permissao::GerenciarEquipe)?;
    entra(&app, &s).await?;
    let nome = c.nome.map(|n| exige_texto(n, 2, 60, "Nome")).transpose()?;
    if let Some(p) = &c.pessoas {
        gente(p)?;
    }
    let mut tx = app.tx(&s).await?;
    let mudou = sqlx::query(
        "with c as (update canais set nome = coalesce($3, nome), versao = versao + 1 \
                    where id = $1 and versao = $2 and not direta returning clinica_id, id, versao), \
              fora as (delete from canal_pessoas p using c \
                       where p.canal_id = c.id and $4::uuid[] is not null and p.usuario_id <> all ($4)), \
              dentro as (insert into canal_pessoas (clinica_id, canal_id, usuario_id, lido_ate) \
                         select distinct c.clinica_id, c.id, x, now() from c, unnest($4) x on conflict do nothing), \
              h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    select clinica_id, id_em_ordem(), $5, 'mudou', 'canal', id, jsonb_build_object('pessoas', $4) from c) \
         select avisa('recado', id, versao) from c",
    )
    .bind(id)
    .bind(c.versao)
    .bind(nome)
    .bind(&c.pessoas)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    // Conversa direta não aparece para quem cuida dos canais: é como se não existisse.
    let canal = um_canal(&mut tx, id).await?.filter(|c| !c.direta).ok_or(Erro::NaoEncontrado)?;
    if mudou.is_none() {
        return Err(Erro::VersaoAntiga);
    }
    tx.commit().await?;
    Ok(Json(canal))
}

#[derive(Deserialize)]
pub struct ComQuem {
    usuario_id: Uuid,
}

/// Conversa entre duas pessoas. Pedir de novo, de qualquer lado, abre a mesma. O id é sorteado: quem o adivinhasse
/// abriria antes um canal com ele e leria a conversa dos outros dois.
pub async fn direta(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<ComQuem>,
) -> Resposta<(StatusCode, Json<Canal>)> {
    entra(&app, &s).await?;
    if c.usuario_id == s.usuario {
        return Err(Erro::invalido("consigo_mesma", "Escolha outra pessoa."));
    }
    let mut tx = app.tx(&s).await?;
    // Os dois lados pedindo ao mesmo tempo: o segundo espera e acha a conversa do primeiro.
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('direta/' || $1::uuid || least($2::uuid, $3) || greatest($2, $3), 0))",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(c.usuario_id)
    .execute(&mut *tx)
    .await?;
    let id: Uuid = sqlx::query_scalar(
        "with q as (select id from usuarios where id = $3 and ativo), \
              tem as (select c.id from canais c where c.direta \
                        and (select count(*) = 2 and bool_and(p.usuario_id in ($2, $3)) \
                             from canal_pessoas p where p.canal_id = c.id) order by c.criado_em limit 1), \
              c as (insert into canais (clinica_id, id, direta) \
                    select $1, $4, true from q where not exists (select 1 from tem) returning id), \
              p as (insert into canal_pessoas (clinica_id, canal_id, usuario_id) \
                    select $1, c.id, x from c, unnest(array[$2, $3]) x) \
         select coalesce((select id from tem), (select id from c)) from q",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(c.usuario_id)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let canal = um_canal(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(canal)))
}

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    de: Uuid,
    de_nome: String,
    texto: String,
    apagado: bool,
    paciente_id: Option<Uuid>,
    paciente_nome: Option<String>,
    enviado_em: Hora,
    respostas: Jsonb<Vec<Respondeu>>,
    tarefa: Option<Jsonb<TarefaDoRecado>>,
}

#[derive(Serialize, Deserialize)]
struct Respondeu {
    id: Uuid,
    nome: String,
    resposta: String,
    quando: Hora,
}

#[derive(Serialize, Deserialize)]
struct TarefaDoRecado {
    id: Uuid,
    para: Option<String>,
    feita_em: Option<Hora>,
}

#[derive(Serialize)]
pub struct Recado {
    id: Uuid,
    de: Pessoa,
    /// Vazio quando quem escreveu apagou para todos.
    texto: String,
    apagado: bool,
    paciente: Option<Citado>,
    enviado_em: Hora,
    respostas: Vec<Respondeu>,
    tarefa: Option<TarefaDoRecado>,
}

impl Linha {
    fn para(self, s: &Sessao) -> Recado {
        Recado {
            id: self.id,
            de: Pessoa { id: self.de, nome: self.de_nome },
            texto: self.texto,
            apagado: self.apagado,
            paciente: Citado::para(s, self.paciente_id, self.paciente_nome),
            enviado_em: self.enviado_em,
            respostas: self.respostas.0,
            tarefa: self.tarefa.map(|t| t.0),
        }
    }
}

macro_rules! recado {
    ($de:literal) => {
        concat!(
            "select r.id, r.de, u.nome as de_nome, r.apagado_em is not null as apagado, r.enviado_em, \
                    case when r.apagado_em is null then r.texto else '' end as texto, \
                    case when r.apagado_em is null then r.paciente_id end as paciente_id, \
                    coalesce(p.nome_social, p.nome) as paciente_nome, \
                    (select coalesce(jsonb_agg(jsonb_build_object('id', x.usuario_id, 'nome', q.nome, \
                              'resposta', x.resposta, 'quando', x.quando) order by x.quando), '[]') \
                     from recado_respostas x join usuarios q on q.clinica_id = x.clinica_id and q.id = x.usuario_id \
                     where x.recado_id = r.id) as respostas, \
                    (select jsonb_build_object('id', t.id, 'feita_em', t.feita_em, 'para', \
                              (select nome from usuarios where id = t.para)) \
                     from tarefas t where t.recado_id = r.id order by t.id limit 1) as tarefa \
             from (",
            $de,
            ") r join usuarios u on u.clinica_id = r.clinica_id and u.id = r.de \
             left join pacientes p on p.clinica_id = r.clinica_id and p.id = r.paciente_id \
             order by r.enviado_em desc, r.id desc"
        )
    };
}

#[derive(Deserialize)]
pub struct Pagina {
    cursor: Option<Uuid>,
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(canal): Caminho<Uuid>,
    Busca(p): Busca<Pagina>,
) -> Resposta<Json<Lista<Recado>>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let dentro: bool = sqlx::query_scalar(
        "select exists (select 1 from canal_pessoas where canal_id = $1 and usuario_id = $2)",
    )
    .bind(canal)
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    if !dentro {
        return Err(Erro::NaoEncontrado);
    }
    // Dois textos: num só, com "$2 is null or", o banco deixaria de andar pelo índice.
    let q = if p.cursor.is_some() {
        sqlx::query_as(recado!(
            "select * from recados where canal_id = $1 and (enviado_em, id) < \
               (select enviado_em, id from recados where id = $2 and canal_id = $1) \
             order by enviado_em desc, id desc limit $3"
        ))
        .bind(canal)
        .bind(p.cursor)
        .bind(PAGINA as i64 + 1)
    } else {
        sqlx::query_as(recado!(
            "select * from recados where canal_id = $1 order by enviado_em desc, id desc limit $2"
        ))
        .bind(canal)
        .bind(PAGINA as i64 + 1)
    };
    let l: Vec<Linha> = q.fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let l = l.into_iter().map(|l| l.para(&s)).collect();
    Ok(Json(Lista::corta(l, PAGINA, |r: &Recado| r.id)))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    texto: String,
    paciente_id: Option<Uuid>,
}

pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(canal): Caminho<Uuid>,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Recado>)> {
    entra(&app, &s).await?;
    if n.paciente_id.is_some() {
        s.exige(Permissao::VerFichaPaciente)?;
    }
    let texto = exige_texto(n.texto, 1, 2000, "Recado")?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // O recado já é o próprio histórico: tem autor, hora e não muda. Não vai cópia para a auditoria.
    sqlx::query(
        "with r as (insert into recados (clinica_id, id, canal_id, de, texto, paciente_id) \
                    select $1, $2, canal_id, $4, $5, $6 from canal_pessoas where canal_id = $3 and usuario_id = $4 \
                    on conflict (clinica_id, id) do nothing returning canal_id) \
         select avisa('recado', canal_id, 0), nomeia_passo('enviou', 'recado', $2) from r",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(canal)
    .bind(s.usuario)
    .bind(&texto)
    .bind(n.paciente_id)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    // Fora do canal nada foi gravado, e nada aparece aqui. Envio repetido devolve o primeiro.
    let l: Linha = sqlx::query_as(recado!(
        "select r.* from recados r join canal_pessoas x on x.canal_id = r.canal_id and x.usuario_id = r.de \
         where r.id = $1 and r.canal_id = $2 and r.de = $3"
    ))
    .bind(id)
    .bind(canal)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(l.para(&s))))
}

#[derive(Deserialize, Default)]
pub struct AteOnde {
    /// O último recado que a pessoa viu. Sem ele, vale tudo até agora.
    ate: Option<Uuid>,
}

pub async fn lido(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(canal): Caminho<Uuid>,
    Corpo(a): Corpo<AteOnde>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "update canal_pessoas set lido_ate = greatest(lido_ate, case when $3::uuid is null then now() \
           else (select enviado_em from recados where id = $3 and canal_id = $1) end) \
         where canal_id = $1 and usuario_id = $2",
    )
    .bind(canal)
    .bind(s.usuario)
    .bind(a.ate)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    if n == 0 { Err(Erro::NaoEncontrado) } else { Ok(StatusCode::NO_CONTENT) }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curta {
    Entendi,
    JaVou,
    Feito,
    #[serde(rename = "em_10")]
    Em10,
}

#[derive(Deserialize)]
pub struct Responder {
    /// Nulo tira a resposta.
    resposta: Option<Curta>,
}

pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(recado): Caminho<Uuid>,
    Corpo(r): Corpo<Responder>,
) -> Resposta<StatusCode> {
    entra(&app, &s).await?;
    let resposta = r.resposta.map(|r| match r {
        Curta::Entendi => "entendi",
        Curta::JaVou => "ja_vou",
        Curta::Feito => "feito",
        Curta::Em10 => "em_10",
    });
    let mut tx = app.tx(&s).await?;
    let canal: Uuid = sqlx::query_scalar(
        "with r as (select r.id, r.canal_id from recados r join canal_pessoas x on x.canal_id = r.canal_id \
                    where r.id = $2 and x.usuario_id = $3), \
              bota as (insert into recado_respostas (clinica_id, recado_id, usuario_id, resposta) \
                      select $1, id, $3, $4 from r where $4 is not null \
                      on conflict (clinica_id, recado_id, usuario_id) \
                      do update set resposta = excluded.resposta, quando = now()), \
              tira as (delete from recado_respostas x using r \
                       where x.recado_id = r.id and x.usuario_id = $3 and $4 is null) \
         select canal_id from r",
    )
    .bind(s.clinica.id)
    .bind(recado)
    .bind(s.usuario)
    .bind(resposta)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let m = Mudanca {
        acao: "respondeu",
        alvo: "recado",
        id: recado,
        versao: 0,
        detalhe: json!({ "resposta": resposta }),
        avisa: Some(("recado", canal)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
