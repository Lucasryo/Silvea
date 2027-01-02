//! O certificado de cada pessoa e o da empresa: pôr, ver, tirar e pegar para assinar.
//!
//! Pôr tem dois passos, e o primeiro não guarda nada: a prévia lê o arquivo e devolve de quem é; confirmar manda o
//! arquivo de novo, agora com o PIN. Assim não existe chave de ninguém esperando no banco.

use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::Corpo,
    eventos, novo_id,
    sessao::{Quem, resume},
};
use papel::Assinatura;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::{
    certificado::{self, Chaveiro, Lido},
    chave::{self, Dona, Guardada},
    nuvem,
};

/// Arquivo A1 tem de 3 a 10 KB. Com a cadeia inteira e chave de 4096, uns 15.
const ARQUIVO: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finalidade {
    Pessoa,
    Nota,
}

impl Finalidade {
    fn nome(self) -> &'static str {
        match self {
            Self::Pessoa => "pessoa",
            Self::Nota => "nota",
        }
    }
    fn exige(self, s: &Sessao) -> Resposta<()> {
        match self {
            Self::Pessoa => Ok(()),
            Self::Nota => s.exige(Permissao::ConfigurarFaturamento),
        }
    }
    fn dono(self, s: &Sessao) -> Option<Uuid> {
        (self == Self::Pessoa).then_some(s.usuario)
    }
}

/// `***.444.777-**`: dá para a pessoa reconhecer, e não serve para mais nada.
pub(crate) fn mascara(l: &Lido) -> String {
    let meio = |d: &str, de: usize, ate: usize| d.get(de..ate).unwrap_or_default().to_owned();
    match (&l.cnpj, &l.cpf) {
        (Some(c), _) => format!("**.{}.{}/****-**", meio(c, 2, 5), meio(c, 5, 8)),
        (None, Some(c)) => format!("***.{}.{}-**", meio(c, 3, 6), meio(c, 6, 9)),
        (None, None) => String::new(),
    }
}

#[derive(Deserialize)]
pub struct Arquivo {
    /// Base64.
    arquivo: String,
    senha: String,
    #[serde(default)]
    pin: String,
}

impl Drop for Arquivo {
    fn drop(&mut self) {
        self.arquivo.zeroize();
        self.senha.zeroize();
        self.pin.zeroize();
    }
}

pub(crate) fn recusa(e: &certificado::Erro) -> Erro {
    use crate::pfx::Erro as P;
    let codigo = match e {
        certificado::Erro::Pfx(P::Senha) => "senha_do_arquivo",
        certificado::Erro::Vencido(_) => "certificado_vencido",
        certificado::Erro::ForaDaCadeia => "fora_da_icp",
        _ => "certificado_invalido",
    };
    Erro::invalido(codigo, e.to_string())
}

async fn abre(e: &Arquivo) -> Resposta<Chaveiro> {
    let ruim = || Erro::invalido("certificado_invalido", "Escolha o arquivo .pfx ou .p12 do certificado.");
    if e.arquivo.len() > ARQUIVO * 4 / 3 + 4 || e.senha.len() > 200 {
        return Err(ruim());
    }
    let bytes = Zeroizing::new(STANDARD.decode(&e.arquivo).map_err(|_| ruim())?);
    let senha = Zeroizing::new(e.senha.clone());
    // A senha do arquivo passa por milhares de voltas de propósito.
    chave::na_vaga(move || {
        certificado::abre_pfx(&bytes, &senha, OffsetDateTime::now_utc()).map_err(|e| recusa(&e))
    })
    .await
}

