//! A conta da dose, com os números que a pessoa digitou e nada mais. Não conhece remédio e não sugere dose.
//!
//! Tudo é fração de inteiros: 0,1 é um décimo, e não o vizinho dele em ponto flutuante. Só o resultado que não termina
//! é arredondado, e a conta diz "cerca de".

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};

/// Fração sempre positiva e reduzida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Conta {
    cima: i128,
    baixo: i128,
}

fn mdc(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { mdc(b, a % b) }
}

impl Conta {
    fn nova(cima: i128, baixo: i128) -> Self {
        let d = mdc(cima, baixo).max(1);
        Self { cima: cima / d, baixo: baixo / d }
    }
    // Os tetos da entrada seguram o tamanho: nenhum produto daqui passa de 10^31.
    fn vezes(self, o: Self) -> Self {
        Self::nova(self.cima * o.cima, self.baixo * o.baixo)
    }
    fn por(self, o: Self) -> Self {
        Self::nova(self.cima * o.baixo, self.baixo * o.cima)
    }

    /// O número escrito, e se ele é exato. O que não termina em seis casas fica com quatro algarismos que valem.
    fn escreve(self) -> (String, bool) {
        for casas in 0..=6u32 {
            let p = 10i128.pow(casas);
            if (self.cima * p) % self.baixo == 0 {
                return (com_casas(self.cima * p / self.baixo, casas), true);
            }
        }
        let mut casas = 0u32;
        while casas < 12 && self.cima * 10i128.pow(casas) / self.baixo < 1000 {
            casas += 1;
        }
        let p = 10i128.pow(casas);
        // Metade para cima, em inteiros.
        ((com_casas((2 * self.cima * p + self.baixo) / (2 * self.baixo), casas)), false)
    }
}

/// 2400 com três casas é "2,4".
fn com_casas(n: i128, casas: u32) -> String {
    let p = 10i128.pow(casas);
    let (inteiro, resto) = (n / p, n % p);
    if resto == 0 {
        return inteiro.to_string();
    }
    let resto = format!("{resto:0>largura$}", largura = casas as usize);
    format!("{inteiro},{}", resto.trim_end_matches('0'))
}

/// O número como a pessoa digitou. O f64 volta a ser o decimal mais curto que o representa, que é o que veio.
fn le(v: f64, campo: &str, teto: f64) -> Resposta<Conta> {
    let ruim = || Erro::invalido("numero_invalido", format!("Confira {campo}."));
    if !(v.is_finite() && v > 0.0 && v <= teto) {
        return Err(ruim());
    }
    let t = v.to_string();
    let (i, d) = t.split_once('.').unwrap_or((&t, ""));
    if d.len() > 6 {
        return Err(Erro::invalido(
            "numero_invalido",
            format!("Use até 6 casas depois da vírgula em {campo}."),
        ));
    }
    let casas = u32::try_from(d.len()).map_err(|_| ruim())?;
    Ok(Conta::nova(format!("{i}{d}").parse().map_err(|_| ruim())?, 10i128.pow(casas)))
}

#[derive(Deserialize)]
pub struct Pedido {
    peso_kg: f64,
    dose_mg_kg: f64,
    concentracao_mg_ml: Option<f64>,
    mg_por_comprimido: Option<f64>,
    vezes_ao_dia: Option<u8>,
    dias: Option<u16>,
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Total {
    vezes: u32,
    mg: f64,
    ml: Option<f64>,
    comprimidos: Option<f64>,
}
#[derive(Serialize, PartialEq, Debug)]
pub struct Dose {
    mg: f64,
    ml: Option<f64>,
    comprimidos: Option<f64>,
    total: Option<Total>,
    /// Algum número não termina e foi arredondado. A conta diz qual.
    arredondado: bool,
    conta: String,
}

struct Escrita {
    linhas: Vec<String>,
    arredondado: bool,
}

impl Escrita {
    /// Põe o resultado no fim da linha e devolve o número para a tela.
    fn igual(&mut self, linha: &str, r: Conta, unidade: &str) -> f64 {
        let (n, exato) = r.escreve();
        self.arredondado |= !exato;
        self.linhas.push(format!("{linha} = {}{n} {unidade}", if exato { "" } else { "cerca de " }));
        n.replace(',', ".").parse().unwrap_or(f64::NAN)
    }
}

fn plural(n: Conta) -> &'static str {
    if n.cima > n.baixo { "comprimidos" } else { "comprimido" }
}

