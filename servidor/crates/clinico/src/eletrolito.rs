//! Eletrólito que corre na veia: quanto vai por hora e em que concentração, lido de qualquer campo da bolsa (nome, dose,
//! diluente e observação). A conta é do que a pessoa escreveu, e nada aqui escolhe dose, diluição nem tempo. Cada limite
//! vem com a fonte ao lado; o que não tem fonte segura não vira conta: vira pergunta. Pede leitura de profissional.

use crate::texto::limpa;

/// Como se conta o que a bolsa leva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conta {
    /// Em miliequivalentes, com os mg de sal que dão um mEq.
    Meq(u32),
    /// Em mg do sal.
    Mg,
}

/// Um eletrólito perigoso na veia, com o limite da bula e a fonte dele.
struct Sal {
    /// Como aparece escrito, já sem acento. A sigla entra inteira; o resto casa pelo começo da palavra.
    nomes: &'static [&'static str],
    /// Como ele aparece no aviso, em português de gente.
    fala: &'static str,
    conta: Conta,
    /// O mais que pode correr numa hora, na unidade de `conta`.
    teto_hora: f64,
    /// O mais que pode haver em cada litro de bolsa, na unidade de `conta`. Zero quando a bula não diz.
    teto_litro: f64,
    /// A bula de onde saíram os números, para ir escrito no aviso.
    fonte: &'static str,
}

/// Cloreto de potássio: 74,55 mg por mEq, 10 mEq por hora e 40 mEq por litro em veia de braço. Sulfato de magnésio:
/// 150 mg por minuto. Gluconato de cálcio: 200 mg por minuto. Cloreto de cálcio: 100 mg por minuto. Cloreto de sódio
/// acima de 0,9%: os mesmos 100 mL por hora da solução a 3%, em mg de sal.
#[rustfmt::skip]
const SAIS: &[Sal] = &[
    Sal {
        nomes: &["kcl", "potassio", "potassico"], fala: "Potássio", conta: Conta::Meq(75), teto_hora: 10.0, teto_litro: 40.0,
        fonte: "bula do cloreto de potássio injetável e lista de medicamentos potencialmente perigosos do ISMP Brasil",
    },
    Sal {
        nomes: &["mgso4", "magnesio", "magnesico"], fala: "Sulfato de magnésio", conta: Conta::Mg, teto_hora: 9000.0, teto_litro: 0.0,
        fonte: "bula do sulfato de magnésio injetável",
    },
    Sal {
        nomes: &["gluconato de calcio", "gluconato"], fala: "Gluconato de cálcio", conta: Conta::Mg, teto_hora: 12_000.0, teto_litro: 0.0,
        fonte: "bula do gluconato de cálcio injetável",
    },
    Sal {
        nomes: &["cacl2", "cloreto de calcio"], fala: "Cloreto de cálcio", conta: Conta::Mg, teto_hora: 6000.0, teto_litro: 0.0,
        fonte: "bula do cloreto de cálcio injetável",
    },
    Sal {
        nomes: &["nacl", "hipertonico", "hipertonica"], fala: "Cloreto de sódio", conta: Conta::Mg, teto_hora: 3000.0, teto_litro: 0.0,
        fonte: "monografia do cloreto de sódio a 3%, que não passa de 100 mL por hora",
    },
];

/// O que a Silvea achou num campo: o sal, o quanto e de onde veio o número.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Achado {
    /// Índice em `SAIS`.
    qual: usize,
    /// mg do sal, quando a conta fecha.
    mg: Option<f64>,
    /// O pedaço do texto que deu a conta, ou que ficou sem ela.
    trecho: String,
}

/// "19,1%" vira 19.1. Também aceita o número com ponto.
fn por_cento(w: &str) -> Option<f64> {
    w.strip_suffix('%')?.replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0 && *v <= 100.0)
}
fn numero(w: &str) -> Option<f64> {
    w.replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0)
}

