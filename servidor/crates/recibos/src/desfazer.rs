//! Como recibo e nota voltam atrás. Recibo dado e nota emitida já estão na mão de outra pessoa: não se desfazem, se
//! cancelam, e o papel novo diz qual ele troca. Até sair daqui, tudo volta.

use nucleo::{
    Permissao::{self, ConfigurarFaturamento, EditarFinanceiro},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Forte, Leve},
        Plano,
        Rota::{self, Passo},
        Tabela, Tipo,
    },
};
use serde_json::Value;
use uuid::Uuid;

const DINHEIRO: &[Permissao] = &[EditarFinanceiro];
const BALCAO: &[Permissao] = &[EditarFinanceiro, Permissao::ReceberNoBalcao];

const ACOES: &[Acao] = &[
    Acao::nova("recibo", "emitiu", "Recibo dado", Forte, BALCAO).nao(
        "O recibo já pode estar com a pessoa. Cancele, e se preciso refaça na mesma hora: o número antigo fica na lista, \
         dizendo que não vale.",
        "Cancelar o recibo",
        "cancelar_recibo",
    ),
    Acao::nova("recibo", "cancelou", "Recibo cancelado", Forte, DINHEIRO).nao(
        "Recibo cancelado não volta a valer. Dê outro para o mesmo pagamento.",
        "Dar outro recibo",
        "dar_recibo",
    ),
    Acao::nova("nota", "criou", "Nota começada", Leve, DINHEIRO),
    Acao::nova("nota", "mudou", "Nota mudada", Leve, DINHEIRO),
    Acao::nova("nota", "enfileirou", "Nota na fila", Forte, DINHEIRO)
        .fica(&["O número continua com esta nota, para quando ela sair."]),
    Acao::nova("nota", "recolheu", "Nota tirada da fila", Leve, DINHEIRO).nao(
        "Para a nota voltar à fila, mande emitir de novo.",
        "Emitir a nota",
        "emitir_nota",
    ),
    Acao::nova("nota", "descartou", "Nota descartada", Leve, DINHEIRO),
    Acao::nova("nota", "cancelou", "Nota cancelada", Forte, DINHEIRO).nao(
        "O governo já cancelou esta nota. Faça outra para o mesmo pagamento.",
        "Fazer outra nota",
        "fazer_nota",
    ),
    Acao::nova("receita_saude", "lancou", "Marcado como lançado no Receita Saúde", Leve, BALCAO)
        .fica(&["O que foi lançado na Receita continua lá. Para tirar, cancele no aplicativo dela, em até dez dias."]),
    Acao::nova("receita_saude", "tirou", "Marca do Receita Saúde tirada", Leve, BALCAO),
    Acao::nova("caixa", "disse_quem_atendeu", "Quem atendeu num pagamento", Leve, BALCAO)
        .fica(&["O recibo que já saiu não muda: cancele e faça outro."]),
    Acao::nova("nota", "configurou", "Configuração da nota", Leve, &[ConfigurarFaturamento]),
];

const DA_NOTA: Tipo = Tipo::Palavra(&[
    ("rascunho", "rascunho"),
    ("na_fila", "na fila"),
    ("emitida", "emitida"),
    ("recusada", "recusada"),
    ("cancelada", "cancelada"),
    ("substituida", "trocada"),
]);

const ONDE: Tipo =
    Tipo::Palavra(&[("clinica", "na clínica"), ("fora", "fora da clínica"), ("distancia", "à distância")]);

const TABELAS: &[Tabela] = &[
    Tabela::nova("recibos", "o recibo", &[("cancelado_em", "", Tipo::Calado)]),
    Tabela::nova(
        "notas",
        "a nota",
        &[
            ("situacao", "a situação", DA_NOTA),
            ("descricao", "a descrição", Tipo::Texto),
            ("competencia", "o dia do serviço", Tipo::Dia),
            ("valor", "o valor", Tipo::Reais),
            ("tomador", "quem recebe a nota", Tipo::Calado),
            ("onde", "onde foi o atendimento", ONDE),
            ("iss_retido", "o ISS retido pela empresa", Tipo::SimNao),
            ("cancelada_em", "", Tipo::Calado),
            ("cancelada_motivo", "", Tipo::Calado),
        ],
    )
    .frase(da_nota),
    Tabela::nova("receita_saude_marcas", "a marca do Receita Saúde", &[]).frase(da_marca),
    Tabela::nova("nota_lancamentos", "o pagamento da nota", &[]).frase(calada),
    Tabela::nova(
        "nota_config",
        "a configuração da nota",
        &[
            ("serie", "a série", Tipo::Texto),
            ("servico", "o serviço", Tipo::Texto),
            ("descricao", "a descrição", Tipo::Texto),
            ("leva_inscricao", "levar a inscrição municipal", Tipo::SimNao),
            ("ibscbs_regular", "pagar IBS e CBS fora do Simples", Tipo::SimNao),
            ("iss_retido_empresa", "empresa retém o ISS", Tipo::SimNao),
            ("nbs", "a classificação do IBS e da CBS", Tipo::Texto),
            ("classe", "o código da classificação", Tipo::Texto),
            ("classe_por", "", Tipo::Calado),
            ("classe_em", "", Tipo::Calado),
        ],
    ),
];

