//! Os formatos (transfer syntaxes) que a Ponte aceita: os que o navegador e o servidor sabem ler.

pub const IMPLICITO: &str = "1.2.840.10008.1.2";
pub const EXPLICITO: &str = "1.2.840.10008.1.2.1";
pub const RLE: &str = "1.2.840.10008.1.2.5";
pub const JPEG: &str = "1.2.840.10008.1.2.4.50";

/// Sem perda primeiro: se o aparelho oferece dois, ficamos com a imagem como ela é.
const PARADA: [&str; 4] = [EXPLICITO, IMPLICITO, RLE, JPEG];
/// Vídeo de ultrassom e de endoscópio solto passa fácil de 512 MB, e aí não chega nunca.
const VIDEO: [&str; 4] = [JPEG, RLE, EXPLICITO, IMPLICITO];

pub fn sem_compressao(ts: &str) -> bool {
    ts == IMPLICITO || ts == EXPLICITO
}

fn varios_quadros(classe: &str) -> bool {
    // Ultrassom de vários quadros (o de hoje e o antigo), captura colorida, vídeo de endoscópio, de microscópio e foto.
    matches!(
        classe.strip_prefix(super::GUARDAR),
        Some("3.1" | "3" | "7.4" | "77.1.1.1" | "77.1.2.1" | "77.1.4.1")
    )
}

/// O melhor entre os que o aparelho ofereceu. Nada em comum, `None`.
pub fn escolhe(classe: &str, oferecidos: &[String]) -> Option<&'static str> {
    let ordem = if varios_quadros(classe) { VIDEO } else { PARADA };
    ordem.into_iter().find(|t| oferecidos.iter().any(|o| limpo(o) == *t))
}

/// Tira o zero e o espaço que completam o tamanho par.
pub fn limpo(uid: &str) -> &str {
    uid.trim_end_matches(['\0', ' '])
}

/// Nome que o técnico reconhece no menu do aparelho.
pub fn nome(ts: &str) -> &str {
    match limpo(ts) {
        IMPLICITO => "sem compressão (Implicit)",
        EXPLICITO => "sem compressão (Explicit)",
        "1.2.840.10008.1.2.2" => "Big Endian",
        "1.2.840.10008.1.2.1.99" => "Deflated",
        RLE => "RLE",
        JPEG => "JPEG Baseline",
        "1.2.840.10008.1.2.4.51" => "JPEG 12 bits",
        "1.2.840.10008.1.2.4.57" | "1.2.840.10008.1.2.4.70" => "JPEG Lossless",
        "1.2.840.10008.1.2.4.80" | "1.2.840.10008.1.2.4.81" => "JPEG-LS",
        "1.2.840.10008.1.2.4.90" | "1.2.840.10008.1.2.4.91" => "JPEG 2000",
        t if t.starts_with("1.2.840.10008.1.2.4.10") => "vídeo MPEG",
        _ => "um formato que a Ponte não conhece",
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn imagem_parada_sem_perda_e_video_comprimido() {
        let o = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let us = "1.2.840.10008.5.1.4.1.1.6.1";
        let filme = "1.2.840.10008.5.1.4.1.1.3.1";
        assert_eq!(escolhe(us, &o(&[JPEG, "1.2.840.10008.1.2\0"])), Some(IMPLICITO));
        assert_eq!(escolhe(us, &o(&[IMPLICITO, EXPLICITO])), Some(EXPLICITO));
        assert_eq!(escolhe(filme, &o(&[EXPLICITO, JPEG])), Some(JPEG));
        assert_eq!(escolhe(us, &o(&["1.2.840.10008.1.2.4.90"])), None);
    }
}
