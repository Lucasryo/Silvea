//! Como o prontuário volta atrás. O que foi encerrado ou assinado não volta, por lei: aqui fica o caminho certo.
//! Nenhuma frase daqui leva texto clínico, nem o nome da substância.

use nucleo::{
    Permissao::{self, ChecarInfusao, DesfazerDosOutros, EditarProntuario, Prescrever},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes,
        Peso::{Forte, Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Calada, Passo, Sem},
        Tabela, Tipo,
    },
};
use serde_json::Value;
use uuid::Uuid;

const ESCREVE: &[Permissao] = &[EditarProntuario];
const CUIDADO: &[Permissao] = &[EditarProntuario, ChecarInfusao];
const RECEITA: &[Permissao] = &[Prescrever];
const CUIDA: &[Permissao] = &[ChecarInfusao];

const ACOES: &[Acao] = &[
    Acao::nova("atendimento", "abriu_atendimento", "Atendimento aberto", Motivo, &[EditarProntuario, DesfazerDosOutros]),
    Acao::nova("atendimento", "mudou_de_paciente", "Atendimento levado a outra pessoa", Motivo, ESCREVE),
    Acao::nova("atendimento", "encerrou_atendimento", "Evolução encerrada", Forte, ESCREVE).nao(
        "Evolução encerrada não se apaga, por lei. Escreva um complemento, ou marque como registrada no paciente errado.",
        "Escrever um complemento",
        "adendo",
    ),
    Acao::nova("atendimento", "marcou_engano", "Registro no paciente errado", Forte, ESCREVE)
        .fica(&["O papel assinado com certificado continua cancelado. O registro volta a sair para assinar à mão."]),
    Acao::nova("paciente", "registrou_alergia", "Alergia registrada", Motivo, CUIDADO)
        .fica(&["Fica na história que ela foi registrada e retirada."]),
    Acao::nova("paciente", "retirou_alergia", "Alergia retirada", Leve, CUIDADO),
    Acao::nova("paciente", "perguntou_alergia", "Pergunta sobre alergia", Leve, CUIDADO),
    Acao::nova("atendimento", "disse_de_outro", "Alergia do texto que não é da pessoa", Leve, ESCREVE),
    Acao::nova("atendimento", "deixou_fora_da_receita", "Trecho do texto que não é para a receita", Leve, ESCREVE),
    Acao::nova("paciente", "disse_de_outro", "Alergia do texto que não é da pessoa", Leve, ESCREVE),
    Acao::nova("receita", "criou_receita", "Receita começada", Leve, RECEITA),
    Acao::nova("receita", "apagou_receita", "Rascunho de receita apagado", Leve, RECEITA),
    Acao::nova("receita", "assinou_receita", "Receita assinada", Forte, RECEITA).nao(
        "Receita assinada não se desfaz. Cancele, e a nova já vem preenchida.",
        "Cancelar e refazer",
        "cancelar_receita",
    ),
    Acao::nova("receita", "cancelou_receita", "Receita cancelada", Forte, RECEITA).nao(
        "Receita cancelada não volta a valer. Faça outra igual e assine.",
        "Fazer outra igual",
        "refazer_receita",
    ),
    Acao::nova("paciente", "mudou_arcada", "Arcada mudada", Leve, ESCREVE),
    Acao::nova("orcamento", "orcou_arcada", "Orçamento da arcada", Leve, RECEITA),
    Acao::nova("infusao", "criou_infusao", "Folha de infusão começada", Leve, RECEITA),
    Acao::nova("infusao", "assinou_infusao", "Folha de infusão assinada", Forte, RECEITA).nao(
        "Folha assinada não se desfaz. Suspenda e faça outra.",
        "Suspender a folha",
        "suspender_infusao",
    ),
    Acao::nova("infusao", "checou_infusao", "Checagem", Leve, CUIDA).nao(
        "Checagem não se apaga. Corrija, e as duas ficam na folha.",
        "Corrigir a checagem",
        "corrigir_checagem",
    ),
    Acao::nova("infusao", "corrigiu_checagem", "Checagem corrigida", Leve, CUIDA).nao(
        "Checagem não se apaga. Corrija de novo, e tudo fica na folha.",
        "Corrigir a checagem",
        "corrigir_checagem",
    ),
    Acao::nova("infusao", "mudou_a_poltrona", "Poltrona", Leve, CUIDA),
    Acao::nova("infusao", "encerrou_infusao", "Folha de infusão encerrada", Forte, CUIDA),
    Acao::nova("infusao", "suspendeu_infusao", "Folha de infusão suspensa", Forte, RECEITA),
    Acao::nova("frase", "gravou", "Frase guardada", Leve, ESCREVE),
    Acao::nova("frase", "apagou", "Frase apagada", Leve, ESCREVE),
];

const DA_FOLHA: Tipo = Tipo::Palavra(&[
    ("rascunho", "rascunho"),
    ("assinada", "assinada"),
    ("em_curso", "em curso"),
    ("encerrada", "encerrada"),
    ("suspensa", "suspensa"),
]);

