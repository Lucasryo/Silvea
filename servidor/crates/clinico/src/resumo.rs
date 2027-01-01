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
//! - atendimento que a IA ajudou a escrever: `atendimento.2`, com os mesmos campos e mais `ajuda_ia` e
//!   `ajuda_ia_contada_em` (vazio se quem foi atendido não soube). Sem ajuda, continua `atendimento.1`
//! - atendimento desde a migração 0174: `atendimento.3`, com os campos do `atendimento.2`, tenha ou não ajuda, e mais
//!   `assinou`, com o nome, o conselho e a especialidade de quem encerrou
//! - `paciente` é o do dia em que se assinou: ficha juntada depois a outra confere com o de antes
//! - receita: `silvea` = `receita.1`, `clinica`, `id`, `paciente`, `profissional`, `assinada_em`, `itens`, `avisos`
//! - infusão: `silvea` = `infusao.1`, `clinica`, `id`, `paciente`, `profissional`, `assinada_em`, `indicacao`,
//!   `orientacao`, `inicio` (vazio sem horário), `itens`, `avisos`
//!
//! Id é o uuid com traços e minúsculas. Hora é o número de microssegundos desde 1970 em UTC. JSON vai sem
//! espaço, com as chaves em ordem de byte e número redondo sem casa decimal. Mudou a forma, muda o número no primeiro campo: resumo antigo
//! continua conferindo com a forma antiga.

use nucleo::ordem::ordenado;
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
        self.campo(nome, &ordenado(v));
    }
    fn fim(self) -> [u8; 32] {
        self.0.finalize().into()
    }
}

/// A hora como entra na conta: vazia quando não há.
fn micros(q: Option<OffsetDateTime>) -> String {
    q.map(|q| (q.unix_timestamp_nanos() / 1000).to_string()).unwrap_or_default()
}

#[must_use]
pub fn de_atendimento(
    d: &Dono,
    texto: &str,
    marcas: &Value,
    exame: &Value,
    (ajuda, contada_em): (&Value, Option<OffsetDateTime>),
    assinou: Option<&Value>,
) -> [u8; 32] {
    let ajudou = ajuda.as_array().is_some_and(|l| !l.is_empty());
    let forma = match (assinou, ajudou) {
        (Some(_), _) => "atendimento.3",
        (None, true) => "atendimento.2",
        (None, false) => "atendimento.1",
    };
    let mut c = Conta::nova(forma, d, "encerrado_em");
    c.campo("texto", texto);
    c.json("marcas", marcas);
    c.json("exame", exame);
    if ajudou || assinou.is_some() {
        c.json("ajuda_ia", ajuda);
        c.campo("ajuda_ia_contada_em", &micros(contada_em));
    }
    if let Some(a) = assinou {
        c.json("assinou", a);
    }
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
    c.campo("inicio", &micros(inicio));
    c.json("itens", itens);
    c.json("avisos", avisos);
    c.fim()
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

    /// Escrito à mão, que é o de sempre.
    fn a_mao(d: &Dono, texto: &str, m: &Value, e: &Value) -> [u8; 32] {
        de_atendimento(d, texto, m, e, (&json!([]), None), None)
    }

    #[test]
    fn a_ajuda_da_ia_entra_no_resumo() {
        let (m, e) = (json!([]), json!({}));
        let com = |linhas: i32, contada| {
            de_atendimento(&dono(), "x", &m, &e, (&json!([{ "linhas": linhas }]), contada), None)
        };
        assert_ne!(com(1, None), a_mao(&dono(), "x", &m, &e));
        assert_ne!(com(1, None), com(2, None));
        assert_ne!(com(1, None), com(1, Some(dono().quando)));
    }

    #[test]
    fn quem_assinou_entra_no_resumo() {
        let faz = |quem: Value| {
            de_atendimento(&dono(), "x", &json!([]), &json!({}), (&json!([]), None), Some(&quem))
        };
        let ana = json!({ "nome": "Ana", "conselho": "CRM 1 SP" });
        assert_eq!(faz(ana.clone()), faz(ana.clone()));
        assert_ne!(faz(ana.clone()), faz(json!({ "nome": "Bia", "conselho": "CRM 1 SP" })));
        assert_ne!(faz(ana), a_mao(&dono(), "x", &json!([]), &json!({})));
    }

    #[test]
    fn uma_letra_muda_o_resumo() {
        let (m, e) = (json!([{"id": 1, "forca": 6}]), json!({}));
        let a = a_mao(&dono(), "Conduta\nRepouso.", &m, &e);
        assert_eq!(a, a_mao(&dono(), "Conduta\nRepouso.", &m, &e));
        assert_ne!(a, a_mao(&dono(), "Conduta\nrepouso.", &m, &e));
        assert_ne!(a, a_mao(&dono(), "Conduta\nRepouso.", &json!([{"id": 1, "forca": 7}]), &e));
        assert_ne!(a, a_mao(&dono(), "Conduta\nRepouso.", &m, &json!({"a": 1})));
    }

    #[test]
    fn paciente_profissional_e_hora_mudam_o_resumo() {
        let faz = |d: Dono| a_mao(&d, "x", &json!([]), &json!({}));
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
        let a = ordenado(&json!({"b": [1.0, 0.5], "a": {"d": null, "c": "é\"\n"}}));
        let b = ordenado(&json!({"a": {"c": "é\"\n", "d": null}, "b": [1, 0.5]}));
        assert_eq!(a, b);
        assert_eq!(a, r#"{"a":{"c":"é\"\n","d":null},"b":[1,0.5]}"#);
    }

    /// Trava a forma: se este teste quebrar, o resumo de tudo que já foi assinado deixou de conferir.
    /// Os valores foram refeitos em Python, só com o texto do começo deste arquivo.
    #[test]
    fn forma_nao_muda_sem_querer() {
        assert_eq!(
            hexa(&a_mao(&dono(), "Conduta\nRepouso e água.", &json!([{"id": 1}]), &json!({}))),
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