fn letras(t: &str) -> String {
    t.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// Primeiro e último nome do cadastro aparecem no titular?
fn parece(titular: &str, nome: &str) -> bool {
    let t = letras(titular);
    let t: Vec<&str> = t.split_whitespace().collect();
    let n = letras(nome);
    let n: Vec<&str> = n.split_whitespace().filter(|p| !p.ends_with('.')).collect();
    n.first().is_some_and(|p| t.contains(p)) && n.last().is_some_and(|p| t.contains(p))
}

/// Confere de quem é. Diferença de CPF barra; diferença de nome só avisa, porque gente casa e muda de nome.
async fn confere(app: &App, s: &Sessao, f: Finalidade, l: &Lido) -> Resposta<Vec<&'static str>> {
    let mut avisos = vec![];
    match f {
        Finalidade::Pessoa => {
            if l.cnpj.is_some() || l.cpf.is_none() {
                return Err(Erro::invalido(
                    "certificado_de_empresa",
                    "Este certificado é de empresa. Para assinar papel, use o da pessoa, o e-CPF.",
                ));
            }
            let mut tx = app.tx(s).await?;
            let cpf: Option<String> = sqlx::query_scalar(
                "select f.cpf from profissionais_ficha f join profissionais p on p.id = f.profissional_id \
                 where p.usuario_id = $1 and f.cpf is not null",
            )
            .bind(s.usuario)
            .fetch_optional(&mut *tx)
            .await?;
            tx.commit().await?;
            if cpf.is_some() && cpf != l.cpf {
                return Err(Erro::invalido(
                    "outra_pessoa",
                    "O CPF do certificado não é o do seu cadastro. Confira os dois.",
                ));
            }
            if !parece(&l.titular, &s.nome) {
                avisos.push("nome_diferente");
            }
        }
        Finalidade::Nota => {
            if l.cnpj.is_none() {
                return Err(Erro::invalido(
                    "certificado_de_pessoa",
                    "Este certificado é de pessoa. Para a nota, use o da empresa, o e-CNPJ.",
                ));
            }
            let mut tx = app.tx(s).await?;
            let cnpj: Option<String> =
                sqlx::query_scalar("select cnpj from clinicas where id = $1 and cnpj is not null")
                    .bind(s.clinica.id)
                    .fetch_optional(&mut *tx)
                    .await?;
            tx.commit().await?;
            if cnpj.is_some() && cnpj != l.cnpj {
                avisos.push("cnpj_diferente");
            }
        }
    }
    if l.vale_ate - OffsetDateTime::now_utc() < time::Duration::days(30) {
        avisos.push("vence_logo");
    }
    if certificado::em_teste() {
        avisos.push("servidor_de_teste");
    }
    Ok(avisos)
}

#[derive(Serialize)]
struct Mostra<'a> {
    titular: &'a str,
    documento: String,
    emissor: &'a str,
    serie: &'a str,
    #[serde(with = "rfc3339")]
    vale_de: OffsetDateTime,
    #[serde(with = "rfc3339")]
    vale_ate: OffsetDateTime,
    avisos: Vec<&'static str>,
}

async fn previa(app: &App, s: &Sessao, f: Finalidade, e: &Arquivo) -> Resposta<Json<Value>> {
    f.exige(s)?;
    chave::cofre(app)?;
    let c = abre(e).await?;
    let m = Mostra {
        documento: mascara(&c.lido),
        avisos: confere(app, s, f, &c.lido).await?,
        titular: &c.lido.titular,
        emissor: &c.lido.emissor,
        serie: &c.lido.serie,
        vale_de: c.lido.vale_de,
        vale_ate: c.lido.vale_ate,
    };
    Ok(Json(serde_json::to_value(m).map_err(|e| Erro::Interno(e.to_string()))?))
}

