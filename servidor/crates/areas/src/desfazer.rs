//! Como cada coisa das áreas volta atrás. O que é de atendimento encerrado não volta, por lei. A anotação sigilosa só
//! volta pela mão de quem escreveu. Nenhuma frase daqui leva texto clínico, nem diz de que ficha ou vacina se trata.

use nucleo::{
    Permissao::{self, ChecarInfusao, ConfigurarModulos, EditarProntuario, GerenciarUsuarios},
    Sessao, areas,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Sem},
        Tabela,
    },
};
use serde_json::Value;

const ESCREVE: &[Permissao] = &[EditarProntuario];
/// A enfermagem dá a vacina e escreve na carteira.
const APLICA: &[Permissao] = &[EditarProntuario, ChecarInfusao];

const ACOES: &[Acao] = &[
    Acao::nova("clinica", "mudou_areas", "Áreas da clínica", Leve, &[ConfigurarModulos])
        .fica(&["O que foi preenchido nas fichas continua guardado."]),
    Acao::nova("profissional", "mudou_area", "Área do profissional", Leve, &[GerenciarUsuarios]),
    Acao::nova("paciente", "fez_avaliacao", "Avaliação feita", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_avaliacao", "Avaliação mudada", Leve, ESCREVE),
    Acao::nova("paciente", "apagou_avaliacao", "Avaliação apagada", Leve, ESCREVE),
    Acao::nova("paciente", "registrou_vacina", "Vacina registrada", Motivo, APLICA),
    Acao::nova("paciente", "mudou_vacina", "Vacina mudada", Leve, APLICA),
    Acao::nova("paciente", "apagou_vacina", "Vacina apagada", Leve, APLICA),
    Acao::nova("paciente", "abriu_tratamento", "Tratamento aberto", Leve, ESCREVE),
    Acao::nova("paciente", "mudou_tratamento", "Tratamento mudado", Leve, ESCREVE),
    Acao::nova("paciente", "contou_sessao", "Sessão contada", Leve, ESCREVE),
    Acao::nova("paciente", "tirou_sessao", "Sessão tirada", Leve, ESCREVE),
    Acao::nova("paciente", "guardou_sigilosa", "Anotação sigilosa guardada", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_sigilosa", "Anotação sigilosa mudada", Leve, ESCREVE),
    Acao::nova("paciente", "apagou_sigilosa", "Anotação sigilosa apagada", Leve, ESCREVE),
    Acao::nova("paciente", "marcou_aplicacao", "Aplicação registrada", Motivo, ESCREVE),
    Acao::nova("paciente", "mudou_aplicacao", "Aplicação mudada", Leve, ESCREVE),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova("clinica_areas", "a escolha das áreas", &[]).frase(das_areas),
    Tabela::nova("avaliacoes", "a avaliação", &[]).frase(da_avaliacao),
    Tabela::nova("aplicacoes", "a aplicação", &[]).frase(da_aplicacao),
    Tabela::nova("vacinas", "a vacina", &[]).frase(da_vacina),
    Tabela::nova("tratamentos", "o tratamento", &[]).frase(do_tratamento),
    Tabela::nova("tratamento_sessoes", "a sessão", &[]).frase(da_sessao),
    Tabela::nova("sigilosas", "a anotação sigilosa", &[]).frase(da_sigilosa),
];

fn das_areas(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("A clínica volta a não ter área escolhida.".into());
    }
    let nomes: Vec<&str> = l
        .antes
        .get("areas")?
        .as_array()?
        .iter()
        .filter_map(|a| areas::acha(a.as_str()?).map(|a| a.nome))
        .collect();
    Some(format!("As áreas da clínica voltam a ser: {}.", nomes.join(", ")))
}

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
    ("PUT", "/areas", Passo(&["clinica.mudou_areas"])),
    ("PUT", "/profissionais/{id}/area", Passo(&["profissional.mudou_area"])),
    ("POST", "/fichas/{id}/conta", Sem("Só faz a conta na tela. Nada é gravado.")),
    ("POST", "/pacientes/{id}/avaliacoes", Passo(&["paciente.fez_avaliacao"])),
    ("PATCH", "/avaliacoes/{id}", Passo(&["paciente.mudou_avaliacao"])),
    ("DELETE", "/avaliacoes/{id}", Passo(&["paciente.apagou_avaliacao"])),
    ("POST", "/pacientes/{id}/vacinas", Passo(&["paciente.registrou_vacina"])),
    ("PATCH", "/vacinas/{id}", Passo(&["paciente.mudou_vacina"])),
    ("DELETE", "/vacinas/{id}", Passo(&["paciente.apagou_vacina"])),
    ("POST", "/pacientes/{id}/tratamentos", Passo(&["paciente.abriu_tratamento"])),
    ("PATCH", "/tratamentos/{id}", Passo(&["paciente.mudou_tratamento"])),
    ("POST", "/tratamentos/{id}/sessoes", Passo(&["paciente.contou_sessao"])),
    ("DELETE", "/tratamentos/{id}/sessoes/{sessao}", Passo(&["paciente.tirou_sessao"])),
    ("POST", "/pacientes/{id}/sigilosas", Passo(&["paciente.guardou_sigilosa"])),
    ("PUT", "/sigilosas/{id}", Passo(&["paciente.mudou_sigilosa"])),
    ("DELETE", "/sigilosas/{id}", Passo(&["paciente.apagou_sigilosa"])),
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
        let de_outro = p.da("sigilosas").any(|l| l.t("autor_id") != Some(&eu));
        Ok(Olhar {
            barra: de_outro
                .then(|| Barra::nova("Só quem escreveu a anotação sigilosa volta atrás nela.", None)),
            ..Olhar::default()
        })
    })
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, _: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let nova = |t: &str| Some(Barra::nova(t, None::<NoLugar>));
        Ok(match (r.regra.as_deref(), r.tabela.as_deref()) {
            (Some("ja_encerrado"), Some("avaliacoes" | "aplicacoes")) => nova(
                "O atendimento já foi encerrado, e o que está nele não se apaga nem muda, por lei. Registre de novo com o certo.",
            ),
            (Some("passou_um_dia"), Some("avaliacoes" | "aplicacoes")) => {
                nova("Passou um dia, e o registro já faz parte do prontuário. Registre de novo com o certo.")
            }
            (Some("atendimento_de_outro"), _) => {
                nova("O atendimento foi levado para outra pessoa. Registre de novo.")
            }
            (Some("sessao_do_atendimento"), _) => nova("Este atendimento já contou outra sessão."),
            (_, Some("tratamento_sessoes")) => {
                nova("O tratamento já tem sessão contada. Encerre em vez de apagar.")
            }
            _ => None,
        })
    })
}
