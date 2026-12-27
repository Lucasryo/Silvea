//! A definição de cada ficha. A tela desenha pelo que está aqui e o servidor confere pelo mesmo lugar.
//! Escala só entra se o uso é livre e a fonte está escrita. O resto é campo de descrever, sem nota nem soma.
//! `min` e `max` pegam erro de digitação: não dizem o que é normal.

use nucleo::{Erro, Resposta};
use serde::Serialize;
use serde_json::{Map, Value};

pub type Valores = Map<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Numero,
    Escolha,
    /// De 0 a 10.
    Escala,
    /// `{d, e}`: direito e esquerdo no mesmo campo. Com opções, cada lado é uma delas.
    Lado,
    Texto,
    /// `2026-12-21`.
    Dia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum V {
    N(i32),
    T(&'static str),
}

impl V {
    fn igual(self, v: &Value) -> bool {
        match self {
            Self::N(n) => v.as_f64() == Some(f64::from(n)),
            Self::T(t) => v.as_str() == Some(t),
        }
    }
    fn json(self) -> Value {
        match self {
            Self::N(n) => n.into(),
            Self::T(t) => t.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Opcao {
    pub v: V,
    pub t: &'static str,
}

/// O que é comum numa espécie, com a fonte ao lado na tela.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Comum {
    pub especie: &'static str,
    pub de: f64,
    pub ate: f64,
    pub fonte: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Campo {
    pub id: &'static str,
    pub nome: &'static str,
    /// Para o gráfico e a tabela estreita.
    pub curto: &'static str,
    pub tipo: Tipo,
    pub unidade: Option<&'static str>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub casas: u8,
    pub opcoes: &'static [Opcao],
    pub ajuda: Option<&'static str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub comum: &'static [Comum],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Parte {
    pub nome: &'static str,
    pub campos: &'static [Campo],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Conta {
    pub id: &'static str,
    pub nome: &'static str,
    pub unidade: Option<&'static str>,
    pub casas: u8,
    pub formula: &'static str,
    pub fonte: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Ficha {
    pub id: &'static str,
    /// A área principal. `areas` são todas as que usam.
    pub area: &'static str,
    pub areas: &'static [&'static str],
    pub nome: &'static str,
    pub texto: &'static str,
    /// O crédito que a tela mostra junto, quando a escala é de alguém.
    pub credito: Option<&'static str>,
    pub partes: &'static [Parte],
    pub contas: &'static [Conta],
    pub linhas: &'static [&'static str],
    /// Campos que separam uma linha do gráfico da outra: o joelho não entra na linha do ombro.
    #[serde(skip)]
    pub grupo: &'static [&'static str],
}

impl Ficha {
    pub fn campos(&self) -> impl Iterator<Item = &'static Campo> {
        self.partes.iter().flat_map(|p| p.campos)
    }
    #[must_use]
    pub fn da_enfermagem(&self) -> bool {
        DA_ENFERMAGEM.contains(&self.id)
    }
    #[must_use]
    pub fn campo(&self, id: &str) -> Option<&'static Campo> {
        self.campos().find(|c| c.id == id)
    }
}

const fn campo(id: &'static str, nome: &'static str, tipo: Tipo) -> Campo {
    Campo {
        id,
        nome,
        curto: nome,
        tipo,
        unidade: None,
        min: None,
        max: None,
        casas: 0,
        opcoes: &[],
        ajuda: None,
        comum: &[],
    }
}
const fn numero(
    id: &'static str,
    nome: &'static str,
    unidade: &'static str,
    min: f64,
    max: f64,
    casas: u8,
) -> Campo {
    Campo { unidade: Some(unidade), min: Some(min), max: Some(max), casas, ..campo(id, nome, Tipo::Numero) }
}
const fn escolha(id: &'static str, nome: &'static str, opcoes: &'static [Opcao]) -> Campo {
    Campo { opcoes, ..campo(id, nome, Tipo::Escolha) }
}
const fn escala(id: &'static str, nome: &'static str) -> Campo {
    Campo { min: Some(0.0), max: Some(10.0), ..campo(id, nome, Tipo::Escala) }
}
const fn texto(id: &'static str, nome: &'static str) -> Campo {
    campo(id, nome, Tipo::Texto)
}
const fn lados(id: &'static str, nome: &'static str, opcoes: &'static [Opcao]) -> Campo {
    Campo { opcoes, ..campo(id, nome, Tipo::Lado) }
}
const fn ajuda(ajuda: &'static str, c: Campo) -> Campo {
    Campo { ajuda: Some(ajuda), ..c }
}
const fn curto(curto: &'static str, c: Campo) -> Campo {
    Campo { curto, ..c }
}
const fn comum(comum: &'static [Comum], c: Campo) -> Campo {
    Campo { comum, ..c }
}
const fn o(v: &'static str, t: &'static str) -> Opcao {
    Opcao { v: V::T(v), t }
}
const fn n(v: i32, t: &'static str) -> Opcao {
    Opcao { v: V::N(v), t }
}
const fn c(especie: &'static str, de: f64, ate: f64, fonte: &'static str) -> Comum {
    Comum { especie, de, ate, fonte }
}
const fn dobra(id: &'static str, nome: &'static str) -> Campo {
    numero(id, nome, "mm", 1.0, 100.0, 1)
}

const GESTACAO: Ficha = Ficha {
    id: "gestacao",
    area: "medica",
    areas: &["medica"],
    nome: "Gestação",
    texto: "As datas que contam as semanas: a última menstruação e o ultrassom.",
    credito: None,
    partes: &[
        Parte {
            nome: "Datas",
            campos: &[
                curto("Última menstruação", campo("dum", "Primeiro dia da última menstruação", Tipo::Dia)),
                campo("us_dia", "Dia do ultrassom", Tipo::Dia),
                curto(
                    "Semanas no ultrassom",
                    numero("us_semanas", "Semanas que o ultrassom deu", "semanas", 4.0, 42.0, 0),
                ),
                curto("Dias no ultrassom", numero("us_dias", "Mais os dias", "dias", 0.0, 6.0, 0)),
            ],
        },
        Parte {
            nome: "Quando acaba",
            campos: &[ajuda(
                "Parto ou perda. Com este dia, as semanas param de contar.",
                campo("terminou", "Terminou em", Tipo::Dia),
            )],
        },
    ],
    contas: &[],
    linhas: &[],
    grupo: &[],
};

const SIM_NAO: &[Opcao] = &[o("sim", "Sim"), o("nao", "Não")];

const JACKSON: &str = "Homem: Jackson e Pollock, British Journal of Nutrition, 1978, 40, 497. Mulher: Jackson, Pollock e Ward, \
    Medicine and Science in Sports and Exercise, 1980, 12, 175. Gordura: Siri, 1961";
const MIFFLIN: &str = "Mifflin e St Jeor, American Journal of Clinical Nutrition, 1990, 51, 241";

/// Fichas que a enfermagem também preenche: sinais, peso e triagem. As outras são de quem atende.
const DA_ENFERMAGEM: &[&str] = &["sinais", "antropometria", "sinais_animal"];

const SINAIS: Ficha = Ficha {
    id: "sinais",
    area: "medica",
    areas: &["medica", "odonto", "estetica", "podologia", "fisioterapia"],
    nome: "Sinais e triagem",
    texto: "Pressão, batimentos, temperatura, dor, peso e o que trouxe a pessoa hoje.",
    credito: None,
    partes: &[
        Parte {
            nome: "Sinais",
            campos: &[
                numero("maxima", "Pressão máxima", "mmHg", 40.0, 300.0, 0),
                numero("minima", "Pressão mínima", "mmHg", 20.0, 200.0, 0),
                curto("Batimentos", numero("fc", "Frequência cardíaca", "por minuto", 20.0, 300.0, 0)),
                curto("Respiração", numero("fr", "Frequência respiratória", "por minuto", 4.0, 100.0, 0)),
                curto("Saturação", numero("saturacao", "Saturação de oxigênio", "%", 40.0, 100.0, 0)),
                numero("temperatura", "Temperatura", "°C", 28.0, 44.0, 1),
                curto("Glicose", numero("glicose", "Glicose na ponta do dedo", "mg/dL", 10.0, 900.0, 0)),
            ],
        },
        Parte {
            nome: "Peso e altura",
            campos: &[
                numero("peso", "Peso", "kg", 0.3, 500.0, 2),
                numero("altura", "Altura", "cm", 30.0, 260.0, 1),
            ],
        },
        Parte {
            nome: "Triagem",
            campos: &[
                ajuda("Zero é sem dor, e 10 é a pior dor que a pessoa imagina.", escala("dor", "Dor")),
                texto("queixa", "O que trouxe a pessoa hoje"),
            ],
        },
    ],
    contas: &[],
    linhas: &["maxima", "minima", "fc", "fr", "saturacao", "temperatura", "glicose", "peso", "dor"],
    grupo: &[],
};

const ANTROPOMETRIA: Ficha = Ficha {
    id: "antropometria",
    area: "nutricao",
    areas: &["nutricao", "medica"],
    nome: "Medidas do corpo",
    texto: "Peso, altura, circunferências e dobras, com as contas prontas.",
    credito: None,
    partes: &[
        Parte {
            nome: "Peso e altura",
            campos: &[
                numero("peso", "Peso", "kg", 0.3, 500.0, 2),
                numero("altura", "Altura", "cm", 30.0, 260.0, 1),
            ],
        },
        Parte {
            nome: "Circunferências",
            campos: &[
                numero("cintura", "Cintura", "cm", 20.0, 300.0, 1),
                numero("quadril", "Quadril", "cm", 20.0, 300.0, 1),
                numero("braco", "Braço", "cm", 4.0, 100.0, 1),
                numero("panturrilha", "Panturrilha", "cm", 4.0, 100.0, 1),
            ],
        },
        Parte {
            nome: "Dobras",
            campos: &[
                dobra("triceps", "Tríceps"),
                dobra("biceps", "Bíceps"),
                dobra("subescapular", "Subescapular"),
                dobra("suprailiaca", "Suprailíaca"),
                dobra("abdominal", "Abdominal"),
                dobra("coxa", "Coxa"),
                dobra("peitoral", "Peitoral"),
                dobra("axilar_media", "Axilar média"),
            ],
        },
        Parte {
            nome: "Rotina",
            campos: &[ajuda(
                "De 1,40 a 1,69 na rotina sedentária ou leve, de 1,70 a 1,99 na ativa e de 2,00 a 2,40 na vigorosa (FAO, OMS e UNU, 2001).",
                Campo { unidade: None, ..numero("atividade", "Nível de atividade", "", 1.2, 2.5, 2) },
            )],
        },
    ],
    contas: &[
        Conta {
            id: "imc",
            nome: "Índice de massa corporal",
            unidade: Some("kg/m²"),
            casas: 1,
            formula: "Peso dividido pela altura, em metros, ao quadrado",
            fonte: "Organização Mundial da Saúde, Obesity and overweight",
        },
        Conta {
            id: "cintura_altura",
            nome: "Cintura por altura",
            unidade: None,
            casas: 2,
            formula: "Cintura dividida pela altura, na mesma medida",
            fonte: "NICE, guideline NG246",
        },
        Conta {
            id: "cintura_quadril",
            nome: "Cintura por quadril",
            unidade: None,
            casas: 2,
            formula: "Cintura dividida pelo quadril",
            fonte: "Organização Mundial da Saúde, Waist circumference and waist-hip ratio, 2008",
        },
        Conta {
            id: "gordura_3",
            nome: "Gordura por 3 dobras",
            unidade: Some("%"),
            casas: 1,
            formula: "Soma de peitoral, abdominal e coxa no homem, ou de tríceps, suprailíaca e coxa na mulher, com a idade. \
                      A densidade vira gordura por Siri",
            fonte: JACKSON,
        },
        Conta {
            id: "gordura_7",
            nome: "Gordura por 7 dobras",
            unidade: Some("%"),
            casas: 1,
            formula: "Soma de peitoral, axilar média, tríceps, subescapular, abdominal, suprailíaca e coxa, com a idade. \
                      A densidade vira gordura por Siri",
            fonte: JACKSON,
        },
        Conta {
            id: "massa_magra",
            nome: "Massa magra",
            unidade: Some("kg"),
            casas: 1,
            formula: "Peso menos a gordura, pela conta de 7 dobras ou, sem ela, pela de 3",
            fonte: JACKSON,
        },
        Conta {
            id: "gasto_repouso",
            nome: "Gasto de repouso",
            unidade: Some("kcal"),
            casas: 0,
            formula: "10 x peso + 6,25 x altura em cm - 5 x idade, mais 5 no homem ou menos 161 na mulher",
            fonte: MIFFLIN,
        },
        Conta {
            id: "gasto_dia",
            nome: "Gasto do dia",
            unidade: Some("kcal"),
            casas: 0,
            formula: "Gasto de repouso vezes o nível de atividade",
            fonte: "FAO, OMS e UNU, Human energy requirements, 2001, com o repouso de Mifflin e St Jeor, 1990",
        },
    ],
    linhas: &["peso", "cintura", "imc", "gordura_7", "gordura_3", "massa_magra"],
    grupo: &[],
};

const TEMPERATURA: &str = "Merck Veterinary Manual, Normal Rectal Temperature Ranges";
const BATIMENTOS: &str = "Merck Veterinary Manual, Resting Heart Rates";
const RESPIRACAO: &str = "Merck Veterinary Manual, Resting Respiratory Rates";

const SINAIS_ANIMAL: Ficha = Ficha {
    id: "sinais_animal",
    area: "veterinaria",
    areas: &["veterinaria"],
    nome: "Sinais do animal",
    texto: "Temperatura, batimentos, respiração, mucosas, hidratação, escore e peso.",
    credito: None,
    partes: &[
        Parte {
            nome: "Sinais",
            campos: &[
                comum(
                    &[
                        c("cao", 37.5, 39.2, TEMPERATURA),
                        c("gato", 38.1, 39.2, TEMPERATURA),
                        c("coelho", 38.6, 40.1, TEMPERATURA),
                    ],
                    numero("temperatura", "Temperatura", "°C", 25.0, 46.0, 1),
                ),
                comum(
                    &[
                        c("cao", 70.0, 120.0, BATIMENTOS),
                        c("gato", 120.0, 140.0, BATIMENTOS),
                        c("coelho", 180.0, 350.0, BATIMENTOS),
                        c("cavalo", 28.0, 40.0, BATIMENTOS),
                    ],
                    curto("Batimentos", numero("fc", "Frequência cardíaca", "por minuto", 5.0, 900.0, 0)),
                ),
                comum(
                    &[
                        c("cao", 18.0, 34.0, RESPIRACAO),
                        c("gato", 16.0, 40.0, RESPIRACAO),
                        c("cavalo", 10.0, 14.0, RESPIRACAO),
                    ],
                    curto("Respiração", numero("fr", "Frequência respiratória", "por minuto", 1.0, 400.0, 0)),
                ),
                numero("enchimento", "Enchimento capilar", "segundos", 0.0, 15.0, 1),
                escolha(
                    "mucosas",
                    "Mucosas",
                    &[
                        o("rosadas", "Rosadas"),
                        o("palidas", "Pálidas"),
                        o("avermelhadas", "Avermelhadas"),
                        o("azuladas", "Azuladas"),
                        o("amareladas", "Amareladas"),
                        o("acinzentadas", "Acinzentadas"),
                    ],
                ),
                escolha(
                    "hidratacao",
                    "Hidratação",
                    &[
                        o("normal", "Sem sinal de desidratação"),
                        o("leve", "Desidratação leve"),
                        o("moderada", "Desidratação moderada"),
                        o("grave", "Desidratação grave"),
                    ],
                ),
            ],
        },
        Parte {
            nome: "Corpo",
            campos: &[
                numero("peso", "Peso", "kg", 0.005, 2000.0, 3),
                ajuda(
                    "De 1, muito magro, a 9, obeso. O ideal é 4 ou 5 no cão e 5 no gato (Merck Veterinary Manual).",
                    Campo { unidade: None, ..numero("escore", "Escore corporal", "", 1.0, 9.0, 0) },
                ),
            ],
        },
    ],
    contas: &[],
    linhas: &["peso", "escore", "temperatura", "fc", "fr"],
    grupo: &[],
};

/// Escala do Medical Research Council, com o crédito que a licença pede.
const FORCA: &[Opcao] = &[
    n(0, "0, sem contração"),
    n(1, "1, contração sem movimento"),
    n(2, "2, move sem a gravidade"),
    n(3, "3, vence a gravidade, sem resistência"),
    n(4, "4, vence resistência moderada"),
    n(5, "5, força completa"),
];

const DOR_E_MOVIMENTO: Ficha = Ficha {
    id: "dor_e_movimento",
    area: "fisioterapia",
    areas: &["fisioterapia", "terapia_ocupacional", "medica"],
    nome: "Dor e movimento",
    texto: "Dor, amplitude e força dos dois lados, uma articulação por vez.",
    credito: Some("Força pela MRC Muscle Scale. Used with the permission of the Medical Research Council."),
    partes: &[
        Parte {
            nome: "Dor",
            campos: &[ajuda("Zero é sem dor, e 10 é a pior dor que a pessoa imagina.", escala("dor", "Dor"))],
        },
        Parte {
            nome: "Movimento",
            campos: &[
                escolha(
                    "articulacao",
                    "Articulação",
                    &[
                        o("cervical", "Pescoço"),
                        o("toracica", "Coluna torácica"),
                        o("lombar", "Coluna lombar"),
                        o("ombro", "Ombro"),
                        o("cotovelo", "Cotovelo"),
                        o("punho", "Punho"),
                        o("mao", "Mão e dedos"),
                        o("quadril", "Quadril"),
                        o("joelho", "Joelho"),
                        o("tornozelo", "Tornozelo"),
                        o("pe", "Pé e dedos"),
                    ],
                ),
                escolha(
                    "movimento",
                    "Movimento",
                    &[
                        o("flexao", "Flexão"),
                        o("extensao", "Extensão"),
                        o("abducao", "Abdução"),
                        o("aducao", "Adução"),
                        o("rotacao_interna", "Rotação interna"),
                        o("rotacao_externa", "Rotação externa"),
                        o("rotacao", "Rotação"),
                        o("inclinacao", "Inclinação"),
                        o("pronacao", "Pronação"),
                        o("supinacao", "Supinação"),
                        o("dorsiflexao", "Dorsiflexão"),
                        o("flexao_plantar", "Flexão plantar"),
                        o("desvio_radial", "Desvio radial"),
                        o("desvio_ulnar", "Desvio ulnar"),
                        o("inversao", "Inversão"),
                        o("eversao", "Eversão"),
                    ],
                ),
                Campo {
                    unidade: Some("graus"),
                    min: Some(-90.0),
                    max: Some(200.0),
                    ajuda: Some(
                        "De 0 a 200 graus. Na extensão e na dorsiflexão, negativo é o que falta para chegar ao zero.",
                    ),
                    ..lados("graus", "Amplitude", &[])
                },
                lados("forca", "Força", FORCA),
            ],
        },
    ],
    contas: &[],
    linhas: &["dor", "graus", "forca"],
    grupo: &["articulacao", "movimento"],
};

const PFIZER: &str = "Desenvolvido pelos Drs. Robert L. Spitzer, Janet B.W. Williams, Kurt Kroenke e colegas, com um subsídio \
    educacional da Pfizer Inc. Não é necessária permissão para reproduzir, traduzir, exibir ou distribuir.";
const PERGUNTA: &str = "Durante as últimas 2 semanas, com que frequência você foi incomodado/a por qualquer um dos problemas abaixo?";
const PERGUNTA_GAD: &str =
    "Durante as últimas 2 semanas, com que frequência você foi incomodado/a pelos problemas abaixo?";
const VEZES: &[Opcao] =
    &[n(0, "Nenhuma vez"), n(1, "Vários dias"), n(2, "Mais da metade dos dias"), n(3, "Quase todos os dias")];

const fn q(id: &'static str, curto: &'static str, nome: &'static str) -> Campo {
    Campo { curto, ..escolha(id, nome, VEZES) }
}
const fn soma(formula: &'static str, fonte: &'static str) -> Conta {
    Conta { id: "soma", nome: "Soma", unidade: Some("pontos"), casas: 0, formula, fonte }
}
const fn faixa(formula: &'static str, fonte: &'static str) -> Conta {
    Conta { id: "faixa", nome: "Faixa publicada", unidade: None, casas: 0, formula, fonte }
}
const KROENKE: &str = "Kroenke, Spitzer e Williams, Journal of General Internal Medicine, 2001, 16, 606";
const SPITZER: &str = "Spitzer, Kroenke, Williams e Löwe, Archives of Internal Medicine, 2006, 166, 1092, e o manual do PHQ e do GAD-7";

const PHQ9: Ficha = Ficha {
    id: "phq9",
    area: "psicologia",
    areas: &["psicologia", "medica"],
    nome: "PHQ-9",
    texto: "Nove perguntas sobre as últimas duas semanas. Ajuda a acompanhar e não faz diagnóstico.",
    credito: Some(PFIZER),
    partes: &[
        Parte {
            nome: PERGUNTA,
            campos: &[
                q("p1", "Interesse", "Pouco interesse ou pouco prazer em fazer as coisas"),
                q("p2", "Ânimo", "Se sentir “para baixo”, deprimido/a ou sem perspectiva"),
                q(
                    "p3",
                    "Sono",
                    "Dificuldade para pegar no sono ou permanecer dormindo, ou dormir mais do que de costume",
                ),
                q("p4", "Energia", "Se sentir cansado/a ou com pouca energia"),
                q("p5", "Apetite", "Falta de apetite ou comendo demais"),
                q(
                    "p6",
                    "Sobre si",
                    "Se sentir mal consigo mesmo/a, ou achar que você é um fracasso ou que decepcionou sua família ou você mesmo/a",
                ),
                q(
                    "p7",
                    "Atenção",
                    "Dificuldade para se concentrar nas coisas, como ler o jornal ou ver televisão",
                ),
                q(
                    "p8",
                    "Ritmo",
                    "Lentidão para se movimentar ou falar, a ponto das outras pessoas perceberem? Ou o oposto: estar tão agitado/a \
                     ou irrequieto/a que você fica andando de um lado para o outro muito mais do que de costume",
                ),
                q("p9", "Se ferir", "Pensar em se ferir de alguma maneira ou que seria melhor estar morto/a"),
            ],
        },
        Parte {
            nome: "No dia a dia",
            campos: &[Campo {
                curto: "Dificuldade",
                ajuda: Some("Não entra na soma."),
                ..escolha(
                    "dificuldade",
                    "Se você assinalou qualquer um dos problemas, indique o grau de dificuldade que os mesmos lhe causaram para \
                     realizar seu trabalho, tomar conta das coisas em casa ou para se relacionar com as pessoas?",
                    &[
                        n(0, "Nenhuma dificuldade"),
                        n(1, "Alguma dificuldade"),
                        n(2, "Muita dificuldade"),
                        n(3, "Extrema dificuldade"),
                    ],
                )
            }],
        },
    ],
    contas: &[
        soma("Soma das 9 respostas, de 0 a 27", KROENKE),
        faixa(
            "0 a 4 mínima, 5 a 9 leve, 10 a 14 moderada, 15 a 19 moderadamente grave, 20 a 27 grave",
            KROENKE,
        ),
    ],
    linhas: &["soma"],
    grupo: &[],
};

const GAD7: Ficha = Ficha {
    id: "gad7",
    area: "psicologia",
    areas: &["psicologia", "medica"],
    nome: "GAD-7",
    texto: "Sete perguntas sobre as últimas duas semanas. Ajuda a acompanhar e não faz diagnóstico.",
    credito: Some(PFIZER),
    partes: &[Parte {
        nome: PERGUNTA_GAD,
        campos: &[
            q("p1", "Tensão", "Sentir-se nervoso/a, ansioso/a ou muito tenso/a"),
            q("p2", "Controle", "Não ser capaz de impedir ou de controlar as preocupações"),
            q("p3", "Preocupação", "Preocupar-se muito com diversas coisas"),
            q("p4", "Relaxar", "Dificuldade para relaxar"),
            q("p5", "Agitação", "Ficar tão agitado/a que se torna difícil permanecer sentado/a"),
            q("p6", "Irritação", "Ficar facilmente aborrecido/a ou irritado/a"),
            q("p7", "Medo", "Sentir medo como se algo horrível fosse acontecer"),
        ],
    }],
    contas: &[
        soma("Soma das 7 respostas, de 0 a 21", SPITZER),
        faixa("0 a 4 mínima, 5 a 9 leve, 10 a 14 moderada, 15 a 21 grave", SPITZER),
    ],
    linhas: &["soma"],
    grupo: &[],
};

const FALA_E_DEGLUTICAO: Ficha = Ficha {
    id: "fala_e_degluticao",
    area: "fono",
    areas: &["fono"],
    nome: "Fala e deglutição",
    texto: "Como a pessoa fala, como engole e o que mudou desde a última vez.",
    credito: None,
    partes: &[
        Parte {
            nome: "Fala e voz",
            campos: &[
                curto(
                    "Entende-se",
                    ajuda("Zero é nada, e 10 é tudo.", escala("entende", "Quanto se entende da fala")),
                ),
                escolha(
                    "voz",
                    "Voz",
                    &[
                        o("sem_mudanca", "Sem mudança"),
                        o("rouca", "Rouca"),
                        o("soprosa", "Soprosa"),
                        o("tensa", "Tensa"),
                        o("fraca", "Fraca"),
                        o("anasalada", "Anasalada"),
                    ],
                ),
                escolha(
                    "fluencia",
                    "Fluência",
                    &[o("fluente", "Fluente"), o("pausas", "Com pausas"), o("repete", "Repete ou trava")],
                ),
                texto("sons", "Sons que troca ou omite"),
            ],
        },
        Parte {
            nome: "Deglutição",
            campos: &[
                escolha(
                    "alimenta",
                    "Como se alimenta",
                    &[o("boca", "Só pela boca"), o("mista", "Boca e sonda"), o("sonda", "Só por sonda")],
                ),
                escolha(
                    "consistencia",
                    "Consistência que testou",
                    &[
                        o("liquido", "Líquido"),
                        o("espessado", "Líquido espessado"),
                        o("pastoso", "Pastoso"),
                        o("solido", "Sólido"),
                    ],
                ),
                escolha(
                    "tosse",
                    "Tosse ou engasgo",
                    &[
                        o("nao", "Não"),
                        o("antes", "Antes de engolir"),
                        o("durante", "Ao engolir"),
                        o("depois", "Depois de engolir"),
                    ],
                ),
                escolha("voz_molhada", "Voz molhada depois de engolir", SIM_NAO),
                numero("engasgos", "Engasgos por dia", "vezes", 0.0, 99.0, 0),
                numero("refeicao", "Tempo de refeição", "minutos", 1.0, 240.0, 0),
            ],
        },
    ],
    contas: &[],
    linhas: &["entende", "engasgos", "refeicao"],
    grupo: &[],
};

const AJUDA: &[Opcao] = &[o("sozinho", "Sozinho"), o("com_ajuda", "Com ajuda"), o("nao_faz", "Não faz")];

const ATIVIDADES_DO_DIA: Ficha = Ficha {
    id: "atividades_do_dia",
    area: "terapia_ocupacional",
    areas: &["terapia_ocupacional", "fisioterapia"],
    nome: "Atividades do dia",
    texto: "O que a pessoa faz sozinha, com ajuda ou não faz. Sem nota.",
    credito: None,
    partes: &[
        Parte {
            nome: "Cuidar de si",
            campos: &[
                escolha("comer", "Comer", AJUDA),
                escolha("banho", "Tomar banho", AJUDA),
                escolha("vestir", "Vestir-se", AJUDA),
                escolha("banheiro", "Usar o banheiro", AJUDA),
                escolha("cama", "Sair da cama e da cadeira", AJUDA),
                escolha("andar", "Andar em casa", AJUDA),
                escolha("escada", "Subir escada", AJUDA),
            ],
        },
        Parte {
            nome: "Casa e rua",
            campos: &[
                escolha("cozinhar", "Cozinhar", AJUDA),
                escolha("compras", "Fazer compras", AJUDA),
                escolha("remedios", "Tomar os remédios", AJUDA),
                escolha("dinheiro", "Cuidar do dinheiro", AJUDA),
                escolha("telefone", "Usar o telefone", AJUDA),
                escolha("transporte", "Sair de casa", AJUDA),
            ],
        },
        Parte {
            nome: "Para a pessoa",
            campos: &[
                texto("meta", "O que ela quer voltar a fazer"),
                curto(
                    "Satisfação",
                    ajuda(
                        "Zero é nada, e 10 é muito.",
                        escala("satisfacao", "Satisfação com o que consegue fazer"),
                    ),
                ),
            ],
        },
    ],
    contas: &[],
    linhas: &["satisfacao"],
    grupo: &[],
};

const PE: Ficha = Ficha {
    id: "pe",
    area: "podologia",
    areas: &["podologia"],
    nome: "Ficha do pé",
    texto: "Pele, unhas, sensibilidade e pulso dos dois lados.",
    credito: None,
    partes: &[
        Parte {
            nome: "A pessoa",
            campos: &[
                escolha(
                    "diabetes",
                    "Tem diabetes",
                    &[o("sim", "Sim"), o("nao", "Não"), o("nao_sabe", "Não sabe")],
                ),
                escolha(
                    "calcado",
                    "Calçado que usa",
                    &[
                        o("adequado", "Adequado"),
                        o("aperta", "Aperta"),
                        o("largo", "Largo"),
                        o("aberto", "Aberto"),
                    ],
                ),
                escala("dor", "Dor"),
            ],
        },
        Parte {
            nome: "Pele e unhas",
            campos: &[
                lados(
                    "pele",
                    "Pele",
                    &[
                        o("sem_alteracao", "Sem alteração"),
                        o("ressecada", "Ressecada"),
                        o("fissura", "Com fissura"),
                        o("calo", "Com calo"),
                        o("bolha", "Com bolha"),
                        o("ferida", "Com ferida"),
                    ],
                ),
                lados(
                    "unhas",
                    "Unhas",
                    &[
                        o("sem_alteracao", "Sem alteração"),
                        o("encravada", "Encravada"),
                        o("grossa", "Grossa"),
                        o("descolada", "Descolada"),
                        o("mudou_de_cor", "Mudou de cor"),
                    ],
                ),
                texto("onde", "Onde fica e como está"),
            ],
        },
        Parte {
            nome: "Sensibilidade e circulação",
            campos: &[
                ajuda(
                    "Com o fio de 10 gramas, de olhos fechados (IWGDF, Practical guidelines, 2023).",
                    curto(
                        "Sensibilidade",
                        lados(
                            "sensibilidade",
                            "Sente o toque do monofilamento",
                            &[o("sente", "Sente"), o("nao_sente", "Não sente")],
                        ),
                    ),
                ),
                lados(
                    "pulso",
                    "Pulso do pé",
                    &[o("presente", "Presente"), o("fraco", "Fraco"), o("ausente", "Não sentiu")],
                ),
                lados(
                    "temperatura",
                    "Temperatura ao toque",
                    &[o("morno", "Morno"), o("frio", "Frio"), o("quente", "Quente")],
                ),
            ],
        },
    ],
    contas: &[],
    linhas: &["dor"],
    grupo: &[],
};

const PELE: Ficha = Ficha {
    id: "pele",
    area: "estetica",
    areas: &["estetica", "medica"],
    nome: "Ficha da pele",
    texto: "Fototipo, oleosidade, manchas e o que a pessoa quer mudar.",
    credito: None,
    partes: &[
        Parte {
            nome: "Pele",
            campos: &[
                ajuda(
                    "Classificação de Fitzpatrick (DermNet, Skin phototype).",
                    escolha(
                        "fototipo",
                        "Fototipo",
                        &[
                            o("1", "I, sempre queima e não bronzeia"),
                            o("2", "II, queima fácil e bronzeia pouco"),
                            o("3", "III, bronzeia depois de queimar"),
                            o("4", "IV, queima pouco e bronzeia fácil"),
                            o("5", "V, raramente queima e bronzeia muito"),
                            o("6", "VI, nunca queima e bronzeia sempre"),
                        ],
                    ),
                ),
                escolha(
                    "oleosidade",
                    "Oleosidade",
                    &[o("seca", "Seca"), o("normal", "Normal"), o("mista", "Mista"), o("oleosa", "Oleosa")],
                ),
                escolha("sensivel", "Fica vermelha ou arde fácil", SIM_NAO),
                escolha(
                    "protetor",
                    "Usa protetor solar",
                    &[o("todo_dia", "Todo dia"), o("as_vezes", "Às vezes"), o("nao", "Não")],
                ),
            ],
        },
        Parte {
            nome: "O que se vê",
            campos: &[
                escolha(
                    "manchas",
                    "Manchas",
                    &[o("nao", "Não"), o("poucas", "Poucas"), o("muitas", "Muitas")],
                ),
                escolha(
                    "linhas",
                    "Linhas",
                    &[
                        o("nao", "Não"),
                        o("no_movimento", "Só no movimento"),
                        o("no_repouso", "Também no repouso"),
                    ],
                ),
                escolha("cicatriz", "Cicatriz", SIM_NAO),
                texto("onde", "Onde"),
            ],
        },
        Parte {
            nome: "Para a pessoa",
            campos: &[
                texto("incomoda", "O que incomoda"),
                curto(
                    "Satisfação",
                    ajuda("Zero é nada, e 10 é muito.", escala("satisfacao", "Satisfação com a pele")),
                ),
            ],
        },
    ],
    contas: &[],
    linhas: &["satisfacao"],
    grupo: &[],
};

pub const FICHAS: &[Ficha] = &[
    SINAIS,
    ANTROPOMETRIA,
    GESTACAO,
    SINAIS_ANIMAL,
    DOR_E_MOVIMENTO,
    PHQ9,
    GAD7,
    FALA_E_DEGLUTICAO,
    ATIVIDADES_DO_DIA,
    PE,
    PELE,
];

/// As fichas que esta área usa. Sem área, todas.
#[must_use]
pub fn da_area(area: Option<&str>) -> Vec<&'static Ficha> {
    FICHAS.iter().filter(|f| area.is_none_or(|a| f.areas.contains(&a))).collect()
}

