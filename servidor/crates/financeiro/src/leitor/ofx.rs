//! OFX. O antigo é SGML e não fecha as etiquetas; o novo é XML. Aqui os dois são a mesma coisa: etiquetas com um texto
//! depois. Sinal de menor no meio da descrição não quebra nada, porque só conta como etiqueta o que parece uma.

use time::Date;

use super::{DaConta, Lida, fim_da_conta, valor::centavos};

/// Etiqueta de verdade: letras maiúsculas, números e ponto, logo depois do `<`.
fn etiqueta(t: &str) -> Option<(&str, bool, usize)> {
    let r = t.strip_prefix('<')?;
    let (r, fecha) = r.strip_prefix('/').map_or((r, false), |r| (r, true));
    // Só olha até onde um nome vai: procurar o `>` no arquivo inteiro, a cada `<`, levaria horas num arquivo só de `<`.
    if !r.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let fim = r.bytes().take(33).position(|b| b == b'>').filter(|n| *n > 0)?;
    let nome = &r[..fim];
    let certo = nome.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_') && conhecida(nome);
    certo.then_some((nome, fecha, fim + 2 + usize::from(fecha)))
}

/// Dentro da descrição pode vir `<Serviços>` ou `<A>`. As nossas interessam; das outras basta parecerem do formato.
fn conhecida(nome: &str) -> bool {
    let n = nome.to_ascii_uppercase();
    const NOSSAS: [&str; 26] = [
        "OFX",
        "STMTRS",
        "CCSTMTRS",
        "BANKACCTFROM",
        "CCACCTFROM",
        "BANKACCTTO",
        "CCACCTTO",
        "ACCTID",
        "BANKTRANLIST",
        "DTSTART",
        "DTEND",
        "STMTTRN",
        "TRNTYPE",
        "DTPOSTED",
        "TRNAMT",
        "FITID",
        "NAME",
        "MEMO",
        "CHECKNUM",
        "REFNUM",
        "PAYEE",
        "LEDGERBAL",
        "AVAILBAL",
        "BALAMT",
        "DTASOF",
        "PAYEEID",
    ];
    NOSSAS.contains(&n.as_str()) || (nome == n && n.len() >= 3)
}

fn sem_codigo(t: &str) -> String {
    if !t.contains('&') {
        return t.trim().to_owned();
    }
    let mut r = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = resto.find('&') {
        r.push_str(&resto[..i]);
        resto = &resto[i..];
        let fim = resto.bytes().take(9).position(|b| b == b';');
        let troca = fim.and_then(|f| {
            let c = match &resto[1..f] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    let v = n
                        .strip_prefix('x')
                        .map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(v).filter(|c| !c.is_control())?
                }
            };
            Some((c, f + 1))
        });
        match troca {
            Some((c, n)) => {
                r.push(c);
                resto = &resto[n..];
            }
            None => {
                r.push('&');
                resto = &resto[1..];
            }
        }
    }
    r.push_str(resto);
    r.trim().to_owned()
}

#[derive(Default)]
struct Linha {
    tipo: String,
    dia: Option<Date>,
    valor: Option<i64>,
    nome: String,
    memo: String,
}

/// O que não tem sinal e o tipo diz que saiu.
fn saiu(tipo: &str) -> bool {
    matches!(
        tipo,
        "DEBIT"
            | "PAYMENT"
            | "FEE"
            | "SRVCHG"
            | "ATM"
            | "CHECK"
            | "POS"
            | "DIRECTDEBIT"
            | "REPEATPMT"
            | "CASH"
    )
}