async fn confirma(app: &App, s: &Sessao, f: Finalidade, e: Arquivo) -> Resposta<(StatusCode, Json<Value>)> {
    f.exige(s)?;
    chave::cofre(app)?;
    let c = abre(&e).await?;
    confere(app, s, f, &c.lido).await?;
    let mut tx = app.tx(s).await?;
    let pin_de_antes = pin_hash(&mut tx, s).await?;
    tx.commit().await?;
    app.exige_pin(s, &e.pin).await?;
    let id = novo_id();
    let dona = Dona { clinica: s.clinica.id, pessoa: f.dono(s), certificado: id };
    let (de_novo, pin) = (app.clone(), (f == Finalidade::Pessoa).then(|| Zeroizing::new(e.pin.clone())));
    let Chaveiro { chave: privada, cadeia, lido } = c;
    let g = chave::na_vaga(move || {
        chave::guarda(chave::cofre(&de_novo)?, dona, pin.as_ref().map(|p| p.as_str()), &privada)
    })
    .await?;
    let mut tx = app.tx(s).await?;
    // PIN trocado enquanto a conta corria: a chave ficaria fechada com o que não existe mais.
    let pin_hash =
        pin_hash(&mut tx, s).await?.filter(|h| Some(h) == pin_de_antes.as_ref()).ok_or(Erro::VersaoAntiga)?;
    retira(&mut tx, s, f).await?;
    sqlx::query(
        "insert into certificados (clinica_id, id, finalidade, usuario_id, titular, documento, emissor, serie, \
             vale_de, vale_ate, cadeia, sal, embrulho, cifrada, pin_resumo, posto_por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(f.nome())
    .bind(f.dono(s))
    .bind(&lido.titular)
    .bind(mascara(&lido))
    .bind(&lido.emissor)
    .bind(&lido.serie)
    .bind(lido.vale_de)
    .bind(lido.vale_ate)
    .bind(&cadeia)
    .bind(&g.sal)
    .bind(&g.embrulho)
    .bind(&g.cifrada)
    .bind((f == Finalidade::Pessoa).then(|| resume(&pin_hash).to_vec()))
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let detalhe =
        json!({ "finalidade": f.nome(), "serie": lido.serie, "vale_ate": lido.vale_ate.date().to_string() });
    auditoria::registra(&mut tx, s, "ligou_certificado", "certificado", Some(id), Some(detalhe)).await?;
    eventos::publica(&mut tx, s.clinica.id, "certificado", id, 1).await?;
    let l = busca(&mut tx, f.dono(s), f).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(mostra(app, l.as_ref()))))
}

/// Segura a linha da pessoa: troca de PIN ao mesmo tempo espera.
async fn pin_hash(tx: &mut Tx, s: &Sessao) -> Resposta<Option<String>> {
    Ok(sqlx::query_scalar("select pin_hash from usuarios where id = $1 for update")
        .bind(s.usuario)
        .fetch_one(&mut **tx)
        .await?)
}

/// A chave sai do banco. A linha fica, para dizer quem assinou o que já saiu.
async fn retira(tx: &mut Tx, s: &Sessao, f: Finalidade) -> Resposta<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "update certificados set retirado_em = now(), sal = null, embrulho = null, cifrada = null, pin_resumo = null, \
             versao = versao + 1 \
         where finalidade = $1 and usuario_id is not distinct from $2 and retirado_em is null returning id",
    )
    .bind(f.nome())
    .bind(f.dono(s))
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    titular: String,
    documento: String,
    emissor: String,
    serie: String,
    vale_de: OffsetDateTime,
    vale_ate: OffsetDateTime,
    cadeia: Vec<Vec<u8>>,
    sal: Vec<u8>,
    embrulho: Vec<u8>,
    cifrada: Vec<u8>,
    posto_em: OffsetDateTime,
    versao: i32,
    /// O PIN mudou sem levar o certificado.
    travado: bool,
}

impl Linha {
    fn guardada(&self) -> Guardada {
        Guardada { sal: self.sal.clone(), embrulho: self.embrulho.clone(), cifrada: self.cifrada.clone() }
    }
    fn situacao(&self) -> &'static str {
        if self.vale_ate < OffsetDateTime::now_utc() {
            "vencido"
        } else if self.travado {
            "travado"
        } else {
            "pronto"
        }
    }
}

