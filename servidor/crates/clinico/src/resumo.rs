//! Resumo SHA-256 do que foi encerrado ou assinado. Mudou uma letra, muda o resumo.
//!
//! A forma é estável: quem tiver o documento refaz a conta em qualquer linguagem. São campos, um atrás do
//! outro, cada um assim, em UTF-8:
//!
//! ```text
//! nome ":" tamanho em bytes ":" valor "\n"
//! ```
//!
//! O tamanho impede que um texto se passe por outro campo. Os campos e a ordem:
//! - atendimento: `silvea` = `atendimento.1`, `clinica`, `id`, `paciente`, `profissional`, `encerrado_em`,
//!   `texto`, `marcas`, `exame`
//! - receita: `silvea` = `receita.1`, `clinica`, `id`, `paciente`, `profissional`, `assinada_em`, `itens`, `avisos`
//! - infusão: `silvea` = `infusao.1`, `clinica`, `id`, `paciente`, `profissional`, `assinada_em`, `indicacao`,
//!   `orientacao`, `inicio` (vazio sem horário), `itens`, `avisos`
//!
//! Id é o uuid com traços e minúsculas. Hora é o número de microssegundos desde 1970 em UTC. JSON vai sem
//! espaço, com as chaves em ordem de byte e número redondo sem casa decimal. Mudou a forma, muda o número no primeiro campo: resumo antigo
//! continua conferindo com a forma antiga.

use serde_json::Value;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

/// De quem é o documento e quando fechou.
#[derive(Debug, Clone, Copy)]
pub struct Dono {
    pub clinica: Uuid,
    pub id: Uuid,
    pub paciente: Uuid,
    pub profissional: Uuid,
    pub quando: OffsetDateTime,
}

struct Conta(Sha256);

impl Conta {
    fn nova(tipo: &str, d: &Dono, hora: &str) -> Self {
        let mut c = Self(Sha256::new());
        c.campo("silvea", tipo);
        for (nome, id) in
            [("clinica", d.clinica), ("id", d.id), ("paciente", d.paciente), ("profissional", d.profissional)]
        {
            c.campo(nome, &id.to_string());
        }
        c.campo(hora, &(d.quando.unix_timestamp_nanos() / 1000).to_string());
        c
    }
    fn campo(&mut self, nome: &str, valor: &str) {
        self.0.update(format!("{nome}:{}:", valor.len()));
        self.0.update(valor);
        self.0.update("\n");
    }
    fn json(&mut self, nome: &str, v: &Value) {
        let mut t = String::new();
        ordenado(v, &mut t);
        self.campo(nome, &t);
    }
    fn fim(self) -> [u8; 32] {
        self.0.finalize().into()
    }
}

#[must_use]
pub fn de_atendimento(d: &Dono, texto: &str, marcas: &Value, exame: &Value) -> [u8; 32] {
    let mut c = Conta::nova("atendimento.1", d, "encerrado_em");
    c.campo("texto", texto);
    c.json("marcas", marcas);
    c.json("exame", exame);
    c.fim()
}

#[must_use]
pub fn de_receita(d: &Dono, itens: &Value, avisos: &Value) -> [u8; 32] {
    let mut c = Conta::nova("receita.1", d, "assinada_em");
    c.json("itens", itens);
    c.json("avisos", avisos);
    c.fim()
}

#[must_use]
pub fn de_infusao(
    d: &Dono,
    (indicacao, orientacao): (&str, &str),
    inicio: Option<OffsetDateTime>,
    itens: &Value,
    avisos: &Value,
) -> [u8; 32] {
    let mut c = Conta::nova("infusao.1", d, "assinada_em");
    c.campo("indicacao", indicacao);
    c.campo("orientacao", orientacao);
    c.campo("inicio", &inicio.map(|q| (q.unix_timestamp_nanos() / 1000).to_string()).unwrap_or_default());
    c.json("itens", itens);
    c.json("avisos", avisos);
    c.fim()
}

