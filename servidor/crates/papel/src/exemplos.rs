//! Uma folha pronta de cada peça, com gente inventada. Serve para aprender a preencher, para os testes e para
//! olhar o desenho: `cargo run -p papel --example amostras -- pasta`.

use time::{
    Date, OffsetDateTime,
    macros::{date, datetime, time},
};

#[allow(clippy::wildcard_imports)]
use crate::*;

const AGORA: OffsetDateTime = datetime!(2026-12-21 10:20 -3);
const HOJE: Date = date!(2026 - 12 - 21);

fn t(s: &str) -> Option<String> {
    Some(s.to_owned())
}

fn lista(l: &[&str]) -> Vec<String> {
    l.iter().map(|x| (*x).to_owned()).collect()
}

fn secao(titulo: &str, texto: &str) -> Secao {
    Secao { titulo: titulo.into(), texto: texto.into() }
}

#[must_use]
pub fn timbre() -> Timbre {
    Timbre {
        nome: "Lumiar".into(),
        subtitulo: t("Clínica integrada"),
        cnpj: t("12345678000195"),
        cnes: t("1234567"),
        endereco: t("Rua das Palmeiras, 210, sala 4, Centro, Campinas, SP"),
        telefone: t("(19) 5555-0100"),
    }
}

fn folha(peca: Peca) -> Folha {
    Folha {
        timbre: timbre(),
        formato: Formato::A4,
        marca: None,
        aviso: None,
        conferencia: None,
        emitido_em: AGORA,
        peca,
    }
}

fn conferida(peca: Peca) -> Folha {
    Folha {
        conferencia: Some(Conferencia {
            endereco: "https://lumiar.silvea.exemplo/c/7KQ2M9XH4T".into(),
            codigo: "7KQ2M9XH4T".into(),
            segredo: "R4MWT8NC".into(),
        }),
        ..folha(peca)
    }
}

#[must_use]
pub fn paciente() -> Paciente {
    let nascimento = date!(1968 - 3 - 12);
    Paciente {
        nome: "Nair Coelho".into(),
        cpf: t("11144477735"),
        nascimento: Some(nascimento),
        idade: Some(idade(nascimento, HOJE)),
        sexo: t("Feminino"),
        endereco: t("Rua do Sol, 45, Jardim das Flores, Campinas, SP"),
        telefone: t("(19) 95555-0145"),
        ..Paciente::default()
    }
}

#[must_use]
pub fn profissional() -> Profissional {
    Profissional {
        nome: "Dra. Marina Falcão".into(),
        conselho: t("CRM 123456 SP"),
        especialidade: t("Cardiologia, RQE 45678"),
        contato: t("(19) 5555-0100"),
        endereco: t("Rua das Palmeiras, 210, sala 4, Centro, Campinas, SP"),
    }
}

fn digital() -> Assinatura {
    Assinatura::Digital { titular: "Marina Falcão".into(), em: AGORA }
}

fn item(nome: &str, quantidade: &str, instrucao: &str, nota: Option<&str>) -> ItemReceita {
    ItemReceita {
        nome: nome.into(),
        quantidade: t(quantidade),
        instrucao: instrucao.into(),
        nota: nota.map(Into::into),
    }
}

#[must_use]
pub fn receita() -> Folha {
    conferida(Peca::Receita(Receita {
        receita: TipoReceita::Simples,
        paciente: paciente(),
        profissional: profissional(),
        itens: vec![
            item(
                "Losartana 50 mg",
                "60 comprimidos",
                "Tome 1 comprimido de 12 em 12 horas, por 30 dias.",
                None,
            ),
            item("Vitamina D 1.000 UI", "uso contínuo", "Tome 1 cápsula por dia, junto com o almoço.", None),
            item(
                "Paracetamol 500 mg",
                "12 comprimidos",
                "Tome 1 comprimido se tiver dor ou febre. Espere pelo menos 6 horas entre um e outro.",
                Some("No máximo 4 comprimidos em 24 horas."),
            ),
        ],
        orientacao: t("Meça a pressão todo dia de manhã, sentada, e anote. Traga as anotações na volta."),
        validade: None,
        vias: vec![],
        assinatura: digital(),
    }))
}

#[must_use]
pub fn receita_antimicrobiano() -> Folha {
    conferida(Peca::Receita(Receita {
        receita: TipoReceita::Antimicrobiano,
        paciente: paciente(),
        profissional: profissional(),
        itens: vec![item(
            "Azitromicina 500 mg",
            "5 comprimidos",
            "Tome 1 comprimido por dia, por 5 dias. Tome até o fim, mesmo que melhore antes.",
            None,
        )],
        orientacao: None,
        validade: t("Vale por 10 dias, a contar de hoje"),
        vias: lista(&["1ª via, paciente", "2ª via, farmácia"]),
        assinatura: Assinatura::AMao,
    }))
}

#[must_use]
pub fn receita_controle_especial() -> Folha {
    conferida(Peca::Receita(Receita {
        receita: TipoReceita::ControleEspecial,
        paciente: paciente(),
        profissional: profissional(),
        itens: vec![item(
            "Sertralina 50 mg",
            "60 (sessenta) comprimidos",
            "Tome 1 comprimido por dia, de manhã, por 60 dias.",
            None,
        )],
        orientacao: None,
        validade: t("Vale por 30 dias, a contar de hoje"),
        vias: lista(&["1ª via, farmácia", "2ª via, paciente"]),
        assinatura: Assinatura::AMao,
    }))
}

