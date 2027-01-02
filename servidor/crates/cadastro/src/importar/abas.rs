//! A planilha com mais de uma aba. Toda aba com gente é lida, e as colunas de todas viram uma lista só; da que ficou de
//! fora, a tela diz o nome e o motivo antes de alguém confirmar.

use nucleo::{Erro, Resposta};
use planilha::{Aba, Numerada};
use serde::{Deserialize, Serialize};

use super::{
    entende::{Achada, campos, junta, limpo, reconhece},
    mudanca::classifica::olha,
};

/// A linha guarda a aba no milhão: 2 000 005 é a linha 5 da terceira aba.
const POR_ABA: i32 = 1_000_000;

/// O que a tela diz de cada aba.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaAba {
    pub nome: String,
    /// Linhas lidas. Zero quando a aba ficou de fora.
    pub linhas: usize,
    /// Por que ficou de fora.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fora: Option<String>,
}

pub struct Junta {
    pub colunas: Vec<Achada>,
    pub linhas: Numerada,
    /// Vazia quando o arquivo é uma lista só.
    pub abas: Vec<DaAba>,
    /// O que estava escrito acima do cabeçalho: nome da clínica, período, aviso. Não é de paciente nenhum.
    pub acima: Vec<String>,
}

pub fn linha_na_aba(n: i32) -> i32 {
    n % POR_ABA
}

/// "linha 5" ou "linha 5 da aba N a Z".
pub fn onde(abas: &[DaAba], n: i32) -> String {
    let linha = linha_na_aba(n);
    usize::try_from(n / POR_ABA)
        .ok()
        .and_then(|i| abas.get(i))
        .map_or_else(|| format!("linha {linha}"), |a| format!("linha {linha} da aba {}", a.nome))
}

/// Por que esta aba não é a lista pedida. `None` quando é.
fn nao_serve(tipo: &str, nome: &str, colunas: &[Achada], amostra: &Numerada) -> Option<String> {
    let achou = |c: &str| colunas.iter().find(|a| a.campo.as_deref() == Some(c));
    let parece = olha("", nome, colunas.iter().map(|c| c.nome.clone()).collect(), amostra).tipo;
    let outra = |t: &str| {
        Some(match t {
            "agenda" => "Parece a lista de horários. Mande este arquivo de novo em Agenda.",
            "procedimentos" => "Parece a tabela de preços. Mande este arquivo de novo em Serviços.",
            "financeiro" => "Parece a lista de pagamentos. Ela entra pelo arquivo do outro sistema.",
            "evolucoes" => "Parece a lista de consultas passadas. Ela entra pelo arquivo do outro sistema.",
            _ => return None,
        })
    };
    if tipo == "pacientes" {
        let Some(n) = achou("nome") else {
            return Some(outra(parece).unwrap_or("Não tem a coluna do nome da pessoa.").into());
        };
        // Sem cabeçalho, nome e sobrenome numa célula não bastam: a capa também tem.
        if n.como.as_deref() == Some("conteudo") && colunas.iter().filter(|c| c.campo.is_some()).count() < 2 {
            return Some("Não parece uma lista de gente.".into());
        }
        return outra(parece).map(str::to_owned);
    }
    campos(tipo)
        .iter()
        .find(|c| c.obrigatorio && achou(c.campo.id).is_none())
        .map(|c| format!("Não tem a coluna {}.", c.campo.nome.to_lowercase()))
}

/// # Errors
/// As do arquivo, quando nenhuma aba abre.
pub fn le(tipo: &str, bytes: &[u8]) -> Resposta<Junta> {
    junta_abas(tipo, planilha::abas(bytes)?)
}

