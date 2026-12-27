//! Peso e sinais de animal que pedem outra olhada. As faixas são largas de propósito: pegam o erro de dedo, e não dizem o
//! que é normal nem o que é doença. Dentro delas ninguém é perguntado. Fora, a pessoa confirma. O que nenhum animal da
//! espécie alcança não entra.

use serde::Serialize;
use time::Date;

use crate::{Erro, Resposta};

/// De `de` a `ate` entra sem perguntar. Acima de `max` não existe.
#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
pub struct Faixa {
    pub de: f64,
    pub ate: f64,
    pub max: f64,
}
const fn f(de: f64, ate: f64, max: f64) -> Faixa {
    Faixa { de, ate, max }
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
pub struct Faixas {
    pub peso: Faixa,
    pub fc: Faixa,
    pub fr: Faixa,
    pub temp: Faixa,
}

/// Os tetos de peso ficam um pouco acima do maior animal da espécie de que se tem registro.
#[must_use]
pub fn faixas(especie: &str) -> Option<Faixas> {
    let morno = f(32.0, 42.5, 46.0);
    Some(match especie {
        "cao" => Faixas {
            peso: f(0.1, 90.0, 160.0),
            fc: f(40.0, 260.0, 400.0),
            fr: f(4.0, 200.0, 400.0),
            temp: morno,
        },
        "gato" => Faixas {
            peso: f(0.05, 12.0, 25.0),
            fc: f(80.0, 300.0, 400.0),
            fr: f(4.0, 160.0, 300.0),
            temp: morno,
        },
        "coelho" => Faixas {
            peso: f(0.03, 8.0, 25.0),
            fc: f(100.0, 380.0, 500.0),
            fr: f(10.0, 250.0, 400.0),
            temp: morno,
        },
        "roedor" => Faixas {
            peso: f(0.005, 3.0, 100.0),
            fc: f(100.0, 700.0, 1000.0),
            fr: f(10.0, 300.0, 400.0),
            temp: morno,
        },
        "ave" => Faixas {
            peso: f(0.005, 10.0, 160.0),
            fc: f(60.0, 800.0, 1000.0),
            fr: f(4.0, 250.0, 400.0),
            temp: f(35.0, 45.0, 48.0),
        },
        "reptil" => Faixas {
            peso: f(0.002, 30.0, 500.0),
            fc: f(5.0, 150.0, 400.0),
            fr: f(1.0, 80.0, 200.0),
            temp: f(15.0, 40.0, 46.0),
        },
        "cavalo" => Faixas {
            peso: f(20.0, 900.0, 1600.0),
            fc: f(20.0, 180.0, 300.0),
            fr: f(4.0, 120.0, 250.0),
            temp: morno,
        },
        "bovino" => Faixas {
            peso: f(15.0, 1300.0, 2000.0),
            fc: f(30.0, 180.0, 300.0),
            fr: f(4.0, 150.0, 250.0),
            temp: morno,
        },
        _ => return None,
    })
}

fn um(especie: &str) -> &'static str {
    match especie {
        "cao" => "um cão",
        "gato" => "um gato",
        "coelho" => "um coelho",
        "roedor" => "um roedor",
        "ave" => "uma ave",
        "reptil" => "um réptil",
        "cavalo" => "um cavalo",
        _ => "um bovino",
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Medido {
    pub peso: Option<f64>,
    pub fc: Option<f64>,
    pub fr: Option<f64>,
    pub temp: Option<f64>,
}

/// O último peso antes deste, e se o animal ainda cresce.
#[derive(Clone, Copy, Debug)]
pub struct Antes {
    pub kg: f64,
    pub em: Date,
    pub cresce: bool,
}

fn br(v: f64) -> String {
    v.to_string().replace('.', ",")
}

/// `conferido` é a pessoa dizendo que olhou de novo. Não vale para o que não existe.
pub fn confere(especie: Option<&str>, m: &Medido, antes: Option<Antes>, conferido: bool) -> Resposta<()> {
    let mut duvidas = vec![];
    if let Some((e, x)) = especie.and_then(|e| faixas(e).map(|x| (e, x))) {
        // O zero é parada, e se anota sem pergunta.
        let sinais = [
            (m.peso, x.peso, "O peso", "kg"),
            (m.fc, x.fc, "O coração", "por minuto"),
            (m.fr, x.fr, "A respiração", "por minuto"),
            (m.temp, x.temp, "A temperatura", "°C"),
        ];
        for (v, x, nome, un) in sinais {
            let Some(v) = v.filter(|v| *v > 0.0) else { continue };
            if v > x.max {
                return Err(Erro::invalido(
                    "medida_impossivel",
                    format!("{nome} de {} não chega a {} {un}. Confira o número.", um(e), br(v)),
                ));
            }
            if v < x.de || v > x.ate {
                let quanto = if v > x.ate { "muito" } else { "pouco" };
                duvidas.push(format!("{nome}, {} {un}, é {quanto} para {}.", br(v), um(e)));
            }
        }
    }
    if let (Some(v), Some(a)) = (m.peso, antes.filter(|a| a.kg > 0.0)) {
        let vezes = v / a.kg;
        // Filhote dobra de peso em semanas, e não emagrece um terço sem ser notícia.
        if vezes < 0.7 || vezes > if a.cresce { 3.0 } else { 1.4 } {
            duvidas.push(format!(
                "O último peso foi {} kg, em {:02}/{:02}/{}, e agora são {} kg.",
                br(a.kg),
                a.em.day(),
                u8::from(a.em.month()),
                a.em.year(),
                br(v)
            ));
        }
    }
    if duvidas.is_empty() || conferido {
        return Ok(());
    }
    Err(Erro::conflito("confira_medida", format!("{} Confira o número.", duvidas.join(" "))))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    fn diz(especie: &str, m: Medido, antes: Option<Antes>, conferido: bool) -> String {
        confere(Some(especie), &m, antes, conferido).err().map(|e| e.to_string()).unwrap_or_default()
    }
    fn kg(v: f64) -> Medido {
        Medido { peso: Some(v), ..Medido::default() }
    }

    #[test]
    fn o_que_nao_existe_nao_entra_nem_confirmando() {
        for (e, v) in [("gato", 34.0), ("gato", 52.0), ("coelho", 155.0), ("cao", 368.0)] {
            assert!(diz(e, kg(v), None, true).starts_with("medida_impossivel"), "{e} {v}");
        }
        let fc = Medido { fc: Some(999.0), ..Medido::default() };
        assert!(diz("cao", fc, None, true).starts_with("medida_impossivel"));
    }

    #[test]
    fn o_estranho_pergunta_e_passa_quando_a_pessoa_confirma() {
        let e = diz("gato", kg(14.0), None, false);
        assert_eq!(e, "confira_medida: O peso, 14 kg, é muito para um gato. Confira o número.");
        assert_eq!(diz("gato", kg(14.0), None, true), "");
        let frio = Medido { temp: Some(28.4), ..Medido::default() };
        assert!(diz("cao", frio, None, false).contains("28,4 °C, é pouco para um cão"));
    }

    #[test]
    fn compara_com_o_ultimo_peso() {
        let a = |kg, cresce| Some(Antes { kg, em: date!(2026 - 12 - 01), cresce });
        assert_eq!(
            diz("cao", kg(35.2), a(3.52, false), false),
            "confira_medida: O último peso foi 3,52 kg, em 01/12/2026, e agora são 35,2 kg. Confira o número."
        );
        assert_eq!(diz("cao", kg(4.6), a(3.52, false), false), "");
        assert_eq!(diz("cao", kg(8.0), a(3.52, true), false), "", "filhote dobra");
        assert_ne!(diz("cao", kg(2.0), a(3.52, true), false), "");
    }

    #[test]
    fn o_comum_e_a_parada_entram_sem_pergunta() {
        for (e, p, fc) in
            [("cao", 36.8, 96.0), ("gato", 3.52, 210.0), ("coelho", 1.5, 240.0), ("cavalo", 450.0, 36.0)]
        {
            let m = Medido { peso: Some(p), fc: Some(fc), fr: Some(24.0), temp: Some(38.5) };
            assert_eq!(diz(e, m, None, false), "", "{e}");
        }
        let parou = Medido { fc: Some(0.0), fr: Some(0.0), ..Medido::default() };
        assert_eq!(diz("cao", parou, None, false), "");
        assert_eq!(diz("outro", kg(1900.0), None, false), "");
    }
}
