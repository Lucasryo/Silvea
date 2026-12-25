//! Cada conta, inteira: o que usou, o que falta, o resultado, a faixa que a fonte publica e o que ela não diz. Informa e
//! não indica conduta. Fora de quem o estudo mediu, não sai número: sai o porquê.

use serde::Serialize;
use time::{Date, Duration};

use super::{
    formulas as f,
    mesa::{Campo, Creatinina, De, Mesa, Valor, campo, data, ha, prazo},
};
use crate::{
    comum::dia,
    fichas::{arredonda, escrito},
};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Fonte {
    pub texto: &'static str,
    pub url: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Faixa {
    pub nome: &'static str,
    /// O nome que cabe embaixo da régua.
    pub curto: &'static str,
    /// Os números da faixa, por extenso.
    pub diz: &'static str,
    pub de: f64,
    pub ate: f64,
}
const fn fx(nome: &'static str, curto: &'static str, diz: &'static str, de: f64, ate: f64) -> Faixa {
    Faixa { nome, curto, diz, de, ate }
}

/// A régua: as faixas publicadas em ordem, e em qual delas o resultado cai.
#[derive(Debug, Serialize)]
pub struct Regua {
    pub itens: &'static [Faixa],
    pub em: Option<usize>,
    pub fonte: Fonte,
}

#[derive(Debug, Serialize)]
pub struct Usou {
    #[serde(flatten)]
    pub campo: &'static Campo,
    /// Como volta no pedido: número, `2026-12-21` ou a palavra.
    pub valor: serde_json::Value,
    /// Como se lê, sem a unidade.
    pub texto: String,
    pub de: De,
    #[serde(with = "dia::option")]
    pub em: Option<Date>,
    /// "há 7 meses", quando já passou do prazo de conferir.
    pub velho: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Falta {
    #[serde(flatten)]
    pub campo: &'static Campo,
    /// O que a ficha tem e por que não serviu.
    pub porque: Option<String>,
    /// A conta sai sem ele, e com ele diz mais.
    pub opcional: bool,
}

#[derive(Debug, Serialize)]
pub struct Resultado {
    pub valor: f64,
    pub texto: String,
    pub unidade: &'static str,
}
#[derive(Debug, Serialize)]
pub struct Mais {
    pub nome: &'static str,
    pub texto: String,
}
#[derive(Debug, Serialize)]
pub struct Ponto {
    #[serde(with = "dia")]
    pub em: Date,
    pub v: f64,
}

#[derive(Debug, Serialize)]
pub struct Conta {
    pub id: &'static str,
    pub nome: &'static str,
    /// Qual das fórmulas publicadas foi usada.
    pub metodo: &'static str,
    pub resultado: Option<Resultado>,
    pub mais: Vec<Mais>,
    pub usou: Vec<Usou>,
    pub falta: Vec<Falta>,
    /// Por que não vale para esta pessoa.
    pub nao_vale: Option<String>,
    pub avisos: Vec<String>,
    pub regua: Option<Regua>,
    pub formula: &'static str,
    pub fonte: Fonte,
    pub ressalva: &'static str,
    /// A frase que entra na evolução quando a pessoa quer.
    pub frase: Option<String>,
    pub no_tempo: Vec<Ponto>,
}

/// `72,5` com as casas de verdade: 72, e não 72,0, no que se digita; no resultado, sempre as mesmas casas.
fn com_casas(v: f64, casas: u8) -> String {
    format!("{:.*}", usize::from(casas), arredonda(v, casas)).replace('.', ",")
}

fn conta(id: &'static str, nome: &'static str, metodo: &'static str) -> Conta {
    Conta {
        id,
        nome,
        metodo,
        resultado: None,
        mais: vec![],
        usou: vec![],
        falta: vec![],
        nao_vale: None,
        avisos: vec![],
        regua: None,
        formula: "",
        fonte: Fonte { texto: "", url: "" },
        ressalva: "",
        frase: None,
        no_tempo: vec![],
    }
}

impl Conta {
    fn falta_um(&mut self, m: &Mesa, id: &str, porque: Option<String>) {
        if let Some(campo) = campo(m.area, id) {
            self.falta.push(Falta { campo, porque, opcional: false });
        }
    }

    fn usa(&mut self, m: &Mesa, id: &str) {
        let (Some(d), Some(campo)) = (m.dados.get(id), campo(m.area, id)) else { return };
        let (valor, texto) = match &d.valor {
            Valor::N(v) => (serde_json::json!(v), escrito(*v)),
            Valor::D(x) => (x.to_string().into(), data(*x)),
            Valor::T(t) => (
                (*t).into(),
                match *t {
                    "feminino" => "Mulher",
                    "masculino" => "Homem",
                    "us" => "Ultrassom",
                    _ => "Última menstruação",
                }
                .into(),
            ),
        };
        let dias = d.em.map_or(0, |e| (m.hoje - e).whole_days());
        let (avisa, _) = prazo(id, m.menor(), m.area == "veterinaria");
        let velho = (dias > avisa).then(|| ha(dias));
        self.usou.push(Usou { campo, valor, texto, de: d.de, em: d.em, velho });
    }

    /// O número, já anotado como usado. Sem ele, ou velho demais para uma criança, anota que falta.
    fn numero(&mut self, m: &Mesa, id: &str) -> Option<f64> {
        let v = m.numero(id);
        let d = m.dados.get(id);
        let (_, limite) = prazo(id, m.menor(), m.area == "veterinaria");
        let dias = d.and_then(|d| d.em).map_or(0, |e| (m.hoje - e).whole_days());
        if let Some(v) = v.filter(|_| limite.is_some_and(|l| dias > l)) {
            let un = campo(m.area, id).and_then(|c| c.unidade).unwrap_or_default();
            let porque = format!(
                "A última medida é {} {un}, {}. Criança muda depressa: meça de novo.",
                escrito(v),
                ha(dias)
            );
            self.falta_um(m, id, Some(porque));
            return None;
        }
        if v.is_some() {
            self.usa(m, id);
        } else {
            let porque = (id == "creatinina").then(|| {
                m.sem_unidade.map(|d| format!("O exame de {} não diz a unidade. Escreva em mg/dL.", data(d)))
            });
            self.falta_um(m, id, porque.flatten());
        }
        v
    }

    fn idade(&mut self, m: &Mesa, dia: Date) -> Option<u16> {
        let i = m.idade(dia);
        match (i, campo(m.area, "idade")) {
            (Some(i), Some(c)) => {
                let digitada = m.dados.contains_key("idade") && m.nasceu.is_none();
                self.usou.push(Usou {
                    campo: c,
                    valor: i.into(),
                    texto: i.to_string(),
                    de: if digitada { De::Agora } else { De::Cadastro },
                    em: (dia != m.hoje && !digitada).then_some(dia),
                    velho: None,
                });
            }
            _ => self.falta_um(m, "idade", Some("O cadastro não tem a data de nascimento.".into())),
        }
        i
    }

    /// `true` na mulher.
    fn mulher(&mut self, m: &Mesa) -> Option<bool> {
        let s = m.palavra("sexo");
        if s.is_some() {
            self.usa(m, "sexo");
        } else {
            let porque = if m.intersexo {
                "A fórmula publicada só tem versão para homem e para mulher. Escolha qual usar."
            } else {
                "O cadastro não diz. Escolha a versão da fórmula."
            };
            self.falta_um(m, "sexo", Some(porque.into()));
        }
        s.map(|s| s == "feminino")
    }

    fn da(&mut self, v: f64, casas: u8, unidade: &'static str) -> f64 {
        let v = arredonda(v, casas);
        self.resultado = Some(Resultado { valor: v, texto: com_casas(v, casas), unidade });
        v
    }

    /// A faixa em que o número escrito cai. É o arredondado: o que a pessoa lê é o que a régua mostra.
    fn mede(&mut self, itens: &'static [Faixa], v: f64, fonte: Fonte) -> Option<&'static Faixa> {
        let em = itens.iter().position(|x| v < x.ate).or(itens.len().checked_sub(1));
        self.regua = Some(Regua { itens, em, fonte });
        em.map(|i| &itens[i])
    }

    /// Os números que entraram, para a frase dizer de onde saiu.
    fn com(&self, ids: &[&str]) -> String {
        let l: Vec<String> = self
            .usou
            .iter()
            .filter(|u| ids.contains(&u.campo.id))
            .map(|u| {
                let un = u.campo.unidade.map(|u| format!(" {u}")).unwrap_or_default();
                let em = u.em.map(|d| format!(" de {}", data(d))).unwrap_or_default();
                format!("{} {}{un}{em}", u.campo.nome.to_lowercase(), u.texto)
            })
            .collect();
        l.join(", ")
    }
}

impl Mesa {
    fn menor(&self) -> bool {
        self.area != "veterinaria" && self.idade(self.hoje).is_some_and(|i| i < 20)
    }

    /// O primeiro dia que conta as semanas, pela data que a pessoa escolheu: a menstruação, ou o ultrassom voltando os
    /// dias que ele deu.
    fn pelo_us(&self) -> Option<Date> {
        let (dia, sem) = (self.dia("us_dia")?, self.numero("us_semanas")?);
        let dias = sem * 7.0 + self.numero("us_dias").unwrap_or(0.0);
        // Até 42 semanas e 6 dias: cabe.
        #[allow(clippy::cast_possible_truncation)]
        dia.checked_sub(Duration::days(dias as i64))
    }
    fn comeco(&self) -> Option<Date> {
        let (dum, us) = (self.dia("dum"), self.pelo_us());
        if self.palavra("base") == Some("us") { us.or(dum) } else { dum.or(us) }
    }

    /// Há uma gestação andando na ficha. Passadas 44 semanas sem o fim escrito, a data é antiga e não se supõe nada.
    fn gestante(&self) -> bool {
        self.comeco().is_some_and(|d| (0..308).contains(&(self.hoje - d).whole_days()))
    }
}

const NA_GESTACAO: &str = "A ficha tem uma gestação andando, e esta fórmula não foi feita para ela. \
    Se já terminou, escreva o dia na conta Idade gestacional.";

const OMS_IMC: Fonte = Fonte {
    texto: "Organização Mundial da Saúde, Obesity and overweight",
    url: "https://www.who.int/news-room/fact-sheets/detail/obesity-and-overweight",
};
const MS_IDOSO: Fonte = Fonte {
    texto: "Ministério da Saúde, Cadernos de Atenção Básica 38, 2014, quadro 3",
    url: "https://goias.gov.br/saude/wp-content/uploads/sites/34/2012/12/caderno_38-533.pdf",
};
const IMC_ADULTO: &[Faixa] = &[
    fx("Abaixo do peso", "Abaixo", "menos de 18,5", 15.0, 18.5),
    fx("Peso normal", "Normal", "18,5 a 24,9", 18.5, 25.0),
    fx("Sobrepeso", "Sobrepeso", "25 a 29,9", 25.0, 30.0),
    fx("Obesidade grau 1", "Grau 1", "30 a 34,9", 30.0, 35.0),
    fx("Obesidade grau 2", "Grau 2", "35 a 39,9", 35.0, 40.0),
    fx("Obesidade grau 3", "Grau 3", "40 ou mais", 40.0, 45.0),
];
const IMC_IDOSO: &[Faixa] = &[
    fx("Baixo peso", "Baixo", "menos de 22", 15.0, 22.0),
    fx("Eutrófico", "Eutrófico", "22 a 26,9", 22.0, 27.0),
    fx("Sobrepeso", "Sobrepeso", "27 ou mais", 27.0, 45.0),
];

fn imc(m: &Mesa) -> Conta {
    let mut c = conta("imc", "IMC", "Índice de massa corporal");
    c.formula = "Peso em kg dividido pela altura em metros, ao quadrado";
    c.fonte = OMS_IMC;
    c.ressalva = "Não separa gordura de músculo, e a faixa não diz nada sozinha.";
    let (Some(p), Some(a)) = (c.numero(m, "peso"), c.numero(m, "altura")) else { return c };
    let idade = c.idade(m, m.hoje);
    let v = c.da(f::imc(p, a), 1, "kg/m²");
    let faixa = match idade {
        _ if m.gestante() => {
            c.avisos.push("Há uma gestação na ficha: a faixa do adulto não vale nela.".into());
            None
        }
        None => None,
        Some(..20) => {
            c.avisos.push(
                "Até os 19 anos a faixa é a da curva da OMS para a idade, que ainda não está na Silvea."
                    .into(),
            );
            None
        }
        Some(20..60) => c.mede(IMC_ADULTO, v, OMS_IMC),
        Some(_) => c.mede(IMC_IDOSO, v, MS_IDOSO),
    };
    let usado = c.com(&["peso", "altura"]);
    let diz = faixa.map(|x| {
        let de = if idade >= Some(60) { "do Ministério da Saúde para 60 anos ou mais" } else { "da OMS" };
        format!(" Faixa {de}: {}, {}.", x.nome.to_lowercase(), x.diz)
    });
    c.frase = Some(format!("IMC {} kg/m² ({usado}).{}", com_casas(v, 1), diz.unwrap_or_default()));
    c
}

fn superficie(m: &Mesa) -> Conta {
    let mut c = conta("superficie", "Superfície corporal", "Mosteller");
    c.formula = "Raiz quadrada de peso em kg vezes altura em cm, dividido por 3.600";
    c.fonte = Fonte {
        texto: "Mosteller, New England Journal of Medicine, 1987, 317, 1098",
        url: "https://pubmed.ncbi.nlm.nih.gov/3657876/",
    };
    c.ressalva = "Outras fórmulas dão números um pouco diferentes. Use a que o protocolo pedir.";
    if let (Some(p), Some(a)) = (c.numero(m, "peso"), c.numero(m, "altura")) {
        let v = c.da(f::superficie(p, a), 2, "m²");
        let usado = c.com(&["peso", "altura"]);
        c.frase = Some(format!("Superfície corporal {} m², por Mosteller ({usado}).", com_casas(v, 2)));
    }
    c
}

const KDIGO: Fonte = Fonte {
    texto: "KDIGO 2024, Clinical Practice Guideline for Chronic Kidney Disease",
    url: "https://doi.org/10.1016/j.kint.2023.10.018",
};
const TFG: &[Faixa] = &[
    fx("G5", "G5", "menos de 15", 0.0, 15.0),
    fx("G4", "G4", "15 a 29", 15.0, 30.0),
    fx("G3b", "G3b", "30 a 44", 30.0, 45.0),
    fx("G3a", "G3a", "45 a 59", 45.0, 60.0),
    fx("G2", "G2", "60 a 89", 60.0, 90.0),
    fx("G1", "G1", "90 ou mais", 90.0, 120.0),
];
const TFG_UN: &str = "mL/min/1,73 m²";

/// Só o adulto tem a linha no tempo: na criança cada ponto pediria a altura daquele dia.
fn filtracao_no_tempo(m: &Mesa, mulher: bool) -> Vec<Ponto> {
    let mut sai: Vec<Ponto> = m
        .creatininas
        .iter()
        .filter_map(|Creatinina { em, mg_dl }| {
            let i = m.idade(*em).filter(|i| *i >= 18)?;
            Some(Ponto { em: *em, v: arredonda(f::ckd_epi_2021(*mg_dl, f64::from(i), mulher), 0) })
        })
        .collect();
    sai.drain(..sai.len().saturating_sub(24));
    sai
}

fn filtracao(m: &Mesa) -> Conta {
    let mut c = conta("filtracao", "Filtração do rim", "CKD-EPI 2021, sem raça");
    // A idade é a do dia do exame, como o laboratório faz.
    let dia = m.dados.get("creatinina").and_then(|d| d.em).unwrap_or(m.hoje);
    let crianca = m.idade(dia).is_some_and(|i| i < 18);
    if crianca {
        c.metodo = "Schwartz de 2009, para criança";
        c.formula = "0,413 vezes a altura em cm, dividido pela creatinina em mg/dL";
        c.fonte = Fonte {
            texto: "Schwartz e outros, Journal of the American Society of Nephrology, 2009, 20, 629",
            url: "https://doi.org/10.1681/ASN.2008030287",
        };
        c.ressalva = "O estudo mediu crianças de 1 a 16 anos com doença do rim. Pede creatinina por método enzimático.";
    } else {
        c.formula = "142 x (creatinina/k)^a ou ^-1,2 x 0,9938^idade, e x 1,012 na mulher. k é 0,7 na mulher e 0,9 no \
                     homem; a é -0,241 e -0,302";
        c.fonte = Fonte {
            texto: "Inker e outros, New England Journal of Medicine, 2021, 385, 1737",
            url: "https://doi.org/10.1056/NEJMoa2102953",
        };
        c.ressalva = "Erra quando a creatinina está mudando depressa e em quem tem muito ou pouco músculo. Doença renal \
                      crônica pede mais de 3 meses, e G1 e G2 sozinhas não são doença.";
    }
    if m.gestante() {
        c.nao_vale = Some(NA_GESTACAO.into());
        return c;
    }
    let cr = c.numero(m, "creatinina");
    let Some(idade) = c.idade(m, dia) else {
        return c;
    };
    let v = if crianca {
        if !(1..=16).contains(&idade) {
            c.nao_vale = Some(
                "O estudo da fórmula de criança mediu de 1 a 16 anos, e a do adulto começa aos 18.".into(),
            );
            return c;
        }
        let (Some(cr), Some(a)) = (cr, c.numero(m, "altura")) else { return c };
        f::schwartz_2009(a, cr)
    } else {
        let mulher = c.mulher(m);
        let (Some(cr), Some(mulher)) = (cr, mulher) else { return c };
        if m.dados.get("creatinina").is_some_and(|d| d.de == De::Exame) {
            c.no_tempo = filtracao_no_tempo(m, mulher);
        }
        f::ckd_epi_2021(cr, f64::from(idade), mulher)
    };
    let v = c.da(v, 0, TFG_UN);
    // Antes dos 2 anos o rim ainda amadurece, e a faixa do adulto não vale.
    let faixa = if idade >= 2 { c.mede(TFG, v, KDIGO) } else { None };
    let usado = c.com(&["creatinina", "altura"]);
    let nome = if crianca { "Schwartz de 2009" } else { "CKD-EPI 2021" };
    let diz = faixa.map(|x| format!(" Categoria {} da KDIGO, {}.", x.nome, x.diz)).unwrap_or_default();
    c.frase = Some(format!(
        "Filtração glomerular estimada {} {TFG_UN}, por {nome} ({usado}).{diz}",
        com_casas(v, 0)
    ));
    c
}

fn depuracao(m: &Mesa) -> Conta {
    let mut c = conta("depuracao", "Depuração de creatinina", "Cockcroft e Gault");
    c.formula = "(140 - idade) x peso em kg, dividido por 72 x creatinina em mg/dL, e x 0,85 na mulher";
    c.fonte =
        Fonte { texto: "Cockcroft e Gault, Nephron, 1976, 16, 31", url: "https://doi.org/10.1159/000180580" };
    c.ressalva = "Usa o peso como está aqui e não corrige pela superfície: não se compara com a filtração. A bula diz \
                  qual das duas contas o remédio pede.";
    if m.gestante() {
        c.nao_vale = Some(NA_GESTACAO.into());
        return c;
    }
    let cr = c.numero(m, "creatinina");
    let p = c.numero(m, "peso");
    let Some(idade) = c.idade(m, m.hoje) else {
        return c;
    };
    if !(18..=110).contains(&idade) {
        c.nao_vale = Some("A fórmula é do adulto: vale a partir dos 18 anos.".into());
        return c;
    }
    let mulher = c.mulher(m);
    if let (Some(cr), Some(p), Some(mulher)) = (cr, p, mulher) {
        let v = c.da(f::cockcroft_gault(f64::from(idade), p, cr, mulher), 0, "mL/min");
        let usado = c.com(&["creatinina", "peso"]);
        c.frase = Some(format!(
            "Depuração de creatinina {} mL/min, por Cockcroft e Gault ({usado}).",
            com_casas(v, 0)
        ));
    }
    c
}

const ACOG: Fonte = Fonte {
    texto: "ACOG, Committee Opinion 700, Methods for Estimating the Due Date, 2017",
    url: "https://doi.org/10.1097/AOG.0000000000002046",
};
const TRIMESTRES: &[Faixa] = &[
    fx("Primeiro trimestre", "Primeiro", "até 13 semanas e 6 dias", 0.0, 14.0),
    fx("Segundo trimestre", "Segundo", "14 semanas a 27 semanas e 6 dias", 14.0, 28.0),
    fx("Terceiro trimestre", "Terceiro", "28 semanas em diante", 28.0, 42.0),
];

fn semanas(dias: i64) -> String {
    let (s, d) = (dias / 7, dias % 7);
    let s = if s == 1 { "1 semana".into() } else { format!("{s} semanas") };
    match d {
        0 => s,
        1 => format!("{s} e 1 dia"),
        _ => format!("{s} e {d} dias"),
    }
}

/// De quantos dias em diante a diferença entre as duas datas faz a ACOG ficar com o ultrassom.
fn limite_da_acog(dias_pela_dum: i64) -> i64 {
    match dias_pela_dum {
        ..63 => 5,
        63..112 => 7,
        112..154 => 10,
        154..196 => 14,
        _ => 21,
    }
}

fn gestacao(m: &Mesa) -> Conta {
    let mut c = conta("gestacao", "Idade gestacional", "Pela data, até hoje");
    c.formula = "Os dias desde o começo da última menstruação. O parto provável é 280 dias depois dela. No ultrassom, o \
                 começo é o dia do exame menos o que ele deu";
    c.fonte = ACOG;
    c.ressalva = "Conta com ciclo de 28 dias. Quem decide a data que vale é você.";
    let (dum, us) = (m.dia("dum"), m.pelo_us());
    let (tem_us, pelo_us) = (m.dia("us_dia").is_some() || m.numero("us_semanas").is_some(), us.is_some());
    if dum.is_some() || !tem_us {
        if dum.is_some() { c.usa(m, "dum") } else { c.falta_um(m, "dum", None) }
    }
    for id in ["us_dia", "us_semanas", "us_dias"] {
        if m.dados.contains_key(id) {
            c.usa(m, id);
        } else if let Some(campo) = campo(m.area, id).filter(|_| id != "us_dias" || tem_us) {
            c.falta.push(Falta {
                campo,
                porque: None,
                opcional: dum.is_some() || id == "us_dias" || !tem_us,
            });
        }
    }
    let Some(comeco) = m.comeco() else { return c };
    let dias = (m.hoje - comeco).whole_days();
    if dias < 0 || m.dia("us_dia").is_some_and(|d| d > m.hoje) {
        c.nao_vale = Some("A data é depois de hoje. Confira.".into());
        return c;
    }
    if dias >= 308 {
        c.nao_vale = Some(format!("Já se passaram {}. Confira a data.", semanas(dias)));
        return c;
    }
    if dum.is_some() && pelo_us {
        // Só há o que escolher quando existem as duas.
        if m.dados.contains_key("base") {
            c.usa(m, "base");
        } else if let Some(campo) = campo(m.area, "base") {
            c.usou.push(Usou {
                campo,
                valor: "dum".into(),
                texto: "Última menstruação".into(),
                de: De::Agora,
                em: None,
                velho: None,
            });
        }
    }
    let por_us = us.is_some() && (dum.is_none() || m.palavra("base") == Some("us"));
    #[allow(clippy::cast_precision_loss)]
    let em_semanas = dias as f64 / 7.0;
    c.resultado = Some(Resultado { valor: em_semanas, texto: semanas(dias), unidade: "" });
    c.metodo = if por_us { "Pelo ultrassom" } else { "Pela última menstruação" };
    c.mede(TRIMESTRES, em_semanas, ACOG);
    let parto = comeco + Duration::days(280);
    c.mais.push(Mais { nome: "Parto provável", texto: data(parto) });
    if let (Some(dum), Some(us)) = (dum, us) {
        let outra = if por_us { dum } else { us };
        let nome = if por_us { "Pela menstruação" } else { "Pelo ultrassom" };
        let d = (m.hoje - outra).whole_days();
        if d >= 0 {
            c.mais.push(Mais {
                nome,
                texto: format!("{}, parto em {}", semanas(d), data(outra + Duration::days(280))),
            });
        }
        let dif = (dum - us).whole_days().abs();
        let no_exame = m.dia("us_dia").map_or(0, |d| (d - dum).whole_days());
        let l = limite_da_acog(no_exame);
        if dif > l {
            c.avisos.push(format!(
                "As duas datas diferem {dif} dias. Com esse tempo de gestação, a ACOG fica com o ultrassom quando passa \
                 de {l}. Escolha por qual contar."
            ));
        } else if dif > 0 {
            let s = if dif == 1 { "" } else { "s" };
            c.mais.push(Mais {
                nome: "Diferença entre as duas",
                texto: format!("{dif} dia{s}. A ACOG só troca acima de {l}"),
            });
        }
    }
    let origem = match (por_us, m.dia("us_dia"), dum) {
        (true, Some(d), _) => format!("pelo ultrassom de {}", data(d)),
        (_, _, Some(d)) => format!("pela última menstruação em {}", data(d)),
        _ => String::new(),
    };
    c.frase =
        Some(format!("Idade gestacional {}, {origem}. Parto provável em {}.", semanas(dias), data(parto)));
    c
}

fn gasto_da_crianca(m: &Mesa) -> Conta {
    let mut c = conta("gasto_crianca", "Energia do dia, de 1 a 17 anos", "FAO, OMS e UNU, 2001");
    c.formula = "Menino: 310,2 + 63,3 x peso - 0,263 x peso². Menina: 263,4 + 65,3 x peso - 0,454 x peso². Mais 1% do \
                 crescimento, e menos 7% antes dos 2 anos";
    c.fonte = Fonte {
        texto: "FAO, OMS e UNU, Human energy requirements, 2001, capítulo 4",
        url: "https://www.fao.org/4/y5686e/y5686e06.htm",
    };
    c.ressalva = "É a média de crianças com atividade habitual e peso adequado. Não é meta de dieta.";
    let p = c.numero(m, "peso");
    let Some(idade) = c.idade(m, m.hoje) else {
        return c;
    };
    if !(1..=17).contains(&idade) {
        c.nao_vale = Some("A tabela vai de 1 a 17 anos. Do adulto, a conta está em Medidas.".into());
        return c;
    }
    let mulher = c.mulher(m);
    if let (Some(p), Some(menina)) = (p, mulher) {
        // A equação é uma parábola: dali para cima, mais peso daria menos energia, até ficar abaixo de zero.
        let topo = if menina { 71.0 } else { 120.0 };
        if p > topo {
            c.nao_vale = Some(format!(
                "O estudo mediu crianças de peso adequado, e acima de {} kg a fórmula perde o sentido.",
                com_casas(topo, 0)
            ));
            return c;
        }
        let v = c.da(f::gasto_da_crianca(p, idade, menina), 0, "kcal por dia");
        if idade >= 6 {
            c.mais
                .push(Mais { nome: "Com atividade leve", texto: format!("{} kcal", com_casas(v * 0.85, 0)) });
            c.mais.push(Mais {
                nome: "Com atividade intensa",
                texto: format!("{} kcal", com_casas(v * 1.15, 0)),
            });
        }
        let usado = c.com(&["peso"]);
        c.frase = Some(format!(
            "Necessidade média de energia {} kcal por dia, pela FAO, OMS e UNU de 2001 ({usado}).",
            com_casas(v, 0)
        ));
    }
    c
}

fn caminhada(m: &Mesa) -> Conta {
    let mut c = conta("caminhada", "Caminhada de 6 minutos", "Britto e outros, equação 1");
    c.formula = "890,46 - 6,11 x idade + 0,0345 x idade² + 48,87 no homem - 4,87 x IMC";
    c.fonte = Fonte {
        texto: "Britto e outros, Brazilian Journal of Physical Therapy, 2013, 17, 556",
        url: "https://doi.org/10.1590/S1413-35552012005000122",
    };
    c.ressalva = "Previsto para brasileiros sem doença. O estudo não publica um limite do normal, e o previsto erra 77 m \
                  para mais ou para menos.";
    let Some(idade) = c.idade(m, m.hoje) else {
        c.numero(m, "peso");
        c.numero(m, "altura");
        c.mulher(m);
        return c;
    };
    if !(19..=79).contains(&idade) {
        c.nao_vale = Some("O estudo mediu pessoas de 19 a 79 anos.".into());
        return c;
    }
    let mulher = c.mulher(m);
    let (p, a) = (c.numero(m, "peso"), c.numero(m, "altura"));
    let (Some(p), Some(a), Some(mulher)) = (p, a, mulher) else { return c };
    let imc = f::imc(p, a);
    if !(18.0..=40.0).contains(&imc) {
        c.nao_vale = Some(format!("O IMC é {}, e o estudo mediu de 18 a 40.", com_casas(imc, 1)));
        return c;
    }
    let v = c.da(f::caminhada(f64::from(idade), imc, !mulher), 0, "m previstos");
    let mut andou = String::new();
    if let Some(d) = m.numero("distancia") {
        c.usa(m, "distancia");
        let pc = com_casas(d / v * 100.0, 0);
        c.mais.push(Mais { nome: "Andou", texto: format!("{} m, {pc}% do previsto", escrito(d)) });
        andou = format!("andou {} m, {pc}% do previsto. ", escrito(d));
    } else if let Some(campo) = campo(m.area, "distancia") {
        c.falta.push(Falta { campo, porque: None, opcional: true });
    }
    let usado = c.com(&["idade", "peso", "altura"]);
    c.frase = Some(format!(
        "Caminhada de 6 minutos: {andou}Previsto {} m, por Britto e outros, 2013 ({usado}).",
        com_casas(v, 0)
    ));
    c
}

fn frequencia(m: &Mesa) -> Conta {
    let mut c = conta("frequencia", "Batimentos no exercício", "Porcentagem do máximo pela idade");
    c.formula = "O máximo é 220 menos a idade. Moderado é 64% a 76% dele, e intenso é 77% a 93%";
    c.fonte = Fonte {
        texto: "CDC, Target Heart Rate and Estimated Maximum Heart Rate",
        url: "https://www.cdc.gov/physicalactivity/basics/measuring/heartrate.htm",
    };
    c.ressalva = "O máximo de cada pessoa varia muito em volta deste. Não serve para quem toma remédio que segura os \
                  batimentos, nem no lugar do teste de esforço.";
    let Some(idade) = c.idade(m, m.hoje) else {
        return c;
    };
    if !(18..=90).contains(&idade) {
        c.nao_vale = Some("A conta é do adulto, de 18 a 90 anos.".into());
        return c;
    }
    let maximo = 220.0 - f64::from(idade);
    let de = |a: f64, b: f64| format!("{} a {}", com_casas(maximo * a, 0), com_casas(maximo * b, 0));
    let (moderado, intenso) = (de(0.64, 0.76), de(0.77, 0.93));
    c.resultado = Some(Resultado {
        valor: arredonda(maximo * 0.64, 0),
        texto: moderado.clone(),
        unidade: "por minuto, no moderado",
    });
    c.mais.push(Mais { nome: "No intenso", texto: format!("{intenso} por minuto") });
    c.mais.push(Mais { nome: "Máximo pela idade", texto: format!("{} por minuto", com_casas(maximo, 0)) });
    c.frase = Some(format!(
        "Batimentos no exercício pela idade ({idade} anos), pelo CDC: moderado {moderado} por minuto, intenso {intenso}."
    ));
    c
}

/// O K da tabela e o peso até onde ela faz sentido.
fn cao_ou_gato(m: &Mesa) -> Option<(f64, f64, &'static str, &'static str)> {
    match m.especie.as_deref() {
        Some("cao") => Some((
            10.1,
            100.0,
            "cão",
            "https://www.merckvetmanual.com/multimedia/table/weight-to-body-surface-area-conversion-for-dogs",
        )),
        Some("gato") => Some((
            10.0,
            15.0,
            "gato",
            "https://www.merckvetmanual.com/multimedia/table/weight-to-body-surface-area-conversion-for-cats",
        )),
        _ => None,
    }
}

/// O peso do cão ou do gato, ou o motivo de a conta não valer.
fn do_animal(c: &mut Conta, m: &Mesa) -> Option<(f64, f64, &'static str)> {
    let Some((k, max, nome, _)) = cao_ou_gato(m) else {
        c.nao_vale = Some("A fórmula publicada é de cão e de gato.".into());
        return None;
    };
    let p = c.numero(m, "peso")?;
    if p > max {
        c.nao_vale = Some(format!("{} kg num {nome}? Confira o peso.", escrito(p)));
        return None;
    }
    Some((p, k, nome))
}

fn superficie_animal(m: &Mesa) -> Conta {
    let mut c = conta("superficie_animal", "Superfície corporal", "Pela espécie e pelo peso");
    c.formula = "K x peso em gramas elevado a 2/3, dividido por 10.000. K é 10,1 no cão e 10,0 no gato";
    c.fonte = Fonte {
        texto: "Merck Veterinary Manual, Weight to Body Surface Area Conversion",
        url: cao_ou_gato(m).map_or("https://www.merckvetmanual.com", |x| x.3),
    };
    c.ressalva =
        "No animal muito pequeno a dose por superfície pode passar da segura. Siga o protocolo do remédio.";
    if let Some((p, k, nome)) = do_animal(&mut c, m) {
        let casas = if p < 10.0 { 3 } else { 2 };
        let v = c.da(f::superficie_animal(p, k), casas, "m²");
        let usado = c.com(&["peso"]);
        c.frase = Some(format!(
            "Superfície corporal {} m², pela tabela de {nome} do Merck Veterinary Manual ({usado}).",
            com_casas(v, casas)
        ));
    }
    c
}

fn repouso_animal(m: &Mesa) -> Conta {
    let mut c = conta("repouso_animal", "Energia em repouso", "AAHA, 2021");
    c.formula = "70 x peso em kg elevado a 0,75";
    c.fonte = Fonte {
        texto: "AAHA, Nutrition and Weight Management Guidelines for Dogs and Cats, 2021",
        url: "https://doi.org/10.5326/JAAHA-MS-7232",
    };
    c.ressalva = "É o gasto parado, e não a comida do dia: a idade, a castração e a atividade mudam o total.";
    if let Some((p, _, _)) = do_animal(&mut c, m) {
        let v = c.da(f::repouso_animal(p), 0, "kcal por dia");
        let usado = c.com(&["peso"]);
        c.frase = Some(format!(
            "Energia em repouso {} kcal por dia, pela AAHA de 2021 ({usado}).",
            com_casas(v, 0)
        ));
    }
    c
}

/// As contas desta profissão, e só dela. As que já saíram vêm antes; as que não valem para esta pessoa, no fim.
pub fn da_area(m: &Mesa) -> Vec<Conta> {
    let idade = m.idade(m.hoje);
    let mut l = match m.area {
        "medica" => {
            let mut l = vec![filtracao(m), imc(m), depuracao(m), superficie(m)];
            // De quem pode estar grávida, ou de quem já tem uma data na ficha.
            let cabe = m.palavra("sexo") != Some("masculino") && idade.is_none_or(|i| (10..=55).contains(&i));
            if cabe || m.dados.contains_key("dum") || m.dados.contains_key("us_dia") {
                l.insert(0, gestacao(m));
            }
            l
        }
        "nutricao" => {
            let mut l = vec![imc(m)];
            if idade.is_none_or(|i| (1..=17).contains(&i)) {
                l.push(gasto_da_crianca(m));
            }
            l
        }
        "fisioterapia" => vec![caminhada(m), frequencia(m)],
        "veterinaria" => vec![superficie_animal(m), repouso_animal(m)],
        _ => vec![],
    };
    l.sort_by_key(|c| if c.nao_vale.is_some() { 2 } else { u8::from(c.resultado.is_none()) });
    l
}

/// Só para o texto: quais profissões têm conta aqui.
pub const AREAS: &[&str] = &["medica", "nutricao", "veterinaria", "fisioterapia"];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);

    /// Nair Coelho: 58 anos, 78 kg, 162 cm e creatinina 1,2.
    fn nair() -> Mesa {
        let mut m = Mesa::nova("medica", HOJE);
        m.nasceu = Some(date!(1968 - 3 - 14));
        m.poe("sexo", Valor::T("feminino"), De::Cadastro, None);
        m.poe("peso", Valor::N(78.0), De::Ficha, Some(date!(2026 - 12 - 1)));
        m.poe("altura", Valor::N(162.0), De::Ficha, Some(date!(2024 - 2 - 1)));
        m.poe("creatinina", Valor::N(1.2), De::Exame, Some(date!(2026 - 11 - 24)));
        m
    }
    fn uma(m: &Mesa, id: &str) -> Conta {
        da_area(m).into_iter().find(|c| c.id == id).unwrap()
    }
    fn faltam(c: &Conta) -> Vec<&str> {
        c.falta.iter().filter(|f| !f.opcional).map(|f| f.campo.id).collect()
    }
    fn com(mut m: Mesa, v: &serde_json::Value) -> Mesa {
        assert!(m.troca(v.as_object().unwrap()).is_empty());
        m
    }

    #[test]
    fn a_consulta_de_quem_tem_tudo_na_ficha() {
        let m = nair();
        let c = uma(&m, "filtracao");
        assert_eq!(c.resultado.as_ref().unwrap().texto, "52");
        assert_eq!(
            c.frase.as_deref(),
            Some(
                "Filtração glomerular estimada 52 mL/min/1,73 m², por CKD-EPI 2021 (creatinina 1,2 mg/dL de \
                 24/11/2026). Categoria G3a da KDIGO, 45 a 59."
            )
        );
        assert_eq!(c.regua.as_ref().unwrap().em, Some(3));
        let c = uma(&m, "imc");
        assert_eq!(c.resultado.as_ref().unwrap().texto, "29,7");
        assert!(c.frase.unwrap().ends_with("Faixa da OMS: sobrepeso, 25 a 29,9."));
        // (140 - 58) x 78 x 0,85 / (72 x 1,2).
        assert_eq!(uma(&m, "depuracao").resultado.unwrap().texto, "63");
        assert_eq!(uma(&m, "superficie").resultado.unwrap().texto, "1,87");
        // Aos 58 anos ninguém pergunta da gestação sem uma data na ficha.
        assert!(da_area(&m).iter().all(|c| c.id != "gestacao"));
    }

    #[test]
    fn o_que_falta_tem_nome_e_nunca_vira_zero() {
        let m = Mesa::nova("medica", HOJE);
        for c in da_area(&m) {
            assert!(c.resultado.is_none() && c.frase.is_none(), "{}", c.id);
            assert!(!faltam(&c).is_empty(), "{}", c.id);
        }
        assert_eq!(faltam(&uma(&m, "filtracao")), ["creatinina", "idade"]);
        let mut m = nair();
        m.dados.remove("sexo");
        assert_eq!(faltam(&uma(&m, "filtracao")), ["sexo"]);
        m.intersexo = true;
        assert!(uma(&m, "depuracao").falta[0].porque.as_ref().unwrap().contains("Escolha qual usar"));
        let m = com(m, &json!({ "sexo": "masculino" }));
        assert_eq!(uma(&m, "filtracao").resultado.unwrap().texto, "70");
        let mut m = nair();
        m.dados.remove("creatinina");
        m.sem_unidade = Some(date!(2026 - 12 - 10));
        assert!(
            uma(&m, "filtracao").falta[0].porque.as_ref().unwrap().contains("10/12/2026 não diz a unidade")
        );
    }

    #[test]
    fn energia_da_crianca_para_onde_a_formula_para() {
        let crianca = |sexo: &'static str, peso: f64| {
            let mut m = Mesa::nova("nutricao", HOJE);
            m.nasceu = Some(date!(2012 - 3 - 14));
            m.poe("sexo", Valor::T(sexo), De::Cadastro, None);
            m.poe("peso", Valor::N(peso), De::Ficha, Some(date!(2026 - 12 - 1)));
            uma(&m, "gasto_crianca")
        };
        let kcal = |sexo, peso| crianca(sexo, peso).resultado.map(|r| r.valor);
        // Do lado de cá, mais peso é sempre mais energia.
        for (sexo, topo) in [("feminino", 71.0), ("masculino", 120.0)] {
            assert!(kcal(sexo, topo) > kcal(sexo, topo - 10.0), "{sexo}");
            for peso in [topo + 0.5, 150.0, 200.0] {
                let c = crianca(sexo, peso);
                assert!(c.resultado.is_none() && c.frase.is_none() && c.nao_vale.is_some(), "{sexo} {peso}");
            }
        }
    }

    #[test]
    fn numero_velho_avisa_e_o_de_crianca_nem_entra() {
        let mut m = nair();
        m.poe("peso", Valor::N(78.0), De::Ficha, Some(date!(2026 - 4 - 1)));
        let c = uma(&m, "imc");
        let velho = |c: &Conta, id: &str| c.usou.iter().find(|u| u.campo.id == id).unwrap().velho.clone();
        assert_eq!(velho(&c, "peso").as_deref(), Some("há 8 meses"));
        assert_eq!(velho(&c, "altura"), None, "a altura do adulto quase não muda");
        assert!(c.resultado.is_some());
        m.nasceu = Some(date!(2020 - 3 - 14));
        let c = uma(&m, "imc");
        assert!(c.resultado.is_none());
        assert_eq!(faltam(&c), ["peso", "altura"]);
        assert!(c.falta[0].porque.as_ref().unwrap().contains("Criança muda depressa"));
    }

    #[test]
    fn a_faixa_do_imc_segue_a_idade() {
        let peso = |m: Mesa, kg: f64| com(m, &json!({ "peso": kg, "altura": 170 }));
        // 72,1 kg em 1,70 m dão 24,948, que se escreve 24,9: a faixa é a do número que se lê.
        for (kg, faixa) in [
            (53.3, "Abaixo do peso"),
            (53.5, "Peso normal"),
            (72.1, "Peso normal"),
            (72.3, "Sobrepeso"),
            (115.7, "Obesidade grau 3"),
        ] {
            let r = uma(&peso(nair(), kg), "imc").regua.unwrap();
            assert_eq!(r.itens[r.em.unwrap()].nome, faixa, "{kg}");
        }
        let mut velha = nair();
        velha.nasceu = Some(date!(1966 - 12 - 21));
        let c = uma(&peso(velha, 63.0), "imc");
        assert_eq!(
            c.regua.as_ref().unwrap().itens[0].nome,
            "Baixo peso",
            "60 anos hoje usa a faixa do idoso"
        );
        assert!(c.frase.unwrap().contains("60 anos ou mais"));
        let mut moca = nair();
        moca.nasceu = Some(date!(2007 - 12 - 21));
        let c = uma(&peso(moca, 60.0), "imc");
        assert!(c.resultado.is_some() && c.regua.is_none() && c.avisos[0].contains("curva da OMS"));
    }

    #[test]
    fn crianca_usa_a_formula_dela() {
        let mut m = nair();
        m.nasceu = Some(date!(2019 - 3 - 14));
        let m = com(m, &json!({ "altura": 120, "creatinina": 0.5, "peso": 22 }));
        let c = uma(&m, "filtracao");
        assert_eq!((c.metodo, c.resultado.unwrap().texto.as_str()), ("Schwartz de 2009, para criança", "99"));
        assert!(uma(&m, "depuracao").nao_vale.is_some());
        let mut b = Mesa::nova("medica", HOJE);
        b.nasceu = Some(date!(2026 - 3 - 14));
        let b = com(b, &json!({ "altura": 65, "creatinina": 0.3 }));
        assert!(uma(&b, "filtracao").nao_vale.unwrap().contains("1 a 16 anos"));
        // Quem faz 18 anos hoje já é do adulto.
        let mut j = nair();
        j.nasceu = Some(date!(2008 - 12 - 21));
        j.poe("creatinina", Valor::N(0.9), De::Exame, Some(HOJE));
        assert_eq!(uma(&j, "filtracao").metodo, "CKD-EPI 2021, sem raça");
    }

    #[test]
    fn a_filtracao_no_tempo_usa_a_idade_de_cada_dia() {
        let mut m = nair();
        m.creatininas = vec![
            Creatinina { em: date!(1985 - 1 - 10), mg_dl: 0.6 },
            Creatinina { em: date!(2023 - 6 - 1), mg_dl: 0.8 },
            Creatinina { em: date!(2026 - 11 - 24), mg_dl: 1.2 },
        ];
        let c = uma(&m, "filtracao");
        let v: Vec<f64> = c.no_tempo.iter().map(|p| p.v).collect();
        // Aos 16 anos a fórmula é outra: fica fora da linha. Aos 55, com 0,8, dá 86,96.
        assert_eq!(v, [87.0, 52.0]);
        // Com a creatinina digitada, a linha dos exames não acompanha.
        let m = com(m, &json!({ "creatinina": 1.0 }));
        assert!(uma(&m, "filtracao").no_tempo.is_empty());
    }

    fn gravida(v: &serde_json::Value) -> Mesa {
        let mut m = nair();
        m.nasceu = Some(date!(1996 - 3 - 14));
        com(m, v)
    }

    #[test]
    fn semanas_pela_menstruacao_e_pelo_ultrassom() {
        let c = uma(&gravida(&json!({ "dum": "2026-08-10" })), "gestacao");
        // 133 dias.
        assert_eq!(c.resultado.as_ref().unwrap().texto, "19 semanas");
        assert_eq!(c.mais[0].texto, "17/05/2027");
        assert_eq!(c.regua.as_ref().unwrap().em, Some(1));
        // Ultrassom de 05/10 com 9 semanas e 2 dias: começou em 01/08. São 142 dias, e a diferença é de 9.
        let v = json!({ "dum": "2026-08-10", "us_dia": "2026-10-05", "us_semanas": 9, "us_dias": 2 });
        let c = uma(&gravida(&v), "gestacao");
        assert_eq!(c.resultado.as_ref().unwrap().texto, "19 semanas", "a troca é de quem atende");
        assert!(c.avisos[0].contains("diferem 9 dias") && c.avisos[0].contains("de 5."), "{:?}", c.avisos);
        let mut m = gravida(&v);
        m.troca(json!({ "base": "us" }).as_object().unwrap());
        let c = uma(&m, "gestacao");
        assert_eq!(c.resultado.unwrap().texto, "20 semanas e 2 dias");
        assert_eq!(c.mais[0].texto, "08/05/2027");
        assert!(c.frase.unwrap().contains("pelo ultrassom de 05/10/2026"));
        // Dentro do limite não pede troca.
        let v = json!({ "dum": "2026-08-10", "us_dia": "2026-10-05", "us_semanas": 8, "us_dias": 5 });
        assert!(uma(&gravida(&v), "gestacao").avisos.is_empty());
    }

    #[test]
    fn data_impossivel_nao_vira_semana() {
        for (dum, diz) in [("2026-12-22", "depois de hoje"), ("2026-02-10", "44 semanas")] {
            let c = uma(&gravida(&json!({ "dum": dum })), "gestacao");
            assert!(c.resultado.is_none() && c.nao_vale.unwrap().contains(diz), "{dum}");
        }
        assert_eq!(
            uma(&gravida(&json!({ "dum": "2026-12-21" })), "gestacao").resultado.unwrap().texto,
            "0 semanas"
        );
        let l = [(62, 5), (63, 7), (111, 7), (112, 10), (153, 10), (154, 14), (195, 14), (196, 21)];
        assert!(l.iter().all(|(d, l)| limite_da_acog(*d) == *l));
    }

    #[test]
    fn na_gestacao_a_conta_do_adulto_se_cala() {
        let m = gravida(&json!({ "dum": "2026-08-10" }));
        for id in ["filtracao", "depuracao"] {
            let c = uma(&m, id);
            assert!(c.resultado.is_none() && c.nao_vale.is_some(), "{id}");
        }
        let c = uma(&m, "imc");
        assert!(c.regua.is_none() && c.avisos[0].contains("gestação"));
    }

    #[test]
    fn cada_profissao_tem_so_as_suas() {
        let ids = |a: &'static str| {
            let mut m = nair();
            m.area = a;
            da_area(&m).iter().map(|c| c.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("nutricao"), ["imc"]);
        assert_eq!(ids("fisioterapia"), ["caminhada", "frequencia"]);
        assert_eq!(ids("veterinaria"), ["superficie_animal", "repouso_animal"]);
        for a in ["psicologia", "odonto", "fono", "estetica", "podologia", "terapia_ocupacional"] {
            assert!(ids(a).is_empty(), "{a}");
        }
    }

    #[test]
    fn da_nutricao_e_da_fisioterapia() {
        let mut m = nair();
        m.area = "nutricao";
        m.nasceu = Some(date!(2016 - 3 - 14));
        let m = com(m, &json!({ "peso": 34.7, "altura": 140 }));
        let c = uma(&m, "gasto_crianca");
        assert_eq!(c.resultado.unwrap().texto, "2002");
        assert_eq!(c.mais.len(), 2);

        let mut m = nair();
        m.area = "fisioterapia";
        let c = uma(&m, "caminhada");
        // 890,46 - 354,38 + 116,058 - 4,87 x 29,72.
        assert_eq!(c.resultado.unwrap().texto, "507");
        assert!(c.falta[0].opcional);
        let m = com(m, &json!({ "distancia": 420 }));
        assert_eq!(uma(&m, "caminhada").mais[0].texto, "420 m, 83% do previsto");
        let c = uma(&com(m, &json!({ "peso": 140 })), "caminhada");
        assert!(c.nao_vale.unwrap().contains("18 a 40"));
        // O exemplo do CDC: 50 anos, 109 a 129 por minuto no moderado, máximo de 170.
        let mut m = Mesa::nova("fisioterapia", HOJE);
        m.nasceu = Some(date!(1976 - 1 - 1));
        let c = uma(&m, "frequencia");
        assert_eq!(c.resultado.unwrap().texto, "109 a 129");
        assert_eq!(c.mais[1].texto, "170 por minuto");
    }

    #[test]
    fn cao_e_gato_e_mais_ninguem() {
        let bicho = |e: &str, kg: f64| {
            let mut m = Mesa::nova("veterinaria", HOJE);
            m.especie = Some(e.into());
            m.poe("peso", Valor::N(kg), De::Ficha, Some(HOJE));
            m
        };
        assert_eq!(uma(&bicho("cao", 10.0), "superficie_animal").resultado.unwrap().texto, "0,47");
        assert_eq!(uma(&bicho("gato", 4.0), "superficie_animal").resultado.unwrap().texto, "0,252");
        assert_eq!(uma(&bicho("gato", 4.5), "repouso_animal").resultado.unwrap().texto, "216");
        assert!(
            uma(&bicho("coelho", 2.0), "superficie_animal").nao_vale.unwrap().contains("de cão e de gato")
        );
        assert!(uma(&bicho("gato", 40.0), "repouso_animal").nao_vale.unwrap().contains("Confira o peso"));
    }

    /// Tudo o que a pessoa lê, em todas as contas: sem travessão, sem exclamação e sem ponto decimal.
    #[test]
    fn o_texto_segue_a_casa() {
        for a in AREAS {
            for esp in ["cao", "coelho"] {
                let mut m = nair();
                (m.area, m.especie) = (a, Some(esp.into()));
                m.poe("dum", Valor::D(date!(2026 - 8 - 10)), De::Ficha, Some(HOJE));
                for c in da_area(&m) {
                    let t = serde_json::to_string(&c).unwrap();
                    assert!(!t.contains(['—', '–', '!']), "{t}");
                    assert!(
                        c.fonte.url.starts_with("https://")
                            && !c.ressalva.is_empty()
                            && !c.formula.is_empty()
                    );
                    let f = c.frase.unwrap_or_default();
                    assert!(!f.contains("  "), "{f}");
                }
            }
        }
    }
}