/// Cada eletrólito que aparece no texto, com o quanto quando o texto diz a concentração e o volume. Sem um dos dois, o
/// achado vem sem conta, e quem chamou pergunta.
pub(crate) fn no_texto(texto: &str) -> Vec<Achado> {
    let l = limpa(texto);
    let w: Vec<&str> = l.split(|c: char| c.is_whitespace() || c == '+').filter(|p| !p.is_empty()).collect();
    let limpo = |p: &str| p.trim_matches(|c: char| !c.is_alphanumeric() && c != '%').to_owned();
    let mut v: Vec<Achado> = vec![];
    for (n, p) in w.iter().enumerate() {
        let nu = limpo(p);
        let Some(qual) = SAIS.iter().position(|s| {
            s.nomes.iter().any(|x| match x.split_once(' ') {
                Some((a, b)) => nu.starts_with(a) && w.get(n + 2).is_some_and(|y| limpo(y).starts_with(b)),
                None if x.len() <= 5 => nu == *x,
                None => nu.starts_with(x),
            })
        }) else {
            continue;
        };
        // Perto do nome: até seis palavras para a frente, duas para trás. Assim "SF 0,9% 100 ml + KCl 19,1% 20 ml" não
        // troca um pelo outro.
        let (de, ate) = (n.saturating_sub(2), (n + 7).min(w.len()));
        let mut pct = None;
        let mut ml = None;
        for k in de..ate {
            let x = limpo(w[k]);
            if pct.is_none()
                && let Some(c) = por_cento(&x)
            {
                pct = Some(c);
            }
            if ml.is_none() && k > 0 {
                let antes = limpo(w[k - 1]);
                if x.starts_with("ml") {
                    ml = numero(&antes);
                } else if x.starts_with("ampola") {
                    // Ampola sem o volume escrito não vira conta: cada fábrica enche a sua.
                    ml = numero(&antes).and(None);
                }
            }
        }
        let mg = pct.zip(ml).map(|(c, m)| c * 10.0 * m);
        let trecho: Vec<&str> = w[n..ate.min(n + 4)].to_vec();
        if !v.iter().any(|a| a.qual == qual && (a.mg.is_some() || mg.is_none())) {
            v.retain(|a| a.qual != qual);
            v.push(Achado { qual, mg, trecho: trecho.join(" ") });
        }
    }
    v
}

/// O que dizer de um eletrólito nesta bolsa: a frase e se ela trava. `volume_ml` e `minutos` são os da bolsa inteira.
pub(crate) fn confere(a: &Achado, volume_ml: Option<f64>, minutos: Option<i32>) -> (String, bool) {
    let s = &SAIS[a.qual];
    let nome = s.fala;
    let conta = |v: f64| match s.conta {
        Conta::Meq(mg) => (v / f64::from(mg), "mEq"),
        Conta::Mg => (v, "mg"),
    };
    let escreve = |v: f64, u: &str| format!("{} {u}", (v * 10.0).round() / 10.0).replace('.', ",");
    let (Some(mg), Some(m)) = (a.mg, minutos.filter(|m| *m > 0)) else {
        return (
            format!(
                "Tem {} nesta bolsa e eu não consigo conferir o quanto: escreva a concentração e o volume, ou diga por escrito que confere. Sem isso, não há limite conferido ({}).",
                nome, s.fonte
            ),
            true,
        );
    };
    let (quanto, u) = conta(mg);
    let hora = quanto * 60.0 / f64::from(m);
    if hora > s.teto_hora {
        let (teto, _) = (s.teto_hora, u);
        return (
            format!(
                "{}: a conta dá {} por hora, e o limite é {} por hora ({}).",
                nome,
                escreve(hora, u),
                escreve(teto, u),
                s.fonte
            ),
            true,
        );
    }
    let litro = volume_ml.filter(|v| *v > 0.0).map_or(0.0, |v| quanto * 1000.0 / v);
    if s.teto_litro > 0.0 && litro > s.teto_litro {
        return (
            format!(
                "{}: a bolsa fica com {} por litro, e o limite em veia de braço é {} por litro ({}).",
                nome,
                escreve(litro, u),
                escreve(s.teto_litro, u),
                s.fonte
            ),
            true,
        );
    }
    (
        format!(
            "{}: {} por hora, dentro do limite de {} ({}).",
            nome,
            escreve(hora, u),
            escreve(s.teto_hora, u),
            s.fonte
        ),
        false,
    )
}

/// Dois achados do mesmo sal: vale o que tem conta.
pub(crate) fn mesmo_sal(a: &Achado, b: &Achado) -> bool {
    a.qual == b.qual
}

