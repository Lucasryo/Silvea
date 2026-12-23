//! Como a vigilância volta atrás. Leitura, reprovação e pacote reprovado não voltam: a história é a prova.

use nucleo::{
    Permissao::{self, ConfigurarModulos, RegistrarRotina},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo},
        Tabela, Tipo,
    },
};
use serde_json::Value;

const ROTINA: &[Permissao] = &[RegistrarRotina];
const CONFIGURA: &[Permissao] = &[ConfigurarModulos];
const DA_LEITURA: (&str, &str, &str) = (
    "Leitura não se apaga. Corrija com outra, e as duas ficam na folha.",
    "Corrigir a leitura",
    "corrigir_leitura",
);

const ACOES: &[Acao] = &[
    Acao::nova("aparelho", "criou", "Aparelho criado", Leve, CONFIGURA),
    Acao::nova("aparelho", "mudou", "Aparelho mudado", Leve, CONFIGURA),
    Acao::nova("leitura", "leu", "Temperatura registrada", Leve, ROTINA).nao(
        DA_LEITURA.0,
        DA_LEITURA.1,
        DA_LEITURA.2,
    ),
    Acao::nova("leitura", "corrigiu", "Temperatura corrigida", Leve, ROTINA).nao(
        DA_LEITURA.0,
        DA_LEITURA.1,
        DA_LEITURA.2,
    ),
    Acao::nova("ocorrencia", "abriu", "Ocorrência aberta", Leve, ROTINA),
    Acao::nova("ocorrencia", "mudou", "Ocorrência mudada", Leve, ROTINA),
    Acao::nova("ocorrencia", "conferiu", "Ocorrência conferida", Motivo, ROTINA),
    Acao::nova("roteiro", "criou", "Roteiro criado", Leve, CONFIGURA),
    Acao::nova("roteiro", "mudou", "Roteiro mudado", Leve, CONFIGURA),
    Acao::nova("roteiro_respondido", "respondeu", "Roteiro respondido", Motivo, ROTINA),
    Acao::nova("papel_da_casa", "guardou", "Validade registrada", Leve, ROTINA),
    Acao::nova("papel_da_casa", "mudou", "Validade mudada", Leve, ROTINA),
    Acao::nova("ciclo", "abriu", "Lote de esterilização", Motivo, ROTINA)
        .fica(&["O número do lote não volta a ser usado. Jogue fora as etiquetas dele."]),
    Acao::nova("ciclo", "anotou", "Resultado do indicador", Motivo, ROTINA),
    Acao::nova("ciclo", "liberou", "Lote liberado", Motivo, ROTINA),
    Acao::nova("ciclo", "reprovou", "Lote reprovado", Motivo, ROTINA).nao(
        "Lote reprovado não volta a valer. Embale e esterilize de novo.",
        "Começar outro lote",
        "novo_lote",
    ),
    Acao::nova("pacote", "recolheu", "Pacote recolhido", Motivo, ROTINA)
        .fica(&["Só volte atrás se a embalagem está inteira, seca e fechada."]),
    Acao::nova("uso_de_pacote", "usou", "Pacote usado", Motivo, ROTINA)
        .fica(&["Só volte atrás se o pacote continua fechado. Aberto, ele não está mais esterilizado."]),
];