async fn busca(tx: &mut Tx, dono: Option<Uuid>, f: Finalidade) -> Resposta<Option<Linha>> {
    Ok(sqlx::query_as(
        "select c.id, c.titular, c.documento, c.emissor, c.serie, c.vale_de, c.vale_ate, c.cadeia, c.sal, c.embrulho, \
             c.cifrada, c.posto_em, c.versao, \
             coalesce(c.pin_resumo <> sha256(convert_to(u.pin_hash, 'UTF8')), c.finalidade = 'pessoa') as travado \
         from certificados c left join usuarios u on u.id = c.usuario_id \
         where c.finalidade = $1 and c.usuario_id is not distinct from $2 and c.retirado_em is null",
    )
    .bind(f.nome())
    .bind(dono)
    .fetch_optional(&mut **tx)
    .await?)
}

fn mostra(app: &App, l: Option<&Linha>) -> Value {
    let hora = |t: OffsetDateTime| t.format(&time::format_description::well_known::Rfc3339).ok();
    json!({
        "ligada": app.config.cofre.is_some(),
        "certificado": l.map(|l| json!({
            "id": l.id, "titular": l.titular, "documento": l.documento, "emissor": l.emissor, "serie": l.serie,
            "vale_de": hora(l.vale_de), "vale_ate": hora(l.vale_ate), "posto_em": hora(l.posto_em),
            "situacao": l.situacao(), "versao": l.versao,
        })),
    })
}

async fn ve(app: &App, s: &Sessao, f: Finalidade) -> Resposta<Json<Value>> {
    f.exige(s)?;
    let mut tx = app.tx(s).await?;
    let l = busca(&mut tx, f.dono(s), f).await?;
    tx.commit().await?;
    Ok(Json(mostra(app, l.as_ref())))
}

#[derive(Deserialize)]
pub struct Tirar {
    pin: String,
}

async fn tira(app: &App, s: &Sessao, f: Finalidade, pin: &str) -> Resposta<StatusCode> {
    f.exige(s)?;
    app.exige_pin(s, pin).await?;
    let mut tx = app.tx(s).await?;
    let id = retira(&mut tx, s, f).await?.ok_or(Erro::NaoEncontrado)?;
    auditoria::registra(&mut tx, s, "tirou_certificado", "certificado", Some(id), None).await?;
    eventos::publica(&mut tx, s.clinica.id, "certificado", id, 0).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

macro_rules! rotas_de {
    ($previa:ident, $confirma:ident, $ve:ident, $tira:ident, $f:expr) => {
        pub async fn $previa(
            State(app): State<App>,
            Quem(s): Quem,
            Corpo(e): Corpo<Arquivo>,
        ) -> Resposta<Json<Value>> {
            previa(&app, &s, $f, &e).await
        }
        pub async fn $confirma(
            State(app): State<App>,
            Quem(s): Quem,
            Corpo(e): Corpo<Arquivo>,
        ) -> Resposta<(StatusCode, Json<Value>)> {
            Box::pin(confirma(&app, &s, $f, e)).await
        }
        pub async fn $ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
            ve(&app, &s, $f).await
        }
        pub async fn $tira(
            State(app): State<App>,
            Quem(s): Quem,
            Corpo(e): Corpo<Tirar>,
        ) -> Resposta<StatusCode> {
            tira(&app, &s, $f, &e.pin).await
        }
    };
}
rotas_de!(previa_da_pessoa, confirma_da_pessoa, ve_da_pessoa, tira_da_pessoa, Finalidade::Pessoa);
rotas_de!(previa_da_nota, confirma_da_nota, ve_da_nota, tira_da_nota, Finalidade::Nota);

/// Com quem está a chave.
pub(crate) enum Dono {
    /// Aberta aqui, pronta para assinar. Some da memória quando acaba.
    Chave(Zeroizing<Vec<u8>>),
    /// No prestador da pessoa, com a autorização desta sessão.
    Nuvem(Box<nuvem::Vez>),
}

