//! Como as fichas do cadastro voltam, e o que fazer com certificado e papel. Arquivo, exame, planilha e cadastro juntado já têm a própria volta, que
//! conhece cada linha: aqui eles só dizem onde ela fica.

use nucleo::{
    Permissao::{
        self, ChecarInfusao, ConfigurarModulos, EditarPaciente, EditarProntuario, GerenciarEquipe,
        GerenciarUsuarios,
    },
    desfazer::{
        Acao, Area, Linha, Nomes,
        Peso::{Forte, Leve},
        Rota::{self, Passo, Sem},
        Tabela, Tipo,
    },
};
use serde_json::Value;

const QUEM_ENTRA: &[Permissao] = &[GerenciarUsuarios];

const ACOES: &[Acao] = &[
    // A própria ficha é de quem atende; a dos outros, de quem cuida da equipe.
    Acao::nova(
        "profissional",
        "mudou",
        "Dados do profissional mudados",
        Leve,
        &[GerenciarUsuarios, GerenciarEquipe, EditarProntuario, ChecarInfusao],
    )
    .fica(&["O papel que já saiu fica como está."]),
    Acao::nova("profissional", "mudou_conta", "Conta de quem atende", Forte, QUEM_ENTRA).fica(&[
        "Quem atende e a dona da ficha são avisadas de novo.",
        "O papel que já saiu fica como está.",
    ]),
    Acao::nova("profissional", "criou", "Pessoa posta na agenda", Leve, QUEM_ENTRA)
        .fica(&["O acesso ao sistema, se já existia, continua como está."]),
    Acao::nova("profissional", "desligou", "Quem atende saiu da agenda", Leve, QUEM_ENTRA),
    Acao::nova("profissional", "religou", "Quem atende voltou para a agenda", Leve, QUEM_ENTRA),
    Acao::nova("clinica", "mudou_dados", "Dados da clínica", Leve, &[ConfigurarModulos])
        .fica(&["O papel que já saiu fica como está."]),
    Acao::nova("paciente", "juntou_fichas", "Cadastros juntados", Forte, &[EditarPaciente]).nao(
        "Juntar cadastros tem uma volta própria, que devolve cada coisa a quem era.",
        "Ver os cadastros juntados",
        "ver_juncoes",
    ),
    Acao::nova("paciente", "separou_fichas", "Cadastros separados", Forte, &[EditarPaciente]).nao(
        "Para voltar, junte os dois cadastros de novo.",
        "Juntar cadastros",
        "ver_juncoes",
    ),
];

const LUGAR: [(&str, &str, Tipo); 7] = [
    ("cep", "o CEP", Tipo::Texto),
    ("rua", "a rua", Tipo::Texto),
    ("numero", "o número", Tipo::Texto),
    ("complemento", "o complemento", Tipo::Texto),
    ("bairro", "o bairro", Tipo::Texto),
    ("cidade", "a cidade", Tipo::Texto),
    ("uf", "o estado", Tipo::Texto),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova("pacientes_ficha", "a ficha", &LUGAR).frase(do_paciente),
    Tabela::nova("profissionais_ficha", "a ficha", &[]).frase(de_quem_atende),
    Tabela::nova("clinica_ficha", "os dados da clínica", &LUGAR).frase(da_clinica),
];

/// O que a frase genérica não diz: o resto da ficha, sem repetir na tela o que é de saúde ou da família.
fn sobra(l: &Linha) -> bool {
    !LUGAR.iter().any(|(c, ..)| l.mudou(c))
}

fn do_paciente(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("A ficha volta a ficar em branco.".into());
    }
    if l.mudou("ativo") {
        let volta = l.antes.get("ativo") == Some(&Value::Bool(true));
        return Some(
            if volta { "O cadastro volta a ficar em uso." } else { "O cadastro volta a ficar sem uso." }
                .into(),
        );
    }
    sobra(l).then(|| "A ficha volta a ser como era.".into())
}

fn de_quem_atende(l: &Linha, _: &Nomes) -> Option<String> {
    Some(
        if l.nasceu {
            "A ficha volta a ficar em branco."
        } else {
            "Conselho, especialidades e contato voltam a ser como eram."
        }
        .into(),
    )
}

fn da_clinica(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("Os dados da clínica voltam a ficar em branco.".into());
    }
    // O número é de uma pessoa: a frase diz o que volta, não qual é.
    if l.mudou("cpf") {
        let so_ele = l.antes.keys().chain(l.depois.keys()).all(|c| c == "cpf" || !l.mudou(c));
        return Some(
            if so_ele {
                "O CPF da clínica volta ao de antes."
            } else {
                "O CPF e os outros dados da clínica voltam a ser como eram."
            }
            .into(),
        );
    }
    sobra(l).then(|| "Os dados da clínica voltam a ser como eram.".into())
}

const LEVA: &str = "Só copia para um arquivo. Fica no histórico quem levou.";
const ARQUIVO: &str = "Tem volta própria: excluir traz de volta, com quem e quando.";
const PLANILHA: &str = "A planilha inteira volta em /importacoes/{id}/desfazer.";

const NUVEM: &str =
    "A autorização acaba sozinha no prazo, ou ao sair. Encerrar e autorizar de novo são na mesma tela.";
const CERTO: &str = "Só confere o arquivo. Nada muda antes de confirmar.";
const CERT: &str = "A chave não se guarda para voltar. Envie o arquivo de novo.";
const CONF: &str = "Só confere o papel. Não muda nada da clínica.";