pub fn acha(id: &str) -> Resposta<&'static Ficha> {
    FICHAS
        .iter()
        .find(|f| f.id == id)
        .ok_or_else(|| Erro::invalido("ficha_desconhecida", "Esta ficha não existe."))
}

/// `2026-12-21` vira dia. Data que não existe, nada.
pub fn dia_de(t: &str) -> Option<time::Date> {
    time::Date::parse(t, time::macros::format_description!("[year]-[month]-[day]")).ok()
}

/// `0,3` e `200`, como a pessoa escreve.
pub fn escrito(v: f64) -> String {
    let t = format!("{v}");
    t.replace('.', ",")
}

/// `casas` de verdade: `72,456 kg` vira `72,46`.
pub fn arredonda(v: f64, casas: u8) -> f64 {
    let m = 10f64.powi(i32::from(casas));
    // A folga mínima desfaz o 1,005 que o computador guarda como 1,00499.
    (v * m + 1e-9_f64.copysign(v)).round() / m
}

fn fora(c: &Campo, que: &str) -> Erro {
    Erro::invalido("fora_da_faixa", format!("{}: {que}", c.nome))
}

fn numero_certo(c: &Campo, v: &Value) -> Resposta<Value> {
    let v = v.as_f64().filter(|v| v.is_finite()).ok_or_else(|| fora(c, "escreva um número."))?;
    let (min, max) = (c.min.unwrap_or(f64::MIN), c.max.unwrap_or(f64::MAX));
    let v = arredonda(v, c.casas);
    if v < min || v > max {
        let un = c.unidade.map(|u| format!(" {u}")).unwrap_or_default();
        return Err(fora(c, &format!("vai de {} a {}{un}.", escrito(min), escrito(max))));
    }
    Ok(v.into())
}