fn atestado(
    qual: TipoAtestado,
    cid: Option<&str>,
    observacao: Option<&str>,
    assinatura: Assinatura,
) -> Folha {
    conferida(Peca::Atestado(Atestado {
        atestado: qual,
        paciente: paciente(),
        profissional: profissional(),
        observacao: observacao.map(Into::into),
        cid: cid.map(Into::into),
        assinatura,
    }))
}

#[must_use]
pub fn atestado_afastamento() -> Folha {
    atestado(
        TipoAtestado::Afastamento { dias: 2, desde: HOJE, ate: date!(2026 - 12 - 22) },
        None,
        None,
        digital(),
    )
}

#[must_use]
pub fn atestado_comparecimento() -> Folha {
    atestado(
        TipoAtestado::Comparecimento {
            dia: HOJE,
            chegou: time!(9:40),
            saiu: Some(time!(10:50)),
            para: "consulta médica".into(),
        },
        None,
        None,
        Assinatura::AMao,
    )
}

#[must_use]
pub fn atestado_acompanhante() -> Folha {
    atestado(
        TipoAtestado::Acompanhante {
            nome: "Otávio Coelho".into(),
            cpf: t("52998224725"),
            relacao: t("filho"),
            dia: HOJE,
            chegou: time!(9:40),
            saiu: Some(time!(10:50)),
        },
        None,
        None,
        digital(),
    )
}

#[must_use]
pub fn atestado_aptidao() -> Folha {
    atestado(
        TipoAtestado::Aptidao {
            para: "a prática de atividade física leve e moderada".into(),
            restricoes: t("Não fazer exercício de alta intensidade até a próxima avaliação."),
            vale_ate: Some(date!(2027 - 6 - 21)),
        },
        None,
        t("Pare e procure atendimento se sentir dor no peito, falta de ar fora do comum ou tontura.")
            .as_deref(),
        digital(),
    )
}

#[must_use]
pub fn laudo() -> Folha {
    let m = |nome: &str, valor: &str, referencia: &str, fora| Medida {
        nome: nome.into(),
        valor: valor.into(),
        referencia: t(referencia),
        fora,
    };
    conferida(Peca::Laudo(Laudo {
        titulo: "Laudo de ecocardiograma".into(),
        paciente: paciente(),
        profissional: profissional(),
        dados: vec![
            Par::novo("Feito em", "21/12/2026"),
            Par::novo("Pedido por", "Dr. Davi Arantes"),
            Par::novo("Aparelho", "transdutor de 2,5 MHz"),
        ],
        medidas: vec![
            m("Fração de ejeção", "64%", "acima de 54%", false),
            m("Átrio esquerdo", "42 mm", "27 a 38 mm", true),
            m("Septo interventricular", "10 mm", "6 a 9 mm", true),
            m("Diâmetro diastólico do ventrículo esquerdo", "47 mm", "38 a 52 mm", false),
        ],
        secoes: vec![
            secao(
                "Achados",
                "Ventrículo esquerdo com tamanho normal e contração preservada em todas as paredes.\nÁtrio esquerdo levemente aumentado.\nValvas com abertura normal. Refluxo mitral discreto.\nPericárdio sem derrame.",
            ),
            secao(
                "Técnica",
                "Exame transtorácico, com imagens em repouso, modo M, Doppler colorido e Doppler tecidual.",
            ),
        ],
        conclusao: t(
            "Função do ventrículo esquerdo preservada. Aumento leve do átrio esquerdo e refluxo mitral discreto.",
        ),
        assinatura: digital(),
    }))
}

#[must_use]
pub fn relatorio_medico() -> Folha {
    conferida(Peca::Laudo(Laudo {
        titulo: "Relatório médico".into(),
        paciente: paciente(),
        profissional: profissional(),
        dados: vec![
            Par::novo("Acompanhada desde", "14/02/2024"),
            Par::novo("A pedido de", "própria paciente"),
        ],
        medidas: vec![],
        secoes: vec![
            secao(
                "História",
                "Paciente de 58 anos, em acompanhamento por pressão alta há dois anos e dez meses. Faz uso regular dos remédios e mede a pressão em casa. Relata alergia a penicilina.",
            ),
            secao(
                "Tratamento",
                "- Losartana 50 mg, duas vezes ao dia\n- Vitamina D 1.000 UI, uma vez ao dia\n- Caminhada de 30 minutos, cinco vezes por semana",
            ),
            secao(
                "Situação atual",
                "Pressão controlada nas três últimas consultas, com média de 128 por 82. Sem internação no período. Mantém as atividades do dia a dia sem limitação.",
            ),
        ],
        conclusao: None,
        assinatura: digital(),
    }))
}

#[must_use]
pub fn pedido_exame() -> Folha {
    let i = |nome: &str, codigo: &str, nota: Option<&str>| ItemExame {
        nome: nome.into(),
        codigo: t(codigo),
        nota: nota.map(Into::into),
    };
    conferida(Peca::PedidoExame(PedidoExame {
        paciente: paciente(),
        profissional: profissional(),
        itens: vec![
            i("Hemograma completo", "40304361", None),
            i("Creatinina", "40301630", None),
            i("Potássio", "40302318", None),
            i("Colesterol total e frações", "40301583", None),
            i("Eletrocardiograma de repouso", "40101010", Some("Comparar com o de 14/06/2026.")),
        ],
        indicacao: t("Pressão alta em tratamento. Acompanhar função dos rins e ritmo do coração."),
        cid: None,
        urgente: false,
        preparo: lista(&["Jejum de 8 horas. Água pode.", "Tome os remédios da manhã normalmente."]),
        assinatura: digital(),
    }))
}

