//! Como cada mudança volta. Plano que valeu não volta a rascunho: alguém pode já estar seguindo.

use nucleo::{
    Permissao::{self, EditarProntuario},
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

const E: &[Permissao] = &[EditarProntuario];

const ACOES: &[Acao] = &[
    Acao::nova("alimento", "criou_alimento", "Alimento da clínica", Leve, E)
        .fica(&["O plano que já vale fica como está."]),
    Acao::nova("alimento", "mudou_alimento", "Mudança no alimento", Leve, E)
        .fica(&["O plano que já vale fica como está."]),
    Acao::nova("alimento", "tirou_alimento", "Alimento tirado da busca", Leve, E),
    Acao::nova("receita_de_cozinha", "criou_receita_de_cozinha", "Receita de cozinha", Leve, E)
        .fica(&["O plano que já vale fica como está."]),
    Acao::nova("receita_de_cozinha", "mudou_receita_de_cozinha", "Mudança na receita de cozinha", Leve, E)
        .fica(&["O plano que já vale fica como está."]),
    Acao::nova("receita_de_cozinha", "tirou_receita_de_cozinha", "Receita tirada da busca", Leve, E),
    Acao::nova("plano_alimentar", "criou_plano_alimentar", "Plano alimentar começado", Leve, E),
    Acao::nova("plano_alimentar", "copiou_plano_alimentar", "Cópia do plano alimentar", Leve, E),
    Acao::nova("plano_alimentar", "guardou_modelo_alimentar", "Modelo guardado", Leve, E),
    Acao::nova("plano_alimentar", "apagou_plano_alimentar", "Rascunho do plano apagado", Leve, E),
    Acao::nova("plano_alimentar", "valeu_plano_alimentar", "Plano alimentar valendo", Motivo, E).nao(
        "O paciente já pode estar seguindo este plano. Copie, mude a cópia e ponha para valer no lugar.",
        "Copiar e mudar",
        "copiar_plano_alimentar",
    ),
    Acao::nova("plano_alimentar", "encerrou_plano_alimentar", "Plano alimentar encerrado", Leve, E),
];

const ESTADOS: Tipo =
    Tipo::Palavra(&[("rascunho", "rascunho"), ("valendo", "valendo"), ("encerrado", "encerrado")]);

const TABELAS: &[Tabela] = &[
    Tabela::nova("alimentos_da_clinica", "o alimento", &[]).frase(do_alimento),
    Tabela::nova("receitas_de_cozinha", "a receita", &[]).frase(da_receita),
    Tabela::nova("planos_alimentares", "o plano alimentar", &[("situacao", "o plano alimentar", ESTADOS)])
        .frase(do_plano),
];

fn diz(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or_default()
}

fn nome(l: &Linha) -> &str {
    let daqui = diz(l.v("nome"));
    if daqui.is_empty() { diz(l.antes.get("nome")) } else { daqui }
}

fn da_lista(l: &Linha, coisa: &str) -> String {
    let n = nome(l);
    if l.nasceu {
        format!("{coisa} \"{n}\" sai da lista da clínica.")
    } else if l.antes.get("ativo").and_then(Value::as_bool) == Some(true) {
        format!("{coisa} \"{n}\" volta para a busca.")
    } else {
        format!("{coisa} \"{n}\" volta a ser como era.")
    }
}
fn do_alimento(l: &Linha, _: &Nomes) -> Option<String> {
    Some(da_lista(l, "O alimento"))
}
fn da_receita(l: &Linha, _: &Nomes) -> Option<String> {
    Some(da_lista(l, "A receita"))
}

fn do_plano(l: &Linha, _: &Nomes) -> Option<String> {
    let n = nome(l);
    if l.nasceu {
        Some(format!("O rascunho \"{n}\" deixa de existir."))
    } else if l.sumiu {
        Some(format!("O rascunho \"{n}\" volta."))
    } else if diz(l.antes.get("situacao")) == "valendo" {
        Some(format!("O plano \"{n}\" volta a valer."))
    } else if diz(l.depois.get("situacao")) == "valendo" {
        Some(format!("O plano \"{n}\" continua valendo."))
    } else {
        None
    }
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/alimentos", Passo(&["alimento.criou_alimento"])),
    ("PATCH", "/alimentos/{id}", Passo(&["alimento.mudou_alimento"])),
    ("DELETE", "/alimentos/{id}", Passo(&["alimento.tirou_alimento"])),
    ("POST", "/receitas-de-cozinha", Passo(&["receita_de_cozinha.criou_receita_de_cozinha"])),
    ("PUT", "/receitas-de-cozinha/{id}", Passo(&["receita_de_cozinha.mudou_receita_de_cozinha"])),
    ("DELETE", "/receitas-de-cozinha/{id}", Passo(&["receita_de_cozinha.tirou_receita_de_cozinha"])),
    ("POST", "/pacientes/{id}/planos-alimentares", Passo(&["plano_alimentar.criou_plano_alimentar"])),
    (
        "PUT",
        "/planos-alimentares/{id}",
        Sem("Rascunho: a volta é o desfazer da própria tela, antes de valer."),
    ),
    ("DELETE", "/planos-alimentares/{id}", Passo(&["plano_alimentar.apagou_plano_alimentar"])),
    ("POST", "/planos-alimentares/{id}/valer", Passo(&["plano_alimentar.valeu_plano_alimentar"])),
    ("POST", "/planos-alimentares/{id}/encerrar", Passo(&["plano_alimentar.encerrou_plano_alimentar"])),
    ("POST", "/planos-alimentares/{id}/copiar", Passo(&["plano_alimentar.copiou_plano_alimentar"])),
    ("POST", "/planos-alimentares/{id}/modelo", Passo(&["plano_alimentar.guardou_modelo_alimentar"])),
];

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move { Resposta::Ok(barra(p, r)) })
}

fn barra(p: &Plano, r: &Recusa) -> Option<Barra> {
    let plano = p.da("planos_alimentares").find_map(|l| l.chave.parse().ok());
    match r.regra.as_deref() {
        Some("plano_valendo") => Some(Barra::nova(
            "O paciente já tem outro plano valendo. Encerre esse antes, ou copie este e ponha para valer.",
            Some(NoLugar::novo("Copiar e mudar", "copiar_plano_alimentar", plano)),
        )),
        Some("em_uso") if r.tabela.as_deref() == Some("planos_alimentares") => Some(Barra::nova(
            "Este plano já valeu e fica no prontuário. Encerre, se não vale mais.",
            Some(NoLugar::novo("Abrir o plano", "abrir_plano_alimentar", plano)),
        )),
        _ => None,
    }
}

pub fn area() -> Area {
    Area::nova("nutricao", ACOES, TABELAS, ROTAS).socorre(socorre)
}