const ROTAS: &[(&str, &str, Rota)] = &[
    ("PATCH", "/pacientes/{id}/ficha", Passo(&["paciente.mudou"])),
    ("PATCH", "/profissionais/{id}/ficha", Passo(&["profissional.mudou"])),
    ("PATCH", "/clinica/dados", Passo(&["clinica.mudou_dados"])),
    ("PUT", "/clinica/dados", Passo(&["clinica.mudou_dados"])),
    ("POST", "/profissionais", Passo(&["profissional.criou"])),
    ("POST", "/meu-registro", Passo(&["profissional.criou"])),
    ("PATCH", "/profissionais/{id}", Passo(&["profissional.mudou", "profissional.mudou_conta"])),
    ("POST", "/profissionais/{id}/desligar", Passo(&["profissional.desligou"])),
    ("POST", "/profissionais/{id}/religar", Passo(&["profissional.religou"])),
    ("POST", "/pacientes/{id}/juntar/{outro}", Passo(&["paciente.juntou_fichas"])),
    ("POST", "/juncoes/{id}/desfazer", Passo(&["paciente.separou_fichas"])),
    ("POST", "/repetidos/recusar", Sem("Dizer que são a mesma pessoa volta a comparar os dois.")),
    ("POST", "/pacientes/{id}/anexos/enviar", Sem(ARQUIVO)),
    (
        "PATCH",
        "/anexos/{id}",
        Sem("O nome e o tipo do arquivo mudam de novo quando quiser. O arquivo não muda."),
    ),
    ("POST", "/anexos/{id}/excluir", Sem(ARQUIVO)),
    ("POST", "/anexos/{id}/voltar", Sem(ARQUIVO)),
    ("POST", "/pacientes/{id}/exames", Sem("Resultado não se apaga: retire com motivo e registre o certo.")),
    ("POST", "/exames/{id}/retirar", Sem("Tem volta própria: o resultado retirado volta para a ficha.")),
    ("POST", "/exames/{id}/voltar", Sem("Tem volta própria: retire de novo.")),
    ("POST", "/importacoes/enviar", Sem("Só lê a planilha. Nada entra antes de confirmar.")),
    ("POST", "/importacoes/{id}/conferir", Sem("Só confere a planilha. Nada entra antes de confirmar.")),
    ("POST", "/importacoes/{id}/confirmar", Sem(PLANILHA)),
    ("POST", "/importacoes/{id}/desfazer", Sem("Já é a volta. Para trazer de novo, envie a planilha.")),
    ("POST", "/mudancas", Sem("Só abre um lugar para os arquivos. Nada entra antes de confirmar.")),
    ("DELETE", "/mudancas/{id}", Sem("Apaga os arquivos antes de entrarem. Para trazer, envie de novo.")),
    ("POST", "/mudancas/{id}/arquivos", Sem("Só recebe os arquivos. Nada entra antes de confirmar.")),
    ("DELETE", "/mudancas/{id}/arquivos/{arquivo}", Sem("O arquivo ainda não entrou: envie de novo.")),
    ("POST", "/mudancas/{id}/enviar", Sem("Só recebe os arquivos. Nada entra antes de confirmar.")),
    ("POST", "/mudancas/{id}/ler", Sem("Só lê e confere. Nada entra antes de confirmar.")),
    ("PATCH", "/mudancas/{id}/partes/{parte}", Sem("Muda de novo quando quiser, antes de confirmar.")),
    ("POST", "/mudancas/{id}/nomes", Sem("Muda de novo quando quiser, antes de confirmar.")),
    ("POST", "/mudancas/{id}/confirmar", Sem("A mudança inteira volta em /mudancas/{id}/desfazer.")),
    ("POST", "/mudancas/{id}/desfazer", Sem("Já é a volta. Para trazer de novo, envie os arquivos.")),
    ("POST", "/mudancas/{id}/amostra", Sem("A própria tela muda ou apaga a resposta.")),
    ("POST", "/trazidos/{id}/conferir", Sem("A própria tela liga e desliga.")),
    ("POST", "/alergias/{id}/conferir", Sem("A própria tela liga e desliga.")),
    ("POST", "/pacientes/{id}/levar", Sem(LEVA)),
    ("POST", "/levar", Sem(LEVA)),
    ("POST", "/levar/senhas/{id}", Sem("Só mostra a senha. Fica no histórico quem viu.")),
    ("PUT", "/clinica/fuso", Sem("Escolha a hora de antes na mesma tela: o que está marcado volta junto.")),
    ("POST", "/eu/certificado", Sem(CERTO)),
    ("POST", "/clinica/certificado", Sem(CERTO)),
    ("POST", "/eu/certificado/confirmar", Sem(CERT)),
    ("POST", "/clinica/certificado/confirmar", Sem(CERT)),
    ("DELETE", "/eu/certificado", Sem(CERT)),
    ("DELETE", "/clinica/certificado", Sem(CERT)),
    ("POST", "/eu/nuvem", Sem(NUVEM)),
    ("DELETE", "/eu/nuvem", Sem(NUVEM)),
    ("POST", "/eu/nuvem/papel", Sem("Autorize de novo no celular: o próximo papel já sai assinado.")),
    ("POST", "/c/{codigo}", Sem(CONF)),
    (
        "POST",
        "/assinar-lote",
        Passo(&["receita.assinou_receita", "infusao.assinou_infusao", "documento.emitiu_documento"]),
    ),
];

pub fn area() -> Area {
    Area::nova("cadastro", ACOES, TABELAS, ROTAS)
}
