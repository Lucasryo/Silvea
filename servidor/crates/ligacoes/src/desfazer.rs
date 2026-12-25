//! Como cada ação daqui volta. O que mexe na agenda e no cadastro volta como se uma pessoa tivesse feito; segredo não
//! volta, porque ninguém o tem.

use nucleo::{
    Permissao::{self, EditarAgenda, EditarPaciente},
    desfazer::{
        Acao, Area, Linha, Nomes,
        Peso::{Leve, Motivo},
        Rota::{self, Passo, Sem},
        Tabela, Tipo,
    },
};

const AGENDA: &[Permissao] = &[EditarAgenda];
const FICHA: &[Permissao] = &[EditarPaciente];
const SOUBE: &str = "O outro sistema já soube. Se a pessoa também soube por ele, avise.";

pub const ACOES: &[Acao] = &[
    Acao::nova("compromisso", "marcou_pela_ligacao", "Horário marcado por outro sistema", Motivo, AGENDA)
        .fica(&[SOUBE]),
    Acao::nova("compromisso", "confirmou_pela_ligacao", "Horário confirmado por outro sistema", Leve, AGENDA)
        .fica(&[SOUBE]),
    Acao::nova(
        "compromisso",
        "cancelou_pela_ligacao",
        "Horário desmarcado por outro sistema",
        Motivo,
        AGENDA,
    )
    .fica(&[SOUBE]),
    Acao::nova("paciente", "criou_pela_ligacao", "Paciente criado por outro sistema", Motivo, FICHA),
    Acao::nova("paciente", "mudou_pela_ligacao", "Cadastro mudado por outro sistema", Leve, FICHA),
    Acao::nova("paciente", "criou_pelo_site", "Paciente que chegou pelo site", Motivo, FICHA),
    Acao::nova("compromisso", "confirmou_pela_resposta", "Horário confirmado pela resposta", Leve, AGENDA)
        .fica(&["A resposta da pessoa continua na caixa de entrada."]),
    Acao::nova("compromisso", "cancelou_pela_resposta", "Horário desmarcado pela resposta", Motivo, AGENDA)
        .fica(&["A resposta da pessoa continua na caixa de entrada."]),
    Acao::nova("resposta", "recusou", "Sugestão recusada", Leve, AGENDA),
];

fn da_resposta(_: &Linha, _: &Nomes) -> Option<String> {
    Some("A sugestão da resposta volta a esperar alguém decidir.".into())
}

const TABELAS: &[Tabela] =
    &[Tabela::nova("mensagens_recebidas", "a resposta", &[("sugestao", "a sugestão", Tipo::Texto)])
        .frase(da_resposta)];

/// O que uma IA muda, aprovada ou sozinha, é o que qualquer sistema com chave muda.
const PELA_IA: &[&str] = &[
    "compromisso.marcou_pela_ligacao",
    "compromisso.confirmou_pela_ligacao",
    "compromisso.cancelou_pela_ligacao",
    "paciente.criou_pela_ligacao",
    "paciente.mudou_pela_ligacao",
];

const SEGREDO: &str = "O segredo antigo não volta: ninguém o tem. Faça outro.";
const ROTAS: &[(&str, &str, Rota)] = &[
    ("PUT", "/ligacoes/{id}", Sem("Troque de novo ou desligue na própria tela.")),
    ("POST", "/ligacoes/{id}/testar", Sem("Só prova. Não muda nada.")),
    ("POST", "/ligacoes/{id}/desligar", Sem(SEGREDO)),
    ("POST", "/ligacoes/chaves", Sem("Corte a chave na própria lista.")),
    (
        "DELETE",
        "/ligacoes/chaves/{id}",
        Sem("Chave cortada não volta: outro sistema pode já ter parado. Faça outra."),
    ),
    ("POST", "/ligacoes/avisos", Sem("Desligue ou apague na própria lista.")),
    ("PATCH", "/ligacoes/avisos/{id}", Sem("Mude de novo na própria tela.")),
    ("DELETE", "/ligacoes/avisos/{id}", Sem("O endereço e o segredo saem junto. Faça outro.")),
    ("POST", "/ligacoes/avisos/{id}/testar", Sem("Só prova. Não muda nada.")),
    ("POST", "/ligacoes/avisos/{id}/segredo", Sem("O antigo ainda vale por 24 horas. Depois, só o novo.")),
    (
        "POST",
        "/ligacoes/entregas/{id}/reenviar",
        Sem("O que já saiu não volta. Quem recebe reconhece pelo número do aviso."),
    ),
    ("POST", "/ligacoes/calendarios", Sem("Apague o endereço na própria lista.")),
    ("DELETE", "/ligacoes/calendarios/{id}", Sem("O endereço apagado não volta. Faça outro.")),
    ("POST", "/ligacoes/entrada/{id}/lida", Sem("Só marca que alguém leu.")),
    (
        "POST",
        "/ligacoes/sugestoes/{id}/aceitar",
        Passo(&["compromisso.confirmou_pela_resposta", "compromisso.cancelou_pela_resposta"]),
    ),
    ("POST", "/ligacoes/sugestoes/{id}/recusar", Passo(&["resposta.recusou"])),
    (
        "POST",
        "/chega/{ligacao}/{segredo}",
        Sem("É notícia de fora. O que ela muda na agenda espera uma pessoa decidir."),
    ),
    ("POST", "/marcar", Passo(&["paciente.criou_pelo_site"])),
    ("POST", "/aberta/agenda", Passo(&["compromisso.marcou_pela_ligacao"])),
    ("POST", "/aberta/agenda/{id}/confirmar", Passo(&["compromisso.confirmou_pela_ligacao"])),
    ("POST", "/aberta/agenda/{id}/desmarcar", Passo(&["compromisso.cancelou_pela_ligacao"])),
    ("POST", "/aberta/pacientes", Passo(&["paciente.criou_pela_ligacao"])),
    ("PATCH", "/aberta/pacientes/{id}", Passo(&["paciente.mudou_pela_ligacao"])),
    ("POST", "/ligacoes/ia", Sem("Desligue a IA na própria lista.")),
    ("POST", "/ligacoes/ia/entrada", Sem("Desligue a IA na própria lista.")),
    ("POST", "/ligacoes/ia/pedidos/{id}/aprovar", Passo(PELA_IA)),
    ("POST", "/ligacoes/ia/pedidos/{id}/recusar", Sem("Nada mudou. Se ainda precisar, a IA pede de novo.")),
    ("POST", "/mcp", Passo(PELA_IA)),
    ("POST", "/oauth/passe", Sem("É a IA renovando a entrada. Quem corta é a clínica, na lista.")),
    ("POST", "/oauth/sair", Sem("A IA saiu por conta própria. Para voltar, ligue de novo.")),
    ("POST", "/aberta/contatos", Sem("Apague na ficha do contato.")),
];

#[must_use]
pub const fn area() -> Area {
    Area::nova("ligacoes", ACOES, TABELAS, ROTAS)
}