pub struct Assinante {
    pub certificado: Uuid,
    pub titular: String,
    pub(crate) dono: Dono,
    pub(crate) cadeia: Vec<Vec<u8>>,
}

/// Com o que esta pessoa assina agora: o certificado, ou a caneta de verdade.
#[derive(Clone, Default)]
pub struct Caneta {
    pub(crate) assinante: Option<Arc<Assinante>>,
    /// Por que saiu para assinar à mão mesmo havendo certificado: `certificado_vencido`, `certificado_travado` ou
    /// `nuvem_no_papel`, que a própria pessoa escolheu.
    pub aviso: Option<&'static str>,
}

impl Caneta {
    /// O motivo que vale para todo papel que ainda ia sair com ela, e não só para o que acabou de falhar.
    #[must_use]
    pub fn parou(&self) -> Option<Erro> {
        match &self.assinante.as_ref()?.dono {
            Dono::Nuvem(vez) => vez.parou(),
            Dono::Chave(_) => None,
        }
    }
    /// Para o papel que ninguém assina com certificado, como o da recepção.
    #[must_use]
    pub fn de_tinta() -> Self {
        Self::default()
    }

    /// Abre o certificado da pessoa. O PIN já precisa ter passado por `App::exige_pin`: é lá que a tentativa conta.
    /// Certificado vencido ou travado não impede o atendimento: o papel sai com a linha, e `aviso` diz por quê.
    ///
    /// Com autorização viva no prestador de nuvem, é ele quem assina. Sem ela, vale o A1.
    ///
    /// # Errors
    /// Quando o banco recusa, e `nuvem_autoriza` quando a pessoa só tem o da nuvem e ainda não autorizou.
    pub async fn da_pessoa(app: &App, s: &Sessao, pin: &str) -> Resposta<Self> {
        if app.config.cofre.is_none() {
            return Ok(Self::default());
        }
        if let Some(c) = nuvem::caneta(app, s).await? {
            return Ok(c);
        }
        let mut tx = app.tx(s).await?;
        let l = busca(&mut tx, Some(s.usuario), Finalidade::Pessoa).await?;
        tx.commit().await?;
        let Some(l) = l else { return Ok(Self::default()) };
        let sem = |aviso| Ok(Self { assinante: None, aviso: Some(aviso) });
        match l.situacao() {
            "vencido" => return sem("certificado_vencido"),
            "travado" => return sem("certificado_travado"),
            _ => {}
        }
        let dona = Dona { clinica: s.clinica.id, pessoa: Some(s.usuario), certificado: l.id };
        let (de_novo, pin, g) = (app.clone(), Zeroizing::new(pin.to_owned()), l.guardada());
        let aberta =
            chave::na_vaga(move || chave::usa(chave::cofre(&de_novo)?, dona, Some(&pin), &g)).await?;
        // PIN trocado neste instante, ou a chave do servidor não é mais a mesma: nos dois casos, põe-se de novo.
        let Ok(privada) = aberta else { return sem("certificado_travado") };
        Ok(Self {
            assinante: Some(Arc::new(Assinante {
                certificado: l.id,
                titular: l.titular,
                dono: Dono::Chave(privada),
                cadeia: l.cadeia,
            })),
            aviso: None,
        })
    }

    /// Assina com certificado?
    #[must_use]
    pub fn digital(&self) -> bool {
        self.assinante.is_some()
    }

    /// O que escrever no lugar da assinatura.
    #[must_use]
    pub fn assinatura(&self, em: OffsetDateTime) -> Assinatura {
        match &self.assinante {
            Some(a) => Assinatura::Digital { titular: a.titular.clone(), em },
            None => Assinatura::AMao,
        }
    }
}