#[must_use]
pub fn encaminhamento() -> Folha {
    conferida(Peca::Encaminhamento(Encaminhamento {
        para: "Oftalmologia".into(),
        paciente: paciente(),
        profissional: profissional(),
        prioridade: t("Até 30 dias"),
        motivo: "Avaliação do fundo de olho em paciente com pressão alta há quase três anos, que passou a ver embaçado de longe no último mês.".into(),
        secoes: vec![
            secao("O que já foi feito", "Pressão controlada. Glicemia e função dos rins normais em novembro de 2026."),
            secao("O que pedimos", "- Exame de fundo de olho\n- Medida da pressão dos olhos\n- Retorno com a sua avaliação por escrito"),
        ],
        cid: None,
        assinatura: digital(),
    }))
}

#[must_use]
pub fn orientacoes() -> Folha {
    folha(Peca::Orientacoes(Orientacoes {
        titulo: "Como medir a pressão em casa".into(),
        paciente: paciente(),
        profissional: profissional(),
        passos: vec![
            secao(
                "Escolha a hora",
                "De manhã, antes do remédio e do café. De noite, antes de jantar. Sempre nos mesmos horários.",
            ),
            secao(
                "Descanse cinco minutos",
                "Sente com as costas apoiadas e os dois pés no chão. Vá ao banheiro antes. Não converse.",
            ),
            secao(
                "Meça duas vezes",
                "Braço apoiado na altura do peito, sem roupa apertando.\nEspere um minuto entre uma medida e outra e anote as duas.",
            ),
            secao("Traga as anotações", "Sete dias seguidos já mostram bem como a pressão está."),
        ],
        alerta: lista(&[
            "Dor ou aperto no peito",
            "Falta de ar de repente",
            "Fraqueza de um lado do corpo ou fala enrolada",
            "Pressão acima de 18 por 12 com qualquer mal-estar",
        ]),
        contato: t("Ligue 192. Na dúvida, fale com a clínica: (19) 5555-0100."),
        assinatura: Assinatura::Nenhuma,
    }))
}

#[must_use]
pub fn termo() -> Folha {
    conferida(Peca::Texto(Texto {
        titulo: "Termo de consentimento".into(),
        resumo: t("Procedimento: retirada de pinta na pele"),
        paciente: Some(paciente()),
        profissional: Some(profissional()),
        texto: "Este papel explica o procedimento combinado. Leia com calma e pergunte o que quiser antes de assinar.".into(),
        secoes: vec![
            secao("O que vai ser feito", "Retirada de uma pinta nas costas, com anestesia no local e pontos. Leva cerca de 30 minutos e a pessoa volta para casa no mesmo dia."),
            secao("O que pode acontecer", "- Dor leve e inchaço nos primeiros dias\n- Sangramento pequeno no curativo\n- Infecção, em cerca de 1 a cada 100 pessoas\n- Cicatriz, que varia de pessoa para pessoa"),
            secao("Outros caminhos", "Acompanhar a pinta com fotos a cada seis meses, sem retirar agora."),
            secao("O que eu decido", "Recebi a explicação, tirei minhas dúvidas e concordo com o procedimento. Sei que posso mudar de ideia a qualquer momento antes dele, sem perder o atendimento."),
        ],
        assinatura: Assinatura::AMao,
        assinam: vec![
            Linha { nome: t("Nair Coelho"), papel: "Paciente".into() },
            Linha { nome: None, papel: "Testemunha".into() },
        ],
    }))
}

#[must_use]
pub fn infusao() -> Folha {
    let i = |nome: &str, preparo: &str, via: &str, ritmo: &str, previsto: Option<&str>| ItemInfusao {
        nome: nome.into(),
        preparo: t(preparo),
        via: via.into(),
        ritmo: t(ritmo),
        previsto: previsto.map(Into::into),
        feito: None,
    };
    conferida(Peca::Infusao(Infusao {
        numero: t("PRE 2026/0418"),
        paciente: Paciente { nome: "Helena Prado".into(), idade: Some(52), ..Paciente::default() },
        profissional: profissional(),
        alergias: lista(&["dipirona"]),
        alergia_negada: None,
        indicacao: t("Crise de dor de cabeça"),
        orientacao: t("Administrar na ordem da folha, uma bolsa por vez."),
        itens: vec![
            i("Cetoprofeno 100 mg", "em SF 0,9%, 100 mL", "EV, 20 min", "100 gotas/min", Some("09:30")),
            i("Complexo B 2 mL", "em SF 0,9%, 250 mL", "EV, 60 min", "83 gotas/min", Some("09:55")),
            i("Ondansetrona 8 mg", "em SF 0,9%, 50 mL", "EV, 15 min", "67 gotas/min", None),
        ],
        tempo: t("1 h 25 min, das 09:30 às 10:55, sem o que é só se precisar."),
        nao_feitos: vec![],
        suspensa: None,
        assinatura: digital(),
    }))
}

