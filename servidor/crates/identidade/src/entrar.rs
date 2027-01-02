use std::sync::Arc;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{AppendHeaders, IntoResponse, Response},
};
use nucleo::{
    App, Erro, Resposta, Sessao, areas, auditoria,
    banco::Tx,
    clinica::{Clinica, DoEndereco},
    correio::{avisa_da_conta, avisa_pessoa},
    erro::Corpo,
    eventos::publica,
    modulos::MODULOS,
    novo_id,
    sessao::{COOKIE, HORAS, Quem, exige_marca, novo_token, resume},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::acessos::aparelho;
use crate::fator;
use crate::senha::SENHA_MAX;
use crate::{prova, tentativas};

#[derive(Serialize)]
pub struct Publica {
    id: Uuid,
    slug: String,
    nome: String,
    fuso: String,
    /// O que a tela pública pergunta a quem chega: `nascimento`, `telefone` do tutor, ou `as_duas`.
    chave: &'static str,
    /// Quem esqueceu a senha recebe um link por e-mail. Desligado, a tela manda falar com a gerência.
    recupera: bool,
}

pub async fn clinica(State(app): State<App>, DoEndereco(c): DoEndereco) -> Resposta<Json<Publica>> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    let casa: Option<Vec<String>> =
        sqlx::query_scalar("select areas from clinica_areas").fetch_optional(&mut *tx).await?;
    let recupera = app.correio_ligado(&mut tx).await?;
    tx.commit().await?;
    // Que a clínica está só para leitura é assunto de quem entra: vai no `/eu`.
    let Clinica { id, slug, nome, fuso, .. } = Arc::unwrap_or_clone(c);
    Ok(Json(Publica {
        id,
        slug,
        nome,
        fuso,
        chave: areas::chave_do_link(&casa.unwrap_or_default()),
        recupera,
    }))
}

#[derive(Deserialize)]
pub struct Entrada {
    email: String,
    senha: String,
}

pub async fn entrar(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Entrada>,
) -> Resposta<Response> {
    exige_marca(&Method::POST, &h)?;
    if e.senha.len() > SENHA_MAX || e.email.len() > 200 {
        return Err(Erro::invalido("pedido_invalido", "E-mail ou senha longos demais."));
    }
    // Quem espera aqui não segura conexão do banco nem vaga de quem já está dentro.
    let lugar = app.lugar_para_entrar().await?;
    let email = e.email.trim().to_lowercase();
    let (p, conta) = tentativas::na_porta(&app, c.id, &h, &email).await?;
    let guardado = p.as_ref().map(|p| p.senha_hash.clone());
    let certa = app.confere_entrada(&lugar, e.senha, guardado).await?;
    let errada = || Erro::invalido("entrada_errada", "E-mail ou senha não conferem.");
    if !certa {
        tentativas::avisa_se_trancou(&app, c.id, &conta, p.as_ref().map(|p| p.id)).await?;
    }
    let p = p.filter(|_| certa).ok_or_else(errada)?;

    let agente = agente(&h);
    let resumo_senha = resume(&p.senha_hash);
    let mut tx = app.tx_da_clinica(c.id).await?;
    let mut como = None;
    if p.fator {
        if !de_confianca(&mut tx, &h, p.id).await? {
            return espera(tx, &c, p.id, &resumo_senha, "codigo", &conta).await;
        }
        como = Some("aparelho");
    } else if p.exigido {
        // Sem a chave do servidor não há como ligar: melhor dizer agora do que na tela do código.
        app.cofre()?;
        return espera(tx, &c, p.id, &resumo_senha, "ligar", &conta).await;
    }
    tentativas::acertou(&mut tx, &conta).await?;
    let token = abre_sessao(&mut tx, &c, p.id, &resumo_senha, agente, como).await?.ok_or_else(errada)?;
    if p.fator {
        // O aparelho de confiança passou pelo segundo fator.
        prova::provou_ao_entrar(&mut tx, p.id).await?;
    }
    let visto = tentativas::lembra(&app, &mut tx, c.id, &h, p.id, &email).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, dois_cookies(&app, &token, &visto)?).into_response())
}

#[derive(Deserialize)]
pub struct Chegada {
    passe: String,
}

