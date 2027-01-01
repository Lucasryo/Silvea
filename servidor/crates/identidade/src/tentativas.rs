//! A conta de senhas erradas. É por conta e por rede: quem só sabe o e-mail tranca a rede dele, e não a pessoa. O
//! aparelho e a rede em que ela já entrou têm a própria conta. A espera cresce a cada vez que se tranca de novo.

use axum::http::{HeaderMap, header};
use nucleo::{App, Erro, Resposta, banco::Tx, correio::avisa_pessoa, limites, sessao::resume};
use uuid::Uuid;

/// Erros seguidos até prender, e quanto dura cada vez, em segundos.
const ERROS: i16 = 5;
const ESPERAS: &[i64] = &[60, 300, 900, 3600];
const JANELA_MIN: i32 = 15;
/// De muitas redes, a mesma conta: depois disto em uma hora, só entra quem já entrou por ali.
const ERROS_DE_LONGE: i16 = 50;
const ESPERAS_DE_LONGE: &[i64] = &[900, 3600];
const JANELA_DE_LONGE_MIN: i32 = 60;
/// Quantos navegadores se lembram de cada pessoa.
const CONHECIDOS: i64 = 20;
const CONHECIDO_DIAS: i64 = 400;

pub enum Achar {
    Email(String),
    Id(Uuid),
}

pub struct Pessoa {
    pub id: Uuid,
    pub senha_hash: String,
    /// Já ligou o segundo fator.
    pub fator: bool,
    /// A clínica exige do cargo dela.
    pub exigido: bool,
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Option<Uuid>,
    senha_hash: Option<String>,
    fator: bool,
    exigido: bool,
}

/// O que se contou, para desfazer quando a pessoa acerta e avisar quando trancou.
pub struct Conta {
    propria: [u8; 32],
    de_longe: Option<[u8; 32]>,
    trancou: bool,
}

/// De que conta são as linhas. É o que a tela de acessos usa para dizer de quem é.
pub fn da_conta(email: &str) -> [u8; 32] {
    resume(email)
}

/// A linha de quem já está dentro: uma sessão esquecida aberta não tranca a entrada, nem o contrário.
pub fn de_dentro(usuario: Uuid) -> [u8; 32] {
    resume(&format!("dentro {usuario}"))
}

fn de_longe(email: &str) -> [u8; 32] {
    resume(&format!("de longe {email}"))
}

/// A senha mudou por um caminho certo: as linhas que não têm `conta` e também voltam ao zero.
pub fn as_outras(email: &str, usuario: Uuid) -> Vec<Vec<u8>> {
    vec![de_dentro(usuario).to_vec(), de_longe(email).to_vec()]
}

/// Conta uma tentativa. A conta vem antes da senha: várias mandadas juntas não passam pela trava.
async fn soma(
    tx: &mut Tx,
    clinica: Uuid,
    chave: &[u8; 32],
    conta: Option<&[u8; 32]>,
    (erros, esperas, janela): (i16, &[i64], i32),
) -> Resposta<bool> {
    let trancou: Option<bool> = sqlx::query_scalar(
        "insert into entradas as e (clinica_id, chave, conta) values ($1, $2, $3) \
         on conflict (clinica_id, chave) do update set em = now(), conta = excluded.conta, \
           erros = case when e.presa_ate is not null or e.em < now() - make_interval(mins => $6) then 1 else e.erros + 1 end, \
           presa_ate = case when e.presa_ate is null and e.em >= now() - make_interval(mins => $6) and e.erros + 1 >= $4 \
             then now() + make_interval(secs => ($5::bigint[])[least(e.trancas + 1, cardinality($5))]) end, \
           trancas = case when e.em < now() - interval '1 day' then 0 \
             when e.presa_ate is null and e.em >= now() - make_interval(mins => $6) and e.erros + 1 >= $4 \
             then least(e.trancas + 1, 100) else e.trancas end \
         where e.presa_ate is null or e.presa_ate <= now() returning presa_ate is not null",
    )
    .bind(clinica)
    .bind(chave.as_slice())
    .bind(conta.map(<[u8; 32]>::as_slice))
    .bind(erros)
    .bind(esperas)
    .bind(janela)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(t) = trancou {
        return Ok(t);
    }
    let segundos: Option<i64> = sqlx::query_scalar(
        "select greatest(1, ceil(extract(epoch from presa_ate - now())))::bigint from entradas where chave = $1",
    )
    .bind(chave.as_slice())
    .fetch_optional(&mut **tx)
    .await?
    .flatten();
    Err(Erro::MuitasTentativas { segundos: segundos.unwrap_or(1) })
}

