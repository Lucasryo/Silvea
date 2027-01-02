//! Diz o que cada lista é e quanto confia nisso. Primeiro os formatos que o próprio sistema antigo documenta em público;
//! depois, qualquer lista, pelos nomes das colunas e pelo que está escrito nelas.

use ::planilha::Numerada;

use super::{
    super::aberto::nome_e_sobrenome,
    super::cabecalho::{Cabecalho, monta},
    super::entende::{Achada, acha_colunas, conhecidas, dia_e_hora, hora, limpo, parece, tem_dado},
    tipos::{ORDEM, campos},
};

/// Uma lista do formato conhecido: o nome do arquivo, o que ela é e as colunas que o nome sozinho não resolve.
type Conhecida = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

/// O pacote de saída do Prontuário Verde, como está na central de ajuda deles, em `exportacao/visao-geral-modelo-de-exportacao`,
/// lida em 24/12/2026. "Valot Total" é a grafia deles.
const PRONTUARIO_VERDE: &[Conhecida] = &[
    (
        "paciente",
        "pacientes",
        &[
            ("pac id", "codigo"),
            ("prontuario", ""),
            ("telefone1", "telefone"),
            ("nome responsavel", "responsavel_nome"),
            ("cpf responsavel", "responsavel_cpf"),
            ("origem do paciente", "conheceu"),
        ],
    ),
    ("paciente alerta retorno", "anotacoes", &[("data retorno", "dia")]),
    ("paciente anexo", "indice", &[("uri", "arquivo"), ("tipo", "titulo")]),
    (
        "paciente convenio",
        "complemento",
        &[("convenio", "convenio"), ("numero", "carteirinha"), ("plano", "")],
    ),
    (
        "paciente evolucao",
        "evolucoes",
        &[("data", "dia"), ("evolucao html", "texto"), ("documento", "arquivo"), ("profissional", "autor")],
    ),
    ("paciente orcamento", "anotacoes", &[]),
    (
        "paciente pagamento",
        "financeiro",
        &[
            ("data pagamento", "pago_em"),
            ("meio", "forma"),
            ("valor pago", "valor"),
            ("observacoes", "descricao"),
        ],
    ),
    ("paciente plano tratamento", "anotacoes", &[]),
    (
        "paciente prescricao",
        "evolucoes",
        &[
            ("data", "dia"),
            ("tipo", "titulo"),
            ("prescricao", "texto"),
            ("documento", "arquivo"),
            ("profissional", "autor"),
        ],
    ),
    ("profissional", "fora", &[]),
    ("tabela procedimentos", "procedimentos", &[("nome", "nome"), ("valor cobrado", "preco")]),
    ("agenda", "agenda", &[("telefone1", "telefone"), ("procedimento", "tipo"), ("tipo", "")]),
    (
        "boletos",
        "financeiro",
        &[
            ("nosso numero", "numero"),
            ("valor", "valor"),
            ("valor pago", "valor_pago"),
            ("data cancelamento", ""),
        ],
    ),
    ("contrato termo", "anotacoes", &[]),
    ("despesas", "financeiro", &[("numero", "numero"), ("plano contas", "categoria"), ("pago", "situacao")]),
    ("guias", "anotacoes", &[]),
];

#[derive(Debug)]
pub struct Parecer {
    pub tipo: &'static str,
    pub certeza: i16,
    pub colunas: Vec<Achada>,
    /// O formato é de um sistema que documenta a própria saída.
    pub sistema: Option<&'static str>,
}

/// Onde está o cabeçalho: relatório costuma começar com o nome da clínica e o período. `None` é lista sem cabeçalho.
pub fn cabecalho(primeiras: &[(i32, Vec<String>)]) -> Option<usize> {
    let todos: Vec<_> = ORDEM.iter().flat_map(|t| campos(t.0)).collect();
    let conta = |l: &[String]| conhecidas(&todos, l);
    if let Some(i) = primeiras.iter().position(|l| conta(&l.1) >= 2) {
        return Some(i);
    }
    let primeira = &primeiras.first()?.1;
    // Lista sem cabeçalho: a primeira linha já é alguém.
    let e_gente = primeira.iter().any(|v| nome_e_sobrenome(v));
    (conta(primeira) > 0 || !tem_dado(primeira) && !e_gente).then_some(0)
}

