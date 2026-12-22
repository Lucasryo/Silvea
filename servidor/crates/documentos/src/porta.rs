//! A única porta sem senha para dado de paciente.
//!
//! - O segredo tem 32 bytes sorteados e vem no cabeçalho `x-link`. O banco só conhece o resumo.
//! - A primeira abertura em cada aparelho pede a data de nascimento. Acertou, o aparelho recebe um segundo
//!   segredo num cookie que a tela não lê: link repassado a outra pessoa não abre sem a data. Vale o último aparelho.
//! - Cinco datas erradas encerram o link. O erro é gravado antes da resposta, e em fila na linha do link: cem
//!   tentativas juntas também contam cem.
//! - Link que não existe, venceu, é de outra clínica ou veio com a data errada: a resposta é a mesma, letra por letra.

use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
    time::Duration,
};

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, header, request::Parts},
};
use moka::future::Cache;
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    clinica::{Clinica, DoEndereco},
    novo_id,
    sessao::{exige_marca, novo_token, resume},
};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::links::Assunto;

/// Erros de uma origem antes de ela esperar. Uma clínica inteira sai pela mesma rede, e só erro conta: quem
/// acerta não gasta. Contra adivinhar o segredo bastam os 32 bytes; isto protege o banco de quem insiste.
const ERROS: u32 = 40;
const JANELA: Duration = Duration::from_secs(600);
static ORIGENS: LazyLock<Cache<(Uuid, String), Arc<AtomicU32>>> =
    LazyLock::new(|| Cache::builder().max_capacity(20_000).time_to_live(JANELA).build());

/// A resposta de todo link que não abre.
pub fn fechado() -> Erro {
    Erro::invalido(
        "link_fechado",
        "Não deu para abrir. Confira a data de nascimento. Se continuar, peça outro link à clínica.",
    )
}

/// Pedido do lado do paciente, ainda sem saber se o link vale.
pub struct Batida {
    pub clinica: Arc<Clinica>,
    link: [u8; 32],
    passe: Option<[u8; 32]>,
    cookie: String,
    conta: Option<Arc<AtomicU32>>,
}

fn segredo(v: Option<&str>) -> Option<[u8; 32]> {
    v.filter(|v| v.len() == 64 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).map(resume)
}

fn le_cookie<'a>(h: &'a HeaderMap, nome: &str) -> Option<&'a str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == nome)
        .map(|(_, v)| v)
}

impl FromRequestParts<App> for Batida {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Resposta<Self> {
        exige_marca(&p.method, &p.headers)?;
        let DoEndereco(clinica) = DoEndereco::from_request_parts(p, app).await?;
        // Quem escreve este cabeçalho é o nosso balanceador. Sem ele não há como separar as pessoas, e uma conta só
        // para a clínica deixaria um estranho travar todos os pacientes: aí vale só o limite de cada link.
        let conta = match p.headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            Some(v) => {
                let origem: String = v.chars().take(45).collect();
                Some(ORIGENS.get_with((clinica.id, origem), async { Arc::default() }).await)
            }
            None => None,
        };
        // Conta antes e devolve se acertar: pedidos juntos não passam todos pela mesma folga.
        if let Some(c) = &conta
            && c.fetch_add(1, Relaxed) >= ERROS
        {
            c.fetch_sub(1, Relaxed);
            return Err(Erro::MuitasTentativas { segundos: 600 });
        }
        let link = segredo(p.headers.get("x-link").and_then(|v| v.to_str().ok())).ok_or_else(fechado)?;
        // Um cookie por link: abrir o orçamento não derruba a pré-consulta no mesmo celular.
        let cookie = format!("silvea_p_{:02x}{:02x}{:02x}{:02x}", link[0], link[1], link[2], link[3]);
        let passe = segredo(le_cookie(&p.headers, &cookie));
        Ok(Self { clinica, link, passe, cookie, conta })
    }
}

/// Link que abriu.
#[derive(sqlx::FromRow)]
pub struct Aberto {
    pub paciente_id: Uuid,
    pub assunto: Assunto,
    pub assunto_id: Uuid,
    pub expira_em: OffsetDateTime,
}

#[derive(sqlx::FromRow)]
struct Tentativa {
    certa: bool,
    #[sqlx(flatten)]
    link: Aberto,
}

impl Batida {
    fn acertou(&self) {
        if let Some(c) = &self.conta {
            c.fetch_sub(1, Relaxed);
        }
    }

