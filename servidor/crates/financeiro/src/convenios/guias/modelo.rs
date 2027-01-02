//! Os campos da guia de consulta e da guia de serviço (SP/SADT), na ordem do papel. Modelo do Padrão TISS, Componente de
//! Conteúdo e Estrutura 202511, da ANS. A mesma lista serve à tela de digitar no portal, ao aviso do que falta e ao papel.

use std::collections::BTreeMap;

use papel::{CampoDaGuia, Guia, SecaoDaGuia, escrita::em_data};
use serde::Serialize;
use time::Date;

use super::tabelas;

/// De onde o campo vem, para a tela levar a pessoa ao lugar certo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Onde {
    Convenio,
    Servico,
    Clinica,
    Paciente,
    Profissional,
    Guia,
}
use Onde::{Clinica, Convenio, Guia as DaGuia, Paciente, Profissional, Servico};

#[derive(Debug, Clone, Serialize)]
pub struct Campo {
    /// O número do campo no padrão.
    pub n: &'static str,
    pub nome: &'static str,
    pub valor: String,
    /// O código por extenso: "Não é acidente".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diz: Option<&'static str>,
    pub tam: usize,
    pub onde: Onde,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabela: Option<&'static str>,
    /// A guia não vale sem ele, e ele está vazio.
    pub falta: bool,
    /// A Silvea supôs. Vale conferir.
    pub confira: bool,
    /// Alguém escreveu por cima, só nesta guia.
    pub mudou: bool,
    /// Dá para escrever por cima.
    pub muda: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sugere: Option<String>,
    /// Só existe no papel: lugar de assinar e de datar à mão.
    #[serde(skip)]
    so_papel: bool,
    #[serde(skip)]
    obrigatorio: bool,
    #[serde(skip)]
    largura: u8,
}

#[derive(Debug, Clone, Serialize)]
pub struct Secao {
    pub titulo: &'static str,
    pub linhas: Vec<Vec<Campo>>,
    #[serde(skip)]
    repete: u8,
}

fn c(
    n: &'static str,
    nome: &'static str,
    tam: usize,
    largura: u8,
    onde: Onde,
    valor: impl Into<String>,
) -> Campo {
    let valor: String = valor.into();
    Campo {
        n,
        nome,
        valor: valor.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(tam).collect(),
        diz: None,
        tam,
        onde,
        tabela: None,
        falta: false,
        confira: false,
        mudou: false,
        muda: true,
        sugere: None,
        so_papel: false,
        obrigatorio: false,
        largura,
    }
}
impl Campo {
    fn obriga(mut self) -> Self {
        self.obrigatorio = true;
        self
    }
    fn so_se(mut self, sim: bool) -> Self {
        self.obrigatorio = sim;
        self
    }
    fn da(mut self, tabela: &'static str) -> Self {
        self.tabela = Some(tabela);
        self
    }
    fn confira(mut self) -> Self {
        self.confira = true;
        self
    }
    fn sugere(mut self, v: Option<impl Into<String>>) -> Self {
        self.sugere = v.map(Into::into);
        self
    }
    /// Vem da conta ou de outro campo: corrige-se lá.
    fn preso(mut self) -> Self {
        self.muda = false;
        self
    }
    fn papel(mut self) -> Self {
        self.so_papel = true;
        self
    }
}