fn opcao_certa(c: &Campo, v: &Value) -> Resposta<Value> {
    c.opcoes
        .iter()
        .find(|o| o.v.igual(v))
        .map(|o| o.v.json())
        .ok_or_else(|| fora(c, "escolha uma das opções."))
}

fn certo(c: &Campo, v: &Value) -> Resposta<Option<Value>> {
    let um = |v: &Value| if c.opcoes.is_empty() { numero_certo(c, v) } else { opcao_certa(c, v) };
    Ok(match c.tipo {
        _ if v.is_null() => None,
        Tipo::Numero | Tipo::Escala => Some(numero_certo(c, v)?),
        Tipo::Escolha => Some(opcao_certa(c, v)?),
        Tipo::Texto => {
            let t = v.as_str().ok_or_else(|| fora(c, "escreva um texto."))?;
            crate::comum::texto(Some(t.to_owned()), 2000, c.nome)?.map(Value::String)
        }
        Tipo::Dia => {
            let d = v
                .as_str()
                .and_then(dia_de)
                .filter(|d| (1900..=2100).contains(&d.year()))
                .ok_or_else(|| fora(c, "confira a data."))?;
            Some(d.to_string().into())
        }
        Tipo::Lado => {
            let l = v.as_object().ok_or_else(|| fora(c, "diga o lado."))?;
            if l.keys().any(|k| k != "d" && k != "e") {
                return Err(fora(c, "só tem direito e esquerdo."));
            }
            let mut sai = Map::new();
            for (k, v) in l.iter().filter(|(_, v)| !v.is_null()) {
                sai.insert(k.clone(), um(v)?);
            }
            (!sai.is_empty()).then_some(Value::Object(sai))
        }
    })
}

