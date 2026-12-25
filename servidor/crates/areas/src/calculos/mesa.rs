//! O que a conta tem na mão: cada número com a origem e o dia. O que a pessoa troca na tela passa por cima do que veio
//! da ficha, e o que falta aparece com nome. Nada vira zero.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value};
use time::Date;

use crate::fichas::{arredonda, dia_de, escrito};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Numero,
    Dia,
    Sexo,
    /// Por qual data se contam as semanas: `dum` ou `us`.
    Base,
}

/// Um número que se pode trocar na tela. `min` e `max` pegam erro de digitação: não dizem o que é normal.
#[derive(Debug, Serialize, Clone, Copy)]
pub struct Campo {
    pub id: &'static str,
    pub nome: &'static str,
    pub tipo: Tipo,
    pub unidade: Option<&'static str>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub casas: u8,
    /// A ficha onde ele mora, para quem quiser guardar o que digitou.
    pub ficha: Option<&'static str>,
}

const fn n(
    id: &'static str,
    nome: &'static str,
    unidade: &'static str,
    faixa: (f64, f64),
    casas: u8,
) -> Campo {
    Campo {
        id,
        nome,
        tipo: Tipo::Numero,
        unidade: Some(unidade),
        min: Some(faixa.0),
        max: Some(faixa.1),
        casas,
        ficha: None,
    }
}
const fn outro(id: &'static str, nome: &'static str, tipo: Tipo) -> Campo {
    Campo { id, nome, tipo, unidade: None, min: None, max: None, casas: 0, ficha: None }
}
const fn em(ficha: &'static str, c: Campo) -> Campo {
    Campo { ficha: Some(ficha), ..c }
}

/// De gente que tem ficha de medidas na própria área.
const DE_GENTE: &[Campo] = &[
    em("antropometria", n("peso", "Peso", "kg", (0.3, 500.0), 2)),
    em("antropometria", n("altura", "Altura", "cm", (30.0, 260.0), 1)),
];
const DE_BICHO: &[Campo] = &[em("sinais_animal", n("peso", "Peso", "kg", (0.005, 2000.0), 3))];
const COMUNS: &[Campo] = &[
    n("peso", "Peso", "kg", (0.3, 500.0), 2),
    n("altura", "Altura", "cm", (30.0, 260.0), 1),
    n("idade", "Idade", "anos", (0.0, 120.0), 0),
    outro("sexo", "Sexo", Tipo::Sexo),
    n("creatinina", "Creatinina", "mg/dL", (0.1, 30.0), 2),
    n("distancia", "Distância andada", "m", (1.0, 1500.0), 0),
    em("gestacao", outro("dum", "Última menstruação", Tipo::Dia)),
    em("gestacao", outro("us_dia", "Dia do ultrassom", Tipo::Dia)),
    em("gestacao", n("us_semanas", "Semanas no ultrassom", "semanas", (4.0, 42.0), 0)),
    em("gestacao", n("us_dias", "Dias no ultrassom", "dias", (0.0, 6.0), 0)),
    outro("base", "Contar por", Tipo::Base),
];