/// O que se sabe de um atendimento, antes de virar campo.
#[derive(Debug, Clone, Default)]
pub struct Sabe {
    pub numero: String,
    pub registro_ans: Option<String>,
    pub codigo_na_operadora: Option<String>,
    pub tipo_consulta: Option<String>,
    pub carteira: Option<String>,
    pub carteira_vale: Option<Date>,
    /// Até 30 dias de vida pode estar sendo atendido pela carteira da mãe: aí a pessoa diz.
    pub recem_nascido: bool,
    pub nome: String,
    pub nome_social: Option<String>,
    pub contratado: String,
    /// O contratado é uma empresa: a guia pede quem executou.
    pub empresa: bool,
    pub cnes: Option<String>,
    pub quem: String,
    pub quem_cpf: Option<String>,
    pub conselho: String,
    pub registro: String,
    pub uf: String,
    pub cbo: Option<String>,
    pub cbo_sugere: Option<&'static str>,
    pub dia: Option<Date>,
    pub por_video: bool,
    pub retorno: bool,
    pub primeira: bool,
    pub servico: String,
    pub tabela: Option<String>,
    pub codigo: Option<String>,
    /// `consulta` ou o tipo de atendimento.
    pub guia: Option<String>,
    pub valor: i64,
    pub senha: Option<String>,
    pub senha_vale: Option<Date>,
    pub pede_senha: bool,
    /// O que alguém escreveu por cima.
    pub campos: BTreeMap<String, String>,
}

/// O procedimento pedido e o feito são o mesmo: quem corrige um corrige o outro.
fn igual(n: &str) -> Option<&'static str> {
    const PARES: [(&str, &str); 3] = [("24", "39"), ("25", "40"), ("26", "41")];
    PARES.iter().find_map(|(a, b)| if *a == n { Some(*b) } else { (*b == n).then_some(*a) })
}