fn junta_abas(tipo: &str, abas: Vec<Aba>) -> Resposta<Junta> {
    // Aba vazia é a "Planilha2" que o Excel cria sozinho: não há o que dizer dela.
    let abas: Vec<Aba> = abas
        .into_iter()
        .filter(|a| !matches!(&a.linhas, Err(Erro::Invalido { codigo, .. }) if *codigo == "planilha_vazia"))
        .collect();
    let varias = abas.len() > 1;
    let mut lidas = vec![];
    let mut ditas: Vec<DaAba> = vec![];
    for (i, a) in abas.into_iter().enumerate() {
        let (fora, lida) = match a.linhas {
            _ if a.escondida => (
                Some("Está escondida no Excel. Se tem gente nela, mostre a aba e mande de novo.".into()),
                None,
            ),
            Ok(t) => {
                let (colunas, linhas, escrito) = reconhece(tipo, t);
                let fora = nao_serve(tipo, &a.nome, &colunas, &linhas).filter(|_| varias);
                (fora, Some((i, colunas, linhas, escrito)))
            }
            Err(Erro::Invalido { mensagem, .. }) => (Some(mensagem), None),
            Err(e) => return Err(e),
        };
        ditas.push(DaAba { nome: a.nome, linhas: 0, fora });
        lidas.extend(lida);
    }
    // Nenhuma serve: vale a primeira que abriu, e a pessoa diz o que é cada coluna.
    if let Some(primeira) = lidas.first().map(|l| l.0)
        && lidas.iter().all(|l| ditas[l.0].fora.is_some())
    {
        ditas[primeira].fora = None;
    }
    let mut j = Junta { colunas: vec![], linhas: vec![], abas: vec![], acima: vec![] };
    for (i, colunas, linhas, escrito) in
        lidas.into_iter().filter(|l| ditas[l.0].fora.is_none()).collect::<Vec<_>>()
    {
        ditas[i].linhas = linhas.len();
        let da_aba = |t: String| if varias { format!("{}: {t}", ditas[i].nome) } else { t };
        j.acima.extend(escrito.into_iter().map(da_aba));
        let para = acomoda(&mut j.colunas, colunas);
        let comeco = i32::try_from(i).unwrap_or(0) * POR_ABA;
        for (n, celulas) in linhas {
            let mut nova = vec![String::new(); j.colunas.len()];
            for (v, k) in celulas.into_iter().zip(&para) {
                nova[*k] = v;
            }
            j.linhas.push((comeco + linha_na_aba(n), nova));
        }
    }
    if j.linhas.len() > planilha::SOLTA.linhas {
        return Err(Erro::invalido(
            "planilha_grande",
            "As abas juntas passam de 20 mil linhas. Divida em partes.",
        ));
    }
    if varias {
        j.abas = ditas;
    }
    Ok(j)
}

/// Põe as colunas desta aba na lista de todas e diz onde cada uma ficou: no mesmo campo, ou na de mesmo nome.
fn acomoda(todas: &mut Vec<Achada>, novas: Vec<Achada>) -> Vec<usize> {
    let mut usadas: Vec<usize> = vec![];
    for c in novas {
        let igual = |t: &Achada| match (&t.campo, &c.campo) {
            (Some(a), Some(b)) => a == b && (!junta(a) || limpo(&t.nome) == limpo(&c.nome)),
            (None, None) => limpo(&t.nome) == limpo(&c.nome),
            _ => false,
        };
        let i = (0..todas.len()).find(|i| !usadas.contains(i) && igual(&todas[*i])).unwrap_or_else(|| {
            todas.push(Achada { exemplos: vec![], cuidado: None, cheias: 0, repetidos: vec![], ..c.clone() });
            todas.len() - 1
        });
        let t = &mut todas[i];
        t.exemplos.extend(c.exemplos);
        t.exemplos.truncate(3);
        t.cuidado = t.cuidado.take().or(c.cuidado);
        t.cheias = t.cheias.saturating_add(c.cheias);
        let novos: Vec<String> = c.repetidos.into_iter().filter(|r| !t.repetidos.contains(r)).collect();
        t.repetidos.extend(novos);
        usadas.push(i);
    }
    usadas
}