/// `POST /entrar/chegada`: quem acabou de abrir a clínica em `abrir.<base>` entra nela sem digitar tudo de novo. O
/// bilhete vale uma vez e dez minutos, e só existe até a primeira entrada.
pub async fn chegada(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Chegada>,
) -> Resposta<Response> {
    exige_marca(&Method::POST, &h)?;
    let vencido =
        || Erro::invalido("passe_vencido", "Passou do tempo. Entre com o seu e-mail e a sua senha.");
    let mut tx = app.tx_da_clinica(c.id).await?;
    let quem: Option<(Uuid, String, String)> = sqlx::query_as(
        "with p as (delete from chegada_passes where resumo = $1 returning usuario_id, expira_em) \
         select u.id, u.senha_hash, u.email from p join usuarios u on u.id = p.usuario_id and u.ativo where p.expira_em > now()",
    )
    .bind(resume(&e.passe).as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let (usuario, senha_hash, email) = quem.ok_or_else(vencido)?;
    let token = abre_sessao(&mut tx, &c, usuario, &resume(&senha_hash), agente(&h), None)
        .await?
        .ok_or_else(vencido)?;
    let visto = tentativas::lembra(&app, &mut tx, c.id, &h, usuario, &email).await?;
    tx.commit().await?;
    Ok((StatusCode::NO_CONTENT, dois_cookies(&app, &token, &visto)?).into_response())
}

fn agente(h: &HeaderMap) -> Option<String> {
    h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|v| v.chars().take(200).collect())
}

/// A sessão e o navegador conhecido.
fn dois_cookies(
    app: &App,
    token: &str,
    visto: &str,
) -> Resposta<AppendHeaders<Vec<(header::HeaderName, HeaderValue)>>> {
    let visto = visto.parse().map_err(|_| Erro::Interno("cookie".into()))?;
    Ok(AppendHeaders(vec![
        (header::SET_COOKIE, cookie(app, token, HORAS * 3600)?),
        (header::SET_COOKIE, visto),
    ]))
}

/// Cria a sessão e devolve o segredo do cookie. Nada quando a pessoa não vale mais: a conta da senha demora, e o
/// acesso pode ter sido cortado, a senha trocada ou o segundo fator ligado nesse meio-tempo.
async fn abre_sessao(
    tx: &mut Tx,
    c: &Clinica,
    usuario: Uuid,
    resumo_senha: &[u8; 32],
    agente: Option<String>,
    // Por onde passou no segundo fator.
    como: Option<&str>,
) -> Resposta<Option<String>> {
    let (token, resumo) = novo_token()?;
    let (_, nome) = aparelho(agente.as_deref().unwrap_or(""));
    let entrou = sqlx::query(
        "with limpa as (delete from sessoes where usuario_id = $3 and expira_em < now()) \
         insert into sessoes (clinica_id, token_hash, usuario_id, agente, expira_em) \
         select $1, $2, id, $4, now() + make_interval(hours => $5) \
         from usuarios u where id = $3 and ativo and sha256(convert_to(senha_hash, 'UTF8')) = $6 \
           and ($7 or not exists (select 1 from fatores f where f.clinica_id = u.clinica_id and f.usuario_id = u.id \
                                    and f.ligado_em is not null))",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(usuario)
    .bind(agente)
    .bind(i32::try_from(HORAS).unwrap_or(12))
    .bind(resumo_senha.as_slice())
    .bind(como.is_some())
    .execute(&mut **tx)
    .await?;
    if entrou.rows_affected() == 0 {
        return Ok(None);
    }
    // A primeira entrada de todas não é aparelho novo: é a pessoa chegando.
    let estranho: bool = sqlx::query_scalar(
        "select coalesce(not bool_or(detalhe ->> 'aparelho' = $2), false) from auditoria \
         where usuario_id = $1 and acao = 'entrou' and quando > now() - interval '180 days'",
    )
    .bind(usuario)
    .bind(&nome)
    .fetch_one(&mut **tx)
    .await?;
    if estranho {
        avisa_pessoa(tx, usuario, "aparelho", &format!("{usuario} {nome}"), json!({ "aparelho": nome }), 24)
            .await?;
    }
    // É com isto que `/acessos` reconhece aparelho que a pessoa nunca usou.
    let detalhe = Some(json!({ "aparelho": nome, "fator": como }));
    auditoria::registra_de(tx, c.id, Some(usuario), "entrou", "usuario", Some(usuario), detalhe).await?;
    Ok(Some(token))
}

/// Tempo entre a senha certa e o código.
const PASSE_MIN: i32 = 5;
const CONFIA_DIAS: i32 = 30;

/// Senha certa, falta o segundo fator. O passe abre só as duas rotas daqui, por cinco minutos. A conta de tentativas
/// da senha volta ao zero: a do código é outra, e fica com a pessoa.
async fn espera(
    mut tx: Tx,
    c: &Clinica,
    usuario: Uuid,
    resumo_senha: &[u8; 32],
    falta: &str,
    conta: &tentativas::Conta,
) -> Resposta<Response> {
    let (passe, resumo) = novo_token()?;
    tentativas::acertou(&mut tx, conta).await?;
    sqlx::query(
        "with limpa as (delete from fator_passes where expira_em < now()) \
         insert into fator_passes (clinica_id, token_hash, usuario_id, senha_resumo, expira_em) \
         values ($1, $2, $3, $4, now() + make_interval(mins => $5))",
    )
    .bind(c.id)
    .bind(resumo.as_slice())
    .bind(usuario)
    .bind(resumo_senha.as_slice())
    .bind(PASSE_MIN)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "falta": falta, "passe": passe, "segundos": PASSE_MIN * 60 })).into_response())
}

