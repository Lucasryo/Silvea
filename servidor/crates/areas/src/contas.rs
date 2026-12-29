//! As contas das fichas. Cada uma vale para quem o estudo mediu: fora da idade, do sexo ou da faixa de gordura
//! dele, sai em `faltou` o que falta ou por que não vale. Número inventado, nunca.
//!
//! Conferidas nas fontes:
//! - Jackson e Pollock, 1978, tabela 4, equações 1 e 5: <https://doi.org/10.1079/BJN19780152>
//! - Jackson, Pollock e Ward, 1980: resumo em <https://pubmed.ncbi.nlm.nih.gov/7402053/>, e as duas equações como em
//!   <https://dialnet.unirioja.es/descarga/articulo/6341725.pdf>
//! - Mifflin e St Jeor, 1990: <https://pubmed.ncbi.nlm.nih.gov/2305711/>
//! - Cintura por altura, com o exemplo do teste: <https://www.nice.org.uk/guidance/ng246>
//! - PHQ-9 e GAD-7: <https://pubmed.ncbi.nlm.nih.gov/11556941/> e o manual em <https://www.phqscreeners.com>

use serde_json::{Map, Value};

use crate::fichas::{Ficha, Valores, arredonda};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sexo {
    Mulher,
    Homem,
    /// As fórmulas publicadas só têm as duas versões.
    Intersexo,
}

/// O que vem do cadastro, no dia da avaliação.
#[derive(Debug, Clone, Copy, Default)]
pub struct Quem {
    pub idade: Option<u16>,
    pub sexo: Option<Sexo>,
    /// A última altura medida, só do adulto: vale na conta de quem hoje só mediu o peso.
    pub altura: Option<f64>,
}

impl Quem {
    pub fn novo(idade: Option<u16>, sexo: Option<&str>) -> Self {
        let sexo = match sexo {
            Some("feminino") => Some(Sexo::Mulher),
            Some("masculino") => Some(Sexo::Homem),
            Some("intersexo") => Some(Sexo::Intersexo),
            _ => None,
        };
        Self { idade, sexo, altura: None }
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Feitas {
    pub contas: Map<String, Value>,
    pub faltou: Map<String, Value>,
}

type Da = Result<Value, String>;

struct Mesa<'a> {
    f: &'a Ficha,
    v: &'a Valores,
    q: Quem,
}

fn em_lista(nomes: &[&str]) -> String {
    let min: Vec<String> = nomes.iter().map(|n| n.to_lowercase()).collect();
    match &min[..] {
        [] => String::new(),
        [um] => um.clone(),
        [antes @ .., ultimo] => format!("{} e {ultimo}", antes.join(", ")),
    }
}

impl Mesa<'_> {
    /// Todos os campos, ou o nome dos que faltam.
    fn todos<const N: usize>(&self, ids: [&str; N]) -> Result<[f64; N], String> {
        let mut sai = [0.0; N];
        let mut faltam = vec![];
        for (i, id) in ids.iter().enumerate() {
            let de_antes = self.q.altura.filter(|_| *id == "altura");
            match self.v.get(*id).and_then(Value::as_f64).or(de_antes) {
                Some(v) => sai[i] = v,
                None => faltam.push(self.f.campo(id).map_or("", |c| c.curto)),
            }
        }
        if faltam.is_empty() { Ok(sai) } else { Err(format!("Preencha {}.", em_lista(&faltam))) }
    }

    /// `true` na mulher.
    fn mulher(&self) -> Result<bool, String> {
        match self.q.sexo {
            Some(Sexo::Mulher) => Ok(true),
            Some(Sexo::Homem) => Ok(false),
            Some(Sexo::Intersexo) => {
                Err("A fórmula publicada só tem versão para homem e para mulher.".into())
            }
            None => Err("Falta o sexo no cadastro.".into()),
        }
    }

    fn idade(&self, de: u16, ate: u16) -> Result<f64, String> {
        let i = self.q.idade.ok_or("Falta a data de nascimento no cadastro.")?;
        if (de..=ate).contains(&i) {
            Ok(f64::from(i))
        } else {
            Err(format!("A fórmula vale de {de} a {ate} anos."))
        }
    }

