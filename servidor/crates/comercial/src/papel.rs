//! O contrato da adesão, para o titular assinar. Escreve só as regras que o sistema cumpre: se a regra mudar em
//! `usos` ou em `adesoes`, muda aqui também.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{App, Permissao, Resposta, auditoria, erro::Caminho, sessao::Quem};
use papel::{
    Assinatura, Formato, Linha, Peca, Secao, Texto,
    escrita::{em_data, em_reais},
};
use time::{Date, Duration};
use uuid::Uuid;

use crate::{
    adesoes::{self, Contrato, MESES, Pessoa},
    planos::{AVISO, Incluido, entra},
};

pub async fn contrato(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Response> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let a = adesoes::le(&mut tx, &s, id).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    let titular = dados::paciente(&mut tx, a.titular.id, casa.hoje()).await?.papel;
    auditoria::registra(&mut tx, &s, "imprimiu", "clube", Some(id), None).await?;
    tx.commit().await?;

    let clinica = &casa.timbre.nome;
    let cancelado = a.cancelada_em.map(|h| {
        format!("Este plano foi cancelado em {}.", em_data(h.0.to_offset(casa.agora.offset()).date()))
    });
    let nome = format!("contrato {} {}", a.contrato.nome, titular.nome);
    let peca = Texto {
        titulo: format!("Contrato do plano {}", a.contrato.nome),
        resumo: cancelado,
        texto: format!("{clinica} e {} combinam o que está escrito aqui.", titular.nome),
        assinam: vec![
            Linha { nome: Some(titular.nome.clone()), papel: "Titular do plano".into() },
            Linha { nome: None, papel: "Data".into() },
            Linha { nome: Some(clinica.clone()), papel: "Quem assina pela clínica".into() },
        ],
        paciente: Some(titular),
        profissional: None,
        secoes: secoes(&a.contrato, &a.pessoas, a.inicio.0, a.dia_vence),
        assinatura: Assinatura::Nenhuma,
    };
    let marca = (a.situacao == "cancelada").then_some("cancelado");
    Ok(papeis::resposta(casa.imprime_com(marca, Peca::Texto(peca)).await?, &nome))
}

fn quantas(i: &Incluido) -> String {
    let cada = if i.cada == "ano" { "por ano" } else { "por mês" };
    match i.vezes {
        None => format!("- {}, sem limite", i.nome),
        Some(1) => format!("- {}, 1 vez {cada}", i.nome),
        Some(n) => format!("- {}, {n} vezes {cada}", i.nome),
    }
}

fn secoes(c: &Contrato, pessoas: &[Pessoa], inicio: Date, dia_vence: i16) -> Vec<Secao> {
    let secao = |titulo: &str, texto: String| Secao { titulo: titulo.into(), texto };
    let mut inclui: Vec<String> = c.inclui.iter().map(quantas).collect();
    if c.inclui.iter().any(|i| i.vezes.is_some()) {
        inclui.push(
            "O mês e o ano contam a partir do dia da adesão. O que não for usado não passa para o seguinte."
                .into(),
        );
    }
    if c.desconto > 0 {
        inclui.push(format!(
            "No que não está na lista, {}% de desconto sobre a tabela da clínica.",
            c.desconto
        ));
    }

    let dependentes: Vec<&str> = pessoas.iter().filter(|p| !p.titular).map(|p| &*p.nome).collect();
    let mut quem = match dependentes[..] {
        [] => "Só o titular.".to_owned(),
        _ => format!("O titular e {}.", dependentes.join(", ")),
    };
    match c.dependentes {
        0 => {}
        1 => quem += " O plano aceita 1 dependente.",
        n => quem += &format!(" O plano aceita até {n} dependentes."),
    }

    let comeca = if c.carencia_dias > 0 {
        let libera = inicio + Duration::days(i64::from(c.carencia_dias));
        let dias = if c.carencia_dias == 1 { "1 dia".into() } else { format!("{} dias", c.carencia_dias) };
        format!(
            "A adesão é de {}. O plano pode ser usado a partir de {}, {dias} depois.",
            em_data(inicio),
            em_data(libera)
        )
    } else {
        format!("A adesão é de {}, e o plano já pode ser usado neste dia.", em_data(inicio))
    };

    vec![
        secao(
            "Não é plano de saúde",
            format!(
                "{AVISO} Não é seguro e não tem registro na ANS. Vale só aqui, para o que está escrito neste papel. \
                 Urgência, internação e atendimento em outro lugar ficam de fora."
            ),
        ),
        secao("O que inclui", inclui.join("\n")),
        secao("Quem usa", quem),
        secao(
            "Quanto custa",
            format!(
                "{} por mês. A primeira mensalidade vence em {}, e as outras no dia {dia_vence} de cada mês. \
                 São {MESES} mensalidades. Renovar acrescenta mais {MESES}, com este mesmo preço.",
                em_reais(c.preco),
                em_data(inicio)
            ),
        ),
        secao("Quando começa", comeca),
        secao("Se atrasar", "Com mensalidade vencida, o uso do plano para até o pagamento.".into()),
        secao(
            "Para cancelar",
            "O titular pode cancelar a qualquer momento, avisando a clínica. O que já venceu continua devido. O que \
             ainda não venceu deixa de ser cobrado."
                .into(),
        ),
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn o_contrato_diz_a_regra_que_o_sistema_cumpre() {
        let i = |nome: &str, vezes, cada: &str| Incluido {
            procedimento_id: Uuid::nil(),
            nome: nome.into(),
            vezes,
            cada: cada.into(),
        };
        let mut c = Contrato {
            nome: "Família".into(),
            preco: 12_900,
            carencia_dias: 30,
            dependentes: 3,
            desconto: 10,
            inclui: vec![
                i("Consulta", Some(1), "mes"),
                i("Exame", Some(2), "ano"),
                i("Retorno", None, "mes"),
            ],
        };
        let texto = |c: &Contrato, t: &str| {
            let s = secoes(c, &[], date!(2026 - 12 - 21), 10);
            s.into_iter().find(|s| s.titulo == t).unwrap().texto
        };
        let inclui = texto(&c, "O que inclui");
        assert!(
            inclui
                .starts_with("- Consulta, 1 vez por mês\n- Exame, 2 vezes por ano\n- Retorno, sem limite\n")
        );
        assert!(inclui.ends_with("No que não está na lista, 10% de desconto sobre a tabela da clínica."));
        assert!(texto(&c, "Quando começa").contains("a partir de 20/01/2027, 30 dias depois"));
        assert_eq!(texto(&c, "Quem usa"), "Só o titular. O plano aceita até 3 dependentes.");
        assert!(texto(&c, "Não é plano de saúde").starts_with(AVISO));
        c.carencia_dias = 0;
        assert!(texto(&c, "Quando começa").contains("já pode ser usado"));
    }
}
