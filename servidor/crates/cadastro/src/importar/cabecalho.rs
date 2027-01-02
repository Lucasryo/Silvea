//! Onde está o cabeçalho, em uma ou em duas linhas, e o que está escrito acima dele. Relatório começa com o nome da clínica
//! e o período, e muita planilha agrupa: "Dados de saúde" em cima, "Alergia" e "Medicamento" embaixo.

use super::entende::tem_dado;

/// Entre o nome de cima e o de baixo.
pub const SOB: &str = " › ";

pub struct Cabecalho {
    pub nomes: Vec<String>,
    /// Quantas linhas saem do começo da lista, com o cabeçalho.
    pub sai: usize,
    /// O que estava escrito antes dele. Não é de paciente nenhum, e a tela mostra.
    pub acima: Vec<String>,
}

/// O nome de cima, quando há, e o de baixo.
pub fn partes(nome: &str) -> (Option<&str>, &str) {
    nome.split_once(SOB).map_or((None, nome), |(a, b)| (Some(a), b))
}

fn cheia(l: &[String], i: usize) -> bool {
    l.get(i).is_some_and(|v| !v.trim().is_empty())
}
fn cheias(l: &[String]) -> usize {
    (0..l.len()).filter(|i| cheia(l, *i)).count()
}

/// Estas duas linhas são um cabeçalho só? A de baixo preenche vão da de cima, nenhuma tem dado, e a de baixo não é a
/// primeira pessoa: ou ela deixa em branco uma coluna que as outras linhas preenchem, ou sozinha já tem nome de coluna.
fn e_par(
    cima: &[String],
    baixo: &[String],
    depois: &[(i32, Vec<String>)],
    conta: &dyn Fn(&[String]) -> usize,
) -> bool {
    let largura = cima.len().max(baixo.len());
    let (a, b) = (cheias(cima), cheias(baixo));
    // Uma célula só, no começo da linha, é título.
    let e_titulo = a == 1 && cheia(cima, 0);
    let e_dado = |l: &[String]| {
        tem_dado(l)
            || l.iter().any(|v| {
                v.chars().count() > 80
                    || (!v.trim().is_empty() && !v.chars().any(char::is_alphabetic) && v.trim() != "Nº")
            })
    };
    let vao = (0..largura).any(|i| !cheia(cima, i) && cheia(baixo, i));
    // A faixa que dá um nome a cada coluna não deixa vão: aí quem diz é a linha de baixo, com mais nome de coluna que ela.
    let melhor = conta(baixo) >= 2 && conta(baixo) > conta(cima);
    let toda = b > 1 && (0..largura).all(|i| cheia(cima, i));
    if b == 0 || a == 0 || e_titulo || !(vao || toda && melhor) || e_dado(baixo) || e_dado(cima) {
        return false;
    }
    let olha = depois.len().min(20);
    let em_branco = (0..largura).any(|i| {
        cheia(cima, i)
            && !cheia(baixo, i)
            && olha > 0
            && depois[..olha].iter().filter(|l| cheia(&l.1, i)).count() * 10 >= olha * 8
    });
    em_branco && vao || melhor
}

fn junta(cima: &[String], baixo: &[String]) -> Vec<String> {
    let mut faixa = "";
    (0..cima.len().max(baixo.len()))
        .map(|i| {
            let a = cima.get(i).map_or("", |v| v.trim());
            let b = baixo.get(i).map_or("", |v| v.trim());
            if !a.is_empty() {
                // A faixa só se estende para o lado quando tem o que agrupar.
                faixa = if b.is_empty() { "" } else { a };
            }
            match (if a.is_empty() { faixa } else { a }, b) {
                (a, "") => a.to_owned(),
                ("", b) => b.to_owned(),
                (a, b) if a == b => b.to_owned(),
                (a, b) => format!("{a}{SOB}{b}"),
            }
        })
        .collect()
}

/// `onde` é a linha que parece o cabeçalho. `conta` diz quantas células de uma linha têm nome de coluna conhecido.
pub fn monta(t: &[(i32, Vec<String>)], onde: usize, conta: &dyn Fn(&[String]) -> usize) -> Cabecalho {
    let par = |i: usize| i + 1 < t.len() && e_par(&t[i].1, &t[i + 1].1, &t[i + 2..], conta);
    let comeco = if onde > 0 && par(onde - 1) { Some(onde - 1) } else { par(onde).then_some(onde) };
    let (primeira, nomes, sai) = match comeco {
        Some(i) => (i, junta(&t[i].1, &t[i + 1].1), i + 2),
        None => (onde, t[onde].1.clone(), onde + 1),
    };
    let acima = t[..primeira]
        .iter()
        .map(|l| l.1.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" | "))
        .filter(|l| !l.is_empty())
        .collect();
    // Nome de coluna quebrado em duas linhas dentro da célula é um nome só.
    let nomes = nomes.iter().map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    Cabecalho { nomes, sai, acima }
}