/// "210,00", sem cifrão: é assim que o portal aceita. Zero é que ninguém disse quanto o convênio paga: sai vazio, e falta.
fn valor(centavos: i64) -> String {
    if centavos == 0 {
        return String::new();
    }
    format!("{},{:02}", centavos / 100, centavos % 100)
}
fn dia(d: Option<Date>) -> String {
    d.map(em_data).unwrap_or_default()
}
fn um(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

/// Sem CNES, o padrão manda escrever sete noves. Sem código na operadora, quem só solicita leva catorze.
const SEM_CNES: &str = "9999999";

impl Sabe {
    pub fn de_consulta(&self) -> bool {
        match self.guia.as_deref() {
            Some(g) => g == "consulta",
            None => {
                let n = self.servico.trim().to_lowercase();
                n.starts_with("consulta") || n.starts_with("retorno") || n.starts_with("teleconsulta")
            }
        }
    }
    fn conselho_no_tiss(&self) -> &'static str {
        let c = self.conselho.trim().to_uppercase();
        let c = if c == "CREFONO" { "CRFA" } else { &c };
        tabelas::CONSELHOS.iter().find(|o| o.1 == c).map_or(if c.is_empty() { "" } else { "10" }, |o| o.0)
    }
    fn tabela(&self) -> String {
        self.tabela.clone().unwrap_or_else(|| if self.codigo.is_some() { "22".into() } else { String::new() })
    }
    fn tipo_de_consulta(&self) -> String {
        if self.retorno {
            "2".into()
        } else if self.primeira {
            "1".into()
        } else {
            um(&self.tipo_consulta)
        }
    }
    fn regime(&self) -> Campo {
        c("", "Regime de atendimento", 2, 12, DaGuia, if self.por_video { "05" } else { "01" })
            .obriga()
            .da("regime")
    }
    fn acidente(&self, n: &'static str) -> Campo {
        c(n, "Indicação de acidente", 1, 12, DaGuia, "9").obriga().confira().da("acidente")
    }

    pub fn monta(&self) -> Vec<Secao> {
        let mut secoes = if self.de_consulta() { self.consulta() } else { self.servico() };
        for campo in secoes.iter_mut().flat_map(|s| s.linhas.iter_mut()).flatten() {
            let escrito = self.campos.get(campo.n).or_else(|| self.campos.get(igual(campo.n)?));
            if let Some(v) = escrito.filter(|_| campo.muda) {
                campo.valor.clone_from(v);
                campo.mudou = true;
                campo.confira = false;
            }
            campo.falta = campo.obrigatorio && campo.valor.is_empty();
            campo.diz = campo.tabela.and_then(|t| tabelas::diz(t, &campo.valor));
            if !campo.valor.is_empty() {
                campo.sugere = None;
            }
        }
        secoes
    }

    fn consulta(&self) -> Vec<Secao> {
        let n = |mut campo: Campo, n: &'static str| {
            campo.n = n;
            campo
        };
        let senha = self.senha.as_ref().map(|s| format!("Senha de autorização: {s}")).unwrap_or_default();
        vec![
            Secao {
                titulo: "",
                linhas: vec![vec![
                    c("2", "Nº da guia no prestador", 20, 24, DaGuia, &*self.numero).obriga().preso(),
                    c("1", "Registro ANS", 6, 18, Convenio, um(&self.registro_ans)).obriga(),
                    c("3", "Nº da guia atribuído pela operadora", 20, 58, DaGuia, ""),
                ]],
                repete: 0,
            },
            Secao {
                titulo: "Dados do beneficiário",
                linhas: vec![
                    vec![
                        c("4", "Número da carteira", 20, 50, Paciente, um(&self.carteira)).obriga(),
                        c("5", "Validade da carteira", 10, 25, Paciente, dia(self.carteira_vale)),
                        self.recem("6"),
                    ],
                    vec![c("26", "Nome social", 70, 100, Paciente, um(&self.nome_social))],
                    vec![c("7", "Nome", 70, 100, Paciente, &*self.nome).obriga()],
                ],
                repete: 0,
            },
            Secao {
                titulo: "Dados do contratado",
                linhas: vec![
                    vec![
                        c("9", "Código na operadora", 14, 24, Convenio, um(&self.codigo_na_operadora))
                            .obriga(),
                        c("10", "Nome do contratado", 70, 58, Clinica, &*self.contratado).obriga(),
                        c("11", "Código CNES", 7, 18, Clinica, self.cnes.as_deref().unwrap_or(SEM_CNES))
                            .obriga(),
                    ],
                    vec![
                        c("12", "Nome do profissional executante", 70, 44, Profissional, &*self.quem)
                            .so_se(self.empresa),
                        c("13", "Conselho profissional", 2, 12, Profissional, self.conselho_no_tiss())
                            .obriga()
                            .da("conselho"),
                        c("14", "Número no conselho", 15, 18, Profissional, &*self.registro).obriga(),
                        c("15", "UF", 2, 8, Profissional, &*self.uf).obriga(),
                        self.ocupacao("16"),
                    ],
                ],
                repete: 0,
            },
            Secao {
                titulo: "Dados do atendimento e procedimento realizado",
                linhas: vec![
                    vec![
                        self.acidente("17"),
                        c("27", "Cobertura especial", 2, 20, DaGuia, "").da("cobertura"),
                        n(self.regime(), "28"),
                        c("29", "Saúde ocupacional", 2, 20, DaGuia, "").da("ocupacional"),
                    ],
                    vec![
                        c("18", "Data do atendimento", 10, 18, DaGuia, dia(self.dia)).obriga(),
                        c("19", "Tipo de consulta", 1, 14, DaGuia, self.tipo_de_consulta())
                            .obriga()
                            .da("consulta"),
                        c("20", "Tabela", 2, 12, Servico, self.tabela())
                            .obriga()
                            .da("procedimento")
                            .sugere(Some("22")),
                        c("21", "Código do procedimento", 10, 30, Servico, um(&self.codigo))
                            .obriga()
                            .sugere(Some("10101012")),
                        c("22", "Valor do procedimento", 9, 20, Servico, valor(self.valor)).obriga().preso(),
                    ],
                    vec![
                        c("23", "Observação ou justificativa", 500, 100, DaGuia, senha)
                            .so_se(self.pede_senha),
                    ],
                ],
                repete: 0,
            },
            Secao {
                titulo: "",
                linhas: vec![vec![
                    c("24", "Assinatura do profissional executante", 0, 50, DaGuia, "").papel(),
                    c("25", "Assinatura do beneficiário ou responsável", 0, 50, DaGuia, "").papel(),
                ]],
                repete: 0,
            },
        ]
    }

    fn recem(&self, n: &'static str) -> Campo {
        let campo = c(n, "Atendimento a RN", 1, 25, Paciente, if self.recem_nascido { "" } else { "N" });
        campo.obriga().da("sim_nao")
    }
    fn ocupacao(&self, n: &'static str) -> Campo {
        c(n, "Código CBO", 6, 18, Profissional, um(&self.cbo)).obriga().da("cbo").sugere(self.cbo_sugere)
    }

    #[allow(clippy::too_many_lines)]
    fn servico(&self) -> Vec<Secao> {
        let total = || valor(self.valor);
        let dois = |n: &'static str, mut campo: Campo| {
            campo.n = n;
            campo
        };
        let tipo = um(&self.guia);
        vec![
            Secao {
                titulo: "",
                linhas: vec![
                    vec![
                        c("2", "Nº da guia no prestador", 20, 26, DaGuia, &*self.numero).obriga().preso(),
                        c("1", "Registro ANS", 6, 18, Convenio, um(&self.registro_ans)).obriga(),
                        c("3", "Nº da guia principal", 20, 56, DaGuia, ""),
                    ],
                    vec![
                        c("4", "Data da autorização", 10, 18, DaGuia, ""),
                        c("5", "Senha", 20, 28, DaGuia, um(&self.senha)).so_se(self.pede_senha),
                        c("6", "Validade da senha", 10, 18, DaGuia, dia(self.senha_vale)),
                        c("7", "Nº da guia atribuído pela operadora", 20, 36, DaGuia, ""),
                    ],
                ],
                repete: 0,
            },
            Secao {
                titulo: "Dados do beneficiário",
                linhas: vec![
                    vec![
                        c("8", "Número da carteira", 20, 26, Paciente, um(&self.carteira)).obriga(),
                        c("9", "Validade da carteira", 10, 16, Paciente, dia(self.carteira_vale)),
                        c("89", "Nome social", 70, 44, Paciente, um(&self.nome_social)),
                        dois("12", Campo { largura: 14, ..self.recem("12") }),
                    ],
                    vec![c("10", "Nome", 70, 100, Paciente, &*self.nome).obriga()],
                ],
                repete: 0,
            },
            Secao {
                titulo: "Dados do solicitante",
                linhas: vec![
                    vec![
                        c("13", "Código na operadora", 14, 24, Convenio, um(&self.codigo_na_operadora))
                            .obriga(),
                        c("14", "Nome do contratado", 70, 76, Clinica, &*self.contratado).obriga().confira(),
                    ],
                    vec![
                        c("15", "Nome do profissional solicitante", 70, 36, Profissional, &*self.quem)
                            .so_se(self.empresa)
                            .confira(),
                        c("16", "Conselho", 2, 8, Profissional, self.conselho_no_tiss())
                            .obriga()
                            .da("conselho"),
                        c("17", "Número no conselho", 15, 14, Profissional, &*self.registro).obriga(),
                        c("18", "UF", 2, 6, Profissional, &*self.uf).obriga(),
                        Campo { largura: 10, ..self.ocupacao("19") },
                        c("20", "Assinatura do profissional solicitante", 0, 26, DaGuia, "").papel(),
                    ],
                ],
                repete: 0,
            },
            Secao {
                titulo: "Dados da solicitação e procedimentos solicitados",
                linhas: vec![
                    vec![
                        c("21", "Caráter do atendimento", 1, 14, DaGuia, "1")
                            .obriga()
                            .confira()
                            .da("carater"),
                        c("22", "Data da solicitação", 10, 14, DaGuia, dia(self.dia)),
                        c("23", "Indicação clínica", 500, 54, DaGuia, ""),
                        c("90", "Cobertura especial", 2, 18, DaGuia, "").da("cobertura"),
                    ],
                    vec![
                        c("24", "Tabela", 2, 8, Servico, self.tabela())
                            .obriga()
                            .da("procedimento")
                            .sugere(Some("22")),
                        c("25", "Código do procedimento", 10, 20, Servico, um(&self.codigo)).obriga(),
                        c("26", "Descrição", 150, 52, Servico, &*self.servico).obriga(),
                        c("27", "Qtde. solic.", 3, 10, DaGuia, "1").obriga(),
                        c("28", "Qtde. aut.", 3, 10, DaGuia, if self.senha.is_some() { "1" } else { "" }),
                    ],
                ],
                repete: 4,
            },
            Secao {
                titulo: "Dados do contratado executante",
                linhas: vec![vec![
                    c("29", "Código na operadora", 14, 24, Convenio, um(&self.codigo_na_operadora)).obriga(),
                    c("30", "Nome do contratado", 70, 62, Clinica, &*self.contratado).obriga(),
                    c("31", "Código CNES", 7, 14, Clinica, self.cnes.as_deref().unwrap_or(SEM_CNES)).obriga(),
                ]],
                repete: 0,
            },
            Secao {
                titulo: "Dados do atendimento",
                linhas: vec![vec![
                    c("32", "Tipo de atendimento", 2, 17, Servico, &*tipo).obriga().da("atendimento"),
                    Campo { largura: 17, ..self.acidente("33") },
                    c(
                        "34",
                        "Tipo de consulta",
                        1,
                        15,
                        DaGuia,
                        if tipo == "04" { self.tipo_de_consulta() } else { String::new() },
                    )
                    .so_se(tipo == "04")
                    .da("consulta"),
                    c("35", "Motivo do encerramento", 2, 17, DaGuia, ""),
                    Campo { largura: 17, ..dois("91", self.regime()) },
                    c("92", "Saúde ocupacional", 2, 17, DaGuia, "").da("ocupacional"),
                ]],
                repete: 0,
            },
            Secao {
                titulo: "Dados da execução e procedimentos realizados",
                linhas: vec![vec![
                    c("36", "Data", 10, 9, DaGuia, dia(self.dia)).obriga(),
                    c("37", "Hora inicial", 5, 6, DaGuia, ""),
                    c("38", "Hora final", 5, 6, DaGuia, ""),
                    c("39", "Tabela", 2, 5, Servico, self.tabela())
                        .obriga()
                        .da("procedimento")
                        .sugere(Some("22")),
                    c("40", "Código do procedimento", 10, 12, Servico, um(&self.codigo)).obriga(),
                    c("41", "Descrição", 150, 27, Servico, &*self.servico).obriga(),
                    c("42", "Qtde.", 3, 5, DaGuia, "1").obriga().preso(),
                    c("43", "Via", 1, 4, DaGuia, ""),
                    c("44", "Téc.", 1, 4, DaGuia, ""),
                    c("45", "Fator", 4, 6, DaGuia, "1,00").obriga().preso(),
                    c("46", "Valor unitário", 9, 8, Servico, total()).obriga().preso(),
                    c("47", "Valor total", 9, 8, Servico, total()).obriga().preso(),
                ]],
                repete: 4,
            },
            Secao {
                titulo: "Identificação dos profissionais executantes",
                linhas: vec![vec![
                    c("48", "Seq. ref.", 2, 6, DaGuia, "01").obriga(),
                    c("49", "Grau part.", 2, 6, DaGuia, ""),
                    c("50", "Código na operadora ou CPF", 14, 17, Profissional, um(&self.quem_cpf)).obriga(),
                    c("51", "Nome do profissional", 70, 36, Profissional, &*self.quem).obriga(),
                    c("52", "Conselho", 2, 7, Profissional, self.conselho_no_tiss()).obriga().da("conselho"),
                    c("53", "Número no conselho", 15, 13, Profissional, &*self.registro).obriga(),
                    c("54", "UF", 2, 5, Profissional, &*self.uf).obriga(),
                    Campo { largura: 10, ..self.ocupacao("55") },
                ]],
                repete: 3,
            },
            Secao {
                titulo: "",
                linhas: vec![
                    vec![
                        c(
                            "56",
                            "Datas e assinaturas do beneficiário nos procedimentos em série",
                            0,
                            100,
                            DaGuia,
                            "",
                        )
                        .papel(),
                    ],
                    vec![c("58", "Observação ou justificativa", 500, 100, DaGuia, "")],
                    vec![
                        c("59", "Total de procedimentos", 9, 14, Servico, total()).obriga().preso(),
                        c("60", "Total de taxas e aluguéis", 9, 14, DaGuia, ""),
                        c("61", "Total de materiais", 9, 14, DaGuia, ""),
                        c("62", "Total de OPME", 9, 14, DaGuia, ""),
                        c("63", "Total de medicamentos", 9, 14, DaGuia, ""),
                        c("64", "Total de gases medicinais", 9, 14, DaGuia, ""),
                        c("65", "Total geral", 9, 16, Servico, total()).obriga().preso(),
                    ],
                    vec![
                        c("66", "Assinatura do responsável pela autorização", 0, 33, DaGuia, "").papel(),
                        c("67", "Assinatura do beneficiário ou responsável", 0, 34, DaGuia, "").papel(),
                        c("68", "Assinatura do contratado", 0, 33, DaGuia, "").papel(),
                    ],
                ],
                repete: 0,
            },
        ]
    }
}

