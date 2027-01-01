//! Relatório só lê. O que volta daqui é o que a equipe fez com a opinião do paciente.

use nucleo::{
    Permissao::{EditarFinanceiro, VerIndicadores},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Forte, Leve},
        Plano,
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
    Acao::nova("caixa", "fechou_mes", "Mês do caixa fechado", Forte, &[EditarFinanceiro])
        .fica(&["A pasta que o contador já levou não muda. Se os números mudarem, mande outra."]),
    Acao::nova("caixa", "reabriu_mes", "Mês do caixa reaberto", Forte, &[EditarFinanceiro]).nao(
        FECHA_DE_NOVO,
        "Fechar o mês",
        "fechar_caixa",
    ),
];

const FECHA_DE_NOVO: &str =
    "O mês pode ter mudado depois de reaberto. Feche de novo: a conta sai com os números de agora.";

const TABELAS: &[Tabela] = &[
    Tabela::nova("caixa_fechamentos", "o fechamento do caixa", &[]).frase(do_fechamento),
    Tabela::nova("opinioes", "a opinião", &[]).frase(da_opiniao),
    Tabela::nova("rdo_anotacoes", "a anotação", &[]).frase(da_anotacao),
];

fn do_fechamento(_: &Linha, _: &Nomes) -> Option<String> {
    Some("O mês do caixa reabre, e volta a aceitar mudança.".into())
}

/// Fechar com os números guardados diria ao contador uma coisa que pode não ser mais verdade.
fn olha<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let barra = (p.refaz && p.tem("caixa", "fechou_mes"))
            .then(|| Barra::nova(FECHA_DE_NOVO, Some(NoLugar::novo("Fechar o mês", "fechar_caixa", None))));
        Ok(Olhar { barra, ..Olhar::default() })
    })
}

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
    ("POST", "/caixa/mes/fechar", Passo(&["caixa.fechou_mes"])),
    ("POST", "/caixa/mes/reabrir", Passo(&["caixa.reabriu_mes"])),
    ("POST", "/contador", Sem("Só copia para um arquivo. Fica no histórico quem levou.")),
];

pub fn area() -> Area {
    Area::nova("relatorios", ACOES, TABELAS, ROTAS).olha(olha)
}