/// JSON sem espaço e com as chaves em ordem, qualquer que seja a ordem em que chegaram.
fn ordenado(v: &Value, s: &mut String) {
    match v {
        Value::Object(o) => {
            let mut chaves: Vec<_> = o.iter().collect();
            chaves.sort_unstable_by_key(|(k, _)| k.as_str());
            s.push('{');
            for (i, (k, v)) in chaves.into_iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                s.push_str(&Value::from(k.as_str()).to_string());
                s.push(':');
                ordenado(v, s);
            }
            s.push('}');
        }
        Value::Array(l) => {
            s.push('[');
            for (i, v) in l.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                ordenado(v, s);
            }
            s.push(']');
        }
        // Conta redonda sai igual venha 6 ou 6.0: o banco guarda dos dois jeitos.
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 1e15 => s.push_str(&format!("{f:.0}")),
            _ => s.push_str(&n.to_string()),
        },
        outro => s.push_str(&outro.to_string()),
    }
}

/// Em hexadecimal, como aparece na tela e no papel.
#[must_use]
pub fn hexa(r: &[u8]) -> String {
    r.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn dono() -> Dono {
        Dono {
            clinica: Uuid::from_u128(1),
            id: Uuid::from_u128(2),
            paciente: Uuid::from_u128(3),
            profissional: Uuid::from_u128(4),
            quando: OffsetDateTime::from_unix_timestamp(1_797_852_000).unwrap(),
        }
    }

    #[test]
    fn uma_letra_muda_o_resumo() {
        let (m, e) = (json!([{"id": 1, "forca": 6}]), json!({}));
        let a = de_atendimento(&dono(), "Conduta\nRepouso.", &m, &e);
        assert_eq!(a, de_atendimento(&dono(), "Conduta\nRepouso.", &m, &e));
        assert_ne!(a, de_atendimento(&dono(), "Conduta\nrepouso.", &m, &e));
        assert_ne!(a, de_atendimento(&dono(), "Conduta\nRepouso.", &json!([{"id": 1, "forca": 7}]), &e));
        assert_ne!(a, de_atendimento(&dono(), "Conduta\nRepouso.", &m, &json!({"a": 1})));
    }

    #[test]
    fn paciente_profissional_e_hora_mudam_o_resumo() {
        let faz = |d: Dono| de_atendimento(&d, "x", &json!([]), &json!({}));
        let base = faz(dono());
        let um = Uuid::from_u128(9);
        for d in [
            Dono { clinica: um, ..dono() },
            Dono { id: um, ..dono() },
            Dono { paciente: um, ..dono() },
            Dono { profissional: um, ..dono() },
            Dono { quando: dono().quando + time::Duration::microseconds(1), ..dono() },
        ] {
            assert_ne!(base, faz(d));
        }
    }

    #[test]
    fn ordem_das_chaves_nao_muda() {
        let (mut a, mut b) = (String::new(), String::new());
        ordenado(&json!({"b": [1.0, 0.5], "a": {"d": null, "c": "é\"\n"}}), &mut a);
        ordenado(&json!({"a": {"c": "é\"\n", "d": null}, "b": [1, 0.5]}), &mut b);
        assert_eq!(a, b);
        assert_eq!(a, r#"{"a":{"c":"é\"\n","d":null},"b":[1,0.5]}"#);
    }

    /// Trava a forma: se este teste quebrar, o resumo de tudo que já foi assinado deixou de conferir.
    /// Os valores foram refeitos em Python, só com o texto do começo deste arquivo.
    #[test]
    fn forma_nao_muda_sem_querer() {
        assert_eq!(
            hexa(&de_atendimento(&dono(), "Conduta\nRepouso e água.", &json!([{"id": 1}]), &json!({}))),
            "95492e334d1eb0ced791b50f1e486819a0a7e92b4a74d693b6c293264676b3fa"
        );
        assert_eq!(
            hexa(&de_receita(&dono(), &json!([{"nome": "Dipirona", "dose": 0.5}]), &json!([]))),
            "2848cc6f13da7552bcbff4f83b08a88a456b251659b4259f38ca471e933d57ca"
        );
        let itens = json!([{"volume_ml": 100.0, "medicamento": "Dipirona"}]);
        assert_eq!(
            hexa(&de_infusao(&dono(), ("Dor", ""), Some(dono().quando), &itens, &json!([]))),
            "6d81b71db9660937aaa3cf7612cec6e036391c735138f65fbde7ab4811e73de2"
        );
    }
}