pub fn le(t: &str) -> Vec<DaConta> {
    let mut contas: Vec<(DaConta, Vec<Linha>)> = vec![];
    let mut linha: Option<Linha> = None;
    // Onde estamos: dentro de qual saldo, e se a conta que aparece é a dona do extrato.
    let (mut dona, mut saldo) = (false, false);
    let mut resto = t;
    let dia = |t: &str| super::valor::dia(t, Date::MIN);
    while let Some(i) = resto.find('<') {
        resto = &resto[i..];
        let Some((nome, fecha, anda)) = etiqueta(resto) else {
            resto = &resto[1..];
            continue;
        };
        let nome = nome.to_ascii_uppercase();
        resto = &resto[anda..];
        if fecha {
            match nome.as_str() {
                "STMTTRN" => poe(&mut contas, linha.take()),
                "BANKACCTFROM" | "CCACCTFROM" => dona = false,
                "LEDGERBAL" => saldo = false,
                _ => {}
            }
            continue;
        }
        // O texto vai até a próxima etiqueta de verdade.
        let mut fim = 0;
        while let Some(n) = resto[fim..].find('<') {
            fim += n;
            if etiqueta(&resto[fim..]).is_some() {
                break;
            }
            fim += 1;
        }
        let texto = if resto[fim..].starts_with('<') { &resto[..fim] } else { resto };
        let texto = texto.trim();
        match nome.as_str() {
            "STMTRS" | "CCSTMTRS" => {
                poe(&mut contas, linha.take());
                contas.push((DaConta { cartao: nome == "CCSTMTRS", ..DaConta::default() }, vec![]));
            }
            "STMTTRN" => {
                poe(&mut contas, linha.take());
                linha = Some(Linha::default());
            }
            "BANKACCTFROM" | "CCACCTFROM" => dona = linha.is_none(),
            "BANKTRANLIST" => dona = false,
            "LEDGERBAL" => saldo = true,
            "AVAILBAL" => saldo = false,
            _ => {
                if let Some(l) = &mut linha {
                    match nome.as_str() {
                        "TRNTYPE" => l.tipo = texto.to_ascii_uppercase(),
                        "DTPOSTED" => l.dia = dia(texto),
                        "TRNAMT" => l.valor = centavos(texto),
                        "NAME" => l.nome = sem_codigo(texto),
                        "MEMO" => l.memo = sem_codigo(texto),
                        // Sem fechar a última linha, o saldo do fim cairia dentro dela.
                        "BALAMT" | "DTASOF" => poe(&mut contas, linha.take()),
                        _ => {}
                    }
                }
                if linha.is_some() {
                    continue;
                }
                let Some((c, _)) = contas.last_mut() else { continue };
                match nome.as_str() {
                    "ACCTID" if dona => c.fim = fim_da_conta(texto),
                    "DTSTART" => c.de = dia(texto),
                    "DTEND" => c.ate = dia(texto),
                    "BALAMT" if saldo => {
                        c.saldo =
                            centavos(texto).map(|v| (v, c.ate.or(c.saldo.map(|s| s.1)).unwrap_or(Date::MAX)));
                    }
                    "DTASOF" if saldo => {
                        if let (Some(s), Some(d)) = (&mut c.saldo, dia(texto)) {
                            s.1 = d;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    poe(&mut contas, linha.take());
    contas.into_iter().map(|(c, l)| fecha(c, l)).collect()
}

fn poe(contas: &mut Vec<(DaConta, Vec<Linha>)>, l: Option<Linha>) {
    let Some(l) = l else { return };
    // Arquivo mínimo, sem dizer de que conta é.
    if contas.is_empty() {
        contas.push((DaConta::default(), vec![]));
    }
    if let Some(c) = contas.last_mut() {
        c.1.push(l);
    }
}

fn fecha(mut c: DaConta, linhas: Vec<Linha>) -> DaConta {
    let sem_sinal =
        linhas.iter().all(|l| l.valor.is_none_or(|v| v >= 0)) && linhas.iter().any(|l| saiu(&l.tipo));
    for l in linhas {
        let (Some(dia), Some(valor)) = (l.dia, l.valor) else {
            c.puladas += 1;
            continue;
        };
        let texto = if l.nome.is_empty() || l.memo.contains(&l.nome) {
            l.memo
        } else if l.memo.is_empty() || l.nome.contains(&l.memo) {
            l.nome
        } else {
            format!("{} {}", l.nome, l.memo)
        };
        let valor = if sem_sinal && saiu(&l.tipo) { -valor } else { valor };
        c.linhas.push(Lida { dia, valor, texto: texto.split_whitespace().collect::<Vec<_>>().join(" ") });
    }
    c
}
