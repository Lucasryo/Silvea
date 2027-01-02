//! Como o dinheiro volta atrás. Nada some: o que nasceu errado fica cancelado, com quem e por quê, e o que já
//! entrou num repasse fechado mostra o caminho em vez de mexer na conta de quem já recebeu.

use nucleo::{
    Permissao::{
        self, BaixarGuia, ConfigurarFaturamento, DefinirMetas, EditarFinanceiro, GerenciarLotesTiss,
        LancarAtendimento, ReceberNoBalcao, RegistrarGlosa, VenderPacote,
    },
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Forte, Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Sem},
        Tabela, Tipo, brl,
    },
};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    credito,
    fica::{Volta, no_caixa},
};

const DINHEIRO: &[Permissao] = &[EditarFinanceiro];
/// O que a recepção faz com o dinheiro de quem está na frente dela.
const BALCAO: &[Permissao] = &[ReceberNoBalcao, EditarFinanceiro];
const LANCA: &[Permissao] = &[LancarAtendimento, EditarFinanceiro];
const PRECOS: &[Permissao] = &[ConfigurarFaturamento];
const VENDE: &[Permissao] = &[VenderPacote];
const ENTREGA: &[Permissao] = &[GerenciarLotesTiss, EditarFinanceiro];
const BAIXA: &[Permissao] = &[BaixarGuia, EditarFinanceiro];
const GUIA: &[Permissao] = &[ReceberNoBalcao, GerenciarLotesTiss, EditarFinanceiro];
const GLOSA: &[Permissao] = &[RegistrarGlosa, EditarFinanceiro];

const ACOES: &[Acao] = &[
    Acao::nova("caixa", "lancou", "Lançamento no caixa", Motivo, BALCAO),
    Acao::nova("caixa", "confirmou", "Confirmado no caixa", Forte, BALCAO),
    Acao::nova("caixa", "conciliou", "Extrato levado ao caixa", Forte, DINHEIRO),
    Acao::nova("extrato", "trouxe", "Extrato trazido", Leve, DINHEIRO),
    Acao::nova("extrato", "ensinou", "Linha do extrato explicada", Leve, DINHEIRO),
    Acao::nova("extrato", "repete", "Conta que se repete", Leve, DINHEIRO),
    Acao::nova("extrato", "nao_repete", "Conta que não se repete", Leve, DINHEIRO),
    Acao::nova("extrato", "combinou", "Taxa combinada da maquininha", Leve, DINHEIRO),
    Acao::nova("caixa", "disse_saldo", "Saldo das contas", Leve, DINHEIRO),
    Acao::nova("caixa", "adiou", "Conta que mudou de dia", Leve, DINHEIRO),
    Acao::nova("custo", "mudou", "Gasto da casa explicado", Leve, DINHEIRO),
    Acao::nova("pacote_vendido", "vendeu", "Pacote vendido", Motivo, VENDE),
    Acao::nova("pacote_vendido", "mudou", "Validade do pacote", Leve, VENDE),
    Acao::nova("pacote_vendido", "usou", "Sessão do pacote anotada", Leve, VENDE),
    Acao::nova("pacote_vendido", "devolveu", "Sessão de volta ao pacote", Leve, VENDE),
    Acao::nova("pacote_vendido", "parou", "Pacote que parou", Motivo, DINHEIRO),
    Acao::nova("cobranca", "anotou", "Conversa com quem deve", Leve, DINHEIRO),
    Acao::nova("caixa", "parcelou", "Contas que viraram parcelas", Motivo, DINHEIRO),
    Acao::nova("caixa", "recebeu", "Recebido no balcão", Forte, BALCAO),
    Acao::nova("caixa", "conferiu_gaveta", "Gaveta conferida", Leve, BALCAO),
    Acao::nova("caixa", "cancelou", "Lançamento cancelado", Forte, DINHEIRO),
    Acao::nova("caixa", "devolveu", "Dinheiro devolvido", Forte, DINHEIRO)
        .fica(&["O sistema não busca o dinheiro de volta. Confira com quem recebeu a devolução."]),
    Acao::nova("caixa", "acertou", "Pagamento de mês fechado cancelado", Forte, DINHEIRO)
        .fica(&["O que já foi devolvido à pessoa."]),
    Acao::nova("caixa", "trocou_a_forma", "Forma ou taxa corrigida", Motivo, DINHEIRO),
    Acao::nova("caixa", "dividiu", "Pagamento dividido em formas", Motivo, DINHEIRO),
    Acao::nova("caixa", "deu_desconto", "Desconto no pagamento", Forte, DINHEIRO),
    Acao::nova("caixa", "usou_credito", "Crédito usado na conta", Motivo, BALCAO),
    Acao::nova("producao", "lancou", "Atendimento lançado", Motivo, LANCA),
    Acao::nova("producao", "contou", "Atendimentos levados à conta", Leve, DINHEIRO),
    Acao::nova("producao", "mudou", "Atendimento lançado, mudança", Motivo, LANCA),
    Acao::nova("repasse", "criou_regra", "Regra de repasse criada", Motivo, DINHEIRO),
    Acao::nova("repasse", "encerrou_regra", "Regra de repasse encerrada", Motivo, DINHEIRO),
    Acao::nova("repasse", "ajustou", "Ajuste de repasse", Motivo, DINHEIRO),
    Acao::nova("repasse", "fechou", "Mês de repasse fechado", Forte, DINHEIRO)
        .fica(&["O fechamento de antes fica guardado, com os números daquele dia."]),
    Acao::nova("repasse", "reabriu", "Mês de repasse reaberto", Forte, DINHEIRO),
    Acao::nova("orcamento", "montou", "Orçamento montado", Leve, VENDE),
    Acao::nova("orcamento", "mudou", "Orçamento mudado", Leve, VENDE),
    Acao::nova("orcamento", "aprovou", "Desconto do orçamento aprovado", Leve, VENDE),
    Acao::nova("orcamento", "enviou", "Orçamento enviado", Motivo, VENDE),
    Acao::nova("orcamento", "respondeu", "Resposta do orçamento", Motivo, VENDE),
    Acao::nova("autorizacao", "pediu", "Autorização pedida", Leve, &[LancarAtendimento]),
    Acao::nova("autorizacao", "mudou", "Autorização mudada", Leve, &[LancarAtendimento]),
    Acao::nova("procedimento", "criou", "Procedimento criado", Leve, PRECOS),
    Acao::nova("procedimento", "mudou", "Procedimento mudado", Leve, PRECOS),
    Acao::nova("clinica", "reajustou_precos", "Reajuste de preços", Leve, PRECOS)
        .fica(&["O que já foi cobrado e os orçamentos já montados."]),
    Acao::nova("convenio", "criou", "Convênio criado", Leve, PRECOS),
    Acao::nova("convenio", "mudou", "Convênio mudado", Leve, PRECOS),
    Acao::nova("convenio", "combinou", "Combinado do convênio", Leve, PRECOS),
    Acao::nova("convenio", "mudou_o_que_pede", "O que o convênio pede", Leve, PRECOS),
    Acao::nova("convenio", "combinou_precos", "Preço combinado com o convênio", Leve, PRECOS),
    Acao::nova("convenio", "vinculou", "Fichas ligadas ao convênio", Leve, PRECOS)
        .fica(&["O que já virou conta do convênio continua."]),
    Acao::nova("convenio", "fez_particular", "Fichas passadas a particular", Leve, PRECOS),
    Acao::nova("convenio", "cobrou", "Visitas levadas à conta do convênio", Leve, PRECOS),
    Acao::nova("tipo", "nao_cobra", "Tipo que o convênio não paga", Leve, PRECOS),
    Acao::nova("convenio", "enviou", "Guias entregues ao convênio", Leve, ENTREGA)
        .fica(&["O que já foi entregue continua com o convênio. Avise a eles, se for o caso."]),
    Acao::nova("convenio", "recebeu", "Pagamento do convênio", Forte, BAIXA),
    Acao::nova("convenio", "negou", "Recusa do convênio", Leve, GLOSA),
    Acao::nova("guia", "preencheu", "Guia do convênio preenchida", Leve, GUIA)
        .fica(&["O que já foi digitado no portal da operadora continua lá."]),
    Acao::nova("guia", "digitou", "Guia digitada no portal", Leve, GUIA)
        .fica(&["O que já foi digitado no portal da operadora continua lá."]),
    Acao::nova("guia", "nao_digitou", "Guia de volta à lista de digitar", Leve, GUIA),
    Acao::nova("guia", "disse_ocupacao", "CBO de quem atende", Leve, GUIA),
    Acao::nova("guia", "completou", "O que faltava no cadastro para as guias", Leve, GUIA),
    Acao::nova("glosa", "corrigiu", "Recusa corrigida", Leve, GLOSA),
    Acao::nova("glosa", "recorreu", "Recusa contestada", Leve, GLOSA),
    Acao::nova("glosa", "recuperou", "Dinheiro recuperado do convênio", Forte, BAIXA),
    Acao::nova("glosa", "perdeu", "Perda assumida", Leve, GLOSA),
    Acao::nova("glosa", "reabriu", "Recusa reaberta", Leve, GLOSA),
    Acao::nova("clinica", "trocou_pix", "Chave Pix trocada", Forte, PRECOS)
        .fica(&["O que já foi pago na chave de agora continua na conta dela."]),
    Acao::nova("pix", "conferiu_pix", "Pix conferido", Leve, BAIXA),
    Acao::nova("meta", "definiu", "Meta do mês", Leve, &[DefinirMetas]),
];

