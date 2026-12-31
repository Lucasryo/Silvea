//! Como cada coisa das áreas volta atrás. O que é de atendimento encerrado não volta, por lei. A anotação sigilosa só
//! volta pela mão de quem escreveu. Nenhuma frase daqui leva texto clínico, nem diz de que ficha ou vacina se trata.

use nucleo::{
    Permissao::{self, ChecarInfusao, EditarProntuario, GerenciarUsuarios},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Calada, Passo, Sem},
        Tabela,
    },
};
use serde_json::Value;

const ESCREVE: &[Permissao] = &[EditarProntuario];
/// A enfermagem dá a vacina e escreve na carteira.
const APLICA: &[Permissao] = &[EditarProntuario, ChecarInfusao];

const ACOES: &[Acao] = &[
    Acao::nova("profissional", "mudou_area", "Área do profissional", Leve, &[GerenciarUsuarios]),
    Acao::nova("paciente", "fez_avaliacao", "Avaliação feita", Motivo, APLICA),
    Acao::nova("paciente", "mudou_avaliacao", "Avaliação mudada", Leve, APLICA),
    Acao::nova("paciente", "apagou_avaliacao", "Avaliação apagada", Leve, APLICA),
    Acao::nova("paciente", "registrou_vacina", "Vacina registrada", Motivo, APLICA),
    Acao::nova("paciente", "mudou_vacina", "Vacina mudada", Leve, APLICA),
    Acao::nova("paciente", "apagou_vacina", "Vacina apagada", Leve, APLICA),
    Acao::nova("paciente", "abriu_tratamento", "Tratamento aberto", Leve, ESCREVE),
    Acao::nova("paciente", "mudou_tratamento", "Tratamento mudado", Leve, ESCREVE),
    Acao::nova("paciente", "contou_sessao", "Sessão contada", Leve, ESCREVE),
    Acao::nova("paciente", "anotou_falta", "Falta anotada", Leve, ESCREVE),
    Acao::nova("paciente", "anotou_desmarque", "Desmarcação anotada", Leve, ESCREVE),
    Acao::nova("paciente", "tirou_sessao", "Sessão tirada", Leve, ESCREVE),
    Acao::nova("paciente", "criou_meta_do_tratamento", "Meta criada", Leve, ESCREVE),
    Acao::nova("paciente", "mudou_meta_do_tratamento", "Meta mudada", Leve, ESCREVE)
        .fica(&["As medidas já feitas."]),
    Acao::nova("paciente", "mediu_meta_do_tratamento", "Medida da meta", Leve, ESCREVE),
    Acao::nova("paciente", "tirou_medida_do_tratamento", "Medida tirada", Leve, ESCREVE),
    Acao::nova("paciente", "passou_para_casa", "Programa para casa", Leve, ESCREVE),
    Acao::nova("paciente", "mudou_para_casa", "Programa para casa mudado", Leve, ESCREVE)
        .fica(&["O que a pessoa já marcou."]),
    Acao::nova("paciente", "encerrou_para_casa", "Programa para casa encerrado", Leve, ESCREVE),
    Acao::nova("paciente", "retomou_para_casa", "Programa para casa retomado", Leve, ESCREVE),
    Acao::nova("modelo_de_casa", "guardou_modelo_de_casa", "Modelo para casa guardado", Leve, ESCREVE)
        .fica(&["O que já foi passado com ele."]),
    Acao::nova("modelo_de_casa", "apagou_modelo_de_casa", "Modelo para casa apagado", Leve, ESCREVE),
    Acao::nova("paciente", "guardou_sigilosa", "Anotação sigilosa guardada", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_sigilosa", "Anotação sigilosa mudada", Leve, ESCREVE),
    Acao::nova("paciente", "apagou_sigilosa", "Anotação sigilosa apagada", Leve, ESCREVE),
    Acao::nova("paciente", "guardou_relacoes", "Mapa das relações guardado", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_relacoes", "Mapa das relações mudado", Leve, ESCREVE),
    Acao::nova("paciente", "marcou_no_mapa", "Achado marcado no desenho", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_no_mapa", "Achado do desenho mudado", Leve, ESCREVE),
    Acao::nova("paciente", "provou_consistencia", "Prova de deglutição registrada", Motivo, ESCREVE),
    Acao::nova("paciente", "marcou_aplicacao", "Aplicação registrada", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_aplicacao", "Aplicação mudada", Leve, ESCREVE),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova("avaliacoes", "a avaliação", &[]).frase(da_avaliacao),
    Tabela::nova("aplicacoes", "a aplicação", &[]).frase(da_aplicacao),
    Tabela::nova("vacinas", "a vacina", &[]).frase(da_vacina),
    Tabela::nova("tratamentos", "o tratamento", &[]).frase(do_tratamento),
    Tabela::nova("tratamento_sessoes", "a sessão", &[]).frase(da_sessao),
    Tabela::nova("tratamento_metas", "a meta", &[]).frase(da_meta),
    Tabela::nova("tratamento_meta_passos", "a medida", &[]).frase(da_medida),
    Tabela::nova("casa_programas", "o programa para casa", &[]).frase(do_programa),
    Tabela::nova("casa_modelos", "o modelo para casa", &[]).frase(do_modelo),
    Tabela::nova("sigilosas", "a anotação sigilosa", &[]).frase(da_sigilosa),
    Tabela::nova("relacoes", "o mapa das relações", &[]).frase(das_relacoes),
    Tabela::nova("mapa_achados", "o achado no desenho", &[]).frase(do_achado),
    Tabela::nova("degluticoes", "a prova de deglutição", &[]).frase(da_prova),
];

/// Nasceu, sumiu, foi para outra pessoa ou mudou por dentro. `coisa` já com o artigo e maiúscula.
fn do_prontuario(l: &Linha, n: &Nomes, coisa: &str) -> String {
    let de = |v: Option<&Value>| n.nome(v).map(|p| format!(" de {p}")).unwrap_or_default();
    if l.nasceu {
        format!("{coisa}{} deixa de existir.", de(l.v("paciente_id")))
    } else if l.sumiu {
        format!("{coisa}{} volta.", de(l.antes.get("paciente_id")))
    } else if l.mudou("paciente_id") {
        format!("{coisa} volta para {}.", n.nome(l.antes.get("paciente_id")).unwrap_or("o paciente de antes"))
    } else {
        format!("{coisa}{} volta a ser como era.", de(l.v("paciente_id")))
    }
}

fn da_avaliacao(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "A avaliação"))
}
fn da_aplicacao(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "A aplicação"))
}
fn da_vacina(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "A vacina"))
}
fn do_tratamento(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "O tratamento"))
}
fn da_sigilosa(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "A anotação sigilosa"))
}
fn das_relacoes(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "O mapa das relações"))
}
fn do_achado(l: &Linha, n: &Nomes) -> Option<String> {
    Some(match (l.mudou("situacao"), l.antes.get("situacao").and_then(Value::as_str)) {
        (true, Some("aberto")) if !l.sumiu => "O achado volta a ficar aberto.".into(),
        (true, Some("resolvido")) if !l.sumiu => "O achado volta a ficar resolvido.".into(),
        _ => do_prontuario(l, n, "O achado"),
    })
}
fn da_prova(l: &Linha, n: &Nomes) -> Option<String> {
    Some(do_prontuario(l, n, "A prova de deglutição"))
}
fn do_programa(l: &Linha, n: &Nomes) -> Option<String> {
    Some(match l.antes.get("situacao").and_then(Value::as_str) {
        Some("andando") if !l.sumiu => "O programa para casa volta a andar.".into(),
        Some("encerrado") if !l.sumiu => "O programa para casa volta a ficar encerrado.".into(),
        _ => do_prontuario(l, n, "O programa para casa"),
    })
}
fn nasceu_ou_sumiu(l: &Linha, nasceu: &str, sumiu: &str, mudou: &str) -> Option<String> {
    let f = match (l.nasceu, l.sumiu) {
        (true, _) => nasceu,
        (_, true) => sumiu,
        _ => mudou,
    };
    Some(f.to_owned())
}
fn do_modelo(l: &Linha, _: &Nomes) -> Option<String> {
    nasceu_ou_sumiu(
        l,
        "O modelo para casa sai da lista.",
        "O modelo para casa volta para a lista.",
        "O modelo para casa volta a ser como era.",
    )
}
fn da_meta(l: &Linha, _: &Nomes) -> Option<String> {
    nasceu_ou_sumiu(l, "A meta deixa de existir.", "A meta volta.", "A meta volta a ser como era.")
}
fn da_medida(l: &Linha, _: &Nomes) -> Option<String> {
    nasceu_ou_sumiu(
        l,
        "A medida sai da meta.",
        "A medida volta para a meta.",
        "A medida volta a ficar ligada ao atendimento.",
    )
}
fn da_sessao(l: &Linha, _: &Nomes) -> Option<String> {
    Some(
        if l.nasceu {
            "A sessão sai da conta."
        } else if l.sumiu {
            "A sessão volta para a conta."
        } else {
            "A sessão volta a ficar ligada ao atendimento."
        }
        .into(),
    )
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("PUT", "/profissionais/{id}/area", Passo(&["profissional.mudou_area"])),
    ("POST", "/fichas/{id}/conta", Sem("Só faz a conta na tela. Nada é gravado.")),
    ("POST", "/pacientes/{id}/calculos", Calada("Só refaz as contas na tela. Nada é gravado.")),
    ("POST", "/pacientes/{id}/avaliacoes", Passo(&["paciente.fez_avaliacao"])),
    ("PATCH", "/avaliacoes/{id}", Passo(&["paciente.mudou_avaliacao"])),
    ("DELETE", "/avaliacoes/{id}", Passo(&["paciente.apagou_avaliacao"])),
    ("POST", "/pacientes/{id}/vacinas", Passo(&["paciente.registrou_vacina"])),
    ("PATCH", "/vacinas/{id}", Passo(&["paciente.mudou_vacina"])),
    ("DELETE", "/vacinas/{id}", Passo(&["paciente.apagou_vacina"])),
    ("POST", "/pacientes/{id}/tratamentos", Passo(&["paciente.abriu_tratamento"])),
    ("PATCH", "/tratamentos/{id}", Passo(&["paciente.mudou_tratamento"])),
    (
        "POST",
        "/tratamentos/{id}/sessoes",
        Passo(&["paciente.contou_sessao", "paciente.anotou_falta", "paciente.anotou_desmarque"]),
    ),
    ("DELETE", "/tratamentos/{id}/sessoes/{sessao}", Passo(&["paciente.tirou_sessao"])),
    ("POST", "/tratamentos/{id}/metas", Passo(&["paciente.criou_meta_do_tratamento"])),
    ("PATCH", "/tratamentos/metas/{id}", Passo(&["paciente.mudou_meta_do_tratamento"])),
    ("POST", "/tratamentos/metas/{id}/passos", Passo(&["paciente.mediu_meta_do_tratamento"])),
    ("DELETE", "/tratamentos/metas/{id}/passos/{passo}", Passo(&["paciente.tirou_medida_do_tratamento"])),
    ("POST", "/pacientes/{id}/para-casa", Passo(&["paciente.passou_para_casa"])),
    ("PUT", "/para-casa/{id}", Passo(&["paciente.mudou_para_casa"])),
    ("POST", "/para-casa/{id}/encerrar", Passo(&["paciente.encerrou_para_casa"])),
    ("POST", "/para-casa/{id}/retomar", Passo(&["paciente.retomou_para_casa"])),
    ("POST", "/para-casa/modelos", Passo(&["modelo_de_casa.guardou_modelo_de_casa"])),
    ("DELETE", "/para-casa/modelos/{id}", Passo(&["modelo_de_casa.apagou_modelo_de_casa"])),
    ("POST", "/pacientes/{id}/sigilosas", Passo(&["paciente.guardou_sigilosa"])),
    ("PUT", "/sigilosas/{id}", Passo(&["paciente.mudou_sigilosa"])),
    ("DELETE", "/sigilosas/{id}", Passo(&["paciente.apagou_sigilosa"])),
    ("PUT", "/pacientes/{id}/relacoes", Passo(&["paciente.guardou_relacoes", "paciente.mudou_relacoes"])),
    ("POST", "/pacientes/{id}/mapas/{mapa}", Passo(&["paciente.marcou_no_mapa"])),
    ("PATCH", "/mapas/{mapa}/{id}", Passo(&["paciente.mudou_no_mapa"])),
    ("POST", "/pacientes/{id}/degluticoes", Passo(&["paciente.provou_consistencia"])),
    ("POST", "/pacientes/{id}/aplicacoes", Passo(&["paciente.marcou_aplicacao"])),
    ("PUT", "/aplicacoes/{id}", Passo(&["paciente.mudou_aplicacao"])),
    ("POST", "/aplicacoes/{id}/repetir", Sem("Só monta o rascunho na tela. Nada é gravado.")),
];