fn conta(p: &Pedido) -> Resposta<Dose> {
    let peso = le(p.peso_kg, "o peso", 10_000.0)?;
    let dose = le(p.dose_mg_kg, "a dose por quilo", 100_000.0)?;
    let forca = p.concentracao_mg_ml.map(|v| le(v, "a concentração", 100_000.0)).transpose()?;
    let cada = p.mg_por_comprimido.map(|v| le(v, "os miligramas do comprimido", 100_000.0)).transpose()?;
    let vezes = match (p.vezes_ao_dia, p.dias) {
        (None, None) => None,
        (Some(v @ 1..=24), d) if d.is_none_or(|d| (1..=365).contains(&d)) => {
            Some((v, d, u32::from(v) * u32::from(d.unwrap_or(1))))
        }
        _ => {
            return Err(Erro::invalido(
                "vezes_invalidas",
                "Diga quantas vezes ao dia, de 1 a 24, e por quantos dias, até 365.",
            ));
        }
    };

    let mut e = Escrita { linhas: vec![], arredondado: false };
    let mg = peso.vezes(dose);
    let n_mg = e.igual(&format!("{} kg x {} mg/kg", peso.escreve().0, dose.escreve().0), mg, "mg");
    let t_mg = mg.escreve().0;
    let ml = forca.map(|f| mg.por(f));
    let n_ml =
        ml.zip(forca).map(|(ml, f)| e.igual(&format!("{t_mg} mg / {} mg/ml", f.escreve().0), ml, "ml"));
    let comprimidos = cada.map(|c| mg.por(c));
    let n_comprimidos = comprimidos
        .zip(cada)
        .map(|(n, c)| e.igual(&format!("{t_mg} mg / {} mg por comprimido", c.escreve().0), n, plural(n)));
    let total = vezes.map(|(v, d, n)| {
        let quantas = if v == 1 { "1 vez ao dia".to_owned() } else { format!("{v} vezes ao dia") };
        let quando = match d {
            Some(1) => format!("{quantas}, por 1 dia"),
            Some(d) => format!("{quantas}, por {d} dias"),
            None => quantas,
        };
        // Sai do número exato de cada dose, e não do arredondado: erro pequeno vezes muitas doses fica grande.
        let todas = |c: Conta| c.vezes(Conta::nova(i128::from(n), 1));
        let mut soma =
            |c: Conta, un: &str| e.igual(&format!("{quando}: {n} x {} {un}", c.escreve().0), todas(c), un);
        let mg = soma(mg, "mg");
        let ml = ml.map(|c| soma(c, "ml"));
        let comprimidos = comprimidos.map(|c| {
            e.igual(&format!("{quando}: {n} x {} {}", c.escreve().0, plural(c)), todas(c), plural(todas(c)))
        });
        Total { vezes: n, mg, ml, comprimidos }
    });
    Ok(Dose {
        mg: n_mg,
        ml: n_ml,
        comprimidos: n_comprimidos,
        total,
        arredondado: e.arredondado,
        conta: e.linhas.join("\n"),
    })
}