const FORMAS: Tipo = Tipo::Palavra(&[
    ("pix", "Pix"),
    ("credito", "crédito"),
    ("debito", "débito"),
    ("dinheiro", "dinheiro"),
    ("boleto", "boleto"),
    ("convenio", "convênio"),
    ("transferencia", "transferência"),
]);
const DO_CAIXA: Tipo =
    Tipo::Palavra(&[("previsto", "previsto"), ("confirmado", "confirmado"), ("cancelado", "cancelado")]);
const DA_PRODUCAO: Tipo = Tipo::Palavra(&[
    ("aguarda", "esperando pagamento"),
    ("recebido", "recebido"),
    ("glosa", "glosa"),
    ("cancelado", "cancelado"),
]);
const DO_ORCAMENTO: Tipo = Tipo::Palavra(&[
    ("rascunho", "rascunho"),
    ("enviado", "enviado"),
    ("fechado", "fechado"),
    ("recusado", "recusado"),
    ("cancelado", "cancelado"),
]);
const DA_AUTORIZACAO: Tipo = Tipo::Palavra(&[
    ("pedida", "pedida"),
    ("autorizada", "autorizada"),
    ("negada", "negada"),
    ("vencida", "vencida"),
    ("usada", "usada"),
    ("cancelada", "cancelada"),
]);

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "lancamentos",
        "o lançamento",
        &[
            ("situacao", "a situação", DO_CAIXA),
            ("descricao", "a descrição", Tipo::Texto),
            ("valor", "o valor", Tipo::Reais),
            ("taxa", "a taxa", Tipo::Reais),
            ("desconto", "o desconto", Tipo::Reais),
            ("forma", "a forma", FORMAS),
            ("dia", "o dia no caixa", Tipo::Dia),
            ("vence_em", "o vencimento", Tipo::Dia),
            ("adiado_de", "", Tipo::Calado),
            ("atendeu_id", "quem atendeu", Tipo::Nome),
            ("pacote_id", "", Tipo::Calado),
            ("confirmado_em", "", Tipo::Calado),
            ("confirmado_por", "", Tipo::Calado),
            ("pelo_banco", "", Tipo::Calado),
            ("cancelado_em", "", Tipo::Calado),
            ("cancelado_por", "", Tipo::Calado),
            ("cancelado_motivo", "", Tipo::Calado),
        ],
    )
    .frase(do_lancamento),
    Tabela::nova(
        "producao",
        "o atendimento lançado",
        &[
            ("situacao", "a situação", DA_PRODUCAO),
            ("valor", "o valor", Tipo::Reais),
            ("desconto", "o desconto", Tipo::Reais),
            ("dia", "o dia", Tipo::Dia),
            ("profissional_id", "quem atendeu", Tipo::Nome),
            ("procedimento_id", "o procedimento", Tipo::Nome),
            ("convenio_id", "o convênio", Tipo::Nome),
            ("lancamento_id", "", Tipo::Calado),
            ("recebido_em", "", Tipo::Calado),
            ("explicacao", "", Tipo::Calado),
            ("desconto_nome", "", Tipo::Calado),
            ("abatido", "", Tipo::Calado),
            ("taxa", "", Tipo::Calado),
            ("mes", "", Tipo::Calado),
            ("mes_feito", "", Tipo::Calado),
            ("fechamento_id", "", Tipo::Calado),
            ("repasse_fixo", "", Tipo::Calado),
            ("entrega_id", "", Tipo::Calado),
            ("devolvida_em", "", Tipo::Calado),
            ("autorizacao_id", "", Tipo::Calado),
            ("senha", "a senha", Tipo::Texto),
        ],
    )
    .frase(da_producao),
    Tabela::nova(
        "orcamentos",
        "o orçamento",
        &[
            ("situacao", "a situação", DO_ORCAMENTO),
            ("titulo", "o título", Tipo::Texto),
            ("total", "o total", Tipo::Reais),
            ("desconto", "o desconto", Tipo::Reais),
            ("parcelas", "as parcelas", Tipo::Texto),
            ("valido_ate", "a validade", Tipo::Dia),
            ("chamar_em", "o próximo contato", Tipo::Dia),
            ("motivo", "", Tipo::Calado),
            ("enviado_em", "", Tipo::Calado),
            ("respondido_em", "", Tipo::Calado),
            ("desconto_aprovado_por", "", Tipo::Calado),
        ],
    )
    .frase(do_orcamento),
    Tabela::nova("orcamento_itens", "o item do orçamento", &[]).frase(do_item),
    Tabela::nova("orcamento_contatos", "o contato com o paciente", &[]).frase(do_contato),
    Tabela::nova(
        "autorizacoes",
        "a autorização",
        &[
            ("situacao", "a situação", DA_AUTORIZACAO),
            ("usadas", "as sessões usadas", Tipo::Texto),
            ("sessoes", "as sessões", Tipo::Texto),
            ("vence_em", "o vencimento", Tipo::Dia),
            ("recurso_ate", "o prazo do recurso", Tipo::Dia),
            ("descricao", "a descrição", Tipo::Texto),
            ("motivo", "", Tipo::Calado),
            ("senha", "a senha", Tipo::Texto),
            ("procedimento_id", "o serviço", Tipo::Nome),
        ],
    )
    .frase(da_autorizacao),
    Tabela::nova(
        "procedimentos",
        "o procedimento",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("preco", "o preço", Tipo::Reais),
            ("ativo", "em uso", Tipo::SimNao),
        ],
    ),
    Tabela::nova(
        "convenios",
        "o convênio",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("ativo", "em uso", Tipo::SimNao),
            ("tambem", "os outros nomes", Tipo::Calado),
            ("contato", "o contato", Tipo::Texto),
            ("dia_entrega", "o dia da entrega", Tipo::Texto),
            ("enviar_em", "o prazo para enviar", Tipo::Texto),
            ("contestar_em", "o prazo para contestar", Tipo::Texto),
            ("responde_em", "o prazo da resposta", Tipo::Texto),
            ("paga_em", "o prazo para pagar", Tipo::Texto),
            ("dias_uteis", "a conta em dias úteis", Tipo::SimNao),
            ("cai_no_util", "o prazo que passa ao próximo útil", Tipo::SimNao),
            ("contrato_em", "o começo do contrato", Tipo::Dia),
            ("observacao", "a observação", Tipo::Texto),
            ("registro_ans", "o registro na ANS", Tipo::Texto),
            ("codigo_na_operadora", "o código na operadora", Tipo::Texto),
            ("tipo_consulta", "", Tipo::Calado),
            ("retencoes", "o imposto retido", Tipo::Calado),
        ],
    ),
    Tabela::nova("convenio_servicos", "o que o serviço pede", &[]).frase(do_servico),
    Tabela::nova("convenio_precos", "o preço combinado", &[]).frase(do_preco),
    Tabela::nova("convenio_entregas", "a entrega ao convênio", &[]).frase(da_entrega),
    Tabela::nova("glosas", "a recusa", &[]).frase(da_glosa),
    Tabela::nova("guias", "a guia", &[]).frase(da_guia),
    Tabela::nova("guia_profissionais", "a ocupação", &[]).frase(da_ocupacao),
    Tabela::nova("metas", "a meta", &[("valor", "a meta", Tipo::Reais)]),
    Tabela::nova(
        "pix_recebe",
        "a chave Pix",
        &[
            ("chave", "a chave", Tipo::Texto),
            ("nome", "quem recebe", Tipo::Texto),
            ("cidade", "a cidade", Tipo::Texto),
            ("tipo", "", Tipo::Calado),
        ],
    ),
    Tabela::nova("pix_entrou", "o Pix para conferir", &[]).frase(do_pix),
    Tabela::nova("caixa_saldos", "o saldo das contas", &[]).frase(do_saldo),
    Tabela::nova("custos_da_casa", "o gasto da casa", &[]).frase(do_custo),
    Tabela::nova(
        "pacotes",
        "o pacote",
        &[
            ("validade", "a validade", Tipo::Dia),
            ("parado_em", "", Tipo::Calado),
            ("parado_motivo", "", Tipo::Calado),
            ("devolvido", "", Tipo::Calado),
        ],
    )
    .frase(do_pacote),
    Tabela::nova("pacote_usos", "a sessão do pacote", &[]).frase(do_uso),
    Tabela::nova("cobrancas", "a conversa", &[]).frase(da_conversa),
    Tabela::nova("extrato_linhas", "a linha do extrato", &[]).frase(da_linha),
    Tabela::nova("extrato_contas", "a conta do extrato", &[]).frase(da_linha),
    Tabela::nova("extrato_cargas", "o extrato", &[]).frase(da_carga),
    Tabela::nova("extrato_movimentos", "a linha do extrato", &[]).frase(da_linha_do_banco),
    Tabela::nova("extrato_fechamentos", "o fechamento do extrato", &[]).frase(do_extrato_fechado),
    Tabela::nova("extrato_aprendidos", "o que você ensinou", &[]).frase(do_aprendido),
    Tabela::nova("extrato_fixas", "a conta que se repete", &[]).frase(da_fixa),
    Tabela::nova("maquininha_combinado", "a taxa combinada", &[]).frase(da_taxa),
    Tabela::nova("repasse_regras", "a regra de repasse", &[("ate", "o fim", Tipo::Dia)]),
    Tabela::nova("repasse_ajustes", "o ajuste de repasse", &[]).frase(do_ajuste),
    Tabela::nova("repasse_fechamentos", "o repasse do mês", &[]).frase(do_fechamento),
];