pub fn campo(area: &str, id: &str) -> Option<&'static Campo> {
    let dela = match area {
        "medica" | "nutricao" => DE_GENTE,
        "veterinaria" => DE_BICHO,
        _ => &[],
    };
    dela.iter().chain(COMUNS).find(|c| c.id == id)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    N(f64),
    D(Date),
    T(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum De {
    Cadastro,
    Ficha,
    Exame,
    /// Digitado agora, na tela ou no texto. Só vale para esta conta até alguém guardar.
    Agora,
}

#[derive(Debug, Clone)]
pub struct Dado {
    pub valor: Valor,
    pub de: De,
    pub em: Option<Date>,
}

#[derive(Debug, Clone, Copy)]
pub struct Creatinina {
    pub em: Date,
    pub mg_dl: f64,
}

pub struct Mesa {
    pub area: &'static str,
    pub hoje: Date,
    pub nasceu: Option<Date>,
    /// `intersexo` não serve para fórmula que só tem duas versões: quem atende escolhe qual usar.
    pub intersexo: bool,
    pub especie: Option<String>,
    pub dados: HashMap<&'static str, Dado>,
    /// Todas as creatininas do sangue, da mais antiga à mais nova.
    pub creatininas: Vec<Creatinina>,
    /// O exame existe, mas o número não diz a unidade.
    pub sem_unidade: Option<Date>,
}

impl Mesa {
    pub fn nova(area: &'static str, hoje: Date) -> Self {
        Self {
            area,
            hoje,
            nasceu: None,
            intersexo: false,
            especie: None,
            dados: HashMap::new(),
            creatininas: vec![],
            sem_unidade: None,
        }
    }

    pub fn poe(&mut self, id: &'static str, valor: Valor, de: De, em: Option<Date>) {
        self.dados.insert(id, Dado { valor, de, em });
    }

    /// Em anos completos, no dia dito. A digitada vale quando o cadastro não tem o nascimento.
    pub fn idade(&self, dia: Date) -> Option<u16> {
        self.nasceu.filter(|n| *n <= dia).map(|n| ::papel::idade(n, dia)).or_else(|| {
            match self.dados.get("idade")?.valor {
                // Conferida de 0 a 120.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Valor::N(v) => Some(v as u16),
                _ => None,
            }
        })
    }

    pub fn numero(&self, id: &str) -> Option<f64> {
        match self.dados.get(id)?.valor {
            Valor::N(v) => Some(v),
            _ => None,
        }
    }
    pub fn dia(&self, id: &str) -> Option<Date> {
        match self.dados.get(id)?.valor {
            Valor::D(d) => Some(d),
            _ => None,
        }
    }
    pub fn palavra(&self, id: &str) -> Option<&'static str> {
        match self.dados.get(id)?.valor {
            Valor::T(t) => Some(t),
            _ => None,
        }
    }

    /// O que a pessoa digitou passa por cima do que veio da ficha. Vazio tira. Fora da faixa não entra e sai em `fora`,
    /// com o motivo: quem está no meio da digitação ainda não errou.
    pub fn troca(&mut self, v: &Map<String, Value>) -> Map<String, Value> {
        let mut fora = Map::new();
        for (id, v) in v {
            let Some(c) = campo(self.area, id) else { continue };
            let havia = self.dados.remove(c.id);
            if v.is_null() {
                continue;
            }
            match le(c, v) {
                // Guardado hoje com o mesmo número: é o da ficha, e não precisa ser guardado de novo.
                Ok(valor) => match havia.filter(|d| d.valor == valor && d.em == Some(self.hoje)) {
                    Some(d) => drop(self.dados.insert(c.id, d)),
                    None => self.poe(c.id, valor, De::Agora, None),
                },
                Err(t) => {
                    fora.insert(id.clone(), t.into());
                }
            }
        }
        fora
    }
}

fn le(c: &Campo, v: &Value) -> Result<Valor, String> {
    match c.tipo {
        Tipo::Numero => {
            let mut v = v.as_f64().filter(|v| v.is_finite()).ok_or("Escreva um número.")?;
            // 1,70 é a altura em metros: nenhuma pessoa mede menos de 30 cm nem mais de 2,60 m.
            if c.id == "altura" && (0.3..=2.6).contains(&v) {
                v *= 100.0;
            }
            let v = arredonda(v, c.casas);
            let (min, max) = (c.min.unwrap_or(f64::MIN), c.max.unwrap_or(f64::MAX));
            if v < min || v > max {
                let un = c.unidade.unwrap_or_default();
                return Err(format!("Vai de {} a {} {un}.", escrito(min), escrito(max)));
            }
            Ok(Valor::N(v))
        }
        Tipo::Dia => v
            .as_str()
            .and_then(dia_de)
            .filter(|d| (1900..=2100).contains(&d.year()))
            .map(Valor::D)
            .ok_or_else(|| "Confira a data.".into()),
        Tipo::Sexo => match v.as_str() {
            Some("feminino") => Ok(Valor::T("feminino")),
            Some("masculino") => Ok(Valor::T("masculino")),
            _ => Err("Escolha uma das duas versões.".into()),
        },
        Tipo::Base => match v.as_str() {
            Some("dum") => Ok(Valor::T("dum")),
            Some("us") => Ok(Valor::T("us")),
            _ => Err("Escolha uma das duas datas.".into()),
        },
    }
}

pub fn data(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.day(), u8::from(d.month()), d.year())
}

/// "há 3 meses", para quem lê decidir se o número ainda serve.
pub fn ha(dias: i64) -> String {
    match dias {
        ..=0 => "hoje".into(),
        1 => "ontem".into(),
        2..=59 => format!("há {dias} dias"),
        60..=729 => format!("há {} meses", dias / 30),
        _ => format!("há {} anos", dias / 365),
    }
}

