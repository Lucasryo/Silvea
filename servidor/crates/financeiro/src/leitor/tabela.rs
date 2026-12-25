//! CSV e planilha. Cada banco tem o seu desenho: título em cima, saldo no meio, o sinal numa coluna separada, crédito e
//! débito em colunas diferentes. A coluna se descobre pelo nome e, sem nome, pelo que há dentro dela.

use nucleo::Resposta;
use time::Date;

use super::{
    Arquivo, DaConta, Lida, Venda, fim_da_conta, minusculo, nao_li,
    valor::{centavos, dia},
};

/// Até onde o cabeçalho pode estar.
const TITULO_MAX: usize = 40;

type Linha = [String];

#[derive(Debug, Default)]
struct Colunas {
    dia: usize,
    textos: Vec<usize>,
    valor: Option<usize>,
    credito: Option<usize>,
    debito: Option<usize>,
    sinal: Option<usize>,
    saldo: Option<usize>,
}

fn acha(nomes: &[String], serve: impl Fn(&str) -> bool) -> Option<usize> {
    nomes.iter().position(|n| serve(n))
}

fn cabecalho(l: &Linha) -> Option<Colunas> {
    let n: Vec<String> = l.iter().map(|c| minusculo(c).trim().to_owned()).collect();
    let data = |x: &str| x.starts_with("data") || x.starts_with("dt ") || matches!(x, "dia" | "date" | "dt");
    let dia = acha(&n, |x| data(x) && (x.contains("lanc") || x.contains("mov")))
        .or_else(|| acha(&n, |x| data(x) && !x.contains("balancete")))
        .or_else(|| acha(&n, data))?;
    let saldo = acha(&n, |x| x.contains("saldo") || x == "balance");
    let credito = acha(&n, |x| {
        x.starts_with("credito") || x.starts_with("entrada") || x == "valor credito" || x == "credit"
    });
    let debito = acha(&n, |x| {
        x.starts_with("debito") || x.starts_with("saida") || x == "valor debito" || x == "debit"
    });
    let em_dois = credito.is_some() && debito.is_some();
    let valor = acha(&n, |x| {
        (x.starts_with("valor") || x.starts_with("quantia") || x.starts_with("montante") || x == "amount")
            && !x.contains("saldo")
    });
    if !em_dois && valor.is_none() {
        return None;
    }
    let sinal = acha(&n, |x| {
        let x: String = x.chars().filter(|c| !c.is_whitespace()).collect();
        matches!(
            &*x,
            "dc" | "cd"
                | "d-c"
                | "c-d"
                | "debitocredito"
                | "creditodebito"
                | "tipo"
                | "natureza"
                | "tipolancamento"
                | "tipodelancamento"
                | "tipodolancamento"
                | "sinal"
                | "operacao"
                | "entradasaida"
                | "type"
        )
    });
    const TEXTO: [&str; 14] = [
        "historico",
        "descricao",
        "lancamento",
        "detalhe",
        "memo",
        "titulo",
        "title",
        "favorecido",
        "origem",
        "razao",
        "nome",
        "complemento",
        "description",
        "estabelecimento",
    ];
    let textos = (0..n.len())
        .filter(|i| *i != dia && Some(*i) != sinal && Some(*i) != saldo && Some(*i) != valor)
        .filter(|i| !data(&n[*i]) && TEXTO.iter().any(|t| n[*i].contains(t)))
        .collect();
    Some(Colunas {
        dia,
        textos,
        valor: valor.filter(|_| !em_dois),
        credito: credito.filter(|_| em_dois),
        debito: debito.filter(|_| em_dois),
        sinal: sinal.filter(|_| !em_dois),
        saldo,
    })
}

