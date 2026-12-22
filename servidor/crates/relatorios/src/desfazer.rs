//! Relatório só lê. O que volta daqui é o que a equipe fez com a opinião do paciente.

use nucleo::{
    Permissao::VerIndicadores,
    desfazer::{
        Acao, Area, Linha, Nomes,
        Peso::Leve,
        Rota::{self, Passo, Sem},
        Tabela,
    },
};
use serde_json::Value;

const ACOES: &[Acao] = &[
    Acao::nova("opiniao", "tratou", "Opinião tratada", Leve, &[VerIndicadores])
        .fica(&["A nota e o que o paciente escreveu não mudam."]),
    // Quem vê o caixa também anota, e a rota já confere isso: a volta não pede mais do que a ida.
    Acao::nova("rdo", "anotou", "Anotação no dia", Leve, &[]),
    Acao::nova("rdo", "tirou", "Anotação tirada do dia", Leve, &[]),
    Acao::nova("rdo", "devolveu", "Anotação de volta no dia", Leve, &[]),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova("opinioes", "a opinião", &[]).frase(da_opiniao),
    Tabela::nova("rdo_anotacoes", "a anotação", &[]).frase(da_anotacao),
];

fn da_anotacao(l: &Linha, _: &Nomes) -> Option<String> {
    let tirada = l.antes.get("tirada_em").is_some_and(|t| !t.is_null());
    Some(
        if l.nasceu || tirada {
            "A anotação sai da folha do dia."
        } else {
            "A anotação volta para a folha do dia."
        }
        .into(),
    )
}

fn da_opiniao(l: &Linha, _: &Nomes) -> Option<String> {
    let aberta = l.antes.get("tratada_em").is_none_or(Value::is_null);
    Some(
        if aberta {
            "A opinião volta a esperar resposta da clínica."
        } else {
            "A opinião volta a ficar tratada, com o que foi escrito antes."
        }
        .into(),
    )
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/opinioes/{id}/tratar", Passo(&["opiniao.tratou"])),
    ("POST", "/rdo/anotacoes", Passo(&["rdo.anotou"])),
    ("PATCH", "/rdo/anotacoes/{id}", Passo(&["rdo.tirou", "rdo.devolveu"])),
    ("POST", "/contador", Sem("Só copia para um arquivo. Fica no histórico quem levou.")),
];

pub fn area() -> Area {
    Area::nova("relatorios", ACOES, TABELAS, ROTAS)
}