/// Até quantos dias o número passa sem aviso, e até quantos ele ainda entra na conta. É regra da Silvea, e não de
/// diretriz: criança muda depressa, e a altura do adulto quase não muda.
pub fn prazo(id: &str, menor: bool, animal: bool) -> (i64, Option<i64>) {
    match id {
        "peso" if animal => (30, None),
        "peso" if menor => (30, Some(180)),
        "altura" if menor => (90, Some(180)),
        "peso" => (180, None),
        "altura" => (1825, None),
        "creatinina" => (90, None),
        _ => (i64::MAX, None),
    }
}

/// `creatinina` do sangue, em mg/dL. A da urina, a depuração e a relação com a proteína são outros exames.
pub fn creatinina(exame: &str, item: &str) -> bool {
    const OUTRA: &[&str] = &[
        "urin", "clear", "depura", "24", "rela", "razão", "razao", "/", "albumin", "prote", "estimad",
        "filtra",
    ];
    let item = item.to_lowercase();
    item.contains("creatinina")
        && !OUTRA.iter().any(|x| item.contains(x))
        && !exame.to_lowercase().contains("urin")
}

/// Em mg/dL, ou nada quando a unidade não é conhecida.
pub fn em_mg_dl(v: f64, unidade: Option<&str>) -> Option<f64> {
    let u: String = unidade?.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let v = match u.as_str() {
        "mg/dl" | "mg%" => v,
        // 88,4 µmol/L é 1 mg/dL. Os dois mis do teclado, e quem escreve com u.
        "µmol/l" | "μmol/l" | "umol/l" | "micromol/l" => v / 88.4,
        _ => return None,
    };
    let v = arredonda(v, 2);
    (0.1..=30.0).contains(&v).then_some(v)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;
    use time::macros::date;

    use super::*;

    #[test]
    fn creatinina_do_sangue_e_so_ela() {
        for (e, i, sim) in [
            ("Função renal", "Creatinina", true),
            ("Exames de sangue", "CREATININA SÉRICA", true),
            ("Exames de 24/11", "Creatinina", true),
            ("Urina de 24 horas", "Creatinina", false),
            ("Rim", "Creatinina urinária", false),
            ("Rim", "Clearance de creatinina", false),
            ("Rim", "Relação albumina/creatinina", false),
            ("Rim", "Ureia", false),
        ] {
            assert_eq!(creatinina(e, i), sim, "{e}: {i}");
        }
        assert_eq!(em_mg_dl(1.234, Some("mg/dL")), Some(1.23));
        assert_eq!(em_mg_dl(88.4, Some("µmol/L")), Some(1.0));
        assert_eq!(em_mg_dl(106.0, Some("umol / L")), Some(1.2));
        assert_eq!(em_mg_dl(1.2, None), None);
        assert_eq!(em_mg_dl(1.2, Some("g/L")), None);
        assert_eq!(em_mg_dl(110.0, Some("mg/dL")), None, "é µmol com a unidade errada");
    }

    #[test]
    fn o_digitado_passa_por_cima_e_o_absurdo_fica_fora() {
        let mut m = Mesa::nova("medica", date!(2026 - 12 - 21));
        m.poe("peso", Valor::N(70.0), De::Ficha, Some(date!(2026 - 12 - 1)));
        m.poe("creatinina", Valor::N(1.0), De::Exame, Some(date!(2026 - 12 - 1)));
        let v = json!({ "peso": 72.5, "altura": 1.7, "creatinina": null, "dum": "2026-02-30", "distancia": 5000, "xis": 1 });
        let fora = m.troca(v.as_object().unwrap());
        assert_eq!((m.numero("peso"), m.numero("altura")), (Some(72.5), Some(170.0)));
        assert_eq!(m.dados["peso"].de, De::Agora);
        // Apagar o campo tira o número da ficha da conta. Não vira zero.
        assert_eq!((m.numero("creatinina"), m.dia("dum")), (None, None));
        assert_eq!(fora["dum"], "Confira a data.");
        assert_eq!(fora["distancia"], "Vai de 1 a 1500 m.");
        assert_eq!(fora.len(), 2);
        // O mesmo número medido hoje continua sendo o da ficha. O de outro dia, não: hoje é medida nova.
        for (em, de) in [(m.hoje, De::Ficha), (date!(2026 - 12 - 1), De::Agora)] {
            m.poe("peso", Valor::N(70.0), De::Ficha, Some(em));
            m.troca(json!({ "peso": 70 }).as_object().unwrap());
            assert_eq!(m.dados["peso"].de, de);
        }
    }

    #[test]
    fn diz_ha_quanto_tempo() {
        for (d, t) in [(0, "hoje"), (1, "ontem"), (45, "há 45 dias"), (210, "há 7 meses"), (800, "há 2 anos")]
        {
            assert_eq!(ha(d), t);
        }
    }
}