#[must_use]
pub fn comprovante() -> Folha {
    let p = Comprovante {
        paciente: "Nair Coelho".into(),
        dia: date!(2027 - 1 - 18),
        hora: time!(9:30),
        atendimento: "Retorno".into(),
        profissional: "Dra. Marina Falcão".into(),
        local: t("Consultório 1"),
        preparo: lista(&["Traga as anotações da pressão.", "Traga os exames feitos."]),
        recado: t("Precisa remarcar? Avise até a véspera: (19) 5555-0100."),
    };
    Folha { formato: Formato::A5, ..folha(Peca::Comprovante(p)) }
}

#[must_use]
pub fn comprovante_bobina() -> Folha {
    Folha { formato: Formato::Bobina, ..comprovante() }
}

fn marcado(hora: time::Time, nome: &str, detalhe: &str, tipo: &str, situacao: &str) -> Marcado {
    Marcado {
        hora,
        fim: Some(hora + time::Duration::minutes(if tipo == "Retorno" { 30 } else { 45 })),
        nome: nome.into(),
        detalhe: Some(detalhe.to_owned()).filter(|d| !d.is_empty()),
        tipo: Some(tipo.to_owned()).filter(|d| !d.is_empty()),
        situacao: Some(situacao.to_owned()).filter(|d| !d.is_empty()),
        nota: None,
        apagado: tipo.is_empty(),
    }
}

fn marcados() -> Vec<Marcado> {
    vec![
        marcado(time!(8:00), "Teresa Nunes", "71 anos, (19) 95555-0112", "Retorno", "Atendida"),
        marcado(time!(8:30), "Caio Brandão", "34 anos, (19) 95555-0178", "Consulta", "Atendido"),
        marcado(time!(9:15), "Horário livre", "", "", ""),
        marcado(time!(9:45), "Nair Coelho", "58 anos, (19) 95555-0101", "Consulta", "Em consulta"),
        marcado(time!(10:30), "Ivo Sampaio", "45 anos, primeira vez", "Consulta", "Chegou"),
        marcado(time!(11:15), "Lia Monteiro", "29 anos, (19) 95555-0190", "Exame", "Confirmada"),
        marcado(time!(13:30), "Otávio Coelho", "31 anos, (19) 95555-0146", "Consulta", "Confirmado"),
        marcado(time!(14:15), "Bloqueado", "Reunião da equipe", "", ""),
        marcado(time!(15:00), "Helena Prado", "52 anos, (19) 95555-0125", "Procedimento", "A confirmar"),
        marcado(time!(16:00), "Raul Pimenta", "41 anos, (19) 95555-0133", "Retorno", "Confirmado"),
    ]
}

#[must_use]
pub fn agenda_dia() -> Folha {
    folha(Peca::AgendaDia(AgendaDia {
        dia: HOJE,
        agendas: vec![AgendaDe {
            profissional: "Dra. Marina Falcão".into(),
            sala: t("Consultório 1"),
            recado: None,
            marcados: marcados(),
        }],
    }))
}

#[must_use]
pub fn agenda_semana() -> Folha {
    let dias = (0..6)
        .map(|n| {
            let feriado = n == 4;
            DiaDaSemana {
                dia: HOJE + time::Duration::days(n),
                recado: feriado.then(|| "Natal, clínica fechada".to_owned()),
                marcados: match n {
                    4 => vec![],
                    5 => marcados().into_iter().take(3).collect(),
                    n => marcados()
                        .into_iter()
                        .skip(usize::try_from(n).unwrap_or(0))
                        .step_by(if n == 1 { 2 } else { 1 })
                        .collect(),
                },
            }
        })
        .collect();
    Folha {
        formato: Formato::A4Deitado,
        ..folha(Peca::AgendaSemana(AgendaSemana {
            agendas: vec![SemanaDe {
                profissional: "Dra. Marina Falcão".into(),
                sala: t("Consultório 1"),
                dias,
            }],
        }))
    }
}

#[must_use]
pub fn ficha_paciente() -> Folha {
    folha(Peca::FichaPaciente(FichaPaciente {
        paciente: Some(paciente()),
        email: t("nair@correio.exemplo"),
        convenio: t("Particular"),
        contato: t("Otávio Coelho, filho, (19) 95555-0146"),
        saude: Some(Saude {
            alergias: lista(&["penicilina"]),
            alergia_negada: None,
            remedios: lista(&["Losartana 50 mg, duas vezes ao dia", "Vitamina D 1.000 UI, uma vez ao dia"]),
        }),
        outros: vec![Par::novo("Paciente desde", "14/02/2024"), Par::novo("Como conheceu", "Indicação")],
    }))
}

/// Em branco, para a pessoa preencher na sala de espera.
#[must_use]
pub fn ficha_paciente_vazia() -> Folha {
    folha(Peca::FichaPaciente(FichaPaciente::default()))
}

#[must_use]
pub fn ficha_atendimento() -> Folha {
    folha(Peca::FichaAtendimento(FichaAtendimento {
        paciente: Some(paciente()),
        profissional: t("Dra. Marina Falcão"),
        alergias: lista(&["penicilina"]),
        alergias_fora: false,
        alergia_negada: None,
        convenio: t("Particular"),
        medidas: lista(&["Pressão", "Batimentos", "Saturação", "Temperatura", "Peso", "Altura"]),
    }))
}

/// Sem paciente: para a pilha do balcão, quando a internet cai.
#[must_use]
pub fn ficha_atendimento_vazia() -> Folha {
    folha(Peca::FichaAtendimento(FichaAtendimento {
        paciente: None,
        profissional: None,
        alergias: vec![],
        alergias_fora: false,
        alergia_negada: None,
        convenio: None,
        medidas: lista(&["Pressão", "Batimentos", "Saturação", "Temperatura", "Peso", "Altura"]),
    }))
}

