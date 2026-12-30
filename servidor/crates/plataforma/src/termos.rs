//! O que a gerência aceita ao abrir a clínica e ao assinar. O texto é o mesmo da página de termos do site, lido na hora de
//! montar o programa: um lugar só. Mudou uma palavra, mude a versão no arquivo: o aceite guarda a versão, o resumo do
//! texto e a hora. É minuta: precisa da leitura de um advogado.

use std::sync::LazyLock;

use nucleo::sessao::resume;
use serde::Deserialize;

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

    /// Quem mexeu no texto e esqueceu a versão descobre aqui: aceites diferentes não podem ter o mesmo nome.
    #[test]
    fn texto_novo_pede_versao_nova() {
        let r: String = resumo().iter().take(4).map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            (versao(), r.as_str()),
            ("2026-12-31", "4ba01a48"),
            "mudou o texto: mude a versão e este resumo"
        );
    }
}
