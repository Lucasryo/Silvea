//! Os nutrientes e as contas com eles. Faltar um número é uma resposta, e ela anda junto com a soma.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nutriente {
    Kcal,
    Proteina,
    Carbo,
    Gordura,
    Fibra,
    Colesterol,
    Calcio,
    Magnesio,
    Fosforo,
    Ferro,
    Sodio,
    Potassio,
    Zinco,
    VitaminaC,
}

use Nutriente::{
    Calcio, Carbo, Colesterol, Ferro, Fibra, Fosforo, Gordura, Kcal, Magnesio, Potassio, Proteina, Sodio,
    VitaminaC, Zinco,
};

pub const TODOS: [Nutriente; 14] = [
    Kcal, Proteina, Carbo, Gordura, Fibra, Colesterol, Calcio, Magnesio, Fosforo, Ferro, Sodio, Potassio,
    Zinco, VitaminaC,
];
/// Os três que dizem se uma troca parece com a comida de antes.
pub const MACROS: [Nutriente; 3] = [Proteina, Carbo, Gordura];

impl Nutriente {
    /// Casas que cabem na tela: caloria e a maior parte dos miligramas são inteiros.
    pub fn casas(self) -> i32 {
        match self {
            Proteina | Carbo | Gordura | Fibra | Ferro | Zinco | VitaminaC => 1,
            _ => 0,
        }
    }
    /// O maior número que cabe em 100 gramas: massa não passa de 100 g, e gordura pura fica em 900 kcal.
    pub fn teto(self) -> f64 {
        match self {
            Kcal => 950.0,
            Proteina | Carbo | Gordura | Fibra => 100.0,
            _ => 100_000.0,
        }
    }
}

pub fn arredonda(v: f64, casas: i32) -> f64 {
    let m = 10_f64.powi(casas);
    // Um tantinho a mais: 0,05 guardado como 0,049999 ainda sobe.
    let r = (v * m + v.abs().max(1.0) * 1e-9).round() / m;
    if r == 0.0 { 0.0 } else { r }
}

/// Só tem chave o que alguém mediu.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Valores(pub BTreeMap<Nutriente, f64>);

impl Valores {
    pub fn de(&self, n: Nutriente) -> Option<f64> {
        self.0.get(&n).copied()
    }
    pub fn faltam(&self) -> BTreeSet<Nutriente> {
        TODOS.into_iter().filter(|n| !self.0.contains_key(n)).collect()
    }
    pub fn vezes(&self, k: f64) -> Self {
        Self(self.0.iter().map(|(n, v)| (*n, v * k)).collect())
    }
    pub fn na_tela(&self) -> Self {
        Self(self.0.iter().map(|(n, v)| (*n, arredonda(*v, n.casas()))).collect())
    }
}

/// O que deu para somar, e de que faltou dado em pelo menos um dos alimentos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Soma {
    pub valores: Valores,
    pub sem_dado: BTreeSet<Nutriente>,
}

impl Soma {
    /// Soma `gramas` de algo que tem `por_100g`.
    pub fn junta(&mut self, por_100g: &Valores, sem_dado: &BTreeSet<Nutriente>, gramas: f64) {
        for (n, v) in &por_100g.0 {
            *self.valores.0.entry(*n).or_insert(0.0) += v * gramas / 100.0;
        }
        self.sem_dado.extend(sem_dado);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn v(l: &[(Nutriente, f64)]) -> Valores {
        Valores(l.iter().copied().collect())
    }

    #[test]
    fn soma_o_que_tem_e_diz_o_que_falta() {
        let (arroz, sal) = (v(&[(Kcal, 128.0), (Proteina, 2.5)]), v(&[(Sodio, 39943.0)]));
        let mut s = Soma::default();
        s.junta(&arroz, &arroz.faltam(), 150.0);
        s.junta(&sal, &sal.faltam(), 1.0);
        assert_eq!(s.valores.na_tela(), v(&[(Kcal, 192.0), (Proteina, 3.8), (Sodio, 399.0)]));
        // O sal não tem caloria anotada: a soma é só o que o arroz deu, e avisa.
        assert!(s.sem_dado.contains(&Kcal) && s.sem_dado.contains(&Sodio));
        assert_eq!(s.valores.de(Fibra), None, "nunca zero");
    }

    #[test]
    fn arredonda_para_cima_no_meio() {
        assert_eq!(arredonda(0.05, 1), 0.1);
        assert_eq!(arredonda(1.005, 2), 1.01);
        assert_eq!(arredonda(2.45, 1), 2.5);
        assert_eq!(arredonda(-0.01, 1).to_string(), "0");
    }

    #[test]
    fn os_nomes_sao_os_do_contrato() {
        assert_eq!(serde_json::to_string(&TODOS[..4]).unwrap(), r#"["kcal","proteina","carbo","gordura"]"#);
        assert_eq!(serde_json::to_string(&v(&[(VitaminaC, 1.5)])).unwrap(), r#"{"vitamina_c":1.5}"#);
        assert!(serde_json::from_str::<Valores>(r#"{"acucar":1}"#).is_err());
    }
}
