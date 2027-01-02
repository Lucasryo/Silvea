//! Assinar com o certificado que mora no prestador de confiança da pessoa, como o VIDaaS que o CFM dá.
//!
//! Ela autoriza uma vez no celular, pelo tempo que escolher, e o passe que volta fica fechado no cofre, preso à sessão e
//! à conta dela. Acabou o tempo, saiu ou trocou de aparelho, acabou a assinatura. O PIN da Silvea continua sendo pedido a
//! cada papel: a autorização diz que a chave pode ser usada, o PIN diz que a pessoa quer assinar este.
//!
//! Sai daqui só o resumo do que se assina. Ou todos os papéis de uma vez voltam assinados e conferidos, ou nenhum sai:
//! prestador fora do ar é recusa com motivo, e quem chamou não grava nada.

pub mod revogado;
pub mod rotas;

use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use nucleo::{App, Erro, Resposta, Sessao, banco::Tx, limites::la_fora};
use prestadores::{Ligado, Prestador, Tropeco, anota, padrao::ParaAssinar};
use time::OffsetDateTime;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{
    certificado,
    certificados::{Assinante, Caneta, Dono},
    pdf,
};

pub const MODULO: &str = "certificado_nuvem";

/// Quanto se espera o prestador por uma assinatura, com quantas idas ela pedir. Somado ao da lista de revogados, cabe com
/// folga no prazo do pedido.
const PRAZO: Duration = Duration::from_secs(25);
/// Assinou, mas quem cuida do painel quer saber que demorou.
const DEMORA: Duration = Duration::from_secs(5);

