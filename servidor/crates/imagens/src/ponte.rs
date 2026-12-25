//! O lado de cá da Ponte: parear com o código, a batida de trinta em trinta segundos, a lista de trabalho e a resposta de
//! "Testar". Nada aqui tem sessão de pessoa: quem entra é o programa, com a chave `slp_`.

use axum::{
    Json,
    extract::{FromRequestParts, Path, Query, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    clinica::{Clinica, DoEndereco},
    erro::Corpo,
    eventos, novo_id,
    sessao::{novo_token, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::comum::{Dia, Hora, corta, ligado, recusa};

pub const PREFIXO: &str = "slp_";
/// Tentativas de código por minuto em cada clínica. São oito letras de vinte: ninguém acerta no chute.
const TENTATIVAS: u16 = 10;
const POR_MINUTO: u16 = 600;
/// Aparelho desconhecido que bate na porta aparece na tela. Mais do que isto esperando é alguém varrendo a rede.
const ESPERANDO: i64 = 30;

fn minuto() -> u64 {
    u64::try_from(OffsetDateTime::now_utc().unix_timestamp() / 60).unwrap_or(0)
}
fn falta_do_minuto() -> i64 {
    60 - OffsetDateTime::now_utc().unix_timestamp().rem_euclid(60)
}

/// A Ponte que fez o pedido, já conferida. A chave é lida no banco a cada vez: cortou, parou na hora.
pub struct DaPonte {
    pub clinica: Arc<Clinica>,
    pub id: Uuid,
}

fn da_chave(h: &HeaderMap) -> Option<&str> {
    let (tipo, chave) = h.get(header::AUTHORIZATION)?.to_str().ok()?.split_once(' ')?;
    let chave = chave.trim();
    let serve = tipo.eq_ignore_ascii_case("bearer")
        && chave
            .strip_prefix(PREFIXO)
            .is_some_and(|r| r.len() == 64 && r.bytes().all(|b| b.is_ascii_hexdigit()));
    serve.then_some(chave)
}

impl FromRequestParts<App> for DaPonte {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Resposta<Self> {
        let DoEndereco(clinica) = DoEndereco::from_request_parts(p, app).await?;
        let nao = || {
            recusa(
                401,
                "chave_invalida",
                "A chave desta Ponte não vale. Pareie de novo com um código novo.",
                None,
            )
        };
        let resumo = resume(da_chave(&p.headers).ok_or_else(nao)?);
        if !ligado(app, clinica.id).await? {
            return Err(Erro::ModuloDesligado);
        }
        let mut marca = [0u8; 16];
        marca.copy_from_slice(&resumo[..16]);
        if !app.freios.passa(Uuid::from_bytes(marca), minuto(), POR_MINUTO) {
            return Err(recusa(
                429,
                "muitas_por_minuto",
                "Muitos pedidos no mesmo minuto.",
                Some(falta_do_minuto()),
            ));
        }
        let mut tx = app.tx_da_clinica(clinica.id).await?;
        let id: Option<Uuid> =
            sqlx::query_scalar("select id from pontes where resumo = $1 and cortada_em is null")
                .bind(resumo.as_slice())
                .fetch_optional(&mut *tx)
                .await?;
        tx.commit().await?;
        Ok(Self { id: id.ok_or_else(nao)?, clinica })
    }
}

#[derive(Deserialize)]
pub struct Parear {
    codigo: String,
    #[serde(default)]
    maquina: String,
    #[serde(default)]
    versao: String,
}

pub async fn pareia(
    State(app): State<App>,
    DoEndereco(clinica): DoEndereco,
    Corpo(p): Corpo<Parear>,
) -> Resposta<(StatusCode, Json<Value>)> {
    if !ligado(&app, clinica.id).await? {
        return Err(Erro::ModuloDesligado);
    }
    if !app.freios.passa(Uuid::from_u128(clinica.id.as_u128() ^ 0x51), minuto(), TENTATIVAS) {
        return Err(recusa(
            429,
            "muitas_tentativas",
            "Muitas tentativas. Espere um minuto.",
            Some(falta_do_minuto()),
        ));
    }
    let codigo: String = p
        .codigo
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(20)
        .collect::<String>()
        .to_ascii_uppercase();
    let (chave, id) = (format!("{PREFIXO}{}", novo_token()?.0), novo_id());
    let maquina =
        Some(corta(&p.maquina, 120)).filter(|m| !m.is_empty()).unwrap_or_else(|| "Computador".into());
    let programa = Some(corta(&p.versao, 40)).filter(|m| !m.is_empty()).unwrap_or_else(|| "0".into());
    let mut tx = app.tx_da_clinica(clinica.id).await?;
    let dono: Option<Uuid> = sqlx::query_scalar(
        "select criado_por from ponte_codigos where resumo = $1 and usado_em is null and expira_em > now() for update",
    )
    .bind(resume(&codigo).as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(dono) = dono else {
        return Err(Erro::invalido(
            "codigo_invalido",
            "Este código não vale. Ele dura dez minutos e serve uma vez: gere outro na Silvea.",
        ));
    };
    sqlx::query(
        "with p as (insert into pontes (clinica_id, id, maquina, programa, resumo, pareada_por, vista_em) \
             values ($1, $2, $3, $4, $5, $6, now()) returning id) \
         update ponte_codigos set usado_em = now(), ponte_id = p.id from p where resumo = $7",
    )
    .bind(clinica.id)
    .bind(id)
    .bind(maquina)
    .bind(programa)
    .bind(resume(&chave).as_slice())
    .bind(dono)
    .bind(resume(&codigo).as_slice())
    .execute(&mut *tx)
    .await?;
    nucleo::auditoria::registra_de(&mut tx, clinica.id, Some(dono), "pareou_ponte", "ponte", Some(id), None)
        .await?;
    eventos::publica(&mut tx, clinica.id, "aparelho", id, 0).await?;
    tx.commit().await?;
    let v = json!({ "chave": chave, "clinica": { "nome": clinica.nome }, "ponte_id": id });
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Batida {
    #[serde(default)]
    versao: String,
    #[serde(default)]
    maquina: String,
    #[serde(default)]
    fila: i64,
    mais_velha_em: Option<Hora>,
    escuta: Option<Escuta>,
    #[serde(default)]
    aparelhos: Vec<Visto>,
    #[serde(default)]
    pacs: Vec<PacsVisto>,
}
#[derive(Deserialize)]
struct Escuta {
    #[serde(default)]
    ae: String,
    #[serde(default)]
    porta: i64,
    #[serde(default)]
    ip: String,
}
#[derive(Deserialize)]
struct Visto {
    ae: String,
    #[serde(default)]
    ip: String,
    visto_em: Hora,
    #[serde(default)]
    recebidos: i64,
    erro: Option<String>,
}
#[derive(Deserialize)]
struct PacsVisto {
    id: String,
    certo: bool,
    erro: Option<String>,
}

pub async fn batida(State(app): State<App>, p: DaPonte, Corpo(b): Corpo<Batida>) -> Resposta<Json<Value>> {
    let clinica = p.clinica.id;
    let mut tx = app.tx_da_clinica(clinica).await?;
    let escuta = b.escuta.map_or_else(
        || json!({}),
        |e| json!({ "ae": corta(&e.ae, 16), "porta": e.porta.clamp(0, 65_535), "ip": corta(&e.ip, 45) }),
    );
    let maquina = corta(&b.maquina, 120);
    let voltou: bool = sqlx::query_scalar(
        "with antes as (select vista_em, escuta from pontes where id = $1) \
         update pontes set vista_em = now(), maquina = coalesce(nullif($2, ''), maquina), programa = coalesce(nullif($3, ''), programa), \
             fila = $4, mais_velha_em = $5, escuta = $6 \
         from antes where id = $1 returning antes.vista_em is null or antes.vista_em < now() - interval '90 seconds' or antes.escuta <> $6",
    )
    .bind(p.id)
    .bind(maquina)
    .bind(corta(&b.versao, 40))
    .bind(i32::try_from(b.fila.max(0)).unwrap_or(i32::MAX))
    .bind(b.mais_velha_em)
    .bind(escuta)
    .fetch_one(&mut *tx)
    .await?;
    let mut novidade = voltou;
    for a in b.aparelhos.iter().take(60) {
        novidade |= viu(&mut tx, clinica, a).await?;
    }
    for x in b.pacs.iter().take(30) {
        let Ok(id) = x.id.parse::<Uuid>() else { continue };
        novidade |= sqlx::query_scalar::<_, bool>(
            "with antes as (select certo, erro from imagem_pacs where id = $1) \
             update imagem_pacs set certo = $2, erro = $3, visto_em = now() from antes where id = $1 \
             returning (antes.certo, antes.erro) is distinct from ($2, $3)",
        )
        .bind(id)
        .bind(x.certo)
        .bind(x.erro.as_deref().map(|e| corta(e, 300)))
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(false);
    }
    if novidade {
        eventos::publica(&mut tx, clinica, "aparelho", p.id, 0).await?;
    }
    let config = config(&mut tx).await?;
    let lista = versao_da_lista(&mut tx, &p.clinica.fuso).await?;
    let pedidos: Value = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', id, 'tipo', tipo, 'alvo_id', alvo_id) order by pedido_em), '[]') \
         from ponte_pedidos where respondido_em is null and pedido_em > now() - interval '5 minutes'",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "agora": Hora(OffsetDateTime::now_utc()), "config": config, "lista_versao": lista, "pedidos": pedidos,
    })))
}

/// Anota o aparelho que a Ponte viu. Um que ninguém conhece entra esperando o sim da clínica.
async fn viu(tx: &mut Tx, clinica: Uuid, a: &Visto) -> Resposta<bool> {
    let ae = corta(&a.ae, 16);
    if ae.is_empty() {
        return Ok(false);
    }
    let erro = a.erro.as_deref().map(|e| corta(e, 300)).filter(|e| !e.is_empty());
    let ip = Some(corta(&a.ip, 45)).filter(|i| i.len() >= 3);
    let mudou: Option<bool> = sqlx::query_scalar(
        "with antes as (select id, erro from imagem_aparelhos where ae = $1) \
         update imagem_aparelhos x set visto_em = greatest(coalesce(x.visto_em, $2), $2), visto_ip = coalesce($3, x.visto_ip), \
             recebidos = greatest($4, 0), erro = $5 from antes where x.id = antes.id \
         returning antes.erro is distinct from $5",
    )
    .bind(&ae)
    .bind(a.visto_em)
    .bind(&ip)
    .bind(a.recebidos)
    .bind(&erro)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(m) = mudou {
        return Ok(m);
    }
    let nome = if ae.chars().count() >= 2 { ae.clone() } else { format!("Aparelho {ae}") };
    let novo = sqlx::query(
        "insert into imagem_aparelhos (clinica_id, id, ae, nome, visto_em, visto_ip, recebidos, erro) \
         select $1, $2, $3, $4, $5, $6, greatest($7, 0), $8 \
         where (select count(*) from imagem_aparelhos where situacao = 'esperando') < $9 on conflict do nothing",
    )
    .bind(clinica)
    .bind(novo_id())
    .bind(&ae)
    .bind(nome)
    .bind(a.visto_em)
    .bind(&ip)
    .bind(a.recebidos)
    .bind(&erro)
    .bind(ESPERANDO)
    .execute(&mut **tx)
    .await?;
    Ok(novo.rows_affected() > 0)
}

async fn config(tx: &mut Tx) -> Resposta<Value> {
    Ok(sqlx::query_scalar(
        "select jsonb_build_object('ae', coalesce(j.ae, 'SILVEA'), 'porta', coalesce(j.porta, 11112), 'guarda_dias', coalesce(j.guarda_dias, 30), \
             'aparelhos', (select coalesce(jsonb_agg(jsonb_build_object('id', a.id, 'ae', a.ae, 'ip', a.ip, 'nome', a.nome, \
                 'modalidade', a.modalidade, 'aceito', a.situacao = 'aceito') order by a.id), '[]') from imagem_aparelhos a), \
             'pacs', (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'nome', p.nome, 'ae', p.ae, 'endereco', p.endereco, 'porta', p.porta) order by p.id), '[]') from imagem_pacs p), \
             'pastas', (select coalesce(jsonb_agg(jsonb_build_object('id', p.id, 'caminho', p.caminho, 'modalidade', p.modalidade) order by p.id), '[]') from imagem_pastas p)) \
         from (select 1) um left join imagem_ajustes j on true",
    )
    .fetch_one(&mut **tx)
    .await?)
}

/// Muda quando muda algo na lista de hoje ou de amanhã, até o nome do paciente corrigido no balcão.
async fn versao_da_lista(tx: &mut Tx, fuso: &str) -> Resposta<String> {
    Ok(sqlx::query_scalar(
        "with d as (select (now() at time zone $1)::date as hoje) \
         select md5(d.hoje::text || coalesce((select string_agg(p.id::text || p.versao || '/' || x.versao, ',' order by p.id) \
             from imagem_pedidos p join pacientes x on x.clinica_id = p.clinica_id and x.id = p.paciente_id \
             where p.cancelado_em is null and p.comeca_em >= d.hoje::timestamp at time zone $1 \
               and p.comeca_em < (d.hoje + 2)::timestamp at time zone $1 \
               and not exists (select 1 from estudos e where e.clinica_id = p.clinica_id and e.pedido_id = p.id)), '')) from d",
    )
    .bind(fuso)
    .fetch_one(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct QueDia {
    dia: Option<Dia>,
}

#[derive(FromRow)]
struct Item {
    acesso: String,
    estudo_uid: String,
    id: Uuid,
    paciente_id: Uuid,
    nome: String,
    nascimento: Option<Dia>,
    sexo: Option<String>,
    comeca_em: Hora,
    modalidade: String,
    descricao: String,
    profissional: Option<String>,
}

/// Quem o aparelho vai atender. Vai o mínimo para a pessoa certa ser escolhida na tela dele, e nada do prontuário.
pub async fn lista(State(app): State<App>, p: DaPonte, Query(q): Query<QueDia>) -> Resposta<Json<Value>> {
    let mut tx = app.tx_da_clinica(p.clinica.id).await?;
    let versao = versao_da_lista(&mut tx, &p.clinica.fuso).await?;
    let itens: Vec<Item> = sqlx::query_as(
        "with d as (select coalesce($2, (now() at time zone $1)::date) as dia) \
         select p.acesso, p.estudo_uid, p.id, p.paciente_id, coalesce(x.nome_social, x.nome) as nome, x.nascimento, \
             case coalesce(f.sexo, a.sexo) when 'feminino' then 'F' when 'femea' then 'F' when 'masculino' then 'M' when 'macho' then 'M' \
                 when 'intersexo' then 'O' end as sexo, \
             p.comeca_em, p.modalidade, p.descricao, r.nome as profissional \
         from d join imagem_pedidos p on p.cancelado_em is null and p.comeca_em >= d.dia::timestamp at time zone $1 \
             and p.comeca_em < (d.dia + 1)::timestamp at time zone $1 \
         join pacientes x on x.clinica_id = p.clinica_id and x.id = p.paciente_id \
         left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.paciente_id \
         left join animais a on a.clinica_id = p.clinica_id and a.paciente_id = p.paciente_id \
         left join profissionais r on r.clinica_id = p.clinica_id and r.id = p.profissional_id \
         where not exists (select 1 from estudos e where e.clinica_id = p.clinica_id and e.pedido_id = p.id) \
         order by p.comeca_em, p.id limit 500",
    )
    .bind(&p.clinica.fuso)
    .bind(q.dia)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens: Vec<Value> = itens
        .into_iter()
        .map(|i| {
            json!({
                "acesso": i.acesso, "estudo_uid": i.estudo_uid, "pedido_id": i.id,
                "paciente": { "codigo": i.paciente_id.simple().to_string(), "nome": i.nome, "nascimento": i.nascimento, "sexo": i.sexo },
                "comeca_em": i.comeca_em, "modalidade": i.modalidade, "descricao": i.descricao, "profissional": i.profissional.unwrap_or_default(),
            })
        })
        .collect();
    Ok(Json(json!({ "versao": versao, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Respondeu {
    certo: bool,
    #[serde(default)]
    texto: String,
}

/// Responder duas vezes não muda a primeira resposta.
pub async fn responde(
    State(app): State<App>,
    p: DaPonte,
    Path(id): Path<Uuid>,
    Corpo(r): Corpo<Respondeu>,
) -> Resposta<StatusCode> {
    let texto = Some(corta(&r.texto, 500)).filter(|t| !t.is_empty());
    let texto = texto.unwrap_or_else(|| if r.certo { "Respondeu." } else { "Não respondeu." }.into());
    let mut tx = app.tx_da_clinica(p.clinica.id).await?;
    let foi = sqlx::query(
        "update ponte_pedidos set respondido_em = now(), certo = $2, texto = $3 where id = $1 and respondido_em is null",
    )
    .bind(id)
    .bind(r.certo)
    .bind(texto)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    if foi {
        eventos::publica(&mut tx, p.clinica.id, "aparelho", id, 0).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