/// O certificado da empresa, para quem emite a nota. Não pede PIN: a nota sai sozinha. `None` quando não há.
///
/// # Errors
/// `certificado_travado` quando a chave do servidor não é mais a que fechou, `certificado_vencido`.
pub async fn da_empresa(app: &App, clinica: Uuid) -> Resposta<Option<(Zeroizing<Vec<u8>>, Vec<Vec<u8>>)>> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    let l = busca(&mut tx, None, Finalidade::Nota).await?;
    tx.commit().await?;
    let Some(l) = l else { return Ok(None) };
    if l.situacao() == "vencido" {
        return Err(Erro::conflito("certificado_vencido", "O certificado da empresa venceu. Ponha o novo."));
    }
    let dona = Dona { clinica, pessoa: None, certificado: l.id };
    let (de_novo, g) = (app.clone(), l.guardada());
    let aberta = chave::na_vaga(move || chave::usa(chave::cofre(&de_novo)?, dona, None, &g)).await?;
    let ruim = |_| Erro::conflito("certificado_travado", "Ponha o certificado da empresa de novo.");
    Ok(Some((aberta.map_err(ruim)?, l.cadeia)))
}

/// O certificado já fechado com o PIN novo, esperando a gravação dele.
pub struct Mudanca {
    id: Uuid,
    versao: i32,
    guardada: Guardada,
}

/// Leva o certificado para o PIN novo. Chame antes de abrir a transação que grava o PIN, com o antigo já conferido por
/// `App::exige_pin`, e depois [`Mudanca::grava`] dentro dela.
///
/// # Errors
/// Quando o banco recusa.
pub async fn leva_para_o_pin(app: &App, s: &Sessao, antigo: &str, novo: &str) -> Resposta<Option<Mudanca>> {
    if app.config.cofre.is_none() {
        return Ok(None);
    }
    let mut tx = app.tx(s).await?;
    let l = busca(&mut tx, Some(s.usuario), Finalidade::Pessoa).await?.filter(|l| !l.travado);
    tx.commit().await?;
    let Some(l) = l else { return Ok(None) };
    let dona = Dona { clinica: s.clinica.id, pessoa: Some(s.usuario), certificado: l.id };
    let (de_novo, g) = (app.clone(), l.guardada());
    let (antigo, novo) = (Zeroizing::new(antigo.to_owned()), Zeroizing::new(novo.to_owned()));
    let nova =
        chave::na_vaga(move || chave::troca_pin(chave::cofre(&de_novo)?, dona, &antigo, &novo, &g)).await?;
    Ok(nova.ok().map(|guardada| Mudanca { id: l.id, versao: l.versao, guardada }))
}

impl Mudanca {
    /// # Errors
    /// `VersaoAntiga` quando o certificado mudou no meio do caminho.
    pub async fn grava(self, tx: &mut Tx, pin_hash: &str) -> Resposta<()> {
        let n = sqlx::query(
            "update certificados set sal = $3, embrulho = $4, pin_resumo = $5, versao = versao + 1 \
             where id = $1 and versao = $2 and retirado_em is null",
        )
        .bind(self.id)
        .bind(self.versao)
        .bind(&self.guardada.sal)
        .bind(&self.guardada.embrulho)
        .bind(resume(pin_hash).as_slice())
        .execute(&mut **tx)
        .await?
        .rows_affected();
        if n == 1 { Ok(()) } else { Err(Erro::VersaoAntiga) }
    }
}

#[cfg(test)]
mod testes {
    use super::parece;

    #[test]
    fn nome_do_titular_e_do_cadastro() {
        assert!(parece("MARINA FALCAO DE EXEMPLO", "Dra. Marina Falcão"));
        assert!(parece("MARINA FALCÃO", "Dra. Marina Falcão"));
        assert!(!parece("DAVI ARANTES", "Dra. Marina Falcão"));
        assert!(!parece("", "Dra. Marina Falcão"));
    }
}