const QUEM: &str = "with limpa as ( \
       delete from entradas where (clinica_id, chave) in (select clinica_id, chave from entradas \
         where em < now() - interval '2 days' limit 20 for update skip locked)) \
     select u.id, u.senha_hash, f.ligado_em is not null as fator, coalesce(u.cargo = any (x.cargos), false) as exigido \
     from (select 1) um left join usuarios u on (u.email = $1 or u.id = $2) and u.ativo \
     left join fatores f on f.clinica_id = u.clinica_id and f.usuario_id = u.id \
     left join fator_exigido x on x.clinica_id = u.clinica_id";

async fn quem(tx: &mut Tx, achar: &Achar) -> Resposta<Option<Pessoa>> {
    let (email, id) = match achar {
        Achar::Email(e) => (Some(e.as_str()), None),
        Achar::Id(i) => (None, Some(*i)),
    };
    let l: Linha = sqlx::query_as(QUEM).bind(email).bind(id).fetch_one(&mut **tx).await?;
    let (fator, exigido) = (l.fator, l.exigido);
    Ok(l.id.zip(l.senha_hash).map(|(id, senha_hash)| Pessoa { id, senha_hash, fator, exigido }))
}

/// Uma conta só, com a chave dada: quem já está dentro, ou a rede que pede o link da senha.
pub async fn tenta(app: &App, clinica: Uuid, chave: &[u8; 32], achar: &Achar) -> Resposta<Option<Pessoa>> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    soma(&mut tx, clinica, chave, None, (ERROS, ESPERAS, JANELA_MIN)).await?;
    let p = quem(&mut tx, achar).await?;
    // Devolve a conexão antes da conta pesada da senha: na fila das 8h ela faria falta.
    tx.commit().await?;
    Ok(p)
}

/// Quem está na porta. Vale para qualquer e-mail: preso ou não, a resposta não conta quem tem cadastro.
pub async fn na_porta(
    app: &App,
    clinica: Uuid,
    h: &HeaderMap,
    email: &str,
) -> Resposta<(Option<Pessoa>, Conta)> {
    let conta = da_conta(email);
    let rede = rede(h);
    let visto = visto_do_cookie(h, email);
    let mut tx = app.tx_da_clinica(clinica).await?;
    let (aparelho, na_rede): (bool, bool) = sqlx::query_as(
        "select coalesce(bool_or(a.resumo = $2), false), coalesce(bool_or(a.rede = $3), false) from aparelhos_conhecidos a \
         join usuarios u on u.clinica_id = a.clinica_id and u.id = a.usuario_id where u.email = $1",
    )
    .bind(email)
    .bind(visto.map(|v| v.to_vec()))
    .bind(rede.as_slice())
    .fetch_one(&mut *tx)
    .await?;
    let propria = match visto.filter(|_| aparelho) {
        Some(v) => resume(&format!("aparelho {}", hex(&v))),
        None => resume(&format!("rede {email} {}", hex(&rede))),
    };
    let trancou = soma(&mut tx, clinica, &propria, Some(&conta), (ERROS, ESPERAS, JANELA_MIN)).await?;
    let de_longe = (!aparelho && !na_rede).then(|| de_longe(email));
    if let Some(l) = &de_longe {
        soma(&mut tx, clinica, l, None, (ERROS_DE_LONGE, ESPERAS_DE_LONGE, JANELA_DE_LONGE_MIN))
            .await
            .map_err(|e| match e {
                Erro::MuitasTentativas { .. } => Erro::Recusa {
                    status: axum::http::StatusCode::TOO_MANY_REQUESTS,
                    codigo: "entrada_vigiada",
                    mensagem: "Há muitas tentativas nesta conta, vindas de outros lugares. Entre pelo aparelho ou pela rede de sempre, ou toque em Esqueci a senha.".into(),
                    espera: None,
                },
                e => e,
            })?;
    }
    let p = quem(&mut tx, &Achar::Email(email.to_owned())).await?;
    tx.commit().await?;
    Ok((p, Conta { propria, de_longe, trancou }))
}