#[must_use]
pub fn area() -> Area {
    Area::nova("areas", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

/// Nem quem desfaz pelos outros mexe na anotação alheia: ela sumiria, ou voltaria a um texto que só o dono conhece.
fn olha<'a>(_: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let eu = s.usuario.to_string();
        let de_outro = |t: &str| p.da(t).any(|l| l.t("autor_id") != Some(&eu));
        let barra = if de_outro("sigilosas") {
            Some("Só quem escreveu a anotação sigilosa volta atrás nela.")
        } else if de_outro("relacoes") {
            Some("Só quem desenhou o mapa das relações volta atrás nele.")
        } else {
            None
        };
        Ok(Olhar { barra: barra.map(|t| Barra::nova(t, None)), ..Olhar::default() })
    })
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, _: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let nova = |t: &str| Some(Barra::nova(t, None::<NoLugar>));
        Ok(match (r.regra.as_deref(), r.tabela.as_deref()) {
            (Some("ja_encerrado" | "passou_um_dia"), Some("mapa_achados")) => {
                nova("O achado já faz parte do prontuário. Marque como resolvido, ou registre outro.")
            }
            (Some("ja_encerrado" | "passou_um_dia"), Some("degluticoes")) => {
                nova("A prova já faz parte do prontuário. Faça outra: a mais nova é a que vale.")
            }
            (Some("ja_encerrado"), Some("avaliacoes" | "aplicacoes" | "tratamento_meta_passos")) => nova(
                "O atendimento já foi encerrado, e o que está nele não se apaga nem muda, por lei. Registre de novo com o certo.",
            ),
            (Some("passou_um_dia"), Some("avaliacoes" | "aplicacoes" | "tratamento_meta_passos")) => {
                nova("Passou um dia, e o registro já faz parte do prontuário. Registre de novo com o certo.")
            }
            (Some("atendimento_de_outro"), _) => {
                nova("O atendimento foi levado para outra pessoa. Registre de novo.")
            }
            (Some("sessao_do_atendimento"), _) => nova("Este atendimento já contou outra sessão."),
            (Some("em_uso"), Some("casa_programas")) => {
                nova("A pessoa já marcou alguma coisa neste programa. Encerre em vez de apagar.")
            }
            (Some("em_uso"), Some("tratamento_metas")) => {
                nova("A meta já tem medida. Deixe para trás em vez de apagar.")
            }
            (_, Some("tratamento_metas")) if r.estado.as_deref() == Some("23503") => {
                nova("O tratamento já tem meta. Encerre em vez de apagar.")
            }
            (_, Some("tratamento_sessoes")) => {
                nova("O tratamento já tem sessão contada. Encerre em vez de apagar.")
            }
            _ => None,
        })
    })
}
