//! A única porta sem senha para dado de paciente.
//!
//! - O segredo tem 32 bytes sorteados e vem no cabeçalho `x-link`. O banco só conhece o resumo.
//! - A primeira abertura em cada aparelho pede a chave: a data de nascimento ou, do animal, os 4 últimos números do
//!   telefone do tutor. Acertou, o aparelho recebe um segundo segredo num cookie que a tela não lê: link repassado a
//!   outra pessoa não abre sem a chave. Vale o último aparelho.
//! - Cinco erros encerram o link, e a chave do outro tipo é um erro. Ele é gravado antes da resposta, e em fila na
//!   linha do link: cem tentativas juntas também contam cem.
//! - Link que não existe, venceu, é de outra clínica ou veio com a data errada: a resposta é a mesma, letra por letra.
//!   A do animal difere em duas coisas, só para quem já tem o segredo na mão: pede o telefone, e diz quando esgotou.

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
    App, Erro, Resposta, areas,
    banco::Tx,
    chave::Chave,
    clinica::{Clinica, DoEndereco},
    novo_id,
    sessao::{exige_marca, novo_token, resume},
};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::links::Assunto;

/// Erros de uma origem antes de ela esperar. Uma clínica inteira sai pela mesma rede, e só erro conta: quem
/// acerta não gasta. Contra adivinhar o segredo bastam os 32 bytes; isto protege o banco de quem insiste.
const ERROS: u32 = 40;
const JANELA: Duration = Duration::from_secs(600);
static ORIGENS: LazyLock<Cache<(Uuid, String), Arc<AtomicU32>>> =
    LazyLock::new(|| Cache::builder().max_capacity(20_000).time_to_live(JANELA).build());

#[derive(sqlx::FromRow)]
struct Recusado {
    chave: Option<Chave>,
    areas: Vec<String>,
    esgotou: bool,
    vivo: bool,
}

/// O que dizer de um link que não abriu. O que não existe pede a chave da clínica, como se existisse.
async fn recusa(tx: &mut Tx, link: Option<&[u8; 32]>) -> Resposta<Recusado> {
    Ok(sqlx::query_as(
        "select k.chave, coalesce((select areas from clinica_areas), '{}') as areas, \
             coalesce(k.chave = 'telefone' and l.erros >= 5, false) as esgotou, \
             coalesce(l.encerrado_em is null and l.expira_em > now(), false) as vivo \
         from (values ($1::bytea)) x(token) left join links l on l.token_hash = x.token \
             left join lateral chave_do_paciente(l.paciente_id) k on true",
    )
    .bind(link.map(<[u8; 32]>::as_slice))
    .fetch_one(&mut **tx)
    .await?)
}

impl From<Recusado> for Erro {
    fn from(r: Recusado) -> Self {
        let da_casa = match areas::chave_do_link(&r.areas) {
            "telefone" => Chave::Telefone,
            _ => Chave::Nascimento,
        };
        Self::LinkFechado { chave: r.chave.unwrap_or(da_casa), esgotou: r.esgotou }
    }
}

/// Pedido do lado do paciente, ainda sem saber se o link vale.
pub struct Batida {
    pub clinica: Arc<Clinica>,
    link: [u8; 32],
    passe: Option<[u8; 32]>,
    /// Os passes de todo link aberto neste aparelho: trocar de link não faz dele um aparelho novo.
    passes: Vec<Vec<u8>>,
    cookie: String,
    conta: Option<Arc<AtomicU32>>,
}

fn segredo(v: Option<&str>) -> Option<[u8; 32]> {
    v.filter(|v| v.len() == 64 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).map(resume)
}

fn cookies(h: &HeaderMap) -> impl Iterator<Item = (&str, &str)> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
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
        let Some(link) = segredo(p.headers.get("x-link").and_then(|v| v.to_str().ok())) else {
            return Err(recusa(&mut app.tx_da_clinica(clinica.id).await?, None).await?.into());
        };
        // Um cookie por link: abrir o orçamento não derruba a pré-consulta no mesmo celular.
        let cookie = format!("silvea_p_{:02x}{:02x}{:02x}{:02x}", link[0], link[1], link[2], link[3]);
        let passe = segredo(cookies(&p.headers).find(|(k, _)| *k == cookie).map(|(_, v)| v));
        let passes = cookies(&p.headers)
            .filter(|(k, _)| k.starts_with("silvea_p_"))
            .filter_map(|(_, v)| segredo(Some(v)))
            .map(|r| r.to_vec())
            .take(40)
            .collect();
        Ok(Self { clinica, link, passe, passes, cookie, conta })
    }
}

/// Link que abriu.
#[derive(sqlx::FromRow)]
pub struct Aberto {
    pub paciente_id: Uuid,
    pub assunto: Assunto,
    pub assunto_id: Uuid,
    pub expira_em: OffsetDateTime,
    chave: Chave,
}

impl Aberto {
    /// Abriu, e o que havia dentro não está mais lá: para quem está de fora, é um link que não abre.
    pub fn fechado(&self) -> Erro {
        Erro::LinkFechado { chave: self.chave, esgotou: false }
    }
}

#[derive(sqlx::FromRow)]
struct Tentativa {
    certa: bool,
    erros: i16,
    #[sqlx(flatten)]
    link: Aberto,
}

impl Batida {
    fn acertou(&self) {
        if let Some(c) = &self.conta {
            c.fetch_sub(1, Relaxed);
        }
    }