/// Sem cabeçalho: a coluna que é quase toda data, a primeira quase toda de dinheiro e as de letra.
fn no_olho(linhas: &[Vec<String>], hoje: Date) -> Option<Colunas> {
    let amostra: Vec<_> = linhas.iter().take(200).collect();
    let largura = amostra.first()?.len();
    let quantas = |f: &dyn Fn(&str) -> bool, i: usize| {
        amostra.iter().filter(|l| l.get(i).is_some_and(|c| f(c))).count() * 100 / amostra.len()
    };
    let e_dia = |c: &str| dia(c, hoje).is_some();
    let e_dinheiro = |c: &str| centavos(c).is_some() && (c.contains([',', '.', '-', '$']));
    let d = (0..largura).find(|i| quantas(&e_dia, *i) >= 80)?;
    let dinheiro: Vec<usize> = (0..largura).filter(|i| *i != d && quantas(&e_dinheiro, *i) >= 80).collect();
    let valor = *dinheiro.first()?;
    let textos = (0..largura)
        .filter(|i| *i != d && !dinheiro.contains(i))
        .filter(|i| quantas(&|c| c.chars().filter(|x| x.is_alphabetic()).count() > 2, *i) >= 50)
        .collect();
    Some(Colunas {
        dia: d,
        textos,
        valor: Some(valor),
        saldo: dinheiro.get(1).copied(),
        ..Colunas::default()
    })
}

fn celula(l: &Linha, i: Option<usize>) -> &str {
    i.and_then(|i| l.get(i)).map_or("", |c| c.trim())
}

/// O que a coluna separada diz: `Some(true)` saiu.
fn saiu(t: &str) -> Option<bool> {
    let t = minusculo(t);
    let t = t.trim();
    if matches!(t, "d" | "-" | "s")
        || ["deb", "saida", "pagamento", "enviad"].iter().any(|p| t.starts_with(p))
    {
        Some(true)
    } else if matches!(t, "c" | "+" | "e") || ["cred", "entrada", "receb"].iter().any(|p| t.starts_with(p)) {
        Some(false)
    } else {
        None
    }
}

pub fn le(linhas: &[Vec<String>], hoje: Date) -> Resposta<Arquivo> {
    for (i, l) in linhas.iter().take(TITULO_MAX).enumerate() {
        if let Some(c) = colunas_da_venda(l) {
            return Ok(Arquivo::Vendas(vendas(&linhas[i + 1..], &c, hoje)));
        }
        if let Some(c) = cabecalho(l) {
            return Ok(Arquivo::Extrato(vec![extrato(&linhas[..i], &linhas[i + 1..], &c, hoje)]));
        }
    }
    match no_olho(linhas, hoje) {
        Some(c) => Ok(Arquivo::Extrato(vec![extrato(&[], linhas, &c, hoje)])),
        None => Err(nao_li(
            "Não achei as colunas de data e de valor neste arquivo. Se o banco oferecer, baixe o extrato em OFX.",
        )),
    }
}