/// Um cookie por pessoa: no computador da recepção, a confiança da Bia não serve ao Nico.
fn nome_do_cookie(usuario: Uuid) -> String {
    let r = resume(&usuario.to_string());
    format!("silvea_aparelho_{:02x}{:02x}{:02x}{:02x}", r[0], r[1], r[2], r[3])
}

fn aparelho_do_cookie(h: &HeaderMap, usuario: Uuid) -> Option<[u8; 32]> {
    let nome = nome_do_cookie(usuario);
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == nome && v.len() == 64)
        .map(|(_, v)| resume(v))
}

/// Este navegador já passou pelo código nos últimos 30 dias, e a pessoa disse que confia nele?
async fn de_confianca(tx: &mut Tx, h: &HeaderMap, usuario: Uuid) -> Resposta<bool> {
    let Some(resumo) = aparelho_do_cookie(h, usuario) else { return Ok(false) };
    let n = sqlx::query(
        "update aparelhos_confiaveis set visto_em = now() where usuario_id = $1 and token_hash = $2 and expira_em > now()",
    )
    .bind(usuario)
    .bind(resumo.as_slice())
    .execute(&mut **tx)
    .await?;
    Ok(n.rows_affected() == 1)
}

#[derive(sqlx::FromRow)]
struct Passe {
    usuario_id: Uuid,
    email: String,
    senha_resumo: Vec<u8>,
}

/// De quem é o passe. Vale enquanto a pessoa estiver ativa e a senha for a mesma.
async fn do_passe(tx: &mut Tx, passe: &str) -> Resposta<(Passe, [u8; 32])> {
    let p: Option<Passe> = sqlx::query_as(
        "select p.usuario_id, u.email, p.senha_resumo from fator_passes p \
         join usuarios u on u.clinica_id = p.clinica_id and u.id = p.usuario_id and u.ativo \
           and sha256(convert_to(u.senha_hash, 'UTF8')) = p.senha_resumo \
         where p.token_hash = $1 and p.expira_em > now()",
    )
    .bind(resume(passe).as_slice())
    .fetch_optional(&mut **tx)
    .await?;
    let r = p.and_then(|p| <[u8; 32]>::try_from(p.senha_resumo.as_slice()).ok().map(|r| (p, r)));
    r.ok_or_else(|| Erro::invalido("passe_vencido", "Passou do tempo. Digite a senha de novo."))
}

#[derive(Deserialize)]
pub struct Ligar {
    passe: String,
}