/// Errou, e foi a vez que trancou: a pessoa fica sabendo, uma vez por dia. Quem não tem cadastro gasta a mesma ida ao banco.
pub async fn avisa_se_trancou(app: &App, clinica: Uuid, c: &Conta, pessoa: Option<Uuid>) -> Resposta<()> {
    if !c.trancou {
        return Ok(());
    }
    let mut tx = app.tx_da_clinica(clinica).await?;
    let dia = time::OffsetDateTime::now_utc().date();
    let dados = serde_json::json!({ "de": "senha" });
    avisa_pessoa(&mut tx, pessoa.unwrap_or_default(), "tentativas", &format!("senha {dia}"), dados, 24)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Acertou: a conta deste lugar volta ao zero. A dos outros lugares continua.
pub async fn acertou(tx: &mut Tx, c: &Conta) -> Resposta<()> {
    let chaves: Vec<Vec<u8>> =
        [Some(c.propria), c.de_longe].into_iter().flatten().map(|k| k.to_vec()).collect();
    sqlx::query("delete from entradas where chave = any($1)").bind(chaves).execute(&mut **tx).await?;
    Ok(())
}

fn rede(h: &HeaderMap) -> [u8; 32] {
    resume(&limites::rede(h).unwrap_or_else(|| "sem rede".into()))
}

fn hex(b: &[u8; 32]) -> String {
    use std::fmt::Write as _;
    b.iter().fold(String::with_capacity(64), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// Um cookie por conta: no computador da recepção entram várias pessoas.
fn nome_do_cookie(email: &str) -> String {
    format!("silvea_visto_{}", &hex(&resume(&format!("visto {email}")))[..8])
}

fn visto_do_cookie(h: &HeaderMap, email: &str) -> Option<[u8; 32]> {
    let nome = nome_do_cookie(email);
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == nome && v.len() == 64)
        .map(|(_, v)| resume(v))
}

/// Entrou de verdade: este navegador e esta rede passam a ser conhecidos. Devolve o cookie a guardar. Ele não abre nada:
/// só separa a conta de tentativas.
pub async fn lembra(
    app: &App,
    tx: &mut Tx,
    clinica: Uuid,
    h: &HeaderMap,
    usuario: Uuid,
    email: &str,
) -> Resposta<String> {
    let achado = h
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == nome_do_cookie(email) && v.len() == 64)
        .map(|(_, v)| v.to_owned());
    // O cookie que o navegador trouxe só serve se foi daqui que saiu.
    let velho = match &achado {
        Some(v) => sqlx::query(
            "update aparelhos_conhecidos set visto_em = now(), rede = $3 where usuario_id = $1 and resumo = $2",
        )
        .bind(usuario)
        .bind(resume(v).as_slice())
        .bind(rede(h).as_slice())
        .execute(&mut **tx)
        .await?
        .rows_affected()
            == 1,
        None => false,
    };
    let segredo = match achado.filter(|_| velho) {
        Some(v) => v,
        None => {
            let (segredo, resumo) = nucleo::sessao::novo_token()?;
            sqlx::query(
                "with velhos as (delete from aparelhos_conhecidos where usuario_id = $2 and (visto_em < now() - make_interval(days => $6) \
                   or resumo not in (select resumo from aparelhos_conhecidos where usuario_id = $2 order by visto_em desc limit $5))) \
                 insert into aparelhos_conhecidos (clinica_id, usuario_id, resumo, rede) values ($1, $2, $3, $4)",
            )
            .bind(clinica)
            .bind(usuario)
            .bind(resumo.as_slice())
            .bind(rede(h).as_slice())
            .bind(CONHECIDOS - 1)
            .bind(i32::try_from(CONHECIDO_DIAS).unwrap_or(400))
            .execute(&mut **tx)
            .await?;
            segredo
        }
    };
    let seguro = if app.config.cookie_seguro { "; Secure" } else { "" };
    Ok(format!(
        "{}={segredo}; Path=/api/v1/entrar; HttpOnly; SameSite=Strict; Max-Age={}{seguro}",
        nome_do_cookie(email),
        CONHECIDO_DIAS * 86_400
    ))
}