const TABELAS: &[Tabela] = &[
    Tabela::nova("atendimentos", "o atendimento", &[]).frase(do_atendimento),
    Tabela::nova("alergias", "a alergia", &[]).frase(da_alergia),
    Tabela::nova("alergias_de_outro", "a resposta sobre a alergia do texto", &[]).frase(da_resposta),
    Tabela::nova("trechos_respondidos", "a resposta sobre um trecho do texto", &[]).frase(do_trecho),
    Tabela::nova("receitas", "a receita em rascunho", &[]).frase(da_receita),
    Tabela::nova("arcadas", "a arcada", &[]).frase(da_arcada),
    Tabela::nova(
        "infusoes",
        "a folha de infusão",
        &[
            ("situacao", "a folha", DA_FOLHA),
            ("poltrona", "a poltrona", Tipo::Texto),
            ("encerrada_em", "", Tipo::Calado),
            ("encerrada_por", "", Tipo::Calado),
            ("suspensa_motivo", "", Tipo::Calado),
        ],
    ),
    Tabela::nova("frases", "a frase", &[]).frase(da_frase),
];

fn do_atendimento(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = |v: Option<&Value>| n.nome(v).unwrap_or("o paciente").to_owned();
    if l.nasceu {
        return Some(format!(
            "O atendimento de {} deixa de existir. Nada foi escrito nele.",
            quem(l.v("paciente_id"))
        ));
    }
    if l.sumiu {
        return Some(format!("O atendimento de {} volta a ficar aberto.", quem(l.antes.get("paciente_id"))));
    }
    if l.mudou("paciente_id") {
        return Some(format!(
            "O texto, as marcas e o exame voltam de {} para {}.",
            quem(l.depois.get("paciente_id")),
            quem(l.antes.get("paciente_id"))
        ));
    }
    l.mudou("enganado_em").then(|| {
        if l.antes.get("enganado_em").is_none_or(Value::is_null) {
            "O registro volta para a linha do paciente, sem a marca de engano.".into()
        } else {
            "O registro sai de novo da linha do paciente, com a marca de engano.".into()
        }
    })
}

fn da_alergia(l: &Linha, _: &Nomes) -> Option<String> {
    let ativa = l.antes.get("retirada_em").is_none_or(Value::is_null);
    Some(
        if l.nasceu || !ativa {
            "A alergia sai da ficha, e as receitas deixam de avisar sobre ela."
        } else {
            "A alergia volta para a ficha, e as receitas voltam a avisar sobre ela."
        }
        .into(),
    )
}

fn da_resposta(_: &Linha, _: &Nomes) -> Option<String> {
    Some("A receita volta a perguntar de quem é a alergia escrita no texto.".into())
}

fn do_trecho(_: &Linha, _: &Nomes) -> Option<String> {
    Some("A receita volta a perguntar se o trecho do texto é para ela.".into())
}

fn da_receita(l: &Linha, n: &Nomes) -> Option<String> {
    if l.mudou("paciente_id") {
        return Some(format!(
            "A receita em rascunho volta para {}.",
            n.nome(l.antes.get("paciente_id")).unwrap_or("o paciente")
        ));
    }
    None
}

fn da_arcada(l: &Linha, n: &Nomes) -> Option<String> {
    let de_quem = Value::String(l.chave.clone());
    let nome = n.nome(Some(&de_quem)).map(|n| format!(" de {n}")).unwrap_or_default();
    Some(if l.nasceu {
        format!("A arcada{nome} volta a ficar em branco. Esta versão continua guardada.")
    } else {
        format!("A arcada{nome} volta a ser a da versão anterior. Esta versão continua guardada.")
    })
}