/// A clínica exige e a pessoa ainda não tem: ela liga antes de abrir a primeira tela.
pub async fn liga(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Ligar>,
) -> Resposta<Json<Value>> {
    exige_marca(&Method::POST, &h)?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    let (p, _) = do_passe(&mut tx, &e.passe).await?;
    let r = fator::prepara(&app, &mut tx, &c, p.usuario_id, &p.email).await?;
    tx.commit().await?;
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct ComCodigo {
    passe: String,
    codigo: String,
    #[serde(default)]
    confiar: bool,
}

pub async fn codigo(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<ComCodigo>,
) -> Resposta<Response> {
    exige_marca(&Method::POST, &h)?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    let (p, resumo_senha) = do_passe(&mut tx, &e.passe).await?;
    let passou = match fator::confere(&app, &mut tx, c.id, p.usuario_id, &e.codigo).await? {
        Ok(p) => p,
        Err(e) => {
            // O erro só conta se a transação fechar.
            tx.commit().await?;
            return Err(e);
        }
    };
    let agente = agente(&h);
    let (_, nome) = aparelho(agente.as_deref().unwrap_or(""));
    let como = if passou.reserva { "reserva" } else { "codigo" };
    let token = abre_sessao(&mut tx, &c, p.usuario_id, &resumo_senha, agente, Some(como))
        .await?
        .ok_or_else(|| Erro::invalido("passe_vencido", "Passou do tempo. Digite a senha de novo."))?;
    let novas = if passou.ligou {
        let quem = Some(p.usuario_id);
        auditoria::registra_de(&mut tx, c.id, quem, "ligou_fator", "usuario", quem, None).await?;
        avisa_da_conta(&mut tx, p.usuario_id, "dois_passos").await?;
        Some(fator::reservas(&app, &mut tx, c.id, p.usuario_id).await?)
    } else {
        None
    };
    if !passou.ligou {
        prova::provou_ao_entrar(&mut tx, p.usuario_id).await?;
    }
    let visto = tentativas::lembra(&app, &mut tx, c.id, &h, p.usuario_id, &p.email).await?;
    let mut cookies = dois_cookies(&app, &token, &visto)?;
    if e.confiar {
        let (segredo, resumo) = novo_token()?;
        sqlx::query(
            "with velhos as (delete from aparelhos_confiaveis where usuario_id = $2 and (expira_em < now() or token_hash = $6)) \
             insert into aparelhos_confiaveis (clinica_id, usuario_id, token_hash, id, nome, expira_em) \
             values ($1, $2, $3, $4, $5, now() + make_interval(days => $7))",
        )
        .bind(c.id)
        .bind(p.usuario_id)
        .bind(resumo.as_slice())
        .bind(novo_id())
        .bind(nome)
        .bind(aparelho_do_cookie(&h, p.usuario_id).map(|r| r.to_vec()))
        .bind(CONFIA_DIAS)
        .execute(&mut *tx)
        .await?;
        let seguro = if app.config.cookie_seguro { "; Secure" } else { "" };
        // Só vai junto na hora de entrar: nenhuma outra rota precisa dele.
        let v = format!(
            "{}={segredo}; Path=/api/v1/entrar; HttpOnly; SameSite=Strict; Max-Age={}{seguro}",
            nome_do_cookie(p.usuario_id),
            i64::from(CONFIA_DIAS) * 86_400
        );
        cookies.0.push((header::SET_COOKIE, v.parse().map_err(|_| Erro::Interno("cookie".into()))?));
    }
    let restam: i64 = sqlx::query_scalar(
        "with gasto as (delete from fator_passes where usuario_id = $1) \
         select count(*) from fator_reservas where usuario_id = $1 and usada_em is null",
    )
    .bind(p.usuario_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((cookies, Json(json!({ "reservas": novas, "restam": restam }))).into_response())
}

fn cookie(app: &App, valor: &str, segundos: i64) -> Resposta<HeaderValue> {
    let seguro = if app.config.cookie_seguro { "; Secure" } else { "" };
    format!("{COOKIE}={valor}; Path=/; HttpOnly; SameSite=Lax; Max-Age={segundos}{seguro}")
        .parse()
        .map_err(|_| Erro::Interno("cookie".into()))
}

pub async fn sair(State(app): State<App>, Quem(s): Quem) -> Resposta<impl IntoResponse> {
    let mut tx = app.tx(&s).await?;
    // Saiu, acabou a assinatura em nuvem: o prestador fica sabendo antes de a sessão levar o passe junto.
    assinatura::nuvem::sai(&app, &mut tx, &s).await?;
    sqlx::query("delete from sessoes where token_hash = $1")
        .bind(s.resumo_token.as_slice())
        .execute(&mut *tx)
        .await?;
    auditoria::registra(&mut tx, &s, "saiu", "usuario", Some(s.usuario), None).await?;
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_sessao(&s).await;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie(&app, "", 0)?)]))
}

#[derive(Serialize)]
struct Eu<'a> {
    id: Uuid,
    nome: &'a str,
    email: &'a str,
    cargo: nucleo::Cargo,
    profissional_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct DeQuem {
    tem_pin: bool,
    email_confirmado: bool,
    tem_conselho: Option<bool>,
    conselho: Option<String>,
    area: Option<String>,
    areas: Vec<String>,
    jeito: String,
    convenios: bool,
    prova: Option<String>,
    avisos: i64,
}