fn reais(l: &Linha, n: &Nomes, coluna: &str) -> String {
    n.escreve(Tipo::Reais, l.v(coluna))
}

fn diz(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or_default()
}

/// Qual parcela é, e de quantas. Conta de uma vez só não é parcela.
fn da_parcela(l: &Linha) -> Option<(i64, i64)> {
    let n = |c: &str| l.v(c).and_then(Value::as_i64);
    n("parcela").zip(n("parcelas")).filter(|p| p.1 > 1)
}

/// Quantas parcelas saem do caixa, ou voltam para ele, e quanto somam: a lista corta nas primeiras, e o total não.
fn somadas(p: &Plano) -> Option<String> {
    let vazio = |l: &Linha, c: &str| l.v(c).is_none_or(Value::is_null);
    let soma = |quais: fn(&Linha) -> bool| -> Vec<i64> {
        p.da("lancamentos")
            .filter(|l| quais(l) && da_parcela(l).is_some())
            .filter(|l| ["estorno_de", "resto_de", "credito_de", "parte_de"].iter().all(|c| vazio(l, c)))
            .filter_map(|l| l.v("valor")?.as_i64())
            .collect()
    };
    let mut v = soma(|l| l.nasceu);
    // As próximas que saíram junto. Quando outras nasceram no lugar, a conta é a das que nasceram.
    if v.is_empty() {
        v = soma(|l| l.mudou("situacao") && diz(l.depois.get("situacao")) == "cancelado");
    }
    (v.len() > 1).then(|| format!("São {} parcelas, {} no total.", v.len(), brl(v.iter().sum())))
}

