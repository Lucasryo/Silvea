//! Como cada mudança volta. Plano que valeu não volta a rascunho: alguém pode já estar seguindo.

use nucleo::{
    Permissao::{self, EditarProntuario, RegistrarRotina},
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
const ROTINA: &[Permissao] = &[RegistrarRotina];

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
    Acao::nova("recordatorio", "criou_recordatorio", "Recordatório guardado", Leve, E),
    Acao::nova("recordatorio", "mudou_recordatorio", "Recordatório mudado", Leve, E),
    Acao::nova("recordatorio", "apagou_recordatorio", "Recordatório apagado", Leve, E),
    Acao::nova("grupo", "criou_grupo", "Grupo criado", Leve, E),
    Acao::nova("grupo", "mudou_grupo", "Grupo mudado", Leve, E),
    Acao::nova("grupo", "entrou_no_grupo", "Pessoas no grupo", Leve, E)
        .fica(&["A ficha e os planos de cada pessoa ficam como estão."]),
    Acao::nova("grupo", "saiu_do_grupo", "Pessoa tirada do grupo", Leve, E),
    Acao::nova("grupo", "comecou_planos", "Planos começados para o grupo", Motivo, E),
    Acao::nova("empresa", "criou_empresa", "Empresa cadastrada", Leve, ROTINA),
    Acao::nova("empresa", "mudou_empresa", "Empresa mudada", Leve, ROTINA),
    Acao::nova("visita_tecnica", "comecou_visita", "Visita técnica começada", Leve, ROTINA),
    Acao::nova("visita_tecnica", "apagou_visita", "Rascunho da visita apagado", Leve, ROTINA),
    Acao::nova("visita_tecnica", "fechou_visita", "Visita técnica fechada", Motivo, ROTINA).nao(
        "A visita foi assinada e mostra o que foi visto no dia. Abra outra visita com o certo.",
        "Abrir outra visita",
        "nova_visita_tecnica",
    ),
    Acao::nova("pendencia", "criou_pendencia", "Pendência anotada", Leve, ROTINA),
    Acao::nova("pendencia", "mudou_pendencia", "Pendência mudada", Leve, ROTINA),
    Acao::nova("pendencia", "resolveu_pendencia", "Pendência resolvida", Leve, ROTINA),
];

const ESTADOS: Tipo =
    Tipo::Palavra(&[("rascunho", "rascunho"), ("valendo", "valendo"), ("encerrado", "encerrado")]);

const TABELAS: &[Tabela] = &[
    Tabela::nova("alimentos_da_clinica", "o alimento", &[]).frase(do_alimento),
    Tabela::nova("receitas_de_cozinha", "a receita", &[]).frase(da_receita),
    Tabela::nova("planos_alimentares", "o plano alimentar", &[("situacao", "o plano alimentar", ESTADOS)])
        .frase(do_plano),
    Tabela::nova("recordatorios", "o recordatório", &[]).frase(do_recordatorio),
    Tabela::nova(
        "grupos",
        "o grupo",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("onde", "o lugar", Tipo::Texto),
            ("contato", "o contato", Tipo::Texto),
            ("telefone", "o telefone", Tipo::Texto),
            (
                "situacao",
                "a situação",
                Tipo::Palavra(&[("ativo", "ativo"), ("encerrado", "encerrado")]),
            ),
        ],
    )
    .frase(do_grupo),
    Tabela::nova("grupo_pessoas", "a pessoa no grupo", &[]).frase(da_pessoa),
    Tabela::nova(
        "empresas",
        "a empresa",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("cnpj", "o CNPJ", Tipo::Texto),
            (
                "tipo",
                "o tipo",
                Tipo::Palavra(&[
                    ("restaurante", "restaurante"),
                    ("industria", "indústria"),
                    ("escola", "escola"),
                    ("hospital", "hospital"),
                    ("outro", "outro"),
                ]),
            ),
            ("endereco", "o endereço", Tipo::Texto),
            ("contato", "o contato", Tipo::Texto),
            ("telefone", "o telefone", Tipo::Texto),
            ("email", "o e-mail", Tipo::Texto),
            ("horas_mes", "as horas por mês", Tipo::Texto),
            ("responsavel_tecnica", "a responsabilidade técnica", Tipo::SimNao),
            (
                "situacao",
                "a situação",
                Tipo::Palavra(&[("ativa", "ativa"), ("encerrada", "encerrada")]),
            ),
        ],
    )
    .frase(da_empresa),
    Tabela::nova("visitas_tecnicas", "a visita técnica", &[]).frase(da_visita),
    Tabela::nova(
        "empresa_pendencias",
        "a pendência",
        &[
            ("texto", "o texto", Tipo::Texto),
            ("quem", "quem resolve", Tipo::Texto),
            ("ate", "o prazo", Tipo::Dia),
            ("situacao", "", Tipo::Calado),
            ("resolvida_em", "", Tipo::Calado),
            ("resolvida_por", "", Tipo::Calado),
        ],
    )
    .frase(da_pendencia),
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