const NOME: (&str, &str, Tipo) = ("nome", "o nome", Tipo::Texto);
const ATIVO: (&str, &str, Tipo) = ("ativo", "em uso", Tipo::SimNao);

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "vig_aparelhos",
        "o aparelho",
        &[
            NOME,
            ("onde", "onde fica", Tipo::Texto),
            ("de", "a menor temperatura", Tipo::Texto),
            ("ate", "a maior temperatura", Tipo::Texto),
            ("turnos", "", Tipo::Calado),
            ("todo_dia", "leitura todo dia", Tipo::SimNao),
            ("calibrado_ate", "a data da calibração", Tipo::Dia),
            ("revisado_ate", "a data da revisão", Tipo::Dia),
            ATIVO,
        ],
    )
    .frase(do_aparelho),
    Tabela::nova(
        "vig_ocorrencias",
        "a ocorrência",
        &[
            ("acao", "o que foi feito", Tipo::Texto),
            ("responsavel_id", "o responsável", Tipo::Nome),
            ("prazo", "o prazo", Tipo::Dia),
            ("conferida_em", "", Tipo::Calado),
            ("conferida_por", "", Tipo::Calado),
            ("como_ficou", "", Tipo::Calado),
        ],
    )
    .frase(da_ocorrencia),
    Tabela::nova(
        "vig_listas",
        "o roteiro",
        &[NOME, ("itens", "", Tipo::Calado), ("cada_dias", "de quantos em quantos dias", Tipo::Texto), ATIVO],
    )
    .frase(do_roteiro),
    Tabela::nova("vig_respostas", "a resposta do roteiro", &[]).frase(da_resposta),
    Tabela::nova(
        "vig_papeis",
        "o papel",
        &[
            NOME,
            ("tipo", "", Tipo::Calado),
            ("numero", "o número", Tipo::Texto),
            ("onde", "onde está", Tipo::Texto),
            ("vence_em", "a data em que vence", Tipo::Dia),
            ATIVO,
        ],
    ),
    Tabela::nova(
        "vig_ciclos",
        "o lote",
        &[
            ("quimico", "", Tipo::Calado),
            ("biologico", "", Tipo::Calado),
            ("situacao", "", Tipo::Calado),
            ("liberado_em", "", Tipo::Calado),
            ("liberado_por", "", Tipo::Calado),
        ],
    )
    .frase(do_lote),
    Tabela::nova(
        "vig_pacotes",
        "o pacote",
        &[
            ("recolhido_em", "", Tipo::Calado),
            ("recolhido_por", "", Tipo::Calado),
            ("recolhido_motivo", "", Tipo::Calado),
        ],
    )
    .frase(do_pacote),
    Tabela::nova("vig_usos", "o uso do pacote", &[("paciente_id", "a pessoa", Tipo::Nome)]).frase(do_uso),
];

/// O valor antes de voltar, venha de onde vier.
fn da_linha<'a>(l: &'a Linha, c: &str) -> Option<&'a Value> {
    l.v(c).or_else(|| l.antes.get(c)).or_else(|| l.atual.as_ref()?.get(c))
}
fn diz<'a>(l: &'a Linha, c: &str) -> &'a str {
    da_linha(l, c).and_then(Value::as_str).unwrap_or_default()
}
fn era_nada(l: &Linha, c: &str) -> bool {
    l.antes.get(c).is_none_or(Value::is_null)
}

fn do_aparelho(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some(format!("{} sai da lista de aparelhos.", diz(l, "nome")));
    }
    (l.mudou("turnos") && l.antes.len() == 1).then(|| "Os turnos da leitura voltam a ser os de antes.".into())
}

fn da_ocorrencia(l: &Linha, _: &Nomes) -> Option<String> {
    let o_que = diz(l, "o_que").trim_end_matches('.');
    if l.nasceu {
        return Some(format!("A ocorrência \"{o_que}\" some da lista."));
    }
    (l.mudou("conferida_em") && era_nada(l, "conferida_em"))
        .then(|| "A ocorrência volta a ficar aberta, com a ação e o responsável.".into())
}

fn do_roteiro(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some(format!("O roteiro {} some da lista.", diz(l, "nome")));
    }
    (l.mudou("itens") && l.antes.len() == 1).then(|| "Os itens do roteiro voltam a ser os de antes.".into())
}

fn da_resposta(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| format!("A resposta do roteiro {} deixa de existir.", diz(l, "nome")))
}