fn do_lancamento(l: &Linha, n: &Nomes) -> Option<String> {
    let (valor, o_que) = (reais(l, n, "valor"), diz(l.v("descricao")));
    let entrada = diz(l.v("tipo")) == "entrada";
    if l.nasceu {
        if l.v("estorno_de").is_some_and(|v| !v.is_null()) {
            return Some(format!(
                "A devolução de {valor} sai do caixa, e o dinheiro volta a contar como recebido."
            ));
        }
        if l.v("retido_em").is_some_and(|v| !v.is_null()) {
            return Some(format!("{o_que}, {valor}, sai do caixa."));
        }
        if l.v("resto_de").is_some_and(|v| !v.is_null()) {
            return Some(format!("O que faltava, {valor}, volta para a conta inteira."));
        }
        if l.v("credito_de").is_some_and(|v| !v.is_null()) {
            return Some(format!("O crédito de {valor} sai do caixa."));
        }
        return Some(if l.v("parte_de").is_some_and(|v| !v.is_null()) {
            format!("A parte de {valor} volta para o pagamento inteiro.")
        } else if let Some((qual, quantas)) = da_parcela(l) {
            format!("{o_que}, parcela {qual} de {quantas}, {valor}, fica cancelada no caixa.")
        } else {
            format!("{o_que}, {valor}, fica cancelado no caixa.")
        });
    }
    // Pago em parte, a conta encolheu e entrou de uma vez. O que volta é ela inteira, sem forma de pagamento.
    let sem_forma =
        l.antes.get("forma").or_else(|| l.atual.as_ref()?.get("forma")).is_none_or(Value::is_null);
    // Quando a situação não mudou, vale a de agora: dinheiro trazido de outro sistema já entrou e pode não ter forma.
    let era = if l.mudou("situacao") { l.antes.get("situacao") } else { l.v("situacao") };
    let era_esperado = diz(era) == "previsto";
    // A conta da clínica paga por outro valor também, e ali a forma pode ter nascido com ela.
    let da_clinica = !entrada && l.mudou("situacao");
    if l.mudou("valor") && (sem_forma || da_clinica) && era_esperado {
        let inteira = n.escreve(Tipo::Reais, l.antes.get("valor"));
        return Some(match (entrada, n.nome(l.v("paciente_id"))) {
            (true, Some(quem)) => {
                format!("A conta de {quem} volta a ficar em aberto, com {inteira} a receber.")
            }
            (true, None) => format!("{o_que} volta a ficar em aberto, com {inteira} a receber."),
            _ => format!("{o_que} volta a ficar em aberto, com {inteira} a pagar."),
        });
    }
    if l.mudou("situacao") {
        return Some(match (diz(l.depois.get("situacao")), diz(l.antes.get("situacao"))) {
            ("confirmado", _) if entrada => {
                format!("{o_que}, {valor}, sai do que entrou e volta a ser esperado.")
            }
            ("confirmado", _) => format!("{o_que}, {valor}, sai do que foi pago e volta a ser esperado."),
            ("cancelado", "confirmado") => format!("{o_que}, {valor}, volta a contar no caixa."),
            // As próximas de uma conta saem juntas: sem dizer qual, doze linhas pareceriam uma.
            _ => match da_parcela(l) {
                Some((qual, quantas)) => {
                    format!("{o_que}, parcela {qual} de {quantas}, {valor}, volta a ser esperado no caixa.")
                }
                None => format!("{o_que}, {valor}, volta a ser esperado no caixa."),
            },
        });
    }
    if l.mudou("atendeu_id") {
        return Some(match n.nome(l.antes.get("atendeu_id")) {
            Some(antes) => format!("{o_que}, {valor}, volta a ser de {antes}."),
            None => format!("{o_que}, {valor}, volta a não dizer quem atendeu."),
        });
    }
    if l.mudou("vence_em") {
        return Some(format!(
            "{o_que}, {valor}, volta a vencer em {}.",
            n.escreve(Tipo::Dia, l.antes.get("vence_em"))
        ));
    }
    if l.mudou("forma") || l.mudou("valor") {
        let v = |c: &str| l.antes.get(c).or_else(|| l.atual.as_ref()?.get(c));
        let inteiro = n.escreve(Tipo::Reais, v("valor"));
        return Some(if sem_forma {
            format!("{o_que} volta a ser {inteiro}, sem forma de pagamento.")
        } else {
            format!("{o_que} volta a ser {inteiro} em {}.", n.escreve(FORMAS, v("forma")))
        });
    }
    None
}