/// Os nomes das colunas, com o de cima quando o cabeçalho tem duas linhas.
pub fn nomes(primeiras: &[(i32, Vec<String>)], onde: usize) -> Cabecalho {
    let todos: Vec<_> = ORDEM.iter().flat_map(|t| campos(t.0)).collect();
    monta(primeiras, onde, &|l| conhecidas(&todos, l))
}

/// Só a última parte do caminho, sem a extensão: `Arquivo 1/PACIENTE_evolucao.csv` é `paciente evolucao`.
fn do_arquivo(caminho: &str) -> String {
    let n = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho);
    limpo(n.rsplit_once('.').map_or(n, |x| x.0))
}

fn tem(n: &str, partes: &[&str]) -> bool {
    partes.iter().any(|p| n.contains(p))
}

pub fn colunas_de(tipo: &str, nomes: Vec<String>, amostra: &Numerada) -> Vec<Achada> {
    let mut a = acha_colunas(tipo, &campos(tipo), nomes, amostra);
    let limpos: Vec<String> = a.iter().map(|x| limpo(&x.nome)).collect();
    // "Número" ao lado de "Convênio" é o da carteirinha, não o da casa.
    if tipo == "complemento"
        && limpos.iter().any(|n| n == "convenio")
        && !limpos.iter().any(|n| n == "rua" || n == "logradouro")
    {
        for x in a.iter_mut().filter(|x| x.campo.as_deref() == Some("numero")) {
            x.campo = Some("carteirinha".into());
        }
    }
    // Evolução sem coluna de nome conhecido: o texto é a coluna mais comprida.
    if tipo == "evolucoes" && !a.iter().any(|x| x.campo.as_deref() == Some("texto")) {
        let maior = (0..a.len()).filter(|i| a[*i].campo.is_none()).map(|i| (media(amostra, i), i)).max();
        if let Some((n, i)) = maior.filter(|m| m.0 > 20) {
            debug_assert!(n > 20);
            a[i].campo = Some("texto".into());
            a[i].como = Some("conteudo".into());
        }
    }
    a
}

/// Tamanho médio do que está escrito na coluna.
fn media(t: &Numerada, i: usize) -> usize {
    let l: Vec<usize> =
        t.iter().filter_map(|l| l.1.get(i)).filter(|v| !v.is_empty()).map(|v| v.chars().count()).collect();
    if l.is_empty() { 0 } else { l.iter().sum::<usize>() / l.len() }
}