fn valor(nome: &str, valor: i64) -> ItemDinheiro {
    ItemDinheiro { nome: nome.into(), valor }
}

#[must_use]
pub fn recibo() -> Folha {
    let p = Recibo {
        numero: "2026/01482".into(),
        segunda_via: false,
        de: "Nair Coelho".into(),
        cpf: t("11144477735"),
        paciente: None,
        valor: 47_050,
        itens: vec![valor("Consulta", 35_000), valor("Eletrocardiograma", 12_050)],
        formas: vec![valor("Pix", 20_000), valor("Cartão de crédito, 2 vezes", 27_050)],
        pago_em: HOJE,
        profissional: Some(profissional()),
        por: "Bia Moura".into(),
        recebedores: vec![],
    };
    Folha { formato: Formato::A5, ..conferida(Peca::Recibo(p)) }
}

#[must_use]
pub fn recibo_bobina() -> Folha {
    Folha { formato: Formato::Bobina, conferencia: None, ..recibo() }
}

#[must_use]
pub fn recibo_anual() -> Folha {
    let p = |dia, o_que: &str, recibo: &str, valor| Pagamento {
        dia,
        paciente: "Nair Coelho".into(),
        o_que: o_que.into(),
        profissional: t("Dra. Marina Falcão"),
        recibo: t(recibo),
        valor,
    };
    let pagamentos = vec![
        p(date!(2026 - 2 - 9), "Consulta", "2026/00121", 35_000),
        p(date!(2026 - 4 - 13), "Exame", "2026/00415", 28_000),
        p(date!(2026 - 6 - 14), "Eletrocardiograma", "2026/00702", 12_050),
        p(date!(2026 - 9 - 21), "Consulta", "2026/01093", 35_000),
        p(date!(2026 - 12 - 21), "Consulta e eletrocardiograma", "2026/01482", 47_050),
    ];
    conferida(Peca::ReciboAnual(ReciboAnual {
        ano: 2026,
        de: "Nair Coelho".into(),
        cpf: t("11144477735"),
        total: pagamentos.iter().map(|p| p.valor).sum(),
        partes: vec![ParteDoAno {
            recebedor: None,
            cnpj: t("12345678000195"),
            total: pagamentos.iter().map(|p| p.valor).sum(),
            pagamentos,
        }],
        por: "Nico Tavares".into(),
    }))
}

#[must_use]
pub fn orcamento() -> Folha {
    let i = |nome: &str, detalhe: &str, vezes: u32, valor: i64| ItemOrcamento {
        nome: nome.into(),
        detalhe: t(detalhe),
        vezes,
        valor,
        total: valor * i64::from(vezes),
    };
    let itens = vec![
        i("Retirada de pinta", "Costas, com anestesia no local", 2, 42_000),
        i("Exame do material", "Laboratório parceiro, resultado em 7 dias", 2, 18_000),
        i("Curativo e retirada dos pontos", "Inclui as voltas necessárias", 1, 12_000),
    ];
    let soma: i64 = itens.iter().map(|i| i.total).sum();
    folha(Peca::Orcamento(Orcamento {
        numero: t("2026/0231"),
        situacao: t("Enviado em 21/12/2026"),
        paciente: paciente(),
        profissional: t("Dra. Marina Falcão"),
        itens,
        soma,
        desconto: 13_200,
        total: soma - 13_200,
        formas: lista(&["À vista no Pix", "3 vezes de R$ 396,00 no cartão, sem juros"]),
        vale_ate: Some(date!(2027 - 1 - 20)),
        observacao: None,
    }))
}

#[must_use]
pub fn repasse() -> Folha {
    let l = |dia, paciente: &str, o_que: &str, recebido: i64, parte: i64| LinhaRepasse {
        dia,
        paciente: paciente.into(),
        o_que: o_que.into(),
        recebido,
        parte: format!("{parte}%"),
        valor: recebido * parte / 100,
    };
    let linhas = vec![
        l(date!(2026 - 12 - 1), "Teresa Nunes", "Retorno", 20_000, 60),
        l(date!(2026 - 12 - 3), "Caio Brandão", "Consulta", 35_000, 60),
        l(date!(2026 - 12 - 8), "Ivo Sampaio", "Consulta", 35_000, 60),
        l(date!(2026 - 12 - 10), "Lia Monteiro", "Exame", 28_000, 40),
        l(date!(2026 - 12 - 15), "Helena Prado", "Procedimento", 84_000, 50),
        l(date!(2026 - 12 - 21), "Nair Coelho", "Consulta", 35_000, 60),
    ];
    let produzido: i64 = linhas.iter().map(|l| l.valor).sum();
    folha(Peca::Repasse(Repasse {
        profissional: profissional(),
        periodo: "Dezembro de 2026".into(),
        regra: t("60% de consulta e retorno, 50% de procedimento e 40% de exame, sobre o que foi recebido."),
        linhas,
        produzido,
        ajustes: vec![valor("Material usado", -4_500), valor("Taxa de cartão", -2_310)],
        total: produzido - 6_810,
        situacao: t("Previsto para 05/01/2027, por Pix"),
        notas: lista(&[
            "R$ 350,00 de 1 atendimento ainda não entraram na conta. Entram no repasse do mês em que forem pagos.",
        ]),
    }))
}

