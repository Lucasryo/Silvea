//! O que a gerência aceita ao abrir a clínica e ao assinar. O texto é o mesmo da página de termos do site, lido na hora de
//! montar o programa: um lugar só. Mudou uma palavra, mude a versão no arquivo: o aceite guarda a versão, o resumo do
//! texto e a hora. É minuta: precisa da leitura de um advogado.

use std::sync::LazyLock;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, auditoria,
    erro::Corpo,
    sessao::{Quem, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, Default)]
pub struct Termos {
    pub versao: String,
    /// Título e texto de cada parte.
    pub partes: Vec<(String, String)>,
}

// O teste embaixo garante que o arquivo serve: aqui ele nunca vem vazio.
static DO_SITE: LazyLock<Termos> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../web/src/vitrine/termos.json")).unwrap_or_default()
});

/// O que cada versão trouxe de diferente, em frases curtas, da mais nova para a mais velha.
#[derive(Deserialize)]
pub struct Mudanca {
    versao: String,
    mudou: Vec<String>,
}
static MUDANCAS: LazyLock<Vec<Mudanca>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../web/src/vitrine/termos-mudancas.json")).unwrap_or_default()
});
/// Tudo o que mudou depois da versão que a clínica aceitou, na ordem em que aconteceu.
fn mudou_desde(l: &'static [Mudanca], aceitou: &str) -> Vec<&'static str> {
    l.iter()
        .rev()
        .filter(|m| m.versao.as_str() > aceitou)
        .flat_map(|m| m.mudou.iter().map(String::as_str))
        .collect()
}

/// `GET /termos`: a clínica aceitou uma versão velha? Então vai o que mudou e o texto inteiro.
pub async fn novos(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let aceitou: Option<String> = sqlx::query_scalar("select termos_aceitos()").fetch_one(&mut *tx).await?;
    tx.commit().await?;
    // Quem nunca aceitou por aqui combinou com a equipe da Silvea, e não há o que comparar.
    let Some(velha) = aceitou.filter(|v| v.as_str() < versao()) else {
        return Ok(Json(json!({ "versao": versao(), "novos": false, "mudou": [], "partes": [] })));
    };
    Ok(Json(json!({
        "versao": versao(), "novos": true, "mudou": mudou_desde(&MUDANCAS, &velha), "partes": &termos().partes,
    })))
}

#[derive(Deserialize)]
pub struct Aceite {
    versao: String,
}

/// `POST /termos/aceitar`: a gerência aceita a versão que leu, em nome da clínica.
pub async fn aceita(State(app): State<App>, Quem(s): Quem, Corpo(a): Corpo<Aceite>) -> Resposta<StatusCode> {
    s.exige(Permissao::ConfigurarModulos)?;
    if a.versao != versao() {
        return Err(Erro::conflito("termos_mudaram", "Os termos mudaram de novo. Leia antes de aceitar."));
    }
    let mut tx = app.tx(&s).await?;
    let novo: bool = sqlx::query_scalar("select aceita_termos($1, $2, $3)")
        .bind(s.usuario)
        .bind(versao())
        .bind(resumo().as_slice())
        .fetch_one(&mut *tx)
        .await?;
    if novo {
        let d = json!({ "termos": versao() });
        auditoria::registra(&mut tx, &s, "aceitou_termos", "clinica", Some(s.clinica.id), Some(d)).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn termos() -> &'static Termos {
    &DO_SITE
}

pub fn versao() -> &'static str {
    &DO_SITE.versao
}

pub fn resumo() -> [u8; 32] {
    let t: Vec<String> = DO_SITE.partes.iter().map(|(t, p)| format!("{t}\n{p}")).collect();
    resume(&format!("{}\n{}", DO_SITE.versao, t.join("\n")))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn o_arquivo_do_site_serve() {
        let t = termos();
        crate::recursos::dia(&t.versao).unwrap();
        assert!(t.partes.len() > 5);
        assert!(t.partes.iter().all(|(t, p)| !t.trim().is_empty() && p.trim().len() > 20));
    }

    /// Versão nova sem dizer o que mudou deixaria a clínica com o texto inteiro para comparar sozinha.
    #[test]
    fn a_versao_de_agora_diz_o_que_mudou() {
        assert_eq!(MUDANCAS[0].versao, versao(), "escreva em termos-mudancas.json o que mudou nesta versão");
        assert!(MUDANCAS.is_sorted_by(|a, b| a.versao > b.versao), "da mais nova para a mais velha");
        assert!(MUDANCAS.iter().all(|m| !m.mudou.is_empty()));
        assert!(mudou_desde(&MUDANCAS, versao()).is_empty());
        assert_eq!(mudou_desde(&MUDANCAS, "2000-01-01")[0], MUDANCAS.last().unwrap().mudou[0]);
    }

    /// Quem mexeu no texto e esqueceu a versão descobre aqui: aceites diferentes não podem ter o mesmo nome.
    #[test]
    fn texto_novo_pede_versao_nova() {
        let r: String = resumo().iter().take(4).map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            (versao(), r.as_str()),
            ("2027-01-01", "8d0273c3"),
            "mudou o texto: mude a versão e este resumo"
        );
    }
}