fn extrato(titulo: &[Vec<String>], linhas: &[Vec<String>], c: &Colunas, hoje: Date) -> DaConta {
    let mut r = DaConta::default();
    do_titulo(titulo, hoje, &mut r);
    // Com sinal na coluna ao lado, o valor vem sem ele. Se algum valor já vem negativo, é ele que manda.
    let ja_tem_sinal = linhas.iter().any(|l| centavos(celula(l, c.valor)).is_some_and(|v| v < 0));
    let mut saldos: Vec<(i64, Date)> = vec![];
    for l in linhas {
        let texto = {
            let mut v: Vec<&str> = vec![];
            for t in c.textos.iter().map(|i| celula(l, Some(*i))) {
                if !t.is_empty() && !v.contains(&t) {
                    v.push(t);
                }
            }
            v.join(" ")
        };
        let valor = if c.valor.is_some() {
            let bruto = celula(l, c.valor);
            centavos(bruto).map(|v| {
                match saiu(celula(l, c.sinal)).filter(|_| !ja_tem_sinal && c.sinal.is_some()) {
                    Some(true) => -v.abs(),
                    Some(false) => v.abs(),
                    None => v,
                }
            })
        } else {
            let entrou = centavos(celula(l, c.credito)).map(i64::abs).filter(|v| *v > 0);
            let foi = centavos(celula(l, c.debito)).map(i64::abs).filter(|v| *v > 0);
            entrou.or(foi.map(|v| -v))
        };
        let Some(d) = dia(celula(l, Some(c.dia)), hoje) else {
            // Descrição que continua na linha de baixo.
            if valor.is_none()
                && !texto.is_empty()
                && !super::e_saldo(&texto)
                && let Some(u) = r.linhas.last_mut()
            {
                u.texto = format!("{} {texto}", u.texto);
            } else if valor.is_some() {
                r.puladas += 1;
            }
            continue;
        };
        let saldo = centavos(celula(l, c.saldo));
        if super::e_saldo(&texto) {
            r.puladas += 1;
            // "Saldo anterior" é de antes do período: só serve quando não há outro.
            if !minusculo(&texto).contains("anterior")
                && let Some(v) = saldo.or(valor)
            {
                saldos.push((v, d));
            }
            continue;
        }
        if let Some(v) = saldo {
            saldos.push((v, d));
        }
        match valor {
            Some(valor) => r.linhas.push(Lida { dia: d, valor, texto }),
            None => r.puladas += 1,
        }
    }
    // Do mais novo para o mais velho, o saldo que vale é o primeiro do dia. Ao contrário, o último.
    let desce = r.linhas.first().zip(r.linhas.last()).is_some_and(|(a, b)| a.dia > b.dia);
    let ultimo = saldos.iter().map(|s| s.1).max();
    let mut do_dia = saldos.iter().filter(|s| Some(s.1) == ultimo);
    r.saldo = if desce { do_dia.next() } else { do_dia.next_back() }.copied();
    r
}

/// O que está escrito acima da tabela: o número da conta e o período.
fn do_titulo(titulo: &[Vec<String>], hoje: Date, r: &mut DaConta) {
    for l in titulo {
        let junto = l.iter().filter(|c| !c.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        let baixo = minusculo(&junto);
        if r.fim.is_none()
            && let Some(i) = baixo.find("conta")
        {
            // Depois da palavra conta: a agência costuma vir antes, na mesma linha.
            r.fim = baixo[i..]
                .split_whitespace()
                .find(|p| p.chars().filter(char::is_ascii_digit).count() >= 3)
                .and_then(fim_da_conta);
        }
        r.cartao |= baixo.contains("fatura") || baixo.contains("cartao de credito");
        let dias: Vec<Date> = junto
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|p| p.contains(['/', '-']))
            .filter_map(|p| dia(p, hoje))
            .collect();
        if r.de.is_none()
            && let [a, b] = dias[..]
            && a <= b
        {
            (r.de, r.ate) = (Some(a), Some(b));
        }
    }
}

#[derive(Debug)]
struct DaVenda {
    dia: usize,
    recebe: Option<usize>,
    bruto: usize,
    liquido: Option<usize>,
    taxa: Option<usize>,
    por_cento: Option<usize>,
    formas: Vec<usize>,
    parcela: Option<usize>,
    situacao: Option<usize>,
}

