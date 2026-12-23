//! Como cada mudança volta. O que foi feito num internado não some: fica riscado.

use nucleo::{
    Permissao::{ChecarInfusao, EditarPaciente, EditarProntuario},
    Resposta, Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes,
        Peso::{Forte, Leve, Motivo},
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
    Acao::nova(
        "paciente",
        "registrou_prevencao",
        "Prevenção registrada",
        Motivo,
        &[EditarProntuario, ChecarInfusao],
    ),
    Acao::nova("paciente", "apagou_prevencao", "Prevenção apagada", Leve, &[EditarProntuario, ChecarInfusao]),
    Acao::nova("cirurgia", "criou_cirurgia", "Cirurgia aberta", Motivo, &[EditarProntuario]),
    Acao::nova("cirurgia", "mudou_cirurgia", "Mudança na cirurgia", Leve, &[EditarProntuario, ChecarInfusao])
        .fica(&["O que foi anotado na linha da anestesia."]),
    Acao::nova("cirurgia", "anotou_cirurgia", "Ponto da anestesia", Leve, &[EditarProntuario, ChecarInfusao]),
    Acao::nova(
        "cirurgia",
        "tirou_ponto_da_cirurgia",
        "Ponto tirado da anestesia",
        Leve,
        &[EditarProntuario, ChecarInfusao],
    ),
    Acao::nova("cirurgia", "encerrou_cirurgia", "Cirurgia encerrada", Forte, &[EditarProntuario]).nao(
        "A cirurgia encerrada faz parte do prontuário e não muda mais.",
        "Escrever na evolução",
        "abrir_atendimento",
    ),
    Acao::nova("paciente", "registrou_obito", "Óbito", Motivo, &[EditarProntuario]),
    Acao::nova("paciente", "voltou_obito", "Volta do óbito", Motivo, &[EditarProntuario]),
    Acao::nova("paciente", "marcou_pe", "Achado no pé", Motivo, &[EditarProntuario]),
    Acao::nova("paciente", "mudou_pe", "Mudança no achado do pé", Leve, &[EditarProntuario]),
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
    Tabela::nova("prevencoes", "a prevenção", &[]).frase(da_prevencao),
    Tabela::nova(
        "cirurgias",
        "a cirurgia",
        &[
            ("procedimento", "o procedimento", Tipo::Texto),
            ("atendimento_id", "", Tipo::Calado),
            ("equipe", "", Tipo::Calado),
            ("checagem", "", Tipo::Calado),
        ],
    )
    .frase(da_cirurgia),
    Tabela::nova("cirurgia_linha", "o ponto da anestesia", &[]).frase(do_ponto),
    Tabela::nova("obitos", "o óbito", &[]).frase(do_obito),
    Tabela::nova("pes_achados", "o achado no pé", &[]).frase(do_pe),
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

fn da_prevencao(l: &Linha, _: &Nomes) -> Option<String> {
    let p = diz(l.v("produto"));
    Some(if l.nasceu {
        format!("O registro de \"{p}\" sai da ficha.")
    } else {
        format!("O registro de \"{p}\" volta para a ficha.")
    })
}

fn da_cirurgia(l: &Linha, _: &Nomes) -> Option<String> {
    let p = diz(l.v("procedimento"));
    if l.nasceu {
        return Some(format!("A cirurgia \"{p}\" deixa de existir."));
    }
    if mudou(l, "situacao") {
        let s = match diz(l.antes.get("situacao")) {
            "preparo" => "o preparo",
            "andando" => "andando",
            _ => "a recuperação",
        };
        return Some(format!("A cirurgia volta para {s}."));
    }
    [
        ("checagem", "A lista de conferência volta a ser como era."),
        ("equipe", "A equipe volta a ser a de antes."),
        ("descricao", "A descrição volta a ser a de antes."),
        ("risco", "O risco volta a ser o de antes."),
        ("jejum_desde", "A hora do jejum volta a ser a de antes."),
        ("marcada_para", "A hora marcada volta a ser a de antes."),
        ("atendimento_id", "A cirurgia volta para o atendimento de antes."),
    ]
    .into_iter()
    .find(|(campo, _)| mudou(l, campo))
    .map(|(_, t)| t.into())
}

fn do_ponto(l: &Linha, _: &Nomes) -> Option<String> {
    let t = if l.nasceu {
        "O ponto sai da linha da anestesia."
    } else {
        "O ponto volta para a linha da anestesia, na hora de antes."
    };
    Some(t.into())
}

fn do_obito(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu { "O óbito sai da ficha." } else { "O óbito volta para a ficha." }.into())
}