    fn gordura<const N: usize>(
        &self,
        homem: [&str; N],
        mulher: [&str; N],
        sete: bool,
    ) -> Result<f64, String> {
        let ela = self.mulher()?;
        let dobras = self.todos(if ela { mulher } else { homem })?;
        let idade = self.idade(18, if ela { 55 } else { 61 })?;
        let s: f64 = dobras.iter().sum();
        let [a, b, c, d] = match (ela, sete) {
            (false, true) => [1.112, 0.000_434_99, 0.000_000_55, 0.000_288_26],
            (false, false) => [1.109_38, 0.000_826_7, 0.000_001_6, 0.000_257_4],
            (true, true) => [1.097, 0.000_469_71, 0.000_000_56, 0.000_128_28],
            (true, false) => [1.099_492_1, 0.000_992_9, 0.000_002_3, 0.000_139_2],
        };
        let densidade = a - b * s + c * s * s - d * idade;
        let gordura = 495.0 / densidade - 450.0;
        // A gordura de quem o estudo mediu. Depois de `b / 2c` a curva volta, e mais dobra daria menos gordura.
        let (min, max) = if ela { (4.0, 44.0) } else { (1.0, 33.0) };
        if s > b / (2.0 * c) || gordura < min || gordura > max {
            let quem = if ela { "mulheres" } else { "homens" };
            return Err(format!("O estudo só mediu {quem} de {min} a {max}% de gordura. Confira as dobras."));
        }
        Ok(gordura)
    }

    fn tres(&self) -> Result<f64, String> {
        self.gordura(["peitoral", "abdominal", "coxa"], ["triceps", "suprailiaca", "coxa"], false)
    }

    fn sete(&self) -> Result<f64, String> {
        let todas =
            ["peitoral", "axilar_media", "triceps", "subescapular", "abdominal", "suprailiaca", "coxa"];
        self.gordura(todas, todas, true)
    }

    fn repouso(&self) -> Result<f64, String> {
        let [peso, altura] = self.todos(["peso", "altura"])?;
        let fim = if self.mulher()? { -161.0 } else { 5.0 };
        Ok(10.0 * peso + 6.25 * altura - 5.0 * self.idade(19, 78)? + fim)
    }

    fn soma(&self) -> Result<i64, String> {
        let perguntas = self.f.partes.first().map_or(&[][..], |p| p.campos);
        let respostas: Vec<i64> = perguntas.iter().filter_map(|c| self.v.get(c.id)?.as_i64()).collect();
        match perguntas.len() - respostas.len() {
            0 => Ok(respostas.iter().sum()),
            1 => Err("Falta 1 resposta.".into()),
            n => Err(format!("Faltam {n} respostas.")),
        }
    }

    fn faz(&self, conta: &str) -> Result<f64, String> {
        match conta {
            "imc" => self.todos(["peso", "altura"]).map(|[p, a]| p / (a / 100.0).powi(2)),
            "cintura_altura" => self.todos(["cintura", "altura"]).map(|[c, a]| c / a),
            "cintura_quadril" => self.todos(["cintura", "quadril"]).map(|[c, q]| c / q),
            "gordura_3" => self.tres(),
            "gordura_7" => self.sete(),
            "massa_magra" => {
                let [peso] = self.todos(["peso"])?;
                Ok(peso * (1.0 - self.sete().or_else(|_| self.tres())? / 100.0))
            }
            "gasto_repouso" => self.repouso(),
            "gasto_dia" => {
                let r = self.repouso()?;
                self.todos(["atividade"]).map(|[a]| r * a)
            }
            _ => Err("Esta conta não existe.".into()),
        }
    }
}

/// O nome publicado da faixa, com os números junto. Só palavra da fonte.
fn faixa(gad: bool, soma: i64) -> String {
    let (nome, de, ate) = match soma {
        ..=4 => ("Mínima", 0, 4),
        5..=9 => ("Leve", 5, 9),
        10..=14 => ("Moderada", 10, 14),
        _ if gad => ("Grave", 15, 21),
        15..=19 => ("Moderadamente grave", 15, 19),
        _ => ("Grave", 20, 27),
    };
    format!("{nome}, de {de} a {ate}")
}