fn da_producao(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
    let com = n.nome(l.v("profissional_id")).unwrap_or("quem atendeu");
    if l.nasceu {
        return Some(format!("O atendimento de {quem} deixa de contar no que a clínica paga para {com}."));
    }
    if l.mudou("situacao") {
        return Some(format!(
            "O atendimento de {quem} com {com} volta de {} para {}.",
            n.escreve(DA_PRODUCAO, l.depois.get("situacao")),
            n.escreve(DA_PRODUCAO, l.antes.get("situacao"))
        ));
    }
    if l.mudou("fechamento_id") {
        // O mês inteiro volta de uma vez: uma frase por atendimento seria uma página.
        return Some(String::new());
    }
    None
}

fn do_orcamento(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
    if l.nasceu {
        return Some(format!("O orçamento de {quem} fica cancelado."));
    }
    l.mudou("situacao").then(|| {
        format!(
            "O orçamento de {quem} volta de {} para {}.",
            n.escreve(DO_ORCAMENTO, l.depois.get("situacao")),
            n.escreve(DO_ORCAMENTO, l.antes.get("situacao"))
        )
    })
}

fn do_item(l: &Linha, _: &Nomes) -> Option<String> {
    let nome = diz(if l.sumiu { l.antes.get("descricao") } else { l.v("descricao") }).to_owned();
    Some(if l.nasceu {
        format!("{nome} sai do orçamento.")
    } else if l.sumiu {
        format!("{nome} volta para o orçamento.")
    } else {
        format!("{nome} volta a ter o preço e a quantidade de antes.")
    })
}

fn do_contato(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| "A resposta anotada sai da conversa do orçamento.".into())
}

fn da_autorizacao(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| format!("O pedido de autorização, {}, fica cancelado.", diz(l.v("descricao"))))
}

fn do_servico(l: &Linha, n: &Nomes) -> Option<String> {
    let qual = n.nome(l.v("procedimento_id")).unwrap_or("O serviço");
    Some(format!("{qual} volta a pedir o que pedia antes."))
}

fn do_preco(l: &Linha, n: &Nomes) -> Option<String> {
    let qual = n.nome(l.v("procedimento_id")).unwrap_or("o serviço");
    Some(format!("O preço combinado de {qual} volta a ser o de antes."))
}

fn da_entrega(l: &Linha, _: &Nomes) -> Option<String> {
    l.nasceu.then(|| "A entrega sai do sistema, e as guias voltam a esperar envio.".into())
}

fn da_glosa(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
    let valor = reais(l, n, "valor");
    if l.nasceu {
        return Some(format!("A recusa de {valor}, de {quem}, sai da fila."));
    }
    if !l.mudou("situacao") {
        return Some(format!("A recusa de {valor}, de {quem}, volta a ser como estava."));
    }
    let era = match diz(l.antes.get("situacao")) {
        "aberta" => "volta para a fila, à espera da clínica",
        "recorrida" => "volta a esperar a resposta do convênio",
        "perdida" => "volta a contar como perda",
        "recuperada" => "volta a contar como recuperada",
        _ => "volta a ficar fora da fila",
    };
    Some(format!("A recusa de {valor}, de {quem}, {era}."))
}

fn da_guia(l: &Linha, _: &Nomes) -> Option<String> {
    let numero = l.v("numero").and_then(Value::as_i64).unwrap_or(0);
    Some(if l.mudou("digitada_em") {
        if l.antes.get("digitada_em").is_some_and(|v| !v.is_null()) {
            format!("A guia {numero} volta a constar como digitada.")
        } else {
            format!("A guia {numero} volta para a lista de digitar no portal.")
        }
    } else {
        format!("A guia {numero} volta a ter os campos de antes.")
    })
}

fn da_ocupacao(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("profissional_id")).unwrap_or("quem atende");
    Some(format!("A ocupação de {quem} volta a ser a de antes."))
}

fn do_saldo(l: &Linha, n: &Nomes) -> Option<String> {
    Some(format!("O saldo de {} deixa de valer, e o de antes volta.", reais(l, n, "valor")))
}

fn do_pix(_: &Linha, _: &Nomes) -> Option<String> {
    Some("O Pix volta para a lista do que falta conferir.".into())
}

fn do_custo(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu {
        "Este gasto volta a valer pela média do caixa.".into()
    } else {
        "Vale de novo o que estava escrito antes para este gasto.".into()
    })
}

fn do_pacote(l: &Linha, n: &Nomes) -> Option<String> {
    let nome = diz(l.v("nome"));
    if l.nasceu {
        let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
        return Some(format!("O pacote de {quem}, {nome}, deixa de valer."));
    }
    if l.mudou("parado_em") {
        return Some(if l.antes.get("parado_em").is_some_and(|v| !v.is_null()) {
            format!("{nome} volta a ficar parado.")
        } else {
            format!("{nome} volta a valer, com as sessões que faltavam.")
        });
    }
    None
}

fn do_uso(l: &Linha, n: &Nomes) -> Option<String> {
    let dia = n.escreve(Tipo::Dia, l.v("dia"));
    Some(if l.nasceu {
        format!("A sessão de {dia} volta para o saldo do pacote.")
    } else {
        format!("A sessão de {dia} volta a contar como feita.")
    })
}

fn da_conversa(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
    l.nasceu.then(|| format!("O que foi anotado da conversa com {quem} sai da fila."))
}

/// O lançamento ao lado já conta a história.
fn da_linha(_: &Linha, _: &Nomes) -> Option<String> {
    Some(String::new())
}

fn da_carga(l: &Linha, _: &Nomes) -> Option<String> {
    let nome = diz(l.v("nome"));
    Some(match l.v("novas").and_then(Value::as_i64).unwrap_or(0) {
        0 => format!("{nome} sai do extrato. Ele não tinha linha nova."),
        1 => format!("{nome} sai, com a linha que só ele trouxe."),
        n => format!("{nome} sai, com as {n} linhas que só ele trouxe."),
    })
}

fn da_linha_do_banco(l: &Linha, n: &Nomes) -> Option<String> {
    Some(format!("{}, {}, volta a ser pergunta no extrato.", diz(l.v("quem")), reais(l, n, "valor")))
}