/// O que falta, sem repetir: o mesmo dado aparece em mais de um campo da guia de serviço.
pub fn faltas(secoes: &[Secao]) -> Vec<(&'static str, Onde)> {
    let mut v: Vec<(&'static str, Onde)> = vec![];
    for campo in secoes.iter().flat_map(|s| &s.linhas).flatten().filter(|c| c.falta) {
        let nome = match campo.nome {
            "Conselho" => "Conselho profissional",
            "Valor unitário" | "Valor total" | "Total de procedimentos" | "Total geral" => {
                "Valor do procedimento"
            }
            n => n,
        };
        if !v.contains(&(nome, campo.onde)) {
            v.push((nome, campo.onde));
        }
    }
    v
}

/// Só o que se digita: assinatura e data à mão ficam no papel.
pub fn para_a_tela(secoes: Vec<Secao>) -> Vec<Secao> {
    secoes
        .into_iter()
        .map(|mut s| {
            s.linhas.iter_mut().for_each(|l| l.retain(|c| !c.so_papel));
            s.linhas.retain(|l| !l.is_empty());
            s
        })
        .filter(|s| !s.linhas.is_empty())
        .collect()
}

pub fn no_papel(consulta: bool, numero: &str, secoes: &[Secao]) -> Guia {
    let campo = |c: &Campo| CampoDaGuia {
        n: c.n.into(),
        nome: c.nome.into(),
        valor: c.valor.clone(),
        largura: c.largura,
        assina: c.so_papel,
        falta: c.falta,
    };
    Guia {
        titulo: if consulta { "Guia de consulta" } else { "Guia de serviço, SP/SADT" }.into(),
        numero: numero.into(),
        secoes: secoes
            .iter()
            .map(|s| SecaoDaGuia {
                titulo: s.titulo.into(),
                // O número da guia já vai no alto da folha.
                linhas: s
                    .linhas
                    .iter()
                    .map(|l| l.iter().filter(|c| c.n != "2").map(campo).collect())
                    .collect(),
                repete: s.repete,
            })
            .collect(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nair() -> Sabe {
        Sabe {
            numero: "12".into(),
            registro_ans: Some("123456".into()),
            codigo_na_operadora: Some("0099".into()),
            carteira: Some("0001 2345".into()),
            nome: "Nair Coelho".into(),
            contratado: "Clínica Lumiar".into(),
            empresa: true,
            quem: "Marina Falcão".into(),
            conselho: "CRM".into(),
            registro: "123456".into(),
            uf: "SP".into(),
            cbo: Some("225125".into()),
            dia: Some(time::macros::date!(2026 - 12 - 21)),
            primeira: true,
            servico: "Consulta".into(),
            codigo: Some("10101012".into()),
            valor: 21_000,
            ..Sabe::default()
        }
    }
    fn acha(s: &[Secao], n: &str) -> Campo {
        s.iter().flat_map(|s| &s.linhas).flatten().find(|c| c.n == n).unwrap().clone()
    }

    #[test]
    fn a_consulta_sai_inteira_e_na_ordem_do_papel() {
        let s = nair().monta();
        assert_eq!(faltas(&s), []);
        let ordem: Vec<&str> = s.iter().flat_map(|s| &s.linhas).flatten().map(|c| c.n).collect();
        assert_eq!(
            ordem,
            [
                "2", "1", "3", "4", "5", "6", "26", "7", "9", "10", "11", "12", "13", "14", "15", "16", "17",
                "27", "28", "29", "18", "19", "20", "21", "22", "23", "24", "25"
            ]
        );
        for (n, v) in [
            ("13", "06"),
            ("11", "9999999"),
            ("17", "9"),
            ("18", "21/12/2026"),
            ("19", "1"),
            ("20", "22"),
            ("22", "210,00"),
        ] {
            assert_eq!(acha(&s, n).valor, v, "campo {n}");
        }
    }

    #[test]
    fn o_que_nao_se_sabe_fica_em_branco_e_e_dito() {
        let vazia =
            Sabe { servico: "Consulta".into(), recem_nascido: true, pede_senha: true, ..Sabe::default() };
        let f: Vec<&str> = faltas(&vazia.monta()).into_iter().map(|f| f.0).collect();
        for nome in [
            "Registro ANS",
            "Número da carteira",
            "Atendimento a RN",
            "Código CBO",
            "Tipo de consulta",
            "Código do procedimento",
            "Observação ou justificativa",
        ] {
            assert!(f.contains(&nome), "{nome} em {f:?}");
        }
        // A suposição vem marcada, e some quando alguém escreve.
        assert!(acha(&vazia.monta(), "17").confira);
        let com = Sabe {
            campos: BTreeMap::from([("17".into(), "0".into()), ("2".into(), "999".into())]),
            ..nair()
        };
        let c = acha(&com.monta(), "17");
        assert_eq!((c.valor.as_str(), c.diz, c.mudou, c.confira), ("0", Some("Trabalho"), true, false));
        assert_eq!(acha(&com.monta(), "2").valor, "12", "o número da guia não se troca");
    }

    #[test]
    fn sem_valor_combinado_o_campo_sai_vazio_e_acusado() {
        for (servico, guia, campos) in
            [("Consulta", "consulta", &["22"][..]), ("Eletrocardiograma", "23", &["46", "47", "59", "65"])]
        {
            let sem = Sabe {
                servico: servico.into(),
                guia: Some(guia.into()),
                senha: Some("A1".into()),
                quem_cpf: Some("12345678909".into()),
                valor: 0,
                ..nair()
            };
            let s = sem.monta();
            assert_eq!(faltas(&s), [("Valor do procedimento", Servico)], "{servico}");
            let papel = no_papel(sem.de_consulta(), "12", &s);
            let do_papel: Vec<_> = papel.secoes.iter().flat_map(|s| &s.linhas).flatten().collect();
            for n in campos {
                let c = do_papel.iter().find(|c| c.n == *n).unwrap();
                assert_eq!((c.valor.as_str(), c.falta), ("", true), "campo {n}");
            }
            let com = Sabe { valor: 21_000, ..sem };
            assert_eq!(faltas(&com.monta()), []);
        }
    }

    #[test]
    fn servico_sai_na_guia_de_servico() {
        let mut ecg = Sabe { servico: "Eletrocardiograma".into(), ..nair() };
        assert!(!ecg.de_consulta());
        let f: Vec<&str> = faltas(&ecg.monta()).into_iter().map(|f| f.0).collect();
        assert_eq!(f, ["Tipo de atendimento", "Código na operadora ou CPF"]);
        ecg.guia = Some("23".into());
        ecg.senha = Some("A1".into());
        let s = ecg.monta();
        assert_eq!((acha(&s, "5").valor.as_str(), acha(&s, "32").diz), ("A1", Some("Exame")));
        assert_eq!(acha(&s, "65").valor, "210,00");
        // A consulta pode sair na guia de serviço, quando o convênio quer assim.
        let c = Sabe { guia: Some("04".into()), ..nair() };
        assert_eq!(acha(&c.monta(), "34").valor, "1");
    }
}
