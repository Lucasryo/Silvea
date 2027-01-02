//! A lista. Endereço só vem pronto quando está num documento do prestador ou na lista oficial do ITI (LPSC).

use crate::{Prestador, birdid, padrao, serproid};

pub const PRESTADORES: &[Prestador] = &[
    Prestador {
        id: "vidaas",
        nome: "VIDaaS",
        empresa: "Valid",
        como: "É o que o CFM dá ao médico. Abra o aplicativo VIDaaS e confirme.",
        // O começo é o da LPSC; o caminho é o do padrão. A Valid não publica o manual: confira com ela ao receber a credencial.
        endereco: Some("https://certificado.vidaas.com.br/v0/oauth"),
        ensaio: None,
        pede: "Peça a credencial ao comercial de saúde da Valid, pela página de integração por API.",
        jeito: &padrao::JEITO,
    },
    Prestador {
        id: "birdid",
        nome: "BirdID",
        empresa: "Soluti",
        como: "Abra o aplicativo BirdID e confirme com o código dele.",
        endereco: Some("https://api.birdid.com.br/v0/oauth"),
        ensaio: Some("https://apihom.birdid.com.br/v0/oauth"),
        pede: "Peça a credencial à Soluti, no cadastro de aplicação da documentação do BirdID.",
        jeito: &birdid::JEITO,
    },
    Prestador {
        id: "safeid",
        nome: "SafeID",
        empresa: "Safeweb",
        como: "Abra o aplicativo SafeID e confirme.",
        endereco: Some("https://pscsafeweb.safewebpss.com.br/Service/Microservice/OAuth/api/v0/oauth"),
        ensaio: None,
        pede: "Peça a credencial no painel do SafeID da Safeweb, em aplicações.",
        jeito: &padrao::JEITO,
    },
    Prestador {
        id: "serproid",
        nome: "SerproID",
        empresa: "Serpro",
        como: "Abra o aplicativo SerproID e confirme.",
        endereco: Some("https://serproid.serpro.gov.br/oauth/v0/oauth"),
        ensaio: Some("https://hom.serproid.serpro.gov.br/oauth/v0/oauth"),
        pede: "Peça a credencial no cadastro de aplicação do manual do SerproID. Ela chega por e-mail.",
        jeito: &serproid::JEITO,
    },
    Prestador {
        id: "syngularid",
        nome: "Syngular ID",
        empresa: "Syngular",
        como: "Abra o aplicativo Syngular ID e confirme.",
        endereco: Some("https://psc.syngularid.com.br/v0/oauth"),
        ensaio: None,
        pede: "Peça a credencial à Syngular.",
        jeito: &padrao::JEITO,
    },
    Prestador {
        id: "remoteid",
        nome: "RemoteID",
        empresa: "Certisign",
        como: "Abra o aplicativo RemoteID e confirme.",
        endereco: None,
        ensaio: None,
        pede: "Peça a credencial à Certisign, que também diz o endereço.",
        jeito: &padrao::JEITO,
    },
];

#[must_use]
pub fn acha(id: &str) -> Option<&'static Prestador> {
    PRESTADORES.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_lista_e_limpa() {
        for (n, p) in PRESTADORES.iter().enumerate() {
            assert!(PRESTADORES[..n].iter().all(|q| q.id != p.id && q.nome != p.nome), "{}", p.id);
            assert!(p.id.bytes().all(|b| b.is_ascii_lowercase()), "{}", p.id);
            assert!(p.como.ends_with('.') && p.pede.ends_with('.') && p.jeito.por_vez > 0, "{}", p.id);
            for e in [p.endereco, p.ensaio].into_iter().flatten() {
                assert!(nucleo::saida::le_endereco(e, false).is_ok(), "{e}");
                assert!(e.ends_with("/v0/oauth"), "{e}");
            }
        }
        assert!(acha("vidaas").is_some() && acha("outro").is_none());
    }
}