pub async fn faz(State(app): State<App>, Quem(s): Quem, Corpo(p): Corpo<Pedido>) -> Resposta<Json<Dose>> {
    s.exige(Permissao::Prescrever)?;
    app.exige_modulo(&s, "veterinaria").await?;
    Ok(Json(conta(&p)?))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn p(peso_kg: f64, dose_mg_kg: f64) -> Pedido {
        Pedido {
            peso_kg,
            dose_mg_kg,
            concentracao_mg_ml: None,
            mg_por_comprimido: None,
            vezes_ao_dia: None,
            dias: None,
        }
    }

    /// Cada linha foi conferida à mão: peso x dose, dividido pela concentração.
    #[test]
    fn casos_conferidos_a_mao() {
        for (peso, dose, forca, mg, ml, exato) in [
            (12.0, 10.0, 50.0, 120.0, 2.4, true),
            (4.2, 0.2, 5.0, 0.84, 0.168, true),
            (0.03, 0.1, 0.5, 0.003, 0.006, true),
            // 0,1 x 0,2 em ponto flutuante dá 0,020000000000000004.
            (0.1, 0.2, 10.0, 0.02, 0.002, true),
            (7.35, 2.2, 22.7, 16.17, 0.7123, false),
            // 10 / 3: sem fim, com quatro algarismos.
            (5.0, 2.0, 3.0, 10.0, 3.333, false),
            (450.0, 1.1, 50.0, 495.0, 9.9, true),
            // 0,002 / 3 = 0,00066666: as casas acompanham o tamanho, e a dose pequena não vira zero.
            (0.02, 0.1, 3.0, 0.002, 0.000_666_7, false),
        ] {
            let d = conta(&Pedido { concentracao_mg_ml: Some(forca), ..p(peso, dose) }).unwrap();
            assert_eq!((d.mg, d.ml, d.arredondado), (mg, Some(ml), !exato), "{}", d.conta);
        }
    }

    #[test]
    fn a_conta_fica_escrita() {
        assert_eq!(conta(&p(12.0, 10.0)).unwrap().conta, "12 kg x 10 mg/kg = 120 mg");
        let d = conta(&Pedido {
            concentracao_mg_ml: Some(50.0),
            mg_por_comprimido: Some(80.0),
            vezes_ao_dia: Some(2),
            dias: Some(7),
            ..p(12.0, 10.0)
        })
        .unwrap();
        assert_eq!(
            d.conta,
            "12 kg x 10 mg/kg = 120 mg\n120 mg / 50 mg/ml = 2,4 ml\n120 mg / 80 mg por comprimido = 1,5 comprimidos\n\
             2 vezes ao dia, por 7 dias: 14 x 120 mg = 1680 mg\n2 vezes ao dia, por 7 dias: 14 x 2,4 ml = 33,6 ml\n\
             2 vezes ao dia, por 7 dias: 14 x 1,5 comprimidos = 21 comprimidos"
        );
        assert_eq!(d.total, Some(Total { vezes: 14, mg: 1680.0, ml: Some(33.6), comprimidos: Some(21.0) }));
    }

    #[test]
    fn o_total_sai_do_numero_exato() {
        // Um terço de comprimido, três vezes ao dia, dá um comprimido, e não 0,9999.
        let d =
            conta(&Pedido { mg_por_comprimido: Some(30.0), vezes_ao_dia: Some(3), ..p(1.0, 10.0) }).unwrap();
        assert_eq!((d.comprimidos, d.arredondado), (Some(0.3333), true));
        assert_eq!(d.total.unwrap().comprimidos, Some(1.0));
        assert!(d.conta.contains("= cerca de 0,3333 comprimido\n"), "{}", d.conta);
    }

    #[test]
    fn numero_que_nao_serve_nao_vira_dose() {
        for (peso, dose) in [
            (0.0, 1.0),
            (-1.0, 1.0),
            (f64::NAN, 1.0),
            (f64::INFINITY, 1.0),
            (1.0, 0.0),
            (1e9, 1.0),
            (1.000_000_1, 1.0),
        ] {
            assert!(conta(&p(peso, dose)).is_err(), "{peso} {dose}");
        }
        assert!(conta(&Pedido { concentracao_mg_ml: Some(0.0), ..p(1.0, 1.0) }).is_err());
        for (vezes_ao_dia, dias) in
            [(None, Some(7)), (Some(0), None), (Some(25), None), (Some(2), Some(0)), (Some(2), Some(366))]
        {
            assert!(conta(&Pedido { vezes_ao_dia, dias, ..p(1.0, 1.0) }).is_err());
        }
        // O maior que cabe não estoura.
        let teto = Pedido {
            concentracao_mg_ml: Some(0.000_001),
            mg_por_comprimido: Some(0.000_007),
            vezes_ao_dia: Some(24),
            dias: Some(365),
            ..p(9_999.999_999, 99_999.999_999)
        };
        assert!(conta(&teto).is_ok());
    }
}
