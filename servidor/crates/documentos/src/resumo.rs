//! Resumo SHA-256 do documento emitido e do assinado pelo paciente. Mudou uma letra, muda o resumo.
//! É registro interno: mostra que o texto é o mesmo de quando foi emitido. Não é assinatura digital com
//! certificado ICP-Brasil, e nenhuma tela deve chamar assim.
//!
//! A forma é a mesma do prontuário (`clinico::resumo`). São campos, um atrás do outro, cada um assim, em UTF-8:
//!
//! ```text
//! nome ":" tamanho em bytes ":" valor "\n"
//! ```
//!
//! - emitido: `silvea` = `documento.1`, `clinica`, `id`, `paciente`, `profissional` (vazio na recepção),
//!   `emitido_em`, `tipo`, `titulo`, `texto`
//! - assinado pelo paciente: `silvea` = `documento.assinado.1`, `documento` (o resumo de cima em hexadecimal),
//!   `texto`, `assinado_em`, `nome`, `modo`, `traco` (vazio quando assinou com o nome)
//!
//! Id é o uuid com traços e minúsculas. Hora é o número de microssegundos desde 1970 em UTC.

use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

fn conta(campos: &[(&str, &str)]) -> [u8; 32] {
    let mut c = Sha256::new();
    for (nome, valor) in campos {
        c.update(format!("{nome}:{}:", valor.len()));
        c.update(valor);
        c.update("\n");
    }
    c.finalize().into()
}

fn micros(q: OffsetDateTime) -> String {
    (q.unix_timestamp_nanos() / 1000).to_string()
}

#[derive(Debug, Clone, Copy)]
pub struct Emitido<'a> {
    pub clinica: Uuid,
    pub id: Uuid,
    pub paciente: Uuid,
    pub profissional: Option<Uuid>,
    pub emitido_em: OffsetDateTime,
    pub tipo: &'a str,
    pub titulo: &'a str,
    pub texto: &'a str,
}

#[must_use]
pub fn do_emitido(d: &Emitido<'_>) -> [u8; 32] {
    conta(&[
        ("silvea", "documento.1"),
        ("clinica", &d.clinica.to_string()),
        ("id", &d.id.to_string()),
        ("paciente", &d.paciente.to_string()),
        ("profissional", &d.profissional.map(|p| p.to_string()).unwrap_or_default()),
        ("emitido_em", &micros(d.emitido_em)),
        ("tipo", d.tipo),
        ("titulo", d.titulo),
        ("texto", d.texto),
    ])
}

#[must_use]
pub fn do_assinado(
    emitido: &[u8],
    texto: &str,
    quando: OffsetDateTime,
    nome: &str,
    modo: &str,
    traco: Option<&str>,
) -> [u8; 32] {
    conta(&[
        ("silvea", "documento.assinado.1"),
        ("documento", &hexa(emitido)),
        ("texto", texto),
        ("assinado_em", &micros(quando)),
        ("nome", nome),
        ("modo", modo),
        ("traco", traco.unwrap_or("")),
    ])
}

/// Em hexadecimal, como aparece na tela e no papel.
#[must_use]
pub fn hexa(r: &[u8]) -> String {
    r.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> Emitido<'static> {
        Emitido {
            clinica: Uuid::from_u128(1),
            id: Uuid::from_u128(2),
            paciente: Uuid::from_u128(3),
            profissional: Some(Uuid::from_u128(4)),
            emitido_em: OffsetDateTime::from_unix_timestamp(1_797_852_000).unwrap(),
            tipo: "termo",
            titulo: "Termo",
            texto: "Entendi e concordo.",
        }
    }

    #[test]
    fn qualquer_campo_muda_o_resumo() {
        let base = do_emitido(&exemplo());
        let um = Uuid::from_u128(9);
        for d in [
            Emitido { clinica: um, ..exemplo() },
            Emitido { id: um, ..exemplo() },
            Emitido { paciente: um, ..exemplo() },
            Emitido { profissional: None, ..exemplo() },
            Emitido { emitido_em: exemplo().emitido_em + time::Duration::microseconds(1), ..exemplo() },
            Emitido { tipo: "outro", ..exemplo() },
            Emitido { titulo: "termo", ..exemplo() },
            Emitido { texto: "Entendi e concordo", ..exemplo() },
        ] {
            assert_ne!(base, do_emitido(&d));
        }
        let q = exemplo().emitido_em;
        let a = do_assinado(&base, "t", q, "Nair Coelho", "nome", None);
        assert_ne!(a, do_assinado(&base, "u", q, "Nair Coelho", "nome", None));
        assert_ne!(a, do_assinado(&base, "t", q, "Nair Coelha", "nome", None));
        assert_ne!(a, do_assinado(&base, "t", q, "Nair Coelho", "dedo", Some("M1 1")));
    }

    /// Trava a forma: se quebrar, o que já foi emitido deixou de conferir.
    /// Os valores foram refeitos em Python, só com o texto do começo deste arquivo.
    #[test]
    fn forma_nao_muda_sem_querer() {
        let e = do_emitido(&exemplo());
        assert_eq!(hexa(&e), "78eade078fdd685223cada093f6984bfb97303a66eb213143440f47f930e2488");
        let a = do_assinado(&e, "Entendi e concordo.", exemplo().emitido_em, "Nair Coelho", "nome", None);
        assert_eq!(hexa(&a), "8b9a47c93d518434889b909fe894c8e634740eddf44462681b3ef462d56bfa8a");
    }
}