fn da_frase(l: &Linha, _: &Nomes) -> Option<String> {
    let atalho = |v: Option<&Value>| format!("/{}", v.and_then(Value::as_str).unwrap_or_default());
    Some(if l.nasceu {
        format!("A frase {} sai da sua lista.", atalho(l.v("atalho")))
    } else if l.sumiu {
        format!("A frase {} volta para a sua lista.", atalho(l.antes.get("atalho")))
    } else {
        "A frase volta a ser a de antes.".into()
    })
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/atendimentos", Passo(&["atendimento.abriu_atendimento"])),
    (
        "PUT",
        "/atendimentos/{id}/rascunho",
        Rota::Rapida("Grava a cada pausa de quem escreve. A volta é o desfazer do próprio texto, na tela."),
    ),
    ("POST", "/atendimentos/{id}/encerrar", Passo(&["atendimento.encerrou_atendimento"])),
    (
        "POST",
        "/atendimentos/{id}/adendos",
        Sem("Complemento é parte do prontuário e não se apaga. Errou, escreva outro."),
    ),
    ("POST", "/atendimentos/{id}/alergias-de-outro", Passo(&["atendimento.disse_de_outro"])),
    ("POST", "/atendimentos/{id}/trechos", Passo(&["atendimento.deixou_fora_da_receita"])),
    ("POST", "/atendimentos/{id}/mover", Passo(&["atendimento.mudou_de_paciente"])),
    ("POST", "/atendimentos/{id}/engano", Passo(&["atendimento.marcou_engano"])),
    ("POST", "/pacientes/{id}/alergias", Passo(&["paciente.registrou_alergia"])),
    ("POST", "/pacientes/{id}/alergias/{alergia}/retirar", Passo(&["paciente.retirou_alergia"])),
    ("POST", "/pacientes/{id}/alergias-de-outro", Passo(&["paciente.disse_de_outro"])),
    ("POST", "/pacientes/{id}/alergias/nenhuma", Passo(&["paciente.perguntou_alergia"])),
    ("PUT", "/frases/{atalho}", Passo(&["frase.gravou"])),
    ("DELETE", "/frases/{atalho}", Passo(&["frase.apagou"])),
    ("POST", "/receitas", Passo(&["receita.criou_receita"])),
    ("POST", "/receitas/como-sai", Sem("Só mostra a frase do papel. Nada é gravado.")),
    ("PUT", "/receitas/{id}", Calada("Rascunho: a volta é o desfazer da própria tela, antes de assinar.")),
    ("DELETE", "/receitas/{id}", Passo(&["receita.apagou_receita"])),
    ("POST", "/receitas/{id}/assinar", Passo(&["receita.assinou_receita"])),
    ("POST", "/receitas/{id}/cancelar", Passo(&["receita.cancelou_receita"])),
    ("PUT", "/pacientes/{id}/arcada", Passo(&["paciente.mudou_arcada"])),
    ("POST", "/pacientes/{id}/arcada/orcamento", Passo(&["orcamento.orcou_arcada"])),
    ("POST", "/infusoes", Passo(&["infusao.criou_infusao"])),
    ("PUT", "/infusoes/{id}", Sem("Rascunho: a volta é o desfazer da própria tela, antes de assinar.")),
    ("POST", "/infusoes/{id}/assinar", Passo(&["infusao.assinou_infusao"])),
    ("POST", "/infusoes/{id}/checagens", Passo(&["infusao.checou_infusao", "infusao.corrigiu_checagem"])),
    ("PUT", "/infusoes/{id}/poltrona", Passo(&["infusao.mudou_a_poltrona"])),
    ("POST", "/infusoes/{id}/encerrar", Passo(&["infusao.encerrou_infusao"])),
    ("POST", "/infusoes/{id}/suspender", Passo(&["infusao.suspendeu_infusao"])),
];

pub fn area() -> Area {
    Area::nova("clinico", ACOES, TABELAS, ROTAS).socorre(socorre)
}

/// O que nasceu deste atendimento e segura ele no lugar, dito como está: rascunho não é papel que saiu.
async fn o_que_ficou(tx: &mut Tx, atendimento: Option<Uuid>) -> nucleo::Resposta<&'static str> {
    let (rascunho, saiu): (bool, bool) = sqlx::query_as(
        "select coalesce(bool_or(s = 'rascunho'), false), coalesce(bool_or(s not in ('rascunho','cancelada','cancelado')), false) \
         from (select situacao as s from receitas where atendimento_id = $1 \
               union all select situacao from documentos where atendimento_id = $1) x",
    )
    .bind(atendimento)
    .fetch_one(&mut **tx)
    .await?;
    Ok(match (saiu, rascunho) {
        (true, _) => {
            "Já saiu receita ou documento deste atendimento. Cancele antes, ou leve o rascunho para a pessoa certa."
        }
        (_, true) => {
            "Há uma receita ou um documento em rascunho neste atendimento. Apague o rascunho antes, e desfaça de novo."
        }
        _ => {
            "Há receita ou documento cancelado neste atendimento. O registro fica guardado, e o atendimento não pode sumir."
        }
    })
}

fn socorre<'a>(tx: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let alvo = p.da("atendimentos").find_map(|l| l.chave.parse().ok());
        Ok(match (r.regra.as_deref(), r.tabela.as_deref()) {
            (Some("em_uso"), Some("atendimentos")) => Some(Barra::nova(
                "Já há texto neste atendimento, e ele não pode sumir. Leve o que foi escrito para a pessoa certa.",
                Some(NoLugar::novo("Levar para a pessoa certa", "mover_atendimento", alvo)),
            )),
            // Receita ou documento nasceu daqui e ficou.
            (_, Some("receitas" | "documentos")) if p.tem("atendimento", "abriu_atendimento") => {
                Some(Barra::nova(
                    o_que_ficou(tx, alvo).await?,
                    Some(NoLugar::novo("Abrir o atendimento", "abrir_atendimento", alvo)),
                ))
            }
            (Some("alergia_ativa"), _) => Some(Barra::nova(
                "Esta alergia já foi registrada de novo na ficha. Não há o que voltar.",
                None,
            )),
            (Some("atendimento_do_compromisso" | "atendimento_avulso_aberto"), _) => Some(Barra::nova(
                "Já há outro atendimento aberto no lugar deste. Continue por ele.",
                Some(NoLugar::novo("Abrir o atendimento", "abrir_atendimento", alvo)),
            )),
            (Some("poltrona_ocupada"), _) => {
                Some(Barra::nova("A poltrona de antes já está com outra pessoa. Escolha outra.", None))
            }
            _ => None,
        })
    })
}