fn do_extrato_fechado(l: &Linha, _: &Nomes) -> Option<String> {
    let n = |c: &str| l.v(c).and_then(Value::as_i64).unwrap_or(0);
    let linhas = match n("linhas") {
        1 => "A linha do banco volta a esperar".to_owned(),
        x => format!("As {x} linhas do banco voltam a esperar"),
    };
    Some(match n("novas") {
        0 => format!("{linhas}."),
        1 => format!("{linhas}, e o lançamento que nasceu delas sai do caixa."),
        x => format!("{linhas}, e os {x} lançamentos que nasceram delas saem do caixa."),
    })
}

fn do_aprendido(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu {
        "A Silvea esquece esta resposta, e volta a perguntar.".into()
    } else {
        "Vale de novo a resposta de antes.".into()
    })
}

fn da_fixa(l: &Linha, _: &Nomes) -> Option<String> {
    Some(format!("{} volta a ser só uma conta que parece se repetir.", diz(l.v("nome"))))
}

fn da_taxa(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu {
        "A taxa combinada sai.".into()
    } else {
        "A taxa combinada volta a ser a de antes.".into()
    })
}

fn do_ajuste(l: &Linha, n: &Nomes) -> Option<String> {
    let com = n.nome(l.v("profissional_id")).unwrap_or("quem atende");
    let valor = reais(l, n, "valor");
    Some(if l.nasceu || l.antes.get("desfeito_em").is_some_and(|v| !v.is_null()) {
        format!("O ajuste de {valor} sai do repasse de {com}.")
    } else {
        format!("O ajuste de {valor} volta para o repasse de {com}.")
    })
}

fn do_fechamento(l: &Linha, n: &Nomes) -> Option<String> {
    let com = n.nome(l.v("profissional_id")).unwrap_or("quem atende");
    let total = reais(l, n, "total");
    Some(if fecha_de_novo(l) {
        format!("O repasse de {com}, {total}, volta a ficar fechado como estava.")
    } else {
        format!("O repasse de {com}, {total}, volta a ficar aberto.")
    })
}

/// A volta deste passo fecha um mês, em vez de abrir.
fn fecha_de_novo(l: &Linha) -> bool {
    !l.nasceu && l.depois.get("reaberto_em").is_some_and(|v| !v.is_null())
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("PUT", "/procedimentos/{id}", Passo(&["procedimento.criou", "procedimento.mudou"])),
    ("PUT", "/convenios/{id}", Passo(&["convenio.criou", "convenio.mudou"])),
    ("PUT", "/convenios/{id}/ficha", Passo(&["convenio.combinou"])),
    ("PUT", "/convenios/{id}/servicos", Passo(&["convenio.mudou_o_que_pede"])),
    ("POST", "/convenios/{id}/precos", Passo(&["convenio.combinou_precos"])),
    ("POST", "/convenios/vincular", Passo(&["convenio.vinculou", "convenio.fez_particular"])),
    ("POST", "/convenios/cobrar", Passo(&["convenio.cobrou", "tipo.nao_cobra"])),
    ("POST", "/convenios/{id}/enviar", Passo(&["convenio.enviou"])),
    ("POST", "/convenios/{id}/receber", Passo(&["convenio.recebeu"])),
    ("POST", "/convenios/{id}/negar", Passo(&["convenio.negou"])),
    ("PUT", "/guias/{id}", Passo(&["guia.preencheu", "guia.digitou", "guia.nao_digitou"])),
    ("PUT", "/guias/ocupacao/{profissional_id}", Passo(&["guia.disse_ocupacao"])),
    ("PUT", "/guias/{id}/cadastro", Passo(&["guia.completou"])),
    (
        "PATCH",
        "/glosas/{id}",
        Passo(&["glosa.corrigiu", "glosa.recorreu", "glosa.recuperou", "glosa.perdeu", "glosa.reabriu"]),
    ),
    ("POST", "/orcamentos", Passo(&["orcamento.montou"])),
    ("PUT", "/orcamentos/{id}", Passo(&["orcamento.mudou"])),
    ("POST", "/orcamentos/{id}/aprovar", Passo(&["orcamento.aprovou"])),
    ("POST", "/orcamentos/{id}/enviar", Passo(&["orcamento.enviou"])),
    ("POST", "/orcamentos/{id}/resposta", Passo(&["orcamento.respondeu"])),
    ("POST", "/autorizacoes", Passo(&["autorizacao.pediu"])),
    ("PATCH", "/autorizacoes/{id}", Passo(&["autorizacao.mudou"])),
    ("POST", "/caixa", Passo(&["caixa.lancou", "caixa.confirmou"])),
    ("POST", "/caixa/gaveta", Passo(&["caixa.conferiu_gaveta"])),
    ("POST", "/caixa/{id}/confirmar", Passo(&["caixa.confirmou"])),
    ("POST", "/caixa/saldo", Passo(&["caixa.disse_saldo"])),
    ("POST", "/caixa/{id}/adiar", Passo(&["caixa.adiou"])),
    ("PUT", "/custo", Passo(&["custo.mudou"])),
    ("POST", "/pacotes-vendidos", Passo(&["pacote_vendido.vendeu"])),
    ("PUT", "/pacotes-vendidos/{id}", Passo(&["pacote_vendido.mudou"])),
    ("POST", "/pacotes-vendidos/{id}/usos", Passo(&["pacote_vendido.usou"])),
    ("POST", "/pacotes-vendidos/{id}/usos/{uso}/tirar", Passo(&["pacote_vendido.devolveu"])),
    ("POST", "/pacotes-vendidos/{id}/parar", Passo(&["pacote_vendido.parou"])),
    ("POST", "/devedores/{paciente_id}/conversas", Passo(&["cobranca.anotou"])),
    ("POST", "/devedores/{paciente_id}/parcelar", Passo(&["caixa.parcelou"])),
    ("POST", "/balcao/{compromisso_id}", Passo(&["caixa.recebeu", "caixa.lancou"])),
    ("POST", "/balcao/paciente/{paciente_id}", Passo(&["caixa.recebeu", "caixa.lancou"])),
    ("POST", "/caixa/{id}/cancelar", Passo(&["caixa.cancelou", "caixa.acertou"])),
    ("POST", "/caixa/{id}/devolver", Passo(&["caixa.devolveu"])),
    ("POST", "/caixa/{id}/forma", Passo(&["caixa.trocou_a_forma"])),
    ("POST", "/caixa/{id}/dividir", Passo(&["caixa.dividiu"])),
    ("POST", "/caixa/{id}/desconto", Passo(&["caixa.deu_desconto"])),
    ("POST", "/caixa/{id}/credito", Passo(&["caixa.usou_credito"])),
    ("POST", "/producao", Passo(&["producao.lancou"])),
    ("PATCH", "/producao/{id}", Passo(&["producao.mudou"])),
    ("POST", "/repasses/regras", Passo(&["repasse.criou_regra"])),
    ("POST", "/repasses/regras/{id}/encerrar", Passo(&["repasse.encerrou_regra"])),
    ("POST", "/repasses/ajustes", Passo(&["repasse.ajustou"])),
    ("POST", "/repasses/contar", Passo(&["producao.contou"])),
    ("POST", "/repasses/fechar", Passo(&["repasse.fechou"])),
    ("POST", "/repasses/reabrir", Passo(&["repasse.reabriu"])),
    ("POST", "/extrato/arquivos", Passo(&["extrato.trouxe"])),
    ("POST", "/extrato/responder", Passo(&["extrato.ensinou"])),
    ("POST", "/extrato/fechar", Passo(&["caixa.conciliou"])),
    ("POST", "/extrato/repete", Passo(&["extrato.repete", "extrato.nao_repete"])),
    ("PUT", "/extrato/maquininha/combinado", Passo(&["extrato.combinou"])),
    ("POST", "/precos/reajuste", Passo(&["clinica.reajustou_precos"])),
    ("PUT", "/pix", Passo(&["clinica.trocou_pix"])),
    (
        "PUT",
        "/pix/banco",
        Sem("O segredo antigo não volta: ninguém o tem. Troque de novo ou desligue na própria tela."),
    ),
    (
        "POST",
        "/pix/banco/olhar",
        Sem("Só pergunta ao banco. O que ele contar volta como qualquer recebimento."),
    ),
    ("POST", "/pix/banco/desligar", Sem("O segredo antigo não volta: ninguém o tem. Ligue de novo.")),
    ("POST", "/pix/conferir/{id}", Passo(&["pix.conferiu_pix"])),
    ("POST", "/pix/ultimos", Passo(&["caixa.confirmou"])),
    ("PUT", "/metas/{mes}", Passo(&["meta.definiu"])),
];

