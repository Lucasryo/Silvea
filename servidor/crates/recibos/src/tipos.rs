//! O que as rotas daqui dividem: datas, lista, textos, quem pode e o recado do banco.

use nucleo::{Erro, Permissao, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

#[derive(Serialize)]
pub struct Lista<T> {
    pub itens: Vec<T>,
    pub cursor: Option<Uuid>,
}

impl<T> Lista<T> {
    /// Quem busca pede um a mais: se ele veio, há outra página.
    pub fn corta(mut itens: Vec<T>, limite: usize, id: impl Fn(&T) -> Uuid) -> Self {
        let tem_mais = itens.len() > limite;
        itens.truncate(limite);
        let cursor = itens.last().filter(|_| tem_mais).map(id);
        Self { itens, cursor }
    }
}

/// Dar recibo é do balcão: quem lança atendimento também pode. Ver a lista toda é só de quem vê o dinheiro.
pub fn do_balcao(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::EditarFinanceiro).or_else(|_| s.exige(Permissao::ReceberNoBalcao))
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    Ok(t)
}

/// Texto que não pode faltar, com um mínimo de letras.
pub fn exige(t: Option<String>, minimo: usize, limite: usize, campo: &str) -> Resposta<String> {
    texto(t, limite, campo)?
        .filter(|t| t.chars().count() >= minimo)
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva ao menos {minimo} letras.")))
}

pub fn motivo(t: Option<String>, minimo: usize) -> Resposta<String> {
    texto(t, 200, "Motivo")?.filter(|t| t.chars().count() >= minimo).ok_or_else(|| {
        Erro::invalido("falta_motivo", format!("Diga o motivo, com ao menos {minimo} letras."))
    })
}

/// Confere o PIN sem segurar nada no banco.
pub async fn com_pin(app: &nucleo::App, s: &Sessao, pin: Option<String>) -> Resposta<()> {
    let pin = pin.ok_or_else(|| Erro::invalido("falta_pin", "Isto pede o seu PIN."))?;
    app.exige_pin(s, &pin).await
}

/// Histórico e aviso ao vivo numa ida só ao banco. Sem pessoa quando foi o sistema.
pub async fn registra(
    tx: &mut Tx,
    (clinica, quem): (Uuid, Option<Uuid>),
    acao: &'static str,
    (alvo, id, versao): (&'static str, Uuid, i32),
    detalhe: Value,
) -> Resposta<()> {
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) select avisa($5, $6, $8)",
    )
    .bind(clinica)
    .bind(novo_id())
    .bind(quem)
    .bind(acao)
    .bind(alvo)
    .bind(id)
    .bind(detalhe)
    .bind(versao)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub fn de_quem(s: &Sessao) -> (Uuid, Option<Uuid>) {
    (s.clinica.id, Some(s.usuario))
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: impl Into<Erro>) -> Erro {
    let e = e.into();
    match e.regra() {
        Some("ja_tem_recibo") => Erro::conflito(
            "ja_tem_recibo",
            "Este pagamento já tem recibo. Tire a segunda via, ou cancele e refaça.",
        ),
        Some("ja_tem_nota") => {
            Erro::conflito("ja_tem_nota", "Este pagamento já tem nota. Abra a que existe, ou substitua.")
        }
        Some("ja_tem_substituta") => {
            Erro::conflito("ja_tem_substituta", "Esta nota já está sendo trocada por outra.")
        }
        Some("nao_entrou") => {
            Erro::conflito("nao_entrou", "Confirme o recebimento antes: papel é só de dinheiro que entrou.")
        }
        Some("pagamento_mudou") => Erro::conflito(
            "pagamento_mudou",
            "O pagamento desta nota mudou ou foi cancelado. Descarte este rascunho e faça outro.",
        ),
        Some("nota_saindo") => Erro::conflito(
            "nota_saindo",
            "A nota já foi mandada, e o governo ainda não respondeu. Ela só sai da fila com a resposta dele.",
        ),
        Some("nota_anda" | "nota_fixa") => {
            Erro::conflito("passo_invalido", "A nota já mudou de situação. Veja como ela está agora.")
        }
        Some("nota_retida") => {
            Erro::invalido("nao_retem", "Só empresa retém o ISS. Para pessoa, tire a retenção da nota.")
        }
        Some("recibo_fixo") => Erro::conflito("ja_cancelado", "Este recibo já está cancelado."),
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.contains("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}