#[must_use]
pub fn estorno() -> Folha {
    let p = Estorno {
        numero: "2026/0017".into(),
        para: "Caio Brandão".into(),
        cpf: t("52998224725"),
        valor: 35_000,
        de_que: "ao recibo 2026/01466, de 18/12/2026".into(),
        motivo: "Consulta cancelada pela clínica".into(),
        forma: "Pix, na mesma chave que pagou".into(),
        prazo: t("Até 1 dia útil"),
        pedido_por: "Bia Moura".into(),
        autorizado_por: t("Sofia Lins"),
        recebedores: vec![],
    };
    Folha { formato: Formato::A5, ..conferida(Peca::Estorno(p)) }
}

fn quadro_de_profissionais() -> Quadro {
    let l = |nome: &str, marcados, atendidos, faltas, ocupacao, recebido| {
        vec![
            nome.into(),
            Celula::Inteiro(marcados),
            Celula::Inteiro(atendidos),
            Celula::Inteiro(faltas),
            Celula::PorCento(ocupacao),
            Celula::Dinheiro(recebido),
        ]
    };
    Quadro {
        titulo: t("Por profissional"),
        nota: None,
        colunas: vec![
            Coluna::nova("Profissional", Tipo::Texto),
            Coluna::nova("Marcados", Tipo::Numero),
            Coluna::nova("Atendidos", Tipo::Numero),
            Coluna::nova("Faltas", Tipo::Numero),
            Coluna::nova("Agenda ocupada", Tipo::Barra),
            Coluna::nova("Recebido", Tipo::Numero),
        ],
        linhas: vec![
            l("Dra. Marina Falcão", 9, 7, 1, 875, 214_050),
            l("Dr. Davi Arantes", 8, 7, 0, 760, 183_000),
            l("Enf. Paula Reis", 6, 5, 1, 610, 74_000),
        ],
        total: Some(l("Total", 23, 19, 2, 755, 471_050)),
    }
}

/// O relatório diário de operações, montado com o relatório comum.
#[must_use]
pub fn rdo() -> Folha {
    let n = |rotulo: &str, valor, detalhe: &str| Numero { rotulo: rotulo.into(), valor, detalhe: t(detalhe) };
    let par =
        |nome: &str, dia: i64, mes: i64| vec![nome.into(), Celula::Dinheiro(dia), Celula::Dinheiro(mes)];
    let duas = |titulo: &str, primeira: &str| Quadro {
        titulo: t(titulo),
        nota: None,
        colunas: vec![
            Coluna::nova(primeira, Tipo::Texto),
            Coluna::nova("Dia", Tipo::Numero),
            Coluna::nova("Acumulado", Tipo::Numero),
        ],
        linhas: vec![],
        total: None,
    };
    folha(Peca::Relatorio(Relatorio {
        titulo: "Relatório diário de operações".into(),
        periodo: t("Segunda-feira, 21 de dezembro de 2026"),
        filtros: vec![
            Par::novo("Unidade", "Lumiar"),
            Par::novo("Acumulado", "desde 01/12/2026"),
            Par::novo("Fechado em", "22/12/2026 às 02:00"),
        ],
        numeros: vec![
            n("Atendidos", Celula::Inteiro(19), "Acumulado: 312"),
            n("Faltas", Celula::Inteiro(2), "Acumulado: 21"),
            n("Agenda ocupada", Celula::PorCento(755), "Acumulado: 71,2%"),
            n("Recebido", Celula::Dinheiro(471_050), "Acumulado: R$ 78.420,00"),
        ],
        quadros: vec![
            quadro_de_profissionais(),
            Quadro {
                linhas: vec![
                    par("Pix", 198_050, 3_310_000),
                    par("Cartão de crédito", 187_000, 3_142_000),
                    par("Cartão de débito", 56_000, 910_000),
                    par("Dinheiro", 30_000, 480_000),
                ],
                total: Some(par("Total recebido", 471_050, 7_842_000)),
                ..duas("Recebido por forma", "Forma")
            },
            Quadro {
                nota: t("Tudo que foi desfeito no dia, com quem fez e por quê."),
                colunas: vec![
                    Coluna::nova("Hora", Tipo::Quando),
                    Coluna::nova("O que", Tipo::Texto),
                    Coluna::nova("Quem", Tipo::Texto),
                    Coluna { peso: 2, ..Coluna::nova("Motivo", Tipo::Texto) },
                ],
                linhas: vec![
                    vec![
                        Celula::Hora(time!(9:12)),
                        "Chegada desfeita".into(),
                        "Bia Moura".into(),
                        "Marcou a pessoa errada na lista".into(),
                    ],
                    vec![
                        Celula::Hora(time!(11:40)),
                        "Estorno de R$ 350,00".into(),
                        "Sofia Lins".into(),
                        "Consulta cancelada pela clínica".into(),
                    ],
                ],
                ..duas("Desfeito", "")
            },
        ],
        definicoes: vec![
            Par::novo("Atendidos", "Quem teve o atendimento encerrado no dia."),
            Par::novo("Faltas", "Quem não veio e não avisou até a hora marcada."),
            Par::novo("Agenda ocupada", "Minutos atendidos divididos pelos minutos abertos na agenda."),
            Par::novo("Recebido", "Dinheiro que entrou no dia, já sem os estornos."),
        ],
        por: t("Sofia Lins"),
    }))
}