/// O que só se confere olhando dois campos juntos. Devolve o campo e a recusa.
fn combina(f: &Ficha, v: &Valores) -> Option<(&'static str, Erro)> {
    let n = |id: &str| v.get(id).and_then(Value::as_f64);
    match f.id {
        "dor_e_movimento" => {
            let negativo = v
                .get("graus")
                .and_then(Value::as_object)
                .is_some_and(|l| l.values().any(|g| g.as_f64().is_some_and(|g| g < 0.0)));
            let pode = matches!(v.get("movimento").and_then(Value::as_str), Some("extensao" | "dorsiflexao"));
            (negativo && !pode).then(|| {
                let e = Erro::invalido(
                    "fora_da_faixa",
                    "Amplitude: vai de 0 a 200 graus. Negativo só vale na extensão e na dorsiflexão, quando falta para chegar ao zero.",
                );
                ("graus", e)
            })
        }
        "sinais" => n("maxima").zip(n("minima")).is_some_and(|(a, b)| a <= b).then(|| {
            let e =
                Erro::invalido("fora_da_faixa", "Pressão: a máxima é maior que a mínima. Confira as duas.");
            ("minima", e)
        }),
        _ => None,
    }
}

/// O que vai para o banco: só campo da ficha, dentro da faixa e com as casas dela. Vazio sai.
pub fn confere(f: &Ficha, v: &Valores) -> Resposta<Valores> {
    let mut sai = Map::new();
    for (id, v) in v {
        let c = f.campo(id).ok_or_else(|| {
            Erro::invalido("campo_desconhecido", "A ficha mudou. Recarregue a tela e confira.")
        })?;
        if let Some(v) = certo(c, v)? {
            sai.insert(id.clone(), v);
        }
    }
    if sai.is_empty() {
        return Err(Erro::invalido("vazia", "Preencha pelo menos um campo."));
    }
    if let Some((_, e)) = combina(f, &sai) {
        return Err(e);
    }
    Ok(sai)
}