pub fn olha(caminho: &str, folha: &str, nomes: Vec<String>, amostra: &Numerada) -> Parecer {
    let stem = do_arquivo(caminho);
    let limpos: Vec<String> = nomes.iter().map(|n| limpo(n)).collect();
    let ha = |l: &[&str]| limpos.iter().any(|n| l.contains(&n.as_str()));

    if let Some((_, tipo, mapa)) = PRONTUARIO_VERDE.iter().find(|c| c.0 == stem)
        && ha(&["nome paciente", "pac id", "fornecedor", "valor cobrado", "cli id"])
    {
        let mut colunas = colunas_de(tipo, nomes, amostra);
        for (nome, campo) in *mapa {
            let Some(i) = limpos.iter().position(|l| l == nome) else { continue };
            for c in &mut colunas {
                if c.campo.as_deref() == Some(campo) {
                    c.campo = None;
                }
            }
            colunas[i].campo = (!campo.is_empty()).then(|| (*campo).to_owned());
            colunas[i].como = Some("nome".into());
        }
        return Parecer { tipo, certeza: 100, colunas, sistema: Some("Prontuário Verde") };
    }

    let dica = format!("{} {}", stem, limpo(folha));
    let com = |p: &[&str]| limpos.iter().any(|n| tem(n, p));
    let p = |sim: bool, n: i32| if sim { n } else { 0 };
    let celula = |f: &dyn Fn(&str) -> bool| {
        (0..limpos.len()).any(|i| {
            let v: Vec<&String> =
                amostra.iter().take(40).filter_map(|l| l.1.get(i)).filter(|v| !v.is_empty()).collect();
            !v.is_empty() && v.iter().filter(|x| f(x)).count() * 10 >= v.len() * 7
        })
    };
    let longo = (0..limpos.len()).map(|i| media(amostra, i)).max().unwrap_or(0);
    let liga = ha(&[
        "paciente",
        "nome paciente",
        "nome do paciente",
        "cliente",
        "nome do cliente",
        "cpf do paciente",
        "patient name",
    ]) || com(&[
        "id paciente",
        "id do paciente",
        "codigo do paciente",
        "codigo paciente",
        "cod paciente",
        "pac id",
        "paciente id",
        "patient id",
        "prontuario",
    ]);
    let nome = ha(&["nome", "nome completo", "name", "full name", "first name", "given name"]);
    let dados_de_gente = [
        ha(&["cpf"]),
        com(&["nascimento", "data nasc", "dt nasc", "aniversario", "birth"]),
        com(&["telefone", "celular", "whatsapp", "phone", "fone"]),
        com(&["email", "e mail"]),
        com(&["cep", "endereco", "logradouro", "bairro", "rua"]),
        ha(&["sexo", "genero", "rg", "mae", "nome da mae", "estado civil", "profissao"]),
    ]
    .iter()
    .filter(|x| **x)
    .count() as i32;
    let valor = com(&["valor", "preco", "total pago"]) || ha(&["total", "saldo"]);
    let vence = com(&["vencimento", "pagamento", "pago em", "recebimento", "parcela"]);
    let dia = ha(&[
        "data",
        "dia",
        "data hora",
        "data e hora",
        "inicio",
        "data da consulta",
        "data do agendamento",
        "data do atendimento",
    ]) || com(&["data atend", "data evol", "data regist"]);
    let tem_hora = com(&["hora", "horario"])
        || celula(&|v| hora(v).is_some() && v.contains(':'))
        || celula(&|v| dia_e_hora(v).is_some_and(|x| x.1.is_some()));
    let escrito = com(&[
        "evolucao",
        "anamnese",
        "historia clinica",
        "texto",
        "conteudo",
        "queixa",
        "conduta",
        "prescricao",
    ]);

    let nota = |t: &str| -> i32 {
        match t {
            "pacientes" => {
                p(nome || ha(&["paciente", "nome do paciente"]), 25)
                    + dados_de_gente * 11
                    + p(tem(&dica, &["pacient", "client", "contat", "cadastro"]), 20)
                    - p(valor, 50)
                    - p(tem_hora, 40)
                    - p(longo > 200 && escrito, 50)
                    - p(liga && !nome && dia, 25)
            }
            "agenda" => {
                p(dia || celula(&|v| parece(v) == Some("dia")), 20)
                    + p(tem_hora, 30)
                    + p(com(&["duracao", "encaixe", "hora fim", "termino"]), 15)
                    + p(com(&["situacao", "status"]), 8)
                    + p(com(&["profissional", "medico", "dentista"]), 8)
                    + p(liga || nome, 10)
                    + p(tem(&dica, &["agenda", "compromiss", "horario", "consulta"]), 25)
                    - p(valor || vence, 25)
                    - p(escrito || longo > 120, 45)
                    - p(!tem_hora, 25)
            }
            "evolucoes" => {
                p(escrito, 45)
                    + p(longo > 60, 25)
                    + p(dia, 15)
                    + p(liga, 15)
                    + p(com(&["profissional", "medico", "autor", "usuario"]), 5)
                    + p(
                        tem(
                            &dica,
                            &[
                                "evoluc",
                                "prontuar",
                                "anamnes",
                                "histor",
                                "atendiment",
                                "prescric",
                                "registro",
                            ],
                        ),
                        25,
                    )
                    - p(valor, 40)
                    - p(dados_de_gente >= 3, 35)
                    - p(longo < 15 && !escrito, 45)
            }
            "financeiro" => {
                p(valor, 35)
                    + p(vence, 25)
                    + p(dia, 8)
                    + p(com(&["forma", "meio"]), 12)
                    + p(com(&["situacao", "status", "categoria", "plano de contas"]), 6)
                    + p(
                        tem(
                            &dica,
                            &[
                                "financ",
                                "pagament",
                                "receb",
                                "boleto",
                                "conta",
                                "despesa",
                                "caixa",
                                "lancament",
                                "fatura",
                                "parcela",
                            ],
                        ),
                        25,
                    )
                    - p(!valor, 60)
                    - p(!dia && !vence, 30)
            }
            "procedimentos" => {
                p(valor, 30)
                    + p(ha(&["procedimento", "servico", "nome", "descricao"]), 25)
                    + p(tem(&dica, &["procediment", "servic", "tabela", "preco"]), 25)
                    - p(!valor, 40)
                    - p(liga, 40)
                    - p(dia || vence, 40)
            }
            "alergias" => {
                p(com(&["alerg", "substancia"]), 45) + p(tem(&dica, &["alerg"]), 40)
                    - p(dados_de_gente >= 3, 60)
            }
            "remedios" => {
                p(com(&["medicamento", "remedio", "medicac", "farmaco"]), 45)
                    + p(com(&["posologia", "dose", "dosagem"]), 20)
                    + p(tem(&dica, &["medicament", "remedio", "medicac"]), 30)
                    - p(dados_de_gente >= 3, 60)
                    - p(com(&["alerg"]), 25)
            }
            "indice" => {
                p(
                    ha(&["uri", "caminho", "nome do arquivo", "nome arquivo", "arquivo", "path", "filename"]),
                    45,
                ) + p(celula(&|v| tem(&v.to_lowercase(), &[".pdf", ".jpg", ".jpeg", ".png", ".webp"])), 35)
                    + p(tem(&dica, &["anexo", "arquivo", "document", "imagen", "foto", "exame"]), 15)
                    - p(escrito && longo > 60, 50)
            }
            "complemento" => {
                p(liga, 15)
                    + p(com(&["convenio", "carteirinha", "responsavel", "operadora"]), 30)
                    + p(tem(&dica, &["convenio", "responsav", "endereco", "contato"]), 25)
                    + p(!dia, 8)
                    - p(valor, 40)
                    - p(!liga, 40)
                    - p(escrito, 40)
            }
            "anotacoes" => p(liga, 34) + p(dia, 4),
            "fora" => 26,
            _ => 0,
        }
    };
    let mut notas: Vec<(i32, &'static str)> = ORDEM.iter().map(|t| (nota(t.0), t.0)).collect();
    notas.sort_by_key(|n| -n.0);
    let (melhor, tipo) = notas[0];
    let certeza = if tipo == "fora" {
        0
    } else {
        (melhor.min(100) * 6 / 10 + (melhor - notas[1].0).min(40)).clamp(20, 98)
    };
    Parecer {
        tipo,
        certeza: i16::try_from(certeza).unwrap_or(0),
        colunas: colunas_de(tipo, nomes, amostra),
        sistema: None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ve(caminho: &str, nomes: &[&str], linhas: &[&[&str]]) -> Parecer {
        let t: Numerada = linhas
            .iter()
            .enumerate()
            .map(|(i, l)| (i as i32 + 2, l.iter().map(|c| (*c).to_owned()).collect()))
            .collect();
        olha(caminho, "", nomes.iter().map(|n| (*n).to_owned()).collect(), &t)
    }
    fn campo<'a>(p: &'a Parecer, coluna: &str) -> &'a str {
        p.colunas.iter().find(|c| c.nome == coluna).and_then(|c| c.campo.as_deref()).unwrap_or("")
    }

    #[test]
    fn diz_o_que_cada_lista_e() {
        let longo = "Paciente refere melhora da dor lombar, mantém exercícios em casa e volta em quinze dias para nova avaliação.";
        for (arquivo, nomes, linha, tipo) in [
            (
                "clientes.csv",
                &["ID", "Nome", "CPF", "Data Nasc", "Celular"][..],
                &["7", "Ana Souza", "529.982.247-25", "01/02/1980", "11900000000"][..],
                "pacientes",
            ),
            ("export (3).csv", &["Nome", "Telefone"], &["Ana Souza", "11900000000"], "pacientes"),
            (
                "relatorio.csv",
                &["Data", "Hora", "Paciente", "Profissional", "Status"],
                &["21/12/2026", "10:30", "Ana Souza", "Dr. Rui", "Confirmado"],
                "agenda",
            ),
            (
                "agendamentos.xlsx",
                &["Início", "Duração", "Cliente", "Procedimento"],
                &["21/12/2026 10:30", "30", "Ana Souza", "Retorno"],
                "agenda",
            ),
            (
                "x.csv",
                &["Paciente", "Data", "Médico", "Evolução"],
                &["Ana Souza", "01/02/2020", "Dr. Rui", longo],
                "evolucoes",
            ),
            (
                "prontuarios.csv",
                &["id_paciente", "data", "conteudo"],
                &["7", "01/02/2020", longo],
                "evolucoes",
            ),
            (
                "recebimentos.xlsx",
                &["ID do paciente", "data de vencimento", "valor", "data de pagamento", "forma de pagamento"],
                &["7", "01/02/2020", "150,00", "01/02/2020", "Pix"],
                "financeiro",
            ),
            (
                "despesas.csv",
                &["Fornecedor", "Descrição", "Vencimento", "Valor"],
                &["Luz", "Conta de luz", "01/02/2020", "300,00"],
                "financeiro",
            ),
            ("tabela.csv", &["Procedimento", "Valor"], &["Limpeza", "150,00"], "procedimentos"),
            (
                "alergias.csv",
                &["Paciente", "Alergia", "Reação"],
                &["Ana Souza", "Dipirona", "Coceira"],
                "alergias",
            ),
            (
                "uso.csv",
                &["Paciente", "Medicamento", "Posologia"],
                &["Ana Souza", "Losartana 50 mg", "1 ao dia"],
                "remedios",
            ),
            (
                "anexos.csv",
                &["Paciente", "Data", "Arquivo"],
                &["Ana Souza", "01/02/2020", "exames/ana.pdf"],
                "indice",
            ),
            (
                "convenios.csv",
                &["Paciente", "Convênio", "Número", "Titular"],
                &["Ana Souza", "Vida", "123", "Ana"],
                "complemento",
            ),
            (
                "contratos.csv",
                &["Nome Paciente", "Modelo", "Versão"],
                &["Ana Souza", "Termo", "2"],
                "anotacoes",
            ),
            ("config.csv", &["Chave", "Ligado"], &["cor", "sim"], "fora"),
        ] {
            let p = ve(arquivo, nomes, &[linha]);
            assert_eq!(p.tipo, tipo, "{arquivo}: {p:?}");
            assert!(p.certeza >= 20 || tipo == "fora", "{arquivo}: {}", p.certeza);
        }
        assert_eq!(
            campo(
                &ve("convenios.csv", &["Paciente", "Convênio", "Número"], &[&["Ana Souza", "Vida", "123"]]),
                "Número"
            ),
            "carteirinha"
        );
        // Coluna de nome estranho: vale o que está escrito.
        let p = ve("evolucao.csv", &["Paciente", "Data", "Campo 9"], &[&["Ana Souza", "01/02/2020", longo]]);
        assert_eq!((p.tipo, campo(&p, "Campo 9")), ("evolucoes", "texto"));
    }

    #[test]
    fn o_formato_que_e_publico_vem_inteiro() {
        let p = ve(
            "Arquivo 1/PACIENTE.csv",
            &["CLI_ID", "PAC_ID", "Prontuário", "Nome", "Telefone1", "Telefone2", "Nome Responsável"],
            &[&["1", "42", "9", "Ana", "11900000000", "", ""]],
        );
        assert_eq!(
            (p.tipo, p.certeza, campo(&p, "PAC_ID"), campo(&p, "Prontuário"), campo(&p, "Nome Responsável")),
            ("pacientes", 100, "codigo", "", "responsavel_nome")
        );
        let p = ve(
            "PACIENTE_pagamento.csv",
            &["Nome Paciente", "Data Pagamento", "Meio", "Valor Pago", "Observações"],
            &[&["Ana", "01/02/2020", "Pix", "10,00", ""]],
        );
        assert_eq!(
            (p.tipo, campo(&p, "Data Pagamento"), campo(&p, "Valor Pago"), campo(&p, "Meio")),
            ("financeiro", "pago_em", "valor", "forma")
        );
        let p = ve(
            "Agenda.csv",
            &["Nome Paciente", "Data", "Tipo", "Procedimento", "Situação", "CLI_ID"],
            &[&["Ana", "01/02/2020 10:00", "Agenda", "Retorno", "Agendado", "1"]],
        );
        assert_eq!((p.tipo, campo(&p, "Tipo"), campo(&p, "Procedimento")), ("agenda", "", "tipo"));
    }

    #[test]
    fn o_cabecalho_pode_nao_ser_a_primeira_linha() {
        let l = |t: &[&str]| t.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        let t = [
            (1, l(&["Clínica Lumiar"])),
            (2, l(&["Emitido em 21/12/2026"])),
            (4, l(&["Nome", "CPF", "Telefone"])),
            (5, l(&["Ana Souza", "", ""])),
        ];
        assert_eq!(cabecalho(&t), Some(2));
        assert_eq!(cabecalho(&[(1, l(&["Ana Souza", "52998224725"]))]), None);
        assert_eq!(cabecalho(&[(1, l(&["Coisa", "Outra"]))]), Some(0));
    }
}