pub fn area() -> Area {
    Area::nova("financeiro", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

fn ids(p: &Plano, tabela: &str, quais: impl Fn(&Linha) -> bool) -> Vec<Uuid> {
    p.da(tabela).filter(|l| quais(l)).filter_map(|l| l.chave.parse().ok()).collect()
}

fn olha<'a>(tx: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        // Um horário que volta não mexe no dinheiro dele: a prévia diz o que fica.
        let visitas = ids(p, "compromissos", |l| l.nasceu || l.mudou("situacao"));
        let base = p.passos.first();
        let volta = Volta {
            fora: &ids(p, "lancamentos", |_| true),
            desde: base.filter(|_| !p.refaz).map(|b| b.id),
            junto: !p.refaz
                && base
                    .is_some_and(|b| b.alvo == "compromisso" && matches!(&*b.acao, "chegou" | "finalizou")),
        };
        let mut o = Olhar { fica: no_caixa(tx, s, &visitas, volta).await?, ..Olhar::default() };
        if !p.refaz {
            o.volta.extend(somadas(p));
        }
        if p.passos.first().is_some_and(|b| b.alvo == "orcamento" && b.acao == "aprovou") {
            o.volta.push(
                if p.refaz {
                    "O desconto volta a valer."
                } else {
                    "O desconto volta a esperar a aprovação."
                }
                .into(),
            );
        }
        if !p.refaz && p.tem("caixa", "confirmou") {
            let pix: Option<i64> = sqlx::query_scalar(
                "select sum(e.valor)::bigint from pix_entrou e join lancamentos l on l.id = e.lancamento_id \
                 where l.id = any($1) and l.situacao = 'confirmado' and l.pelo_banco and e.situacao = 'baixou'",
            )
            .bind(ids(p, "lancamentos", |_| true))
            .fetch_one(&mut **tx)
            .await?;
            if let Some(v) = pix {
                o.fica.push(format!(
                    "O Pix de {} continua na conta da clínica. Para devolver, use o aplicativo do banco.",
                    brl(v)
                ));
            }
        }
        // Voltar o desconto de uma conta já recebida poria no caixa um dinheiro que não entrou.
        let recebido = p
            .da("lancamentos")
            .find(|l| {
                l.mudou("desconto")
                    && !l.mudou("situacao")
                    && l.atual.as_ref().and_then(|a| a.get("situacao")).is_some_and(|x| x == "confirmado")
            })
            .filter(|_| p.tem("caixa", "deu_desconto") && !p.tem("caixa", "confirmou"));
        if let Some(l) = recebido {
            o.barra = Some(Barra::nova(
                "Este desconto já foi recebido. Desfaça o recebimento antes, ou devolva a diferença.",
                Some(NoLugar::novo("Ver o pagamento", "abrir_lancamento", l.chave.parse().ok())),
            ));
            return Ok(o);
        }
        // O crédito que volta é o mesmo dinheiro, no mesmo dia: o mês fechado continua com a mesma soma.
        if p.passos.len() == 1 && p.tem("caixa", "usou_credito") {
            credito::mesmo_dinheiro(tx, true).await?;
        }
        // O mês fechou depois: abrir um mês inteiro nunca vai de carona num passo pequeno.
        let pediu_o_mes =
            p.passos.first().is_some_and(|b| b.alvo == "repasse" && matches!(&*b.acao, "fechou" | "reabriu"));
        if !p.refaz && !pediu_o_mes && p.tem("repasse", "fechou") {
            o.barra = Some(mes_fechado(p));
            return Ok(o);
        }
        let abre = ids(p, "repasse_fechamentos", |l| !fecha_de_novo(l));
        if !abre.is_empty() {
            let pago: Option<String> = sqlx::query_scalar(
                "select string_agg(d.curto, ', ' order by d.curto) from lancamentos l \
                 join repasse_fechamentos f on f.id = l.repasse_de join profissionais d on d.id = f.profissional_id \
                 where l.repasse_de = any($1) and l.situacao = 'confirmado'",
            )
            .bind(&abre)
            .fetch_one(&mut **tx)
            .await?;
            if let Some(quem) = pago {
                o.barra = Some(Barra::nova(
                    format!(
                        "O repasse de {quem} já foi pago. Volte a confirmação desse pagamento no caixa, ou lance um \
                         ajuste no mês seguinte."
                    ),
                    Some(NoLugar::novo("Lançar um ajuste", "ajustar_repasse", None)),
                ));
                return Ok(o);
            }
        }
        // Fechar de novo com os números velhos só vale se nada entrou no mês depois.
        let fecha = ids(p, "repasse_fechamentos", fecha_de_novo);
        if !fecha.is_empty() {
            let meus: Vec<Uuid> = p.passos.iter().map(|x| x.id).collect();
            // As idas e voltas do próprio passo mexem nas mesmas linhas, e não são novidade no mês.
            let mudou: bool = sqlx::query_scalar(
                "with f as (select mes from repasse_fechamentos where id = any($1)), \
                      novas as (select l.tabela, l.chave from passo_linhas l join passos x on x.id = l.passo_id \
                        where l.tabela in ('producao','repasse_ajustes') \
                          and l.passo_id > (select y from unnest($2) y order by y limit 1) and l.passo_id <> all($2) \
                          and x.desfaz <> all($2) is not false and x.refaz <> all($2) is not false) \
                 select exists (select 1 from novas n join producao d on n.tabela = 'producao' and d.id = n.chave::uuid \
                                join f on f.mes in (d.mes, d.mes_feito)) \
                     or exists (select 1 from novas n join repasse_ajustes a on n.tabela = 'repasse_ajustes' \
                                and a.id = n.chave::uuid join f on f.mes = a.mes)",
            )
            .bind(&fecha)
            .bind(meus)
            .fetch_one(&mut **tx)
            .await?;
            if mudou {
                o.barra = Some(Barra::nova(
                    "O mês mudou depois que foi reaberto. Feche de novo: a conta sai com os números de agora.",
                    Some(NoLugar::novo("Fechar o mês", "fechar_mes", None)),
                ));
            }
        }
        Ok(o)
    })
}