    /// Com a data de nascimento: conta o erro ou dá o passe deste aparelho. Devolve também o cookie.
    ///
    /// # Errors
    /// `link_fechado` para tudo o que não abre.
    pub async fn com_data(&self, app: &App, nascimento: Date) -> Resposta<(Tx, Aberto, HeaderValue)> {
        let (passe, resumo) = novo_token()?;
        let mut tx = app.tx_da_clinica(self.clinica.id).await?;
        // Um comando só: a linha do link fica travada, e quem espera relê a conta de erros já somada.
        let t = sqlx::query_as::<_, Tentativa>(
            "with t as ( \
                 update links l set \
                     erros = l.erros + (not c.certa)::int, \
                     encerrado_em = case when not c.certa and l.erros >= 4 then now() end, \
                     aberturas = l.aberturas + c.certa::int, \
                     aberto_em = case when c.certa then coalesce(l.aberto_em, now()) else l.aberto_em end, \
                     passe_hash = case when c.certa then $3 else l.passe_hash end \
                 from links o join pacientes p on p.id = o.paciente_id \
                     cross join lateral (select coalesce(p.nascimento = $2, false) as certa) c \
                 where o.token_hash = $1 and l.clinica_id = o.clinica_id and l.token_hash = o.token_hash \
                     and l.encerrado_em is null and l.expira_em > now() \
                 returning c.certa, l.encerrado_em, l.paciente_id, l.assunto, l.assunto_id, l.expira_em), \
             hist as ( \
                 insert into auditoria (clinica_id, id, acao, alvo, alvo_id) \
                 select $4, $5, case when t.certa then 'paciente_abriu_link' else 'link_encerrado_por_erros' end, \
                     t.assunto, t.assunto_id from t where t.certa or t.encerrado_em is not null) \
             select certa, paciente_id, assunto, assunto_id, expira_em from t",
        )
        .bind(self.link.as_slice())
        .bind(nascimento)
        .bind(resumo.as_slice())
        .bind(self.clinica.id)
        .bind(novo_id())
        .fetch_optional(&mut *tx)
        .await?;
        match t {
            Some(t) if t.certa => {
                self.acertou();
                let cookie = self.cookie(app, &passe, t.link.expira_em)?;
                Ok((tx, t.link, cookie))
            }
            // O erro precisa ficar gravado: sair com `?` daqui desfaria a conta.
            _ => {
                tx.commit().await?;
                Err(fechado())
            }
        }
    }

    /// Com o passe que este aparelho recebeu quando a data foi conferida.
    ///
    /// # Errors
    /// `link_fechado` para tudo o que não abre.
    pub async fn com_passe(&self, app: &App) -> Resposta<(Tx, Aberto)> {
        self.com_passe_em(app, false).await
    }

    async fn com_passe_em(&self, app: &App, anota: bool) -> Resposta<(Tx, Aberto)> {
        let Some(passe) = self.passe else {
            // Aparelho novo, sem data ainda: nem vai ao banco, e não é erro de ninguém.
            self.acertou();
            return Err(fechado());
        };
        let mut tx = if anota {
            app.tx_do_paciente(self.clinica.id).await?
        } else {
            app.tx_da_clinica(self.clinica.id).await?
        };
        let l = sqlx::query_as::<_, Aberto>(
            "select paciente_id, assunto, assunto_id, expira_em from links \
             where token_hash = $1 and passe_hash = $2 and encerrado_em is null and expira_em > now()",
        )
        .bind(self.link.as_slice())
        .bind(passe.as_slice())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(fechado)?;
        self.acertou();
        Ok((tx, l))
    }

    /// Igual a `com_passe`, para uma ação que só cabe em certos assuntos.
    ///
    /// # Errors
    /// `link_fechado` também quando o link é de outro assunto: ele não conta o que mais existe.
    pub async fn para(&self, app: &App, assuntos: &[Assunto]) -> Resposta<(Tx, Aberto)> {
        let (tx, l) = self.com_passe(app).await?;
        if assuntos.contains(&l.assunto) { Ok((tx, l)) } else { Err(fechado()) }
    }

    /// Igual a `para`, para o que a equipe depois pode desfazer: a mudança vira um passo, sem ninguém dela como autor.
    ///
    /// # Errors
    /// Os mesmos de `para`.
    pub async fn para_mudar(&self, app: &App, assuntos: &[Assunto]) -> Resposta<(Tx, Aberto)> {
        let (tx, l) = self.com_passe_em(app, true).await?;
        if assuntos.contains(&l.assunto) { Ok((tx, l)) } else { Err(fechado()) }
    }

    pub fn link_resumo(&self) -> &[u8; 32] {
        &self.link
    }

    /// Resumo do link, para ficar junto da assinatura.
    pub fn link_hexa(&self) -> String {
        crate::resumo::hexa(&self.link)
    }

    fn cookie(&self, app: &App, valor: &str, ate: OffsetDateTime) -> Resposta<HeaderValue> {
        let seguro = if app.config.cookie_seguro { "; Secure" } else { "" };
        let segundos = (ate - OffsetDateTime::now_utc()).whole_seconds().max(0);
        format!(
            "{}={valor}; Path=/api/v1/p; HttpOnly; SameSite=Strict; Max-Age={segundos}{seguro}",
            self.cookie
        )
        .parse()
        .map_err(|_| Erro::Interno("cookie".into()))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn segredo_so_com_64_letras_hexadecimais() {
        assert!(segredo(Some(&"a1".repeat(32))).is_some());
        for s in [None, Some(""), Some("a1")] {
            assert!(segredo(s).is_none());
        }
        assert!(segredo(Some(&"A1".repeat(32))).is_none() && segredo(Some(&"zz".repeat(32))).is_none());
    }
}