/// Lista comprida e deitada, com cabeçalho repetido em cada folha.
#[must_use]
pub fn relatorio_deitado() -> Folha {
    let nomes =
        ["Nair Coelho", "Caio Brandão", "Teresa Nunes", "Ivo Sampaio", "Lia Monteiro", "Helena Prado"];
    let linhas: Vec<Vec<Celula>> = (0..60_i64)
        .map(|n| {
            let i = usize::try_from(n).unwrap_or(0);
            vec![
                Celula::Data(HOJE - time::Duration::days(n / 4)),
                Celula::Hora(time!(8:00) + time::Duration::minutes(n % 12 * 45)),
                nomes.get(i % nomes.len()).copied().unwrap_or_default().into(),
                ["Consulta", "Retorno", "Exame"].get(i % 3).copied().unwrap_or_default().into(),
                ["Dra. Marina Falcão", "Dr. Davi Arantes"].get(i % 2).copied().unwrap_or_default().into(),
                ["Pix", "Cartão", "Dinheiro"].get(i % 3).copied().unwrap_or_default().into(),
                Celula::Dinheiro(20_000 + n % 5 * 3_750),
            ]
        })
        .collect();
    let soma = (0..60_i64).map(|n| 20_000 + n % 5 * 3_750).sum();
    let mut total = vec![Celula::Vazio; 7];
    if let Some(p) = total.first_mut() {
        *p = "Total".into();
    }
    if let Some(p) = total.last_mut() {
        *p = Celula::Dinheiro(soma);
    }
    Folha {
        formato: Formato::A4Deitado,
        ..folha(Peca::Relatorio(Relatorio {
            titulo: "Atendimentos recebidos".into(),
            periodo: t("De 07/12/2026 a 21/12/2026"),
            filtros: vec![Par::novo("Profissional", "todos"), Par::novo("Forma", "todas")],
            numeros: vec![
                Numero { rotulo: "Atendimentos".into(), valor: Celula::Inteiro(60), detalhe: None },
                Numero { rotulo: "Recebido".into(), valor: Celula::Dinheiro(soma), detalhe: None },
                Numero {
                    rotulo: "Média por atendimento".into(),
                    valor: Celula::Dinheiro(soma / 60),
                    detalhe: None,
                },
            ],
            quadros: vec![Quadro {
                titulo: None,
                nota: None,
                colunas: vec![
                    Coluna::nova("Dia", Tipo::Quando),
                    Coluna::nova("Hora", Tipo::Quando),
                    Coluna { peso: 2, ..Coluna::nova("Paciente", Tipo::Texto) },
                    Coluna::nova("Atendimento", Tipo::Texto),
                    Coluna { peso: 2, ..Coluna::nova("Profissional", Tipo::Texto) },
                    Coluna::nova("Forma", Tipo::Texto),
                    Coluna::nova("Valor", Tipo::Numero),
                ],
                linhas,
                total: Some(total),
            }],
            definicoes: vec![],
            por: t("Nico Tavares"),
        }))
    }
}

/// Um maço de duas guias, com a folha de rosto. Fica fora de [`todas`]: guia tem folha própria.
#[must_use]
pub fn guias() -> Folha {
    let c = |n: &str, nome: &str, valor: &str, largura: u8| CampoDaGuia {
        n: n.into(),
        nome: nome.into(),
        valor: valor.into(),
        largura,
        ..CampoDaGuia::default()
    };
    let guia = |titulo: &str, numero: &str| Guia {
        titulo: titulo.into(),
        numero: numero.into(),
        secoes: vec![SecaoDaGuia {
            titulo: "Dados do beneficiário".into(),
            linhas: vec![vec![
                c("4", "Número da carteira", "000123456", 40),
                CampoDaGuia { falta: true, ..c("5", "Validade da carteira", "", 20) },
                c("7", "Nome", "Nair Coelho", 40),
            ]],
            repete: 2,
        }],
    };
    // A de serviço tem quinze linhas, mais as vazias, e é ela que diz se a folha aguenta: as linhas de cada parte, quantas
    // levam assinatura e quantas ficam em branco.
    let servico = Guia {
        secoes: [
            (2, 0, 0),
            (2, 0, 0),
            (1, 1, 0),
            (2, 0, 4),
            (1, 0, 0),
            (1, 0, 0),
            (1, 0, 4),
            (1, 0, 3),
            (2, 2, 0),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(linhas, assinadas, repete))| SecaoDaGuia {
            titulo: if i == 0 || i == 8 { String::new() } else { format!("Parte {i}") },
            linhas: (0..linhas + assinadas)
                .map(|l| {
                    vec![
                        CampoDaGuia {
                            assina: l >= linhas,
                            ..c("10", "Nome do contratado", "Clínica Exemplo", 60)
                        },
                        c("11", "Código", "0099", 40),
                    ]
                })
                .collect(),
            repete,
        })
        .collect(),
        ..guia("Guia de serviço, SP/SADT", "13")
    };
    let linha = |numero: &str| LinhaDoRosto {
        numero: numero.into(),
        paciente: "Nair Coelho".into(),
        carteira: "000123456".into(),
        dia: "21/12/2026".into(),
        servico: "Consulta".into(),
        valor: "R$\u{a0}210,00".into(),
    };
    Folha {
        formato: Formato::A4Deitado,
        ..folha(Peca::Guias(Guias {
            operadora: "Cedro Saúde".into(),
            rosto: Some(Rosto {
                resumo: "Atendimentos de 21/12/2026.".into(),
                linhas: vec![linha("12"), linha("13")],
                total: "R$\u{a0}420,00".into(),
            }),
            guias: vec![guia("Guia de consulta", "12"), servico],
        }))
    }
}