/// O sal é potássio, que além do ritmo nunca corre sem diluir.
pub(crate) fn e_potassio(a: &Achado) -> bool {
    SAIS[a.qual].nomes[0] == "kcl"
}

/// A chave do aviso, para a ciência valer enquanto o texto não muda.
pub(crate) fn chave(a: &Achado) -> String {
    format!("{}:{}", SAIS[a.qual].nomes[0], a.trecho.replace(' ', "-"))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn diz(texto: &str, volume: Option<f64>, minutos: Option<i32>) -> Vec<(String, bool)> {
        no_texto(texto).iter().map(|a| confere(a, volume, minutos)).collect()
    }

    #[test]
    fn a_conta_do_potassio_e_em_mili_equivalentes_por_hora() {
        // 40 mL a 19,1% são 7.640 mg, ou cerca de 102 mEq: numa hora, dez vezes o limite.
        let l = diz("cloreto de potassio 19,1% 40 ml", Some(500.0), Some(60));
        assert_eq!(l.len(), 1);
        assert!(
            l[0].1 && l[0].0.contains("101,9 mEq por hora") && l[0].0.contains("10 mEq por hora"),
            "{}",
            l[0].0
        );
        // 10 mEq em uma hora passam no ritmo, e a bolsa de 100 mL fica acima do limite por litro.
        let l = diz("KCl 19,1% 3 ml", Some(100.0), Some(60));
        assert!(l[0].1 && l[0].0.contains("por litro"), "{}", l[0].0);
        assert!(!diz("KCl 19,1% 3 ml", Some(500.0), Some(60))[0].1);
        assert!(diz("KCl 19,1% 3 ml", Some(500.0), Some(30))[0].1, "em meia hora dobra o ritmo");
    }

    #[test]
    fn o_potassio_do_diluente_e_da_observacao_conta_e_o_soro_ao_lado_nao_atrapalha() {
        let l = diz("SF 0,9% 100 ml + KCl 19,1% 20 ml", Some(120.0), Some(10));
        assert_eq!(l.len(), 1);
        assert!(l[0].1 && l[0].0.contains("mEq por hora"), "{}", l[0].0);
        // Ampola sem volume escrito: ninguém sabe quanto vem nela, então pergunta.
        let l = diz("acrescentar 2 ampolas de KCl 19,1% no soro", Some(100.0), Some(10));
        assert!(l[0].1 && l[0].0.contains("não há limite conferido"), "{}", l[0].0);
    }

    #[test]
    fn sem_tempo_ou_sem_concentracao_a_silvea_pergunta() {
        for (t, v, m) in [
            ("cloreto de potassio 19,1%", Some(500.0), Some(60)),
            ("cloreto de potassio 40 ml", Some(500.0), Some(60)),
            ("cloreto de potassio 19,1% 40 ml", Some(500.0), None),
        ] {
            let l = diz(t, v, m);
            assert!(l.len() == 1 && l[0].1 && l[0].0.contains("não consigo conferir"), "{t}: {l:?}");
        }
    }

    #[test]
    fn os_outros_eletrolitos_tem_o_teto_da_bula_deles() {
        // 10 mL de sulfato de magnésio a 50% são 5 g: em 10 minutos passam de 150 mg por minuto.
        let l = diz("sulfato de magnesio 50% 10 ml", Some(100.0), Some(10));
        assert!(l[0].1 && l[0].0.contains("9000 mg por hora"), "{}", l[0].0);
        assert!(!diz("sulfato de magnesio 50% 10 ml", Some(100.0), Some(60))[0].1);
        let l = diz("gluconato de calcio 10% 10 ml", Some(100.0), Some(2));
        assert!(l[0].1 && l[0].0.contains("12000 mg por hora"), "{}", l[0].0);
        assert!(!diz("gluconato de calcio 10% 10 ml", Some(100.0), Some(10))[0].1);
    }

    #[test]
    fn remedio_que_nao_e_eletrolito_nao_diz_nada() {
        for t in [
            "Dipirona 500 mg/ml",
            "SF 0,9% 100 ml",
            "Soro glicosado 5% 500 ml",
            "Ringer com lactato",
            "",
            "%",
            "ml",
            "19,1% 40 ml",
        ] {
            assert!(no_texto(t).is_empty(), "{t}");
        }
    }
}
