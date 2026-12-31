//! Como documentos, avisos e a conferência da pré-consulta voltam atrás. O que o paciente escreveu ou assinou é
//! dele: a equipe não desfaz, só responde com outro documento.

use nucleo::{
    Permissao::{self, ConfigurarModulos, VerDocumentos, VerProntuario},
    desfazer::{
        Acao, Area, Linha, Nomes,
        Peso::{Forte, Leve},
        Rota::{self, Calada, Passo, Rapida, Sem},
        Tabela, Tipo,
    },
};
use serde_json::Value;

const DOCUMENTO: &[Permissao] = &[VerDocumentos];

const ACOES: &[Acao] = &[
    Acao::nova("documento", "criou_documento", "Documento começado", Leve, DOCUMENTO),
    Acao::nova("documento", "apagou_rascunho", "Rascunho apagado", Leve, DOCUMENTO),
    Acao::nova("documento", "emitiu_documento", "Documento emitido", Forte, DOCUMENTO).nao(
        "Documento emitido não se desfaz. Cancele, e o novo já vem preenchido.",
        "Cancelar e refazer",
        "cancelar_documento",
    ),
    Acao::nova("documento", "cancelou_documento", "Documento cancelado", Forte, DOCUMENTO).nao(
        "Documento cancelado não volta a valer. Faça outro igual e emita.",
        "Fazer outro igual",
        "refazer_documento",
    ),
    Acao::nova("modelo_documento", "mudou_modelo", "Modelo de documento", Leve, &[ConfigurarModulos])
        .fica(&["O que já foi emitido com este modelo fica como está."]),
    Acao::nova("compromisso", "conferiu_preconsulta", "Respostas conferidas", Leve, &[VerProntuario])
        .fica(&["O paciente volta a poder mudar as respostas."]),
    Acao::nova("aviso", "conferiu_aviso", "Aviso conferido", Leve, &[]),
];

const ESTADOS: Tipo = Tipo::Palavra(&[
    ("rascunho", "rascunho"),
    ("emitido", "emitido"),
    ("aguarda_paciente", "esperando o paciente"),
    ("assinado", "assinado"),
    ("cancelado", "cancelado"),
]);

const TABELAS: &[Tabela] = &[
    Tabela::nova("documentos", "o documento", &[("situacao", "o documento", ESTADOS)]).frase(do_documento),
    Tabela::nova("modelos_documento", "o modelo", &[]).frase(do_modelo),
    Tabela::nova("avisos_paciente", "o aviso", &[]).frase(do_aviso),
    Tabela::nova("preconsultas", "a pré-consulta", &[]).frase(da_preconsulta),
];

fn diz(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or_default()
}

fn do_documento(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = |v: Option<&Value>| n.nome(v).unwrap_or("o paciente").to_owned();
    if l.nasceu {
        Some(format!(
            "O rascunho \"{}\" de {} deixa de existir.",
            diz(l.v("titulo")),
            quem(l.v("paciente_id"))
        ))
    } else if l.sumiu {
        let quem = quem(l.antes.get("paciente_id"));
        Some(format!("O rascunho \"{}\" de {quem} volta.", diz(l.antes.get("titulo"))))
    } else {
        None
    }
}

fn do_modelo(l: &Linha, _: &Nomes) -> Option<String> {
    let nome = diz(l.v("nome"));
    Some(if l.nasceu {
        format!("O modelo \"{nome}\" volta a ser o de fábrica, ou sai da lista se foi criado aqui.")
    } else {
        format!("O modelo \"{nome}\" volta a ser como era.")
    })
}

fn do_aviso(l: &Linha, _: &Nomes) -> Option<String> {
    let aberto = l.antes.get("conferido_em").is_none_or(Value::is_null);
    Some(
        if aberto {
            "O aviso volta para a lista do que falta conferir."
        } else {
            "O aviso volta a ficar conferido."
        }
        .into(),
    )
}

fn da_preconsulta(l: &Linha, _: &Nomes) -> Option<String> {
    let aberta = l.antes.get("conferida_em").is_none_or(Value::is_null);
    Some(
        if aberta {
            "As respostas voltam a esperar conferência."
        } else {
            "As respostas voltam a ficar conferidas."
        }
        .into(),
    )
}

const DO_PACIENTE: &str = "É a palavra do paciente, e a equipe não a desfaz.";

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/documentos", Passo(&["documento.criou_documento"])),
    ("PUT", "/documentos/{id}", Calada("Rascunho: a volta é o desfazer da própria tela, antes de emitir.")),
    ("DELETE", "/documentos/{id}", Passo(&["documento.apagou_rascunho"])),
    ("PUT", "/documentos/modelos/{id}", Passo(&["modelo_documento.mudou_modelo"])),
    ("POST", "/documentos/{id}/emitir", Passo(&["documento.emitiu_documento"])),
    ("POST", "/documentos/{id}/cancelar", Passo(&["documento.cancelou_documento"])),
    ("POST", "/links", Sem("Criar outro link já fecha o de antes. O link fecha sozinho no prazo.")),
    (
        "POST",
        "/pacientes/{id}/consentimentos",
        Sem("Cada resposta fica guardada com a data. Errou, registre a certa: vale a última."),
    ),
    ("POST", "/preconsultas/{compromisso}/conferir", Passo(&["compromisso.conferiu_preconsulta"])),
    ("POST", "/avisos/{id}/conferir", Passo(&["aviso.conferiu_aviso"])),
    ("POST", "/p/abrir", Sem("Só abre o link no celular do paciente.")),
    (
        "PUT",
        "/p/preconsulta",
        Rapida("O paciente muda as próprias respostas quantas vezes quiser, até alguém conferir."),
    ),
    ("POST", "/p/preconsulta/enviar", Sem(DO_PACIENTE)),
    ("POST", "/p/chegada", Passo(&["compromisso.chegou"])),
    ("POST", "/p/atraso", Passo(&["compromisso.avisou_atraso"])),
    ("POST", "/p/pagar", Sem("A cobrança nasce a receber. A equipe cancela no caixa, com o motivo.")),
    ("POST", "/p/presenca", Passo(&["compromisso.confirmou", "compromisso.cancelou", "compromisso.reabriu"])),
    (
        "POST",
        "/p/documento/assinar",
        Sem("Assinatura do paciente não se desfaz. A equipe cancela o documento e faz outro."),
    ),
    ("POST", "/p/opiniao", Sem(DO_PACIENTE)),
    ("POST", "/p/para-casa/marcar", Rapida("A própria pessoa desmarca no mesmo dia. A equipe não mexe.")),
    ("POST", "/p/para-casa/desmarcar", Rapida("A pessoa marca de novo. O que estava escrito fica guardado.")),
    (
        "POST",
        "/p/orcamento/resposta",
        Sem("Vira aviso, e quem confirma é a equipe. O que ela confirmar se desfaz."),
    ),
];

pub fn area() -> Area {
    Area::nova("documentos", ACOES, TABELAS, ROTAS)
}