/// Para a conta ao vivo: quem está no meio da digitação ainda não errou. O que não serve fica de fora, com o nome.
pub fn aproveita(f: &Ficha, v: &Valores) -> (Valores, Vec<&'static str>) {
    let (mut sai, mut fora) = (Map::new(), vec![]);
    for c in f.campos() {
        match v.get(c.id).map(|v| certo(c, v)) {
            Some(Ok(Some(v))) => {
                sai.insert(c.id.to_owned(), v);
            }
            Some(Err(_)) => fora.push(c.id),
            _ => {}
        }
    }
    if let Some((id, _)) = combina(f, &sai) {
        sai.remove(id);
        fora.push(id);
    }
    (sai, fora)
}

/// O que a pessoa precisa ver na hora. Não é diagnóstico.
pub fn avisos(ficha: &str, v: &Valores) -> Vec<&'static str> {
    let pensa = ficha == "phq9" && v.get("p9").and_then(Value::as_f64).is_some_and(|v| v > 0.0);
    if pensa {
        vec!["A pergunta 9 foi marcada. Converse sobre isso agora, antes de a pessoa sair."]
    } else {
        vec![]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use nucleo::areas;
    use serde_json::json;

    use super::*;

    fn v(j: Value) -> Valores {
        serde_json::from_value(j).unwrap()
    }

    #[test]
    fn toda_ficha_se_desenha_sozinha() {
        for f in FICHAS {
            assert_eq!(f.areas.first(), Some(&f.area), "{}", f.id);
            assert!(f.areas.iter().all(|a| areas::acha(a).is_some()), "{}", f.id);
            let mut ids: Vec<&str> = f.campos().map(|c| c.id).chain(f.contas.iter().map(|c| c.id)).collect();
            assert!(f.linhas.iter().chain(f.grupo).all(|l| ids.contains(l)), "{}", f.id);
            let quantos = ids.len();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), quantos, "{} tem nome repetido", f.id);
            for c in f.campos() {
                let com_faixa = c.min.is_some() && c.max.is_some();
                let certo = match c.tipo {
                    Tipo::Numero | Tipo::Escala => com_faixa && c.opcoes.is_empty(),
                    Tipo::Escolha => !com_faixa && c.opcoes.len() > 1,
                    Tipo::Lado => com_faixa != (c.opcoes.len() > 1),
                    Tipo::Texto | Tipo::Dia => c.opcoes.is_empty(),
                };
                assert!(certo, "{}.{}", f.id, c.id);
                assert!(c.comum.iter().all(|x| x.de < x.ate && !x.fonte.is_empty()));
            }
            assert!(f.contas.iter().all(|c| !c.formula.is_empty() && !c.fonte.is_empty()));
            let tela = serde_json::to_string(f).unwrap();
            assert!(!tela.contains(['\u{2013}', '\u{2014}', '!']), "{}: travessão ou exclamação", f.id);
        }
        // Todas as áreas que a tela oferece com ficha têm pelo menos uma. Odonto usa a arcada.
        for a in areas::AREAS.iter().filter(|a| a.id != "odonto") {
            assert!(FICHAS.iter().any(|f| f.areas.contains(&a.id)), "{}", a.id);
        }
    }

    #[test]
    fn confere_a_faixa_e_diz_o_campo() {
        let f = acha("antropometria").unwrap();
        assert_eq!(
            confere(f, &v(json!({ "peso": 72.456, "altura": null }))).unwrap(),
            v(json!({ "peso": 72.46 }))
        );
        let e = confere(f, &v(json!({ "altura": 3 }))).unwrap_err().to_string();
        assert_eq!(e, "fora_da_faixa: Altura: vai de 30 a 260 cm.");
        for (j, codigo) in [
            (json!({}), "vazia"),
            (json!({ "peso": null }), "vazia"),
            (json!({ "peso": "72" }), "fora_da_faixa"),
            (json!({ "xis": 1 }), "campo_desconhecido"),
        ] {
            let e = confere(f, &v(j.clone())).unwrap_err().to_string();
            assert!(e.starts_with(codigo), "{j}: {e}");
        }
    }

    #[test]
    fn lado_e_escolha() {
        let f = acha("dor_e_movimento").unwrap();
        let bom = v(
            json!({ "articulacao": "joelho", "movimento": "extensao", "graus": { "d": -5, "e": 130 }, "forca": { "d": 4.0 } }),
        );
        let volta = confere(f, &bom).unwrap();
        assert_eq!(volta["forca"], json!({ "d": 4 }));
        for ruim in [
            json!({ "graus": 90 }),
            json!({ "graus": { "x": 1 } }),
            json!({ "graus": { "d": 900 } }),
            json!({ "forca": { "d": 6 } }),
            json!({ "forca": { "d": 3.5 } }),
            json!({ "articulacao": "asa" }),
            json!({ "dor": 11 }),
        ] {
            assert!(confere(f, &v(ruim.clone())).is_err(), "{ruim}");
        }
        assert!(
            confere(f, &v(json!({ "graus": { "d": null } }))).unwrap_err().to_string().starts_with("vazia")
        );
    }

    #[test]
    fn negativo_so_onde_falta_para_o_zero() {
        let f = acha("dor_e_movimento").unwrap();
        let j = |m: &str, g: i32| v(json!({ "articulacao": "joelho", "movimento": m, "graus": { "d": g } }));
        for (m, g) in [("extensao", -10), ("dorsiflexao", -5), ("flexao", 130), ("flexao", 0)] {
            assert!(confere(f, &j(m, g)).is_ok(), "{m} {g}");
        }
        for (m, g) in [("flexao", -30), ("abducao", -1), ("flexao", 900), ("extensao", -120)] {
            assert!(confere(f, &j(m, g)).is_err(), "{m} {g}");
        }
        assert!(confere(f, &v(json!({ "graus": { "e": -30 } }))).is_err());
        assert_eq!(aproveita(f, &j("flexao", -30)).1, ["graus"]);
    }

    #[test]
    fn a_enfermagem_preenche_sinais_e_nao_escala() {
        let de: Vec<&str> = FICHAS.iter().filter(|f| f.da_enfermagem()).map(|f| f.id).collect();
        assert_eq!(de, ["sinais", "antropometria", "sinais_animal"]);
        let f = acha("sinais").unwrap();
        assert!(confere(f, &v(json!({ "maxima": 120, "minima": 80 }))).is_ok());
        assert!(confere(f, &v(json!({ "maxima": 80, "minima": 120 }))).is_err());
    }

    #[test]
    fn dia_que_nao_existe_nao_entra() {
        let f = acha("gestacao").unwrap();
        let bom = v(json!({ "dum": "2026-08-10", "us_semanas": 9, "us_dias": 0 }));
        assert_eq!(confere(f, &bom).unwrap()["dum"], "2026-08-10");
        for ruim in ["2026-02-30", "10/08/2026", "0026-08-10", ""] {
            assert!(confere(f, &v(json!({ "dum": ruim }))).is_err(), "{ruim}");
        }
        assert!(confere(f, &v(json!({ "us_dias": 7 }))).is_err());
    }

    #[test]
    fn no_meio_da_digitacao_ninguem_errou() {
        let f = acha("antropometria").unwrap();
        let (bom, fora) = aproveita(f, &v(json!({ "peso": 70, "altura": 1, "nada": 3 })));
        assert_eq!((bom, fora), (v(json!({ "peso": 70.0 })), vec!["altura"]));
    }

    #[test]
    fn so_a_pergunta_9_avisa() {
        assert!(avisos("phq9", &v(json!({ "p9": 0, "p1": 3 }))).is_empty());
        assert_eq!(avisos("phq9", &v(json!({ "p9": 1 }))).len(), 1);
        assert!(avisos("gad7", &v(json!({ "p7": 3 }))).is_empty());
    }

    #[test]
    fn arredonda_como_no_papel() {
        for (v, casas, da) in [(1.005, 2, 1.01), (22.857, 1, 22.9), (-1.25, 1, -1.3), (1648.75, 0, 1649.0)] {
            assert!((arredonda(v, casas) - da).abs() < 1e-9, "{v}");
        }
    }
}