/// " de Fulano", ou nada quando não há paciente, como no modelo.
fn de_quem(l: &Linha, nomes: &Nomes) -> String {
    nomes
        .nome(l.v("paciente_id").or_else(|| l.antes.get("paciente_id")))
        .map(|p| format!(" de {p}"))
        .unwrap_or_default()
}

fn do_recordatorio(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = de_quem(l, n);
    Some(if l.nasceu {
        format!("O recordatório{quem} deixa de existir.")
    } else if l.sumiu {
        format!("O recordatório{quem} volta.")
    } else {
        format!("O recordatório{quem} volta a ser como era.")
    })
}

fn do_grupo(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| format!("O grupo \"{}\" some da lista.", nome(l)))
}

fn da_pessoa(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id").or_else(|| l.antes.get("paciente_id"))).unwrap_or("A pessoa");
    Some(if l.nasceu { format!("{quem} sai do grupo.") } else { format!("{quem} volta para o grupo.") })
}

fn da_empresa(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| format!("A empresa \"{}\" some da lista.", nome(l)))
}

fn da_visita(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu { "O rascunho da visita deixa de existir." } else { "O rascunho da visita volta." }.into())
}

fn da_pendencia(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        Some(format!("A pendência \"{}\" some da lista.", diz(l.v("texto"))))
    } else if l.mudou("situacao") {
        Some(
            if diz(l.antes.get("situacao")) == "aberta" {
                "A pendência volta a ficar aberta."
            } else {
                "A pendência volta a ficar resolvida."
            }
            .into(),
        )
    } else {
        None
    }
}

fn do_plano(l: &Linha, nomes: &Nomes) -> Option<String> {
    let n = nome(l);
    let quem = de_quem(l, nomes);
    if l.nasceu {
        Some(format!("O rascunho \"{n}\"{quem} deixa de existir."))
    } else if l.sumiu {
        Some(format!("O rascunho \"{n}\"{quem} volta."))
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
    ("POST", "/pacientes/{id}/recordatorios", Passo(&["recordatorio.criou_recordatorio"])),
    ("PUT", "/recordatorios/{id}", Passo(&["recordatorio.mudou_recordatorio"])),
    ("DELETE", "/recordatorios/{id}", Passo(&["recordatorio.apagou_recordatorio"])),
    ("POST", "/grupos", Passo(&["grupo.criou_grupo"])),
    ("PATCH", "/grupos/{id}", Passo(&["grupo.mudou_grupo"])),
    ("POST", "/grupos/{id}/pessoas", Passo(&["grupo.entrou_no_grupo"])),
    ("DELETE", "/grupos/{id}/pessoas/{paciente}", Passo(&["grupo.saiu_do_grupo"])),
    ("POST", "/grupos/{id}/planos", Passo(&["grupo.comecou_planos"])),
    ("POST", "/empresas", Passo(&["empresa.criou_empresa"])),
    ("PATCH", "/empresas/{id}", Passo(&["empresa.mudou_empresa"])),
    ("POST", "/empresas/{id}/visitas", Passo(&["visita_tecnica.comecou_visita"])),
    ("PUT", "/visitas-tecnicas/{id}", Sem("Rascunho: a volta é na própria tela, antes de fechar.")),
    ("DELETE", "/visitas-tecnicas/{id}", Passo(&["visita_tecnica.apagou_visita"])),
    ("POST", "/visitas-tecnicas/{id}/fechar", Passo(&["visita_tecnica.fechou_visita"])),
    ("POST", "/empresas/{id}/pendencias", Passo(&["pendencia.criou_pendencia"])),
    ("PATCH", "/empresas/pendencias/{id}", Passo(&["pendencia.mudou_pendencia", "pendencia.resolveu_pendencia"])),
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
        Some("passou_um_dia") if r.tabela.as_deref() == Some("recordatorios") => Some(Barra::nova(
            "Passou um dia, e o recordatório já faz parte do prontuário. Faça outro com o certo.",
            None,
        )),
        Some("visita_fechada") => {
            Some(Barra::nova("A visita já foi fechada e não muda. Abra outra visita com o certo.", None))
        }
        Some("empresa_cnpj") => Some(Barra::nova("Outra empresa já usa o CNPJ de antes.", None)),
        Some("pendencia_aberta") => {
            Some(Barra::nova("Este item já tem outra pendência aberta nesta empresa.", None))
        }
        Some("em_uso") => match r.tabela.as_deref() {
            Some("grupos") => Some(Barra::nova("Já há gente neste grupo. Encerre em vez de apagar.", None)),
            Some("empresas") => {
                Some(Barra::nova("Esta empresa já tem visita ou pendência. Encerre em vez de apagar.", None))
            }
            Some("visitas_tecnicas") => {
                Some(Barra::nova("A visita já foi fechada e não muda. Abra outra visita com o certo.", None))
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn area() -> Area {
    Area::nova("nutricao", ACOES, TABELAS, ROTAS).socorre(socorre)
}