pub fn faz(f: &Ficha, v: &Valores, q: Quem) -> Feitas {
    let m = Mesa { f, v, q };
    let mut sai = Feitas::default();
    for c in f.contas {
        let da: Da = match c.id {
            "soma" => m.soma().map(Value::from),
            "faixa" => m.soma().map(|s| faixa(f.id == "gad7", s).into()),
            id => m.faz(id).map(|v| arredonda(v, c.casas).into()),
        };
        match da {
            Ok(v) => sai.contas.insert(c.id.into(), v),
            Err(t) => sai.faltou.insert(c.id.into(), t.into()),
        };
    }
    sai
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;

    use super::*;
    use crate::fichas::acha;

    const ELE: Quem = Quem { idade: Some(40), sexo: Some(Sexo::Homem), altura: None };
    const ELA: Quem = Quem { idade: Some(30), sexo: Some(Sexo::Mulher), altura: None };

    fn conta(ficha: &str, v: Value, q: Quem) -> Feitas {
        faz(acha(ficha).unwrap(), &serde_json::from_value(v).unwrap(), q)
    }
    fn perto(f: &Feitas, id: &str, v: f64) {
        let da = f.contas.get(id).and_then(Value::as_f64);
        assert!(da.is_some_and(|d| (d - v).abs() < 1e-9), "{id}: {da:?}, {:?}", f.faltou.get(id));
    }
    fn falta(f: &Feitas, id: &str) -> String {
        assert!(!f.contas.contains_key(id), "{id} saiu");
        f.faltou[id].as_str().unwrap().to_owned()
    }

    #[test]
    fn o_exemplo_do_nice_e_as_divisoes() {
        // "96.5 cm divided by 170 cm = waist-to-height ratio of 0.57", NG246, quadro 1.
        let f = conta(
            "antropometria",
            json!({ "cintura": 96.5, "altura": 170, "quadril": 100, "peso": 70 }),
            ELE,
        );
        perto(&f, "cintura_altura", 0.57);
        perto(&f, "cintura_quadril", 0.97);
        // 70 / 1,7² = 24,22.
        perto(&f, "imc", 24.2);
    }

    #[test]
    fn gordura_do_homem() {
        // 3 dobras, soma 60, 40 anos: 1,10938 - 0,049602 + 0,00576 - 0,010296 = 1,055242. 495 / D - 450 = 19,087.
        let v = json!({ "peitoral": 15, "abdominal": 25, "coxa": 20, "triceps": 15, "subescapular": 15,
            "suprailiaca": 15, "axilar_media": 15, "peso": 80 });
        let f = conta("antropometria", v, ELE);
        perto(&f, "gordura_3", 19.1);
        // 7 dobras, soma 120: 1,112 - 0,0521988 + 0,00792 - 0,0115304 = 1,0561908. Dá 18,666.
        perto(&f, "gordura_7", 18.7);
        // 80 kg menos 18,666%.
        perto(&f, "massa_magra", 65.1);
    }

    #[test]
    fn a_media_do_estudo_da_a_media_do_estudo() {
        // Tabela 1 de 1978: soma de 7 em 122,6 mm, 32,6 anos, densidade média 1,0586 e gordura média 17,7%.
        let v = json!({ "peitoral": 17.6, "abdominal": 17.5, "coxa": 17.5, "triceps": 17.5, "subescapular": 17.5,
            "suprailiaca": 17.5, "axilar_media": 17.5 });
        let f = conta("antropometria", v, Quem { idade: Some(33), ..ELE });
        let g = f.contas["gordura_7"].as_f64().unwrap();
        assert!((g - 17.7).abs() < 1.0, "{g}");
    }

    #[test]
    fn gordura_da_mulher() {
        // 3 dobras, soma 60, 30 anos: 1,0994921 - 0,059574 + 0,00828 - 0,004176 = 1,0440221. Dá 24,128.
        let v = json!({ "triceps": 20, "suprailiaca": 15, "coxa": 25, "peitoral": 20, "axilar_media": 20,
            "subescapular": 25, "abdominal": 25 });
        let f = conta("antropometria", v, ELA);
        perto(&f, "gordura_3", 24.1);
        // 7 dobras, soma 150: 1,097 - 0,0704565 + 0,0126 - 0,0038484 = 1,0352951. Dá 28,124.
        perto(&f, "gordura_7", 28.1);
        assert_eq!(falta(&f, "massa_magra"), "Preencha peso.");
    }

    #[test]
    fn gasto_de_mifflin() {
        // 10 x 70 + 6,25 x 175 - 5 x 40 + 5 = 1598,75.
        let v = json!({ "peso": 70, "altura": 175, "atividade": 1.55 });
        let f = conta("antropometria", v.clone(), ELE);
        perto(&f, "gasto_repouso", 1599.0);
        perto(&f, "gasto_dia", 2478.0);
        // 700 + 1093,75 - 150 - 161 = 1482,75.
        perto(&conta("antropometria", v, ELA), "gasto_repouso", 1483.0);
    }

    #[test]
    fn fora_do_estudo_nao_sai_numero() {
        let dobras = json!({ "peso": 70, "altura": 175, "peitoral": 15, "abdominal": 25, "coxa": 20, "triceps": 20,
            "suprailiaca": 15 });
        let com = |q| conta("antropometria", dobras.clone(), q);
        let f = com(Quem { idade: Some(17), ..ELE });
        assert_eq!(falta(&f, "gordura_3"), "A fórmula vale de 18 a 61 anos.");
        assert_eq!(falta(&f, "gasto_repouso"), "A fórmula vale de 19 a 78 anos.");
        assert_eq!(
            falta(&com(Quem { idade: Some(56), ..ELA }), "gordura_3"),
            "A fórmula vale de 18 a 55 anos."
        );
        assert_eq!(
            falta(&com(Quem { idade: Some(79), ..ELA }), "gasto_repouso"),
            "A fórmula vale de 19 a 78 anos."
        );
        assert_eq!(falta(&com(Quem { sexo: None, ..ELE }), "gordura_3"), "Falta o sexo no cadastro.");
        assert_eq!(
            falta(&com(Quem { idade: None, ..ELE }), "gasto_dia"),
            "Falta a data de nascimento no cadastro."
        );
        let f = com(Quem { sexo: Some(Sexo::Intersexo), ..ELE });
        assert!(falta(&f, "gordura_3").contains("só tem versão"));
        perto(&f, "imc", 22.9);
        assert_eq!(falta(&com(ELE), "gordura_7"), "Preencha axilar média e subescapular.");

        // Dobra demais: a curva passaria do que o estudo mediu, e depois voltaria a cair.
        for (d, q) in [(40, ELE), (90, ELE), (1, ELA), (70, ELA), (95, ELA)] {
            let v = json!({ "peitoral": d, "abdominal": d, "coxa": d, "triceps": d, "suprailiaca": d });
            let t = falta(&conta("antropometria", v, q), "gordura_3");
            assert!(t.starts_with("O estudo só mediu"), "{d}: {t}");
        }
    }

    #[test]
    fn o_exemplo_do_manual_do_phq() {
        // Manual, tabela 3: 3 respostas de 1, 2 de 2 e 3 de 3 somam 16.
        let v = json!({ "p1": 1, "p2": 1, "p3": 1, "p4": 2, "p5": 2, "p6": 3, "p7": 3, "p8": 3, "p9": 0, "dificuldade": 3 });
        let f = conta("phq9", v, Quem::default());
        assert_eq!(f.contas["soma"], 16);
        assert_eq!(f.contas["faixa"], "Moderadamente grave, de 15 a 19");
        let f = conta("phq9", json!({ "p1": 1 }), Quem::default());
        assert_eq!(falta(&f, "soma"), "Faltam 8 respostas.");
        assert!(f.contas.is_empty());
    }

    #[test]
    fn faixas_publicadas() {
        for (s, phq, gad) in [
            (0, "Mínima, de 0 a 4", "Mínima, de 0 a 4"),
            (4, "Mínima, de 0 a 4", "Mínima, de 0 a 4"),
            (5, "Leve, de 5 a 9", "Leve, de 5 a 9"),
            (10, "Moderada, de 10 a 14", "Moderada, de 10 a 14"),
            (15, "Moderadamente grave, de 15 a 19", "Grave, de 15 a 21"),
            (20, "Grave, de 20 a 27", "Grave, de 15 a 21"),
        ] {
            assert_eq!((faixa(false, s).as_str(), faixa(true, s).as_str()), (phq, gad), "{s}");
        }
        let v = json!({ "p1": 3, "p2": 3, "p3": 3, "p4": 3, "p5": 3, "p6": 3, "p7": 3 });
        assert_eq!(conta("gad7", v, Quem::default()).contas["soma"], 21);
    }

    #[test]
    fn toda_conta_da_ficha_existe() {
        for f in crate::fichas::FICHAS {
            let r = faz(f, &Map::new(), ELE);
            assert_eq!(r.faltou.len(), f.contas.len());
            assert!(r.faltou.values().all(|t| t != "Esta conta não existe."), "{}", f.id);
        }
    }
}
