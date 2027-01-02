//! Quem guarda o certificado ICP-Brasil em nuvem de cada pessoa: os prestadores de serviço de confiança (PSC). A conversa
//! é a do DOC-ICP-17.01, igual para todos, e mora em [`padrao`]. O que um faz diferente fica num arquivo com o nome dele.
//!
//! Daqui saem o CPF de quem assina, para o prestador achar o certificado dela, e o resumo SHA-256 do que se assina. Papel,
//! nome de paciente e título de documento nunca saem.
//!
//! O que foi lido de cada um, com o link e o dia, está em `docs/CERTIFICADO-NUVEM.md`.

mod birdid;
pub mod padrao;
pub mod quais;
mod serproid;

use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    cofre::Cofre,
    saida::{Method, le_endereco, solto},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use zeroize::Zeroizing;

pub use quais::{PRESTADORES, acha};

/// Um prestador e onde ele mora.
pub struct Prestador {
    pub id: &'static str,
    pub nome: &'static str,
    /// De que empresa é. Para o painel, que é onde se pede a credencial.
    pub empresa: &'static str,
    /// O que a pessoa faz, em uma frase.
    pub como: &'static str,
    /// A base até `/v0/oauth`, sem barra no fim. Vazio, é a Silvea quem cola o que o prestador mandou.
    pub endereco: Option<&'static str>,
    /// O de ensaio, quando o prestador publica um.
    pub ensaio: Option<&'static str>,
    /// Onde a Silvea pede a credencial.
    pub pede: &'static str,
    pub jeito: &'static Jeito,
}

/// No que um prestador foge do padrão. O padrão está em [`padrao::JEITO`].
pub struct Jeito {
    /// Como ele quer ler o resumo.
    pub resumo: fn(&[u8; 32]) -> String,
    /// O pedido do passe vai em JSON, e não em formulário.
    pub passe_em_json: bool,
    /// Como se devolve a autorização antes da hora. Vazio, ele não diz como, e ela acaba sozinha no prazo.
    pub solta: Option<fn(&str) -> Solta>,
    /// Quantos resumos aceita de uma vez.
    pub por_vez: usize,
}

/// O pedido que devolve a autorização: o que vem depois da base, e o corpo, se houver.
pub struct Solta {
    pub metodo: Method,
    pub caminho: &'static str,
    pub corpo: Option<Value>,
}

/// O que fica à vista no painel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Campos {
    pub cliente: String,
    pub endereco: String,
}

/// Um prestador com a credencial da Silvea, pronto para conversar.
#[derive(Clone)]
pub struct Ligado {
    pub qual: &'static Prestador,
    pub(crate) cliente: String,
    pub(crate) segredo: Zeroizing<String>,
    /// Sem barra no fim.
    pub(crate) endereco: String,
}

/// O que deu errado do lado de lá.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tropeco {
    Fora,
    Demorou,
    /// Não reconheceu a Silvea.
    Credencial,
    /// Não aceita mais esta autorização.
    Acabou,
    Recusou,
    /// Respondeu algo que não dá para confirmar.
    Estranho,
}

impl Tropeco {
    /// Para o painel, sem nada de quem assinava.
    #[must_use]
    pub fn porque(self) -> &'static str {
        match self {
            Self::Fora => "não respondeu",
            Self::Demorou => "demorou demais para responder",
            Self::Credencial => "não reconheceu a credencial da Silvea",
            Self::Acabou => "não aceitou mais a autorização",
            Self::Recusou => "recusou o pedido",
            Self::Estranho => "respondeu de um jeito que não dá para confirmar",
        }
    }
    /// Interessa a quem cuida do painel? Autorização que acabou é do dia a dia.
    #[must_use]
    pub fn do_prestador(self) -> bool {
        self != Self::Acabou
    }
}

/// A linha em `plataforma_provedores`, que também é o assunto do segredo no cofre.
#[must_use]
pub fn linha(id: &str) -> String {
    format!("nuvem-{id}")
}

#[must_use]
pub fn assunto(id: &str) -> String {
    format!("provedor/nuvem-{id}")
}

impl Ligado {
    /// Monta com o que se digitou no painel. O endereço é só https, fora da máquina de quem desenvolve.
    ///
    /// # Errors
    /// `endereco_invalido`.
    pub fn novo(app: &App, qual: &'static Prestador, c: Campos, segredo: &str) -> Resposta<Self> {
        let endereco = c.endereco.trim().trim_end_matches('/').to_owned();
        let u = le_endereco(&endereco, solto(app))?;
        if u.query().is_some() || u.fragment().is_some() {
            return Err(Erro::invalido("endereco_invalido", "Cole só o endereço, até /oauth."));
        }
        Ok(Self { qual, cliente: c.cliente, segredo: Zeroizing::new(segredo.to_owned()), endereco })
    }

    fn abre(app: &App, cofre: &Cofre, l: Linha) -> Option<Self> {
        let qual = acha(l.id.strip_prefix("nuvem-")?)?;
        let claro = Zeroizing::new(cofre.abre(&assunto(qual.id), &l.segredo).ok()?);
        Self::novo(app, qual, l.campos.0, std::str::from_utf8(&claro).ok()?).ok()
    }
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: String,
    campos: Json<Campos>,
    segredo: Vec<u8>,
}

/// Os que a Silvea já ligou, na ordem da lista. Sem credencial, o prestador não existe para a clínica.
///
/// # Errors
/// Quando o banco recusa.
pub async fn ligados(app: &App, tx: &mut Tx) -> Resposta<Vec<Ligado>> {
    let Ok(cofre) = app.cofre() else { return Ok(vec![]) };
    let l: Vec<Linha> =
        sqlx::query_as("select id, campos, segredo from nuvem_prestadores()").fetch_all(&mut **tx).await?;
    let mut l: Vec<Ligado> = l.into_iter().filter_map(|x| Ligado::abre(app, cofre, x)).collect();
    l.sort_by_key(|x| PRESTADORES.iter().position(|p| p.id == x.qual.id));
    Ok(l)
}

/// Conta ao painel como foi a última conversa. Não segura nem derruba o que a pessoa fazia.
pub async fn anota(app: &App, clinica: uuid::Uuid, qual: &Prestador, foi: Option<Tropeco>) {
    if foi.is_some_and(|t| !t.do_prestador()) {
        return;
    }
    let Ok(mut tx) = app.tx_da_clinica(clinica).await else { return };
    let certo = sqlx::query("select nuvem_anota($1, $2)")
        .bind(linha(qual.id))
        .bind(foi.map(Tropeco::porque))
        .execute(&mut *tx)
        .await;
    if certo.is_ok() {
        let _ = tx.commit().await;
    }
}