/// A autorização viva, aberta para esta assinatura.
pub struct Vez {
    app: App,
    clinica: Uuid,
    sessao: [u8; 32],
    ligado: Ligado,
    passe: Zeroizing<String>,
    apelido: String,
    /// Num lote, o primeiro papel que não sai diz pelos outros: trinta esperas seguidas seriam minutos.
    parou: OnceLock<(&'static str, String)>,
}

/// Entra na conta do cofre: passe copiado para outra clínica, pessoa ou sessão não abre.
fn assunto(s: &Sessao, o_que: &str) -> String {
    let sessao = s.resumo_token.iter().fold(String::with_capacity(64), |t, b| format!("{t}{b:02x}"));
    format!("nuvem/{o_que}/{}/{}/{sessao}", s.clinica.id, s.usuario)
}

/// O que dizer quando o prestador não assinou. Não é `Erro::Invalido` de propósito: quem encerra a consulta guarda
/// papel à mão quando o texto não cabe, e aqui é a pessoa quem decide se espera ou assina no papel.
fn recado(p: &Prestador, t: Tropeco) -> Erro {
    let n = p.nome;
    match t {
        Tropeco::Fora | Tropeco::Demorou => Erro::conflito(
            "nuvem_fora",
            format!(
                "O {n} não respondeu agora. Nada foi assinado, e o que você escreveu continua aqui. Tente de novo, ou escolha assinar no papel."
            ),
        ),
        Tropeco::Credencial => Erro::conflito(
            "nuvem_fora",
            format!(
                "O {n} não está falando com a Silvea. Nada foi assinado. Avise a Silvea e, por enquanto, assine no papel."
            ),
        ),
        Tropeco::Acabou => Erro::conflito(
            "nuvem_autoriza",
            format!(
                "A autorização do {n} acabou. Nada foi assinado. Autorize de novo no celular, ou escolha assinar no papel."
            ),
        ),
        Tropeco::Recusou | Tropeco::Estranho => Erro::conflito(
            "nuvem_nao_confere",
            format!(
                "O {n} respondeu de um jeito que não dá para confirmar. Nada foi assinado. Tente de novo, ou escolha assinar no papel."
            ),
        ),
    }
}

async fn cpf_do_cadastro(tx: &mut Tx, s: &Sessao) -> Resposta<Option<String>> {
    Ok(sqlx::query_scalar(
        "select f.cpf from profissionais_ficha f join profissionais p on p.id = f.profissional_id \
         where p.usuario_id = $1 and f.cpf is not null",
    )
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?)
}

fn outra_pessoa() -> Erro {
    Erro::conflito("outra_pessoa", "O CPF do certificado não é o do seu cadastro. Confira os dois.")
}

#[derive(sqlx::FromRow)]
struct Autorizada {
    estado: String,
    prestador: Option<String>,
    passe: Option<Vec<u8>>,
    apelido: Option<String>,
    certificado: Option<Uuid>,
    titular: Option<String>,
    cadeia: Option<Vec<Vec<u8>>>,
    vale_ate: Option<OffsetDateTime>,
}

/// A caneta da nuvem, quando é com ela que esta sessão assina. `None`, decide o A1.
pub(crate) async fn caneta(app: &App, s: &Sessao) -> Resposta<Option<Caneta>> {
    if !app.modulo_ligado(s, MODULO).await? {
        return Ok(None);
    }
    let mut tx = app.tx(s).await?;
    sqlx::query("delete from assinatura_nuvem where sessao = $1 and vale_ate <= now()")
        .bind(s.resumo_token.as_slice())
        .execute(&mut *tx)
        .await?;
    let a: Option<Autorizada> = sqlx::query_as(
        "select n.estado, n.prestador, n.passe, n.apelido, c.id as certificado, c.titular, c.cadeia, c.vale_ate \
         from assinatura_nuvem n left join certificados c on c.id = n.certificado_id and c.retirado_em is null \
         where n.sessao = $1 and n.usuario_id = $2 and n.estado <> 'pedida'",
    )
    .bind(s.resumo_token.as_slice())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let so_nuvem: Option<String> = if a.is_none() {
        sqlx::query_scalar(
            "select max(prestador) from certificados where usuario_id = $1 and finalidade <> 'nota' and retirado_em is null \
             having count(*) filter (where prestador is null) = 0",
        )
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .flatten()
    } else {
        None
    };
    let cpf = cpf_do_cadastro(&mut tx, s).await?;
    let ligados = prestadores::ligados(app, &mut tx).await?;
    tx.commit().await?;
    let Some(a) = a else {
        // Quem só tem o da nuvem espera que o papel saia assinado: sair em branco sem avisar seria pior que parar.
        return match so_nuvem.as_deref().and_then(prestadores::acha) {
            Some(p) => Err(Erro::conflito(
                "nuvem_autoriza",
                format!(
                    "Autorize o {} no celular, em Minha conta, ou escolha lá assinar no papel. Nada foi assinado.",
                    p.nome
                ),
            )),
            None => Ok(None),
        };
    };
    let sem = |aviso| Ok(Some(Caneta { assinante: None, aviso: Some(aviso) }));
    if a.estado == "papel" {
        return sem("nuvem_no_papel");
    }
    let (Some(id), Some(passe), Some(apelido), Some(certificado), Some(titular), Some(cadeia), Some(ate)) =
        (a.prestador, a.passe, a.apelido, a.certificado, a.titular, a.cadeia, a.vale_ate)
    else {
        return Ok(None);
    };
    let qual = prestadores::acha(&id).ok_or_else(|| Erro::Interno("prestador fora da lista".into()))?;
    let Some(ligado) = ligados.into_iter().find(|l| l.qual.id == id) else {
        return Err(recado(qual, Tropeco::Credencial));
    };
    if ate <= OffsetDateTime::now_utc() {
        return sem("certificado_vencido");
    }
    let dono = cadeia.first().and_then(|f| certificado::le(f).ok()).and_then(|l| l.cpf);
    if cpf.is_none() || dono != cpf {
        return Err(outra_pessoa());
    }
    let passe = Zeroizing::new(app.cofre()?.abre(&assunto(s, "passe"), &passe)?);
    let passe = std::str::from_utf8(&passe).map_err(|_| Erro::Interno("passe da nuvem".into()))?;
    let vez = Vez {
        app: app.clone(),
        clinica: s.clinica.id,
        sessao: s.resumo_token,
        ligado,
        passe: Zeroizing::new(passe.to_owned()),
        apelido,
        parou: OnceLock::new(),
    };
    Ok(Some(Caneta {
        assinante: Some(Arc::new(Assinante {
            certificado,
            titular,
            cadeia,
            dono: Dono::Nuvem(Box::new(vez)),
        })),
        aviso: None,
    }))
}

/// Um papel desenhado, à espera.
pub(crate) struct Desenhado {
    pub bytes: Vec<u8>,
    pub codigo: String,
    pub marcas: Vec<(String, String)>,
}

/// Assina todos, ou nenhum.
pub(crate) async fn assina(
    v: &Vez,
    a: &Assinante,
    em: OffsetDateTime,
    papeis: Vec<Desenhado>,
) -> Resposta<Vec<Vec<u8>>> {
    if let Some(e) = v.parou() {
        return Err(e);
    }
    revogado::confere(&v.app, &a.cadeia).await.map_err(|e| v.para(e))?;
    let mut abertos = Vec::with_capacity(papeis.len());
    let mut resumos = Vec::with_capacity(papeis.len());
    for p in &papeis {
        let pedido = pdf::Pedido {
            chave: &[],
            cadeia: &a.cadeia,
            titular: &a.titular,
            em,
            marcas: &p.marcas,
            carimbo: None,
        };
        let aberto =
            pdf::prepara(&p.bytes, &pedido).map_err(|e| Erro::Interno(format!("assinatura: {e}")))?;
        // O código está no papel e sozinho só diz que ele vale: serve para a pessoa achar qual foi, sem contar de quem é.
        resumos.push(ParaAssinar { resumo: aberto.resumo(), rotulo: format!("Silvea {}", p.codigo) });
        abertos.push(aberto);
    }
    let foi = v.pede(resumos).await?;
    let sai = foi.and_then(|l| {
        let fecha = |(p, x): (pdf::Aberto<'_>, Vec<u8>)| p.fecha(&x, None).map_err(|_| Tropeco::Estranho);
        abertos.into_iter().zip(l).map(fecha).collect::<Result<Vec<_>, _>>()
    });
    // O que o prestador não fez já está anotado. Falta contar o que ele fez, e se a conta fechou.
    if sai.as_ref().err().is_none_or(|t| *t == Tropeco::Estranho) {
        anota(&v.app, v.clinica, v.ligado.qual, sai.as_ref().err().copied()).await;
    }
    match sai {
        Ok(l) => Ok(l),
        Err(t) => {
            let e = v.para(recado(v.ligado.qual, t));
            if t == Tropeco::Acabou {
                v.esquece().await?;
            }
            Err(e)
        }
    }
}

impl Vez {
    /// Por que esta autorização não assina mais nada neste pedido.
    pub(crate) fn parou(&self) -> Option<Erro> {
        self.parou.get().map(|(codigo, m)| Erro::conflito(codigo, m.clone()))
    }
    fn para(&self, e: Erro) -> Erro {
        if let Erro::Conflito { codigo, mensagem } = &e {
            let _ = self.parou.set((*codigo, mensagem.clone()));
        }
        e
    }

    /// A conversa com o prestador, do lado de fora: não segura a vez de ninguém. Corre à parte do pedido, para o painel
    /// saber da demora mesmo quando a pessoa fecha a tela no meio.
    async fn pede(&self, resumos: Vec<ParaAssinar>) -> Resposta<Result<Vec<Vec<u8>>, Tropeco>> {
        let (app, clinica, ligado) = (self.app.clone(), self.clinica, self.ligado.clone());
        let (passe, apelido) = (self.passe.clone(), self.apelido.clone());
        let conversa = tokio::spawn(async move {
            let comeco = Instant::now();
            let foi = tokio::time::timeout(PRAZO, ligado.assina(&app, &passe, &apelido, &resumos))
                .await
                .unwrap_or(Err(Tropeco::Demorou));
            if let Err(t) = foi {
                anota(&app, clinica, ligado.qual, Some(t)).await;
            } else if comeco.elapsed() > DEMORA {
                let segundos = comeco.elapsed().as_secs();
                tracing::warn!(
                    prestador = ligado.qual.nome,
                    segundos,
                    "o prestador do certificado em nuvem demorou para assinar"
                );
            }
            foi
        });
        la_fora(conversa).await.map_err(|e| Erro::Interno(e.to_string()))
    }

    /// O prestador não aceita mais: guardar o passe só faria a próxima tentativa falhar igual.
    async fn esquece(&self) -> Resposta<()> {
        let mut tx = self.app.tx_da_clinica(self.clinica).await?;
        sqlx::query("delete from assinatura_nuvem where sessao = $1 and estado = 'viva'")
            .bind(self.sessao.as_slice())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Tira a autorização desta sessão e devolve o passe ao prestador, sem fazer ninguém esperar por ele.
pub(crate) async fn larga(app: &App, tx: &mut Tx, s: &Sessao) -> Resposta<bool> {
    let l: Option<(String, Option<String>, Option<Vec<u8>>)> = sqlx::query_as(
        "delete from assinatura_nuvem where sessao = $1 and usuario_id = $2 returning estado, prestador, passe",
    )
    .bind(s.resumo_token.as_slice())
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((estado, prestador, passe)) = l else { return Ok(false) };
    if let (Some(id), Some(p)) = (prestador, passe) {
        let ligado = prestadores::ligados(app, tx).await?.into_iter().find(|l| l.qual.id == id);
        let claro = app.cofre()?.abre(&assunto(s, "passe"), &p).ok().and_then(|c| String::from_utf8(c).ok());
        if let (Some(l), Some(p)) = (ligado, claro.map(Zeroizing::new)) {
            let app = app.clone();
            tokio::spawn(async move { l.solta(&app, &p).await });
        }
    }
    Ok(estado == "viva")
}

/// A pessoa está saindo. A linha cai com a sessão de qualquer jeito: aqui o prestador fica sabendo.
///
/// # Errors
/// Quando o banco recusa.
pub async fn sai(app: &App, tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    larga(app, tx, s).await.map(drop)
}