    /// Com a chave: conta o erro ou dá o passe deste aparelho. Devolve também o cookie.
    ///
    /// # Errors
    /// `link_fechado` para tudo o que não abre; `muitas_tentativas` quando o telefone do tutor esgotou as dele.
    pub async fn com_chave(
        &self,
        app: &App,
        (chave, valor): (Chave, String),
    ) -> Resposta<(Tx, Aberto, HeaderValue)> {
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
                 from links o cross join lateral chave_do_paciente(o.paciente_id) k \
                     cross join lateral (select coalesce(k.chave = $2 and k.valor = $6, false) as certa) c \
                 where o.token_hash = $1 and l.clinica_id = o.clinica_id and l.token_hash = o.token_hash \
                     and l.encerrado_em is null and l.expira_em > now() \
                 returning c.certa, k.chave, l.erros, l.encerrado_em, l.paciente_id, l.assunto, l.assunto_id, l.expira_em, \
                     l.criado_por, l.por_email), \
             hist as ( \
                 insert into auditoria (clinica_id, id, acao, alvo, alvo_id, detalhe) \
                 select $4, $5, case when t.certa then 'paciente_abriu_link' else 'link_encerrado_por_erros' end, \
                     t.assunto, t.assunto_id, jsonb_build_object('link_de', case when t.por_email then 'e-mail da clínica' \
                         else (select u.nome from usuarios u where u.id = t.criado_por) end, 'criado_por_id', t.criado_por) \
                 from t where t.certa or t.encerrado_em is not null) \
             select certa, chave, erros, paciente_id, assunto, assunto_id, expira_em from t",
        )
        .bind(self.link.as_slice())
        .bind(chave)
        .bind(resumo.as_slice())
        .bind(self.clinica.id)
        .bind(novo_id())
        .bind(valor)
        .fetch_optional(&mut *tx)
        .await?;
        match t {
            Some(t) if t.certa => {
                self.acertou();
                let cookie = self.cookie(app, &passe, t.link.expira_em)?;
                // O aparelho acaba de trocar de passe: o que foi escrito nele continua dele.
                if t.link.assunto == Assunto::Preconsulta && !self.passes.is_empty() {
                    sqlx::query(
                        "update preconsultas set aparelho = $1 where compromisso_id = $2 and aparelho = any($3) and conferida_em is null",
                    )
                    .bind(resumo.as_slice())
                    .bind(t.link.assunto_id)
                    .bind(&self.passes)
                    .execute(&mut *tx)
                    .await?;
                }
                Ok((tx, t.link, cookie))
            }
            // O erro precisa ficar gravado: sair com `?` daqui desfaria a conta.
            Some(t) => {
                tx.commit().await?;
                let esgotou = t.link.chave == Chave::Telefone && t.erros >= 5;
                Err(Erro::LinkFechado { chave: t.link.chave, esgotou })
            }
            None => {
                let r = recusa(&mut tx, Some(&self.link)).await?;
                Err(r.into())
            }
        }
    }

    /// Com o passe que este aparelho recebeu quando a chave foi conferida.
    ///
    /// # Errors
    /// `link_fechado` para tudo o que não abre.
    pub async fn com_passe(&self, app: &App) -> Resposta<(Tx, Aberto)> {
        self.com_passe_em(app, false).await
    }

    async fn com_passe_em(&self, app: &App, anota: bool) -> Resposta<(Tx, Aberto)> {
        let Some(passe) = self.passe else {
            // Aparelho novo, sem chave ainda: a resposta diz qual perguntar. Se o link vale, não é erro de ninguém.
            let r = recusa(&mut app.tx_da_clinica(self.clinica.id).await?, Some(&self.link)).await?;
            if r.vivo {
                self.acertou();
            }
            return Err(r.into());
        };
        let mut tx = if anota {
            app.tx_do_paciente(self.clinica.id).await?
        } else {
            app.tx_da_clinica(self.clinica.id).await?
        };
        let l = sqlx::query_as::<_, Aberto>(
            "select l.paciente_id, l.assunto, l.assunto_id, l.expira_em, k.chave \
             from links l cross join lateral chave_do_paciente(l.paciente_id) k \
             where token_hash = $1 and passe_hash = $2 and encerrado_em is null and expira_em > now()",
        )
        .bind(self.link.as_slice())
        .bind(passe.as_slice())
        .fetch_optional(&mut *tx)
        .await?;
        let Some(l) = l else { return Err(recusa(&mut tx, Some(&self.link)).await?.into()) };
        self.acertou();
        Ok((tx, l))
    }

    /// Igual a `com_passe`, para uma ação que só cabe em certos assuntos.
    ///
    /// # Errors
    /// `link_fechado` também quando o link é de outro assunto: ele não conta o que mais existe.
    pub async fn para(&self, app: &App, assuntos: &[Assunto]) -> Resposta<(Tx, Aberto)> {
        let (tx, l) = self.com_passe(app).await?;
        if assuntos.contains(&l.assunto) { Ok((tx, l)) } else { Err(l.fechado()) }
    }

    /// Igual a `para`, para o que a equipe depois pode desfazer: a mudança vira um passo, sem ninguém dela como autor.
    ///
    /// # Errors
    /// Os mesmos de `para`.
    pub async fn para_mudar(&self, app: &App, assuntos: &[Assunto]) -> Resposta<(Tx, Aberto)> {
        let (tx, l) = self.com_passe_em(app, true).await?;
        if assuntos.contains(&l.assunto) { Ok((tx, l)) } else { Err(l.fechado()) }
    }

    /// Os resumos dos passes que este aparelho já recebeu.
    pub fn passes(&self) -> &[Vec<u8>] {
        &self.passes
    }

    /// O passe deste link, para saber depois em qual aparelho algo foi escrito.
    pub fn aparelho(&self) -> Option<&[u8]> {
        self.passe.as_ref().map(<[u8; 32]>::as_slice)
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