fn da_marca(l: &Linha, n: &Nomes) -> Option<String> {
    let valor = n.escreve(Tipo::Reais, l.v("valor"));
    Some(if l.nasceu {
        format!("O pagamento de {valor} volta a faltar no Receita Saúde.")
    } else if l.sumiu {
        format!(
            "O pagamento de {} volta a contar como lançado.",
            n.escreve(Tipo::Reais, l.antes.get("valor"))
        )
    } else {
        "A marca volta a ser a de antes.".into()
    })
}

fn calada(_: &Linha, _: &Nomes) -> Option<String> {
    Some(String::new())
}

fn da_nota(l: &Linha, n: &Nomes) -> Option<String> {
    let valor = n.escreve(Tipo::Reais, l.v("valor"));
    if l.nasceu {
        return Some(format!("O rascunho da nota de {valor} some."));
    }
    if l.mudou("situacao") {
        return Some(format!(
            "A nota de {valor} volta de {} para {}.",
            n.escreve(DA_NOTA, l.depois.get("situacao")),
            n.escreve(DA_NOTA, l.antes.get("situacao"))
        ));
    }
    l.mudou("tomador").then(|| {
        let nome =
            |v: Option<&Value>| v.and_then(|t| t["nome"].as_str()).unwrap_or("quem estava antes").to_owned();
        format!("A nota de {valor} volta a ser para {}.", nome(l.antes.get("tomador")))
    })
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/recibos", Passo(&["recibo.emitiu"])),
    ("POST", "/recibos/{id}/cancelar", Passo(&["recibo.cancelou"])),
    ("PUT", "/pagamentos/{id}/quem-atendeu", Passo(&["caixa.disse_quem_atendeu"])),
    ("POST", "/receita-saude", Passo(&["receita_saude.lancou"])),
    ("POST", "/receita-saude/desmarcar", Passo(&["receita_saude.tirou"])),
    ("POST", "/notas", Passo(&["nota.criou"])),
    ("PUT", "/notas/configuracao", Passo(&["nota.configurou"])),
    ("PUT", "/notas/{id}", Passo(&["nota.mudou"])),
    ("POST", "/notas/{id}/emitir", Passo(&["nota.enfileirou"])),
    ("POST", "/notas/{id}/recolher", Passo(&["nota.recolheu"])),
    ("POST", "/notas/{id}/cancelar", Passo(&["nota.descartou", "nota.cancelou"])),
    ("POST", "/notas/{id}/substituir", Passo(&["nota.criou"])),
];

pub fn area() -> Area {
    Area::nova("recibos", ACOES, TABELAS, ROTAS).olha(olha)
}

/// O caminho de volta da nota só existe daqui de dentro. O que já saiu, ou o que precisa de arquivo novo, tem outro
/// botão, e a barra diz qual.
fn olha<'a>(tx: &'a mut Tx, _: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let mut o = Olhar::default();
        for l in p.da("notas") {
            let Ok(id) = l.chave.parse::<Uuid>() else { continue };
            let n: Option<(String, bool, bool)> =
                sqlx::query_as("select situacao, incerta, numero is not null from notas where id = $1")
                    .bind(id)
                    .fetch_optional(&mut **tx)
                    .await?;
            let Some((agora, incerta, com_numero)) = n else { continue };
            let volta_para = l.antes.get("situacao").and_then(Value::as_str);
            o.barra = barra(&agora, incerta, l.nasceu && com_numero, volta_para, id);
            if o.barra.is_some() {
                break;
            }
        }
        Ok(o)
    })
}

fn barra(agora: &str, incerta: bool, numerada: bool, volta_para: Option<&str>, id: Uuid) -> Option<Barra> {
    let com = |texto: &str, rotulo: &str, acao: &str| {
        Some(Barra::nova(texto, Some(NoLugar::novo(rotulo, acao, Some(id)))))
    };
    match agora {
        _ if incerta => Some(Barra::nova(
            "A nota já foi mandada, e o governo ainda não respondeu. Espere a resposta dele.",
            None,
        )),
        "emitida" | "substituida" => com(
            "O governo já emitiu esta nota. Cancele, ou troque por outra.",
            "Cancelar a nota",
            "cancelar_nota",
        ),
        "cancelada" if volta_para == Some("na_fila") => com(
            "A nota foi descartada quando já estava na fila. Faça outra para o mesmo pagamento.",
            "Fazer outra nota",
            "fazer_nota",
        ),
        _ if volta_para == Some("na_fila") => {
            com("Para a nota voltar à fila, mande emitir de novo.", "Emitir a nota", "emitir_nota")
        }
        "recusada" if volta_para == Some("rascunho") => com(
            "O governo recusou esta nota. Corrija e mande emitir de novo, ou descarte.",
            "Corrigir a nota",
            "corrigir_nota",
        ),
        "na_fila" if volta_para.is_none() => {
            com("A nota está na fila. Tire de lá antes.", "Tirar da fila", "recolher_nota")
        }
        _ if numerada => com(
            "Esta nota já tem número. Descarte, e o número dela não vai para outra.",
            "Descartar a nota",
            "cancelar_nota",
        ),
        _ => None,
    }
}