fn mes_fechado(p: &Plano) -> Barra {
    let pago = p
        .da("lancamentos")
        .find(|l| {
            l.v("tipo").is_some_and(|t| t == "entrada") && l.v("situacao").is_some_and(|x| x == "confirmado")
        })
        .and_then(|l| l.chave.parse().ok());
    let lugar = match pago {
        // O mês de quem atendeu fica como está; a devolução desconta no próximo.
        Some(id) => NoLugar::novo("Devolver o dinheiro", "devolver", Some(id)),
        None => NoLugar::novo("Ver o repasse do mês", "reabrir_mes", None),
    };
    Barra::nova(
        "Isto já entrou num repasse fechado. Reabra o mês, ou acerte a diferença no mês seguinte.",
        Some(lugar),
    )
}

/// O recibo que segura os pagamentos deste plano.
async fn recibo_do_plano(tx: &mut Tx, p: &Plano) -> nucleo::Resposta<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "select r from unnest($1::uuid[]) i cross join lateral recibo_deste(i) r where r is not null limit 1",
    )
    .bind(ids(p, "lancamentos", |_| true))
    .fetch_optional(&mut **tx)
    .await?)
}

fn socorre<'a>(tx: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        Ok(match r.regra.as_deref() {
            Some("mes_fechado") => Some(mes_fechado(p)),
            Some("caixa_fechado") => Some(Barra::nova(
                "O caixa deste mês já foi fechado. Cancele pelo Caixa, que o acerto cai no mês aberto, ou reabra o mês.",
                Some(NoLugar::novo("Ver o caixa", "abrir_caixa", None)),
            )),
            Some("em_uso") if r.tabela.as_deref() == Some("pacotes") => Some(Barra::nova(
                "Este pacote já tem sessão feita. Abra o pacote, toque em Parar antes do fim e devolva a diferença.",
                None,
            )),
            Some("em_uso") if r.tabela.as_deref() == Some("extrato_cargas") => Some(Barra::nova(
                "Há linhas deste arquivo que já foram para o caixa. Desfaça o fechamento antes.",
                None,
            )),
            Some("em_uso") if r.tabela.as_deref() == Some("extrato_fechamentos") => Some(Barra::nova(
                "Alguém mudou depois um lançamento que nasceu daqui. Desfaça essa mudança antes, ou cancele só o que está errado.",
                Some(NoLugar::novo("Ver o caixa", "abrir_caixa", None)),
            )),
            Some("ja_devolvido") => Some(Barra::nova(
                "Este dinheiro já foi devolvido, inteiro ou em parte. Desfaça a devolução antes.",
                Some(NoLugar::novo(
                    "Ver o pagamento",
                    "abrir_lancamento",
                    r.detalhe.as_ref().and_then(|d| d.parse().ok()),
                )),
            )),
            Some("tem_recibo") => Some(Barra::nova(
                "Este pagamento tem recibo valendo. Cancele o recibo antes, e o dinheiro fica livre para mudar.",
                Some(NoLugar::novo("Cancelar o recibo", "cancelar_recibo", recibo_do_plano(tx, p).await?)),
            )),
            Some("tem_nota") => Some(Barra::nova(
                "Este pagamento tem nota de serviço. Tire a nota da fila ou cancele antes.",
                Some(NoLugar::novo("Ver a nota", "ver_notas", None)),
            )),
            Some("parcela_do_orcamento") => Some(Barra::nova(
                "Este orçamento já tem outra parcela igual valendo no caixa.",
                Some(NoLugar::novo("Ver o caixa", "abrir_caixa", None)),
            )),
            Some("uma_regra_por_vez") => Some(Barra::nova(
                "Já há outra regra de repasse valendo no lugar desta. Encerre aquela antes.",
                Some(NoLugar::novo("Ver as regras", "ver_regras", None)),
            )),
            Some("procedimento_repetido" | "convenio_repetido") => {
                Some(Barra::nova("Já existe outro com o nome de antes.", None))
            }
            _ => None,
        })
    })
}