pub async fn eu(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let a = app.ajustes(s.clinica.id).await?;
    let ligados: Vec<&str> = MODULOS.iter().map(|m| m.id).filter(|id| s.usa(&a, id)).collect();
    let mut tx = app.tx(&s).await?;
    // O que falta para assinar, para a tela avisar antes, e a área que dá a cara do sistema a esta pessoa.
    let e: DeQuem = sqlx::query_as(
        "select u.pin_hash is not null as tem_pin, \
                exists (select 1 from emails_confirmados e where e.usuario_id = u.id and e.email = u.email) as email_confirmado, \
                case when p.id is not null then nullif(trim(p.conselho), '') is not null \
                     when u.cargo = 'Profissional' and not exists (select from profissionais d where d.usuario_id = u.id or d.dona = u.id) then false \
                end as tem_conselho, \
                coalesce(f.conselho, p.conselho) as conselho, p.area, \
                coalesce(c.areas, '{}') as areas, coalesce(c.jeito, 'equipe') as jeito, \
                exists (select 1 from convenios v where v.ativo) as convenios, \
                (select case when g.libera_em <= now() then 'livre' when g.libera_em is not null then 'espera' else 'falta' end \
                   from provas_pendentes g where g.usuario_id = u.id and (g.dada_por is not null or g.libera_em is not null)) as prova, \
                (select count(*) from avisos_da_conta a where a.usuario_id = u.id and a.visto_em is null and not ja_se_sabe(a.tipo, a.dados, a.em)) as avisos \
         from usuarios u left join clinica_areas c on c.clinica_id = u.clinica_id left join profissionais p on p.clinica_id = u.clinica_id and p.id = $2 \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id where u.id = $1",
    )
    .bind(s.usuario)
    .bind(s.profissional)
    .fetch_one(&mut *tx)
    .await?;
    let teste = crate::teste::prazo(&mut tx, &s).await?;
    let assinatura = crate::teste::assinatura(&mut tx, &s).await?;
    let a_pagar = crate::teste::a_pagar(&mut tx, &s).await?;
    let correio = app.correio_ligado(&mut tx).await?;
    tx.commit().await?;
    let mut usuario = json!(quem(&s));
    usuario["tem_pin"] = e.tem_pin.into();
    // Sem correio ligado não há como confirmar: nulo, e a tela não pede.
    usuario["email_confirmado"] = correio.then_some(e.email_confirmado).into();
    // Profissão sem conselho próprio assina com o nome: nada a avisar.
    let falta = areas::falta_registro(e.area.as_deref(), e.conselho.as_deref(), &e.areas);
    usuario["tem_conselho"] = e.tem_conselho.filter(|tem| *tem || falta).into();
    let area = areas::da_pessoa(e.area.as_deref(), e.conselho.as_deref(), &e.areas);
    let da_casa: Vec<&str> = areas::da_clinica(&e.areas).iter().map(|a| a.id).collect();
    Ok(Json(json!({
        "usuario": usuario,
        // Outra pessoa deu esta senha: a tela pede para escolher a própria.
        "senha_provisoria": s.senha_provisoria,
        // A identidade de quem assina: `falta`, `espera` ou `livre`, e nulo quando está tudo certo.
        "prova": e.prova,
        // O que mexeram na conta dela e ela ainda não leu.
        "avisos": e.avisos,
        "clinica": &*s.clinica,
        "permissoes": s.todas().nomes(),
        "modulos": ligados,
        "area": area.id,
        "areas": da_casa,
        "jeito": e.jeito,
        // Só para quem cuida do sistema, e só enquanto a clínica está em teste.
        "teste": teste,
        "assinatura": assinatura,
        "a_pagar": a_pagar,
        // Clínica só particular não vê nada de convênio.
        "convenios": e.convenios,
    })))
}

fn quem(s: &Sessao) -> Eu<'_> {
    Eu { id: s.usuario, nome: &s.nome, email: &s.email, cargo: s.cargo, profissional_id: s.profissional }
}

#[derive(Serialize, sqlx::FromRow)]
struct Comunicado {
    id: Uuid,
    texto: String,
}

/// Recado da Silvea no alto da tela, como uma manutenção marcada. Só os que valem agora.
pub async fn comunicados(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx_da_clinica(s.clinica.id).await?;
    let l: Vec<Comunicado> = sqlx::query_as(
        "select id, texto from comunicados where de <= now() and ate > now() order by criado_em desc limit 3",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}