/// Uma folha de cada, com o nome do arquivo.
/// Uma carga inteira, no rolo. Fica fora de [`todas`]: etiqueta não tem timbre.
#[must_use]
pub fn etiquetas() -> Folha {
    let nomes =
        ["Kit curativo", "Pinça anatômica", "Caixa de pequena cirurgia com cabo de bisturi e porta-agulha"];
    let itens = (1..=24)
        .map(|n| Etiqueta {
            nome: nomes[n % nomes.len()].into(),
            codigo: format!("214-{n:02}"),
            data: HOJE,
            limite: date!(2027 - 01 - 20),
            metodo: "Vapor 134 °C".into(),
            por: "Paula Reis".into(),
            endereco: format!("https://lumiar.silvea.exemplo/vigilancia/pacote/214-{n:02}"),
        })
        .collect();
    Folha { formato: Formato::Etiqueta, ..folha(Peca::Etiquetas(Etiquetas { itens })) }
}

#[must_use]
pub fn anestesia() -> Folha {
    let faixa = |nome: &str, unidade: &str, menor: &str, maior: &str, y: &[f32]| Faixa {
        nome: nome.into(),
        unidade: unidade.into(),
        menor: menor.into(),
        maior: maior.into(),
        pontos: y.iter().enumerate().map(|(i, y)| (i as f32 / 6.0, *y)).collect(),
    };
    folha(Peca::Anestesia(Anestesia {
        nome: "Mingau".into(),
        procedimento: "Castração".into(),
        dados: vec![
            Par::novo("Espécie", "Gato"),
            Par::novo("Tutor", "Helena Tavares"),
            Par::novo("Peso", "4,8 kg"),
            Par::novo("Risco", "ASA 2"),
        ],
        alergias: lista(&["Dipirona"]),
        grafico: Some(Grafico {
            faixas: vec![
                faixa("Coração", "bpm", "118", "164", &[1.0, 0.6, 0.2, 0.0, 0.3, 0.4, 0.7]),
                faixa("Respiração", "rpm", "16", "28", &[1.0, 0.5, 0.0, 0.2, 0.3, 0.3, 0.8]),
                faixa("Temperatura", "°C", "37,1", "38,4", &[1.0, 0.8, 0.5, 0.3, 0.1, 0.0, 0.1]),
            ],
            horas: vec![(0.0, "09:00".into()), (0.5, "09:30".into()), (1.0, "10:00".into())],
            marcas: vec![(0.05, "1".into()), (0.7, "2".into())],
        }),
        quadros: vec![Quadro {
            titulo: t("Remédios"),
            nota: None,
            colunas: vec![
                Coluna::nova("Nº", Tipo::Numero),
                Coluna::nova("Hora", Tipo::Numero),
                Coluna::nova("Remédio", Tipo::Texto),
                Coluna::nova("Dose", Tipo::Texto),
            ],
            linhas: vec![
                vec![
                    Celula::Inteiro(1),
                    Celula::Texto("09:03".into()),
                    Celula::Texto("Remédio Exemplo A".into()),
                    Celula::Texto("0,5 ml".into()),
                ],
                vec![
                    Celula::Inteiro(2),
                    Celula::Texto("09:42".into()),
                    Celula::Texto("Remédio Exemplo B".into()),
                    Celula::Texto("0,2 ml".into()),
                ],
            ],
            total: None,
        }],
        descricao: t("Procedimento sem intercorrência. Acordou calmo, com boa temperatura."),
        assina: Some(Profissional {
            nome: "Dra. Yara Monte".into(),
            conselho: t("CRMV 12345 SP"),
            ..Profissional::default()
        }),
    }))
}

#[must_use]
pub fn todas() -> Vec<(&'static str, Folha)> {
    vec![
        ("receita", receita()),
        ("receita-antimicrobiano", receita_antimicrobiano()),
        ("receita-controle-especial", receita_controle_especial()),
        ("atestado-afastamento", atestado_afastamento()),
        ("atestado-comparecimento", atestado_comparecimento()),
        ("atestado-acompanhante", atestado_acompanhante()),
        ("atestado-aptidao", atestado_aptidao()),
        ("laudo", laudo()),
        ("relatorio-medico", relatorio_medico()),
        ("pedido-exame", pedido_exame()),
        ("encaminhamento", encaminhamento()),
        ("orientacoes", orientacoes()),
        ("termo", termo()),
        ("infusao", infusao()),
        ("comprovante", comprovante()),
        ("comprovante-bobina", comprovante_bobina()),
        ("agenda-dia", agenda_dia()),
        ("agenda-semana", agenda_semana()),
        ("ficha-paciente", ficha_paciente()),
        ("ficha-paciente-vazia", ficha_paciente_vazia()),
        ("ficha-atendimento", ficha_atendimento()),
        ("ficha-atendimento-vazia", ficha_atendimento_vazia()),
        ("recibo", recibo()),
        ("recibo-bobina", recibo_bobina()),
        ("recibo-anual", recibo_anual()),
        ("orcamento", orcamento()),
        ("repasse", repasse()),
        ("estorno", estorno()),
        ("rdo", rdo()),
        ("relatorio-deitado", relatorio_deitado()),
        ("anestesia", anestesia()),
        ("receita-a5", Folha { formato: Formato::A5, ..receita() }),
        ("receita-rascunho", Folha { marca: t("rascunho"), conferencia: None, ..receita() }),
    ]
}
