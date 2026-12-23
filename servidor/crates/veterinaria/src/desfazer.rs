//! Como cada mudança volta. O que foi feito num internado não some: fica riscado.

use nucleo::{
    Permissao::{ChecarInfusao, EditarPaciente, EditarProntuario},
    Resposta, Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Sem},
        Tabela, Tipo,
    },
};
use serde_json::Value;

const ACOES: &[Acao] = &[
    Acao::nova("tutor", "criou_tutor", "Tutor cadastrado", Leve, &[EditarPaciente]),
    Acao::nova("tutor", "mudou_tutor", "Cadastro do tutor", Leve, &[EditarPaciente])
        .fica(&["O recado que já saiu para o telefone de agora não volta."]),
    Acao::nova("paciente", "criou_animal", "Animal cadastrado", Motivo, &[EditarPaciente]),
    Acao::nova("paciente", "mudou_animal", "Ficha do animal", Leve, &[EditarPaciente]),
    Acao::nova("paciente", "trocou_tutor", "Troca de tutor", Motivo, &[EditarPaciente])
        .fica(&["O que já foi cobrado ou enviado ao tutor de agora fica com ele."]),
    Acao::nova("internacao", "internou", "Internação", Motivo, &[EditarProntuario]),
    Acao::nova("internacao", "mudou_internacao", "Mudança na internação", Leve, &[EditarProntuario]),
    Acao::nova("internacao", "fez_cuidado", "Cuidado feito", Leve, &[EditarProntuario, ChecarInfusao])
        .fica(&["A anotação fica guardada como desfeita."]),
    Acao::nova("internacao", "deu_alta", "Alta da internação", Motivo, &[EditarProntuario]),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "tutores",
        "o cadastro do tutor",
        &[
            ("nome", "o nome do tutor", Tipo::Texto),
            ("cpf", "o CPF do tutor", Tipo::Texto),
            ("telefone", "o telefone do tutor", Tipo::Texto),
            ("email", "o e-mail do tutor", Tipo::Texto),
            ("endereco", "o endereço do tutor", Tipo::Texto),
        ],
    ),
    Tabela::nova(
        "animais",
        "a ficha do animal",
        &[
            ("tutor_id", "", Tipo::Calado),
            ("especie", "", Tipo::Calado),
            ("raca", "a raça", Tipo::Texto),
            ("sexo", "o sexo", Tipo::Palavra(&[("macho", "macho"), ("femea", "fêmea")])),
            ("castrado", "castrado", Tipo::SimNao),
            ("pelagem", "a pelagem", Tipo::Texto),
            ("microchip", "o microchip", Tipo::Texto),
            ("porte", "o porte", Tipo::Texto),
            ("nascimento_estimado", "o nascimento estimado", Tipo::SimNao),
        ],
    )
    .frase(do_animal),
    Tabela::nova("internacoes", "a internação", &[]).frase(da_internacao),
    Tabela::nova("internacao_cuidados", "o cuidado", &[]).frase(do_cuidado),
    Tabela::nova("internacao_feitos", "o cuidado feito", &[]).frase(do_feito),
];

fn diz(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or_default()
}

/// Tem valor antes e outro depois.
fn mudou(l: &Linha, campo: &str) -> bool {
    l.antes.get(campo).is_some() && l.antes.get(campo) != l.depois.get(campo)
}

fn do_animal(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("O animal deixa de ter ficha.".into());
    }
    if mudou(l, "tutor_id") {
        return Some("O animal volta para o tutor de antes, com o telefone e o e-mail dele.".into());
    }
    mudou(l, "especie").then(|| "A espécie volta a ser a de antes.".into())
}

fn da_internacao(l: &Linha, _: &Nomes) -> Option<String> {
    let lugar = diz(l.v("box"));
    if l.nasceu {
        return Some(format!("A internação no box \"{lugar}\" deixa de existir."));
    }
    if l.antes.get("alta_em").is_some_and(Value::is_null)
        && !l.depois.get("alta_em").is_none_or(Value::is_null)
    {
        return Some(format!("A alta sai, e o paciente volta para o box \"{lugar}\"."));
    }
    if mudou(l, "box") {
        return Some(format!("O paciente volta para o box \"{}\".", diz(l.antes.get("box"))));
    }
    mudou(l, "motivo").then(|| "O motivo da internação volta a ser o de antes.".into())
}

fn do_cuidado(l: &Linha, _: &Nomes) -> Option<String> {
    let t = diz(l.v("texto"));
    if l.nasceu {
        return Some(format!("O cuidado \"{t}\" sai da lista."));
    }
    let voltou = l.antes.get("ativo").and_then(Value::as_bool) == Some(true) && mudou(l, "ativo");
    Some(if voltou {
        format!("O cuidado \"{t}\" volta para a lista.")
    } else {
        format!("O cuidado \"{t}\" volta a ser como era.")
    })
}

fn do_feito(_: &Linha, _: &Nomes) -> Option<String> {
    Some("O cuidado volta a esperar por alguém, na hora de antes.".into())
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/tutores", Passo(&["tutor.criou_tutor"])),
    ("PATCH", "/tutores/{id}", Passo(&["tutor.mudou_tutor"])),
    ("POST", "/animais", Passo(&["paciente.criou_animal"])),
    ("PATCH", "/pacientes/{id}/animal", Passo(&["paciente.mudou_animal"])),
    ("POST", "/pacientes/{id}/animal/tutor", Passo(&["paciente.trocou_tutor"])),
    ("POST", "/doses", Sem("Só faz a conta. Nada fica gravado.")),
    ("POST", "/internacao", Passo(&["internacao.internou"])),
    ("PATCH", "/internacao/{id}", Passo(&["internacao.mudou_internacao"])),
    ("POST", "/internacao/{id}/cuidados/{cuidado}/fiz", Passo(&["internacao.fez_cuidado"])),
    ("POST", "/internacao/{id}/alta", Passo(&["internacao.deu_alta"])),
];

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move { Resposta::Ok(barra(p, r)) })
}

fn barra(p: &Plano, r: &Recusa) -> Option<Barra> {
    let internacao = p.da("internacoes").find_map(|l| l.chave.parse().ok());
    let painel = |texto: &str| {
        Some(Barra::nova(texto, Some(NoLugar::novo("Abrir a internação", "abrir_internacao", internacao))))
    };
    match (r.regra.as_deref(), r.tabela.as_deref()) {
        (Some("box_ocupado"), _) => painel("O box já tem outro paciente. Mude um dos dois de lugar antes."),
        (Some("ja_internado"), _) => painel("O paciente já está internado de novo."),
        (Some("ja_teve_alta"), _) => painel("O paciente já teve alta. Desfaça a alta antes."),
        (Some("em_uso"), Some("internacoes" | "internacao_cuidados")) => painel(
            "Alguém já anotou um cuidado feito, e isso fica no prontuário. Dê alta, com o motivo na nota.",
        ),
        (Some("em_uso"), Some("tutores")) => {
            Some(Barra::nova("Este tutor já tem animal cadastrado. Troque o tutor do animal antes.", None))
        }
        (Some("microchip_repetido"), _) => {
            Some(Barra::nova("O microchip de antes já está em outro animal.", None))
        }
        (Some("tutor_cpf"), _) => Some(Barra::nova("O CPF de antes já está em outro tutor.", None)),
        _ => None,
    }
}

pub fn area() -> Area {
    Area::nova("veterinaria", ACOES, TABELAS, ROTAS).socorre(socorre)
}