fn colunas_da_venda(l: &Linha) -> Option<DaVenda> {
    let n: Vec<String> =
        l.iter().map(|c| minusculo(&c.replace('%', " percentual ")).trim().to_owned()).collect();
    let taxa_nome =
        |x: &str| x.contains("taxa") || x.contains("mdr") || x.contains("descont") || x.starts_with("tarifa");
    let liquido = acha(&n, |x| x.contains("liquido"));
    let por_cento = acha(&n, |x| x.contains("percentual"));
    let taxa = acha(&n, |x| taxa_nome(x) && !x.contains("percentual"));
    if liquido.is_none() && taxa.is_none() && por_cento.is_none() {
        return None;
    }
    let bruto = acha(&n, |x| x.contains("bruto"))
        .or_else(|| acha(&n, |x| x.starts_with("valor") && (x.contains("venda") || x.contains("transacao"))))
        .or_else(|| acha(&n, |x| x == "valor"))?;
    let data = |x: &str| x.starts_with("data") || x.starts_with("dt ") || x.starts_with("previsao");
    const CHEGA: [&str; 6] = ["previs", "receb", "pagamento", "credito", "liquida", "deposito"];
    let recebe = acha(&n, |x| data(x) && CHEGA.iter().any(|c| x.contains(c)));
    let dia = acha(&n, |x| data(x) && (x.contains("venda") || x.contains("transacao")))
        .or_else(|| (0..n.len()).find(|i| Some(*i) != recebe && data(&n[*i])))
        .or(recebe)?;
    Some(DaVenda {
        dia,
        recebe,
        bruto,
        liquido,
        taxa,
        por_cento,
        formas: (0..n.len())
            .filter(|i| {
                ["modalidade", "forma", "produto", "tipo", "meio", "metodo"]
                    .iter()
                    .any(|t| n[*i].starts_with(t))
            })
            .collect(),
        parcela: acha(&n, |x| x.contains("parcela") && !x.contains("valor") || x == "plano"),
        situacao: acha(&n, |x| x.starts_with("status") || x.starts_with("situacao")),
    })
}

/// `2 de 3`, `2/3`, `3x`, `3` e "à vista" em (qual, quantas).
fn parcelas(t: &str) -> (i16, i16) {
    let n: Vec<i16> = t
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|p| p.parse().ok())
        .filter(|n| (1..=99).contains(n))
        .collect();
    match n[..] {
        [a, b, ..] if a <= b => (a, b),
        [a, ..] => (1, a),
        [] => (1, 1),
    }
}

fn vendas(linhas: &[Vec<String>], c: &DaVenda, hoje: Date) -> Vec<Venda> {
    let mut r = vec![];
    for l in linhas {
        let foi = minusculo(celula(l, c.situacao));
        if ["cancel", "negad", "recus", "estorn", "desfeit", "nao autor", "expir"]
            .iter()
            .any(|p| foi.contains(p))
        {
            continue;
        }
        let (Some(vendida_em), Some(bruto)) =
            (dia(celula(l, Some(c.dia)), hoje), centavos(celula(l, Some(c.bruto))))
        else {
            continue;
        };
        if bruto <= 0 || vendida_em > hoje {
            continue;
        }
        let taxa = centavos(celula(l, c.taxa))
            .map(i64::abs)
            .or_else(|| centavos(celula(l, c.liquido)).map(|v| bruto - v))
            // Aqui 3,49% chega como 349: centésimos, que é como o sistema conta porcentagem.
            .or_else(|| {
                centavos(celula(l, c.por_cento).trim_end_matches('%'))
                    .map(|p| crate::dinheiro::porcento(bruto, p.clamp(0, crate::dinheiro::CEM)))
            })
            .unwrap_or(0)
            .clamp(0, bruto);
        let como = minusculo(&c.formas.iter().map(|i| celula(l, Some(*i))).collect::<Vec<_>>().join(" "));
        let forma = if como.contains("deb") {
            "debito"
        } else if como.contains("pix") {
            "pix"
        } else {
            "credito"
        };
        // Há relatório que põe "Crédito 3x" na modalidade, sem coluna de parcela.
        let conta = if c.parcela.is_some() { minusculo(celula(l, c.parcela)) } else { como.clone() };
        let (parcela, de) = if forma == "credito" { parcelas(&conta) } else { (1, 1) };
        r.push(Venda {
            vendida_em,
            recebe_em: dia(celula(l, c.recebe), hoje.saturating_add(time::Duration::days(900))),
            bruto,
            taxa,
            forma,
            parcela,
            parcelas: de,
        });
    }
    r
}