fn do_pe(l: &Linha, _: &Nomes) -> Option<String> {
    let t = match (l.nasceu, mudou(l, "situacao"), diz(l.antes.get("situacao"))) {
        (true, ..) => "O achado sai do mapa do pé.",
        (_, true, "aberto") => "O achado volta a ficar aberto.",
        (_, true, _) => "O achado volta a ficar resolvido.",
        _ => "O achado volta a ser como era.",
    };
    Some(t.into())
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
    ("POST", "/pacientes/{id}/prevencoes", Passo(&["paciente.registrou_prevencao"])),
    ("DELETE", "/prevencoes/{id}", Passo(&["paciente.apagou_prevencao"])),
    ("POST", "/pacientes/{id}/cirurgias", Passo(&["cirurgia.criou_cirurgia"])),
    ("PATCH", "/cirurgias/{id}", Passo(&["cirurgia.mudou_cirurgia"])),
    ("POST", "/cirurgias/{id}/linha", Passo(&["cirurgia.anotou_cirurgia"])),
    ("DELETE", "/cirurgias/{id}/linha/{ponto}", Passo(&["cirurgia.tirou_ponto_da_cirurgia"])),
    ("POST", "/cirurgias/{id}/encerrar", Passo(&["cirurgia.encerrou_cirurgia"])),
    ("POST", "/pacientes/{id}/obito", Passo(&["paciente.registrou_obito"])),
    ("POST", "/pacientes/{id}/obito/voltar", Passo(&["paciente.voltou_obito"])),
    ("POST", "/pacientes/{id}/pes", Passo(&["paciente.marcou_pe"])),
    ("PATCH", "/pes/{id}", Passo(&["paciente.mudou_pe"])),
];

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move { Resposta::Ok(barra(p, r)) })
}

fn barra(p: &Plano, r: &Recusa) -> Option<Barra> {
    let internacao = p.da("internacoes").find_map(|l| l.chave.parse().ok());
    let painel = |texto: &str| {
        Some(Barra::nova(texto, Some(NoLugar::novo("Abrir a internação", "abrir_internacao", internacao))))
    };
    let cirurgia = p
        .da("cirurgias")
        .map(|l| l.chave.as_str())
        .chain(p.da("cirurgia_linha").map(|l| diz(l.v("cirurgia_id"))))
        .find_map(|c| c.parse().ok());
    let na_cirurgia = |texto: &str| {
        Some(Barra::nova(texto, Some(NoLugar::novo("Abrir a cirurgia", "abrir_cirurgia", cirurgia))))
    };
    if p.da("obitos").next().is_some() && r.tabela.as_deref() == Some("compromissos") {
        return Some(Barra::nova(
            "Um dos horários já tem outra pessoa, ou mudou depois. Volte pela ficha: o que ainda está livre volta, e o resto aparece na tela.",
            None,
        ));
    }
    match (r.regra.as_deref(), r.tabela.as_deref()) {
        (Some("em_uso"), Some("cirurgias")) => na_cirurgia(
            "A anestesia já tem anotação, e isso fica no prontuário. Encerre a cirurgia dizendo por que não aconteceu.",
        ),
        (Some("cirurgia_encerrada"), _) => {
            na_cirurgia("A cirurgia já foi encerrada e não muda mais. Escreva na evolução do atendimento.")
        }
        (Some("ponto_antigo"), _) => na_cirurgia(
            "Passaram 15 minutos, e o ponto já faz parte da ficha. Anote um evento dizendo o que estava errado.",
        ),
        (Some("ponto_de_outro"), _) => {
            na_cirurgia("Só quem anotou pode tirar este ponto. Peça a essa pessoa.")
        }
        (Some("ja_encerrado" | "passou_um_dia"), Some("pes_achados")) => Some(Barra::nova(
            "O achado já faz parte do prontuário. Marque como resolvido, ou registre outro.",
            None,
        )),
        (Some("paciente_faleceu"), _) => {
            Some(Barra::nova("A ficha tem óbito registrado. Volte atrás no óbito antes.", None))
        }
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