fn do_lote(l: &Linha, _: &Nomes) -> Option<String> {
    let numero = da_linha(l, "numero").and_then(Value::as_i64).unwrap_or_default();
    Some(if l.nasceu {
        format!("O lote {numero} e os pacotes dele somem da lista.")
    } else if l.mudou("situacao") {
        format!("O lote {numero} volta a esperar liberação, e ninguém usa os pacotes até lá.")
    } else {
        format!("O resultado do indicador do lote {numero} volta a ficar em branco.")
    })
}

fn do_pacote(l: &Linha, _: &Nomes) -> Option<String> {
    // O lote já disse que os pacotes somem.
    Some(if l.nasceu {
        String::new()
    } else {
        format!("O pacote {} volta para o armário.", diz(l, "codigo"))
    })
}

fn do_uso(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(da_linha(l, "paciente_id")).unwrap_or("o paciente");
    l.nasceu.then(|| format!("O pacote deixa de estar ligado a {quem} e volta a ficar pronto."))
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/aparelhos", Passo(&["aparelho.criou"])),
    ("PATCH", "/aparelhos/{id}", Passo(&["aparelho.mudou"])),
    ("POST", "/aparelhos/{id}/leituras", Passo(&["leitura.leu", "leitura.corrigiu"])),
    ("POST", "/ocorrencias", Passo(&["ocorrencia.abriu"])),
    ("PATCH", "/ocorrencias/{id}", Passo(&["ocorrencia.mudou"])),
    ("POST", "/ocorrencias/{id}/conferir", Passo(&["ocorrencia.conferiu"])),
    ("POST", "/listas", Passo(&["roteiro.criou"])),
    ("PATCH", "/listas/{id}", Passo(&["roteiro.mudou"])),
    ("POST", "/listas/{id}/respostas", Passo(&["roteiro_respondido.respondeu"])),
    ("POST", "/papeis-da-casa", Passo(&["papel_da_casa.guardou"])),
    ("PATCH", "/papeis-da-casa/{id}", Passo(&["papel_da_casa.mudou"])),
    ("POST", "/ciclos", Passo(&["ciclo.abriu"])),
    ("POST", "/ciclos/{id}/resultado", Passo(&["ciclo.anotou", "ciclo.reprovou"])),
    ("POST", "/ciclos/{id}/liberar", Passo(&["ciclo.liberou"])),
    ("POST", "/ciclos/{id}/reprovar", Passo(&["ciclo.reprovou"])),
    ("POST", "/pacotes/{codigo}/usar", Passo(&["uso_de_pacote.usou"])),
    ("POST", "/pacotes/{codigo}/recolher", Passo(&["pacote.recolheu"])),
];

#[must_use]
pub const fn area() -> Area {
    Area::nova("vigilancia", ACOES, TABELAS, ROTAS).socorre(socorre)
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let alvo = p.passos.first().and_then(|p| p.alvo_id);
        let (regra, tabela) =
            (r.regra.as_deref().unwrap_or_default(), r.tabela.as_deref().unwrap_or_default());
        Ok(match (regra, tabela) {
            ("vig_ciclo_em_uso" | "em_uso", _) | (_, "vig_usos") if p.da("vig_ciclos").next().is_some() => {
                Some(Barra::nova(
                    "Já há pacote deste lote em uso ou liberado. Se há dúvida, reprove o lote: os pacotes são recolhidos.",
                    Some(NoLugar::novo("Abrir o lote", "abrir_lote", alvo)),
                ))
            }
            ("vig_ciclo_reprovado" | "vig_pacote_recolhido" | "vig_uso_recolhido", _) => {
                Some(Barra::nova("O lote deste pacote foi reprovado, e o registro fica como prova.", None))
            }
            ("vig_aparelho_nome" | "vig_lista_nome", _) => {
                Some(Barra::nova("Já existe outro com o nome de antes.", None))
            }
            _ if p.tem("aparelho", "criou") => Some(Barra::nova(
                "Este aparelho já tem registro, e a história dele não some. Tire de uso.",
                Some(NoLugar::novo("Tirar de uso", "abrir_aparelho", alvo)),
            )),
            _ => None,
        })
    })
}
