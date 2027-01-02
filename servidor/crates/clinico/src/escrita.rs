//! A alergia escrita em qualquer texto de uma pessoa: evolução, complemento, documento e o que veio de outro sistema.
//! É uma leitura só, a de `relido`, mais a das linhas "nome da coluna: valor". Quem decide é gente: aqui só se aponta.
//! As listas de palavras pedem leitura de profissional.

use std::sync::Arc;

use nucleo::{App, Resposta, Sessao};

use crate::{
    avisos::{com_maiuscula, e_familia, so_o_nome},
    catalogo::{self, Catalogo},
    relido::{DOENCA, Dita, PARENTE, Texto, ditas, frases_com, nega_todas, resumo_da},
    texto::palavras,
};

/// Uma alergia escrita, e onde.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achada {
    pub nome: String,
    /// A frase como está no texto.
    pub trecho: String,
    /// O resumo da frase sem acento nem ponto. A resposta de quem leu vale para ele.
    pub(crate) frase: String,
}

/// O que um texto diz de alergia.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Lido {
    pub achadas: Vec<Achada>,
    /// Diz que não há nenhuma.
    pub nega: bool,
}

/// Lê alergia em texto de fora do prontuário, com o mesmo catálogo da receita.
#[derive(Clone)]
pub struct Leitor(Arc<Catalogo>);

impl Leitor {
    /// Chame antes de abrir a transação: o catálogo pode ir ao banco.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn le(app: &App, s: &Sessao) -> Resposta<Self> {
        Ok(Self(catalogo::do_banco(app, s).await?))
    }

    /// As alergias de um bloco em que cada linha é "nome da coluna: valor". `"Empolou com: dipirona"` dá Dipirona,
    /// `"Alergia a penicilina: S"` dá Penicilina, e `"Alergia a dipirona: N"` não dá nada.
    #[must_use]
    pub fn bloco(&self, texto: &str) -> Vec<Achada> {
        le(texto, true, &self.0).achadas
    }
}

fn sim(v: &[String]) -> bool {
    matches!(
        v.first().map(String::as_str),
        Some("s" | "sim" | "x" | "positivo" | "positiva" | "tem" | "true" | "verdadeiro")
    )
}
fn nao(v: &[String]) -> bool {
    v.first().is_none_or(|w| {
        matches!(
            w.as_str(),
            "n" | "nao"
                | "nega"
                | "negou"
                | "nenhuma"
                | "nenhum"
                | "nada"
                | "sem"
                | "negativo"
                | "negativa"
                | "ausente"
                | "ausentes"
                | "false"
                | "falso"
                | "0"
                | "desconhece"
                | "desconhecida"
                | "ignora"
                | "nkda"
                | "nka"
                | "nunca"
        )
    })
}

/// Como o nome da coluna fala de alergia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coluna {
    /// Diz alergia: o que vem nela é alergia, mesmo de nome desconhecido.
    Alergia,
    /// Diz uma reação: vale com nome de remédio, ou do que costuma dar alergia.
    Reacao,
    /// Diz que não pode, sem dizer por quê: só vale com nome de remédio.
    Proibe,
    /// O nome da coluna é o do remédio: "Penicilina?".
    Nome,
}

fn coluna(l: &[String], pergunta: bool, bloco: bool) -> Option<Coluna> {
    let tem = |x: &[&str]| l.iter().any(|w| x.iter().any(|c| w.starts_with(c)));
    let junto =
        |a: &str, b: &[&str]| l.windows(2).any(|w| w[0] == a && b.iter().any(|c| w[1].starts_with(c)));
    let outra_coisa = [
        "teste",
        "exame",
        "painel",
        "vacina",
        "tratamento",
        "conduta",
        "orienta",
        "risco",
        "sinais",
        "alergist",
        "alergolog",
    ];
    if l.is_empty()
        || l.len() > 12
        || tem(&outra_coisa)
        || l.iter().any(|w| PARENTE.contains(&w.as_str()) || DOENCA.contains(&w.as_str()))
    {
        return None;
    }
    if tem(&["alerg", "allerg", "hipersens"]) {
        return Some(Coluna::Alergia);
    }
    if tem(&["anafil", "choque", "reaca", "reaco", "reage", "reagiu", "empol", "inchou", "intoler", "sensiv"])
        || junto("problema", &["com"])
        || junto("problemas", &["com"])
        || junto("passou", &["mal"])
        || junto("passa", &["mal"])
        || junto("ci", &["med"])
    {
        return Some(Coluna::Reacao);
    }
    if !bloco {
        return None;
    }
    if tem(&["contraindic", "proibid", "sensibil", "evit"])
        || junto("nao", &["pode", "tomar", "usar", "tolera", "dar"])
    {
        return Some(Coluna::Proibe);
    }
    (pergunta && e_familia(&l.join(" "))).then_some(Coluna::Nome)
}

/// Nome de coluna comprido não é nome de coluna: é frase com dois-pontos no meio.
const MAIOR_COLUNA: usize = 90;

/// As alergias de "nome da coluna: valor", ou nada quando a linha não é disso. Lista vazia diz que é, e que não há alergia.
fn da_linha(linha: &str, bloco: bool, c: &Catalogo) -> Option<Lido> {
    let (nome, valor) = linha.split_once(':')?;
    if nome.len() > MAIOR_COLUNA || valor.trim().is_empty() || nome.contains(['.', ';']) {
        return None;
    }
    // "Dados de saúde, Alergia a penicilina" e "Dados de saúde › Penicilina?": o título de cima vem antes do sinal, e o
    // nome da coluna é o que vem depois dele.
    let nome = nome.rsplit([',', '\u{203a}', '>', '|']).next().unwrap_or(nome).trim().trim_end_matches('?');
    let (l, v) = (palavras(nome), palavras(valor));
    let jeito = coluna(&l, linha[..linha.find(':')?].contains('?'), bloco)?;
    let le = |t: &str| ditas(&Texto::novo(t), c);
    let no_nome = match jeito {
        Coluna::Nome => le(&format!("Alergia a {nome}")),
        _ => le(nome),
    };
    let mut achadas = vec![];
    if !nao(&v) || v.len() > 1 {
        if !no_nome.is_empty() && !nao(&v) {
            achadas = no_nome;
        } else if no_nome.is_empty() && jeito != Coluna::Nome {
            // "Sim, dipirona": o sim não é nome.
            let valor = valor.trim();
            let valor =
                if sim(&v) { valor.split_once([',', '-', ':', '(', ' ']).map_or("", |x| x.1) } else { valor };
            achadas = le(valor);
            if achadas.is_empty() && !nao(&v) && !palavras(valor).is_empty() {
                achadas = match jeito {
                    Coluna::Alergia => le(&format!("Alergias: {}", valor.trim())),
                    _ => valor
                        .split([',', ';', '/', '+'])
                        .flat_map(|v| v.split(" e "))
                        .flat_map(|v| {
                            let l = le(&format!("Alergia com {}", v.trim()));
                            let coisa =
                                (l.is_empty() && jeito == Coluna::Reacao).then(|| so_o_nome(v, c)).flatten();
                            l.into_iter().chain(coisa.map(|nome| Dita {
                                nome,
                                frase: String::new(),
                                trecho: String::new(),
                            }))
                        })
                        .collect(),
                };
            }
        }
    }
    let inteira = linha.trim();
    let trecho = match inteira.char_indices().nth(160) {
        Some((n, _)) => format!("{} ...", &inteira[..n]),
        None => inteira.to_owned(),
    };
    Some(Lido {
        nega: achadas.is_empty() && jeito == Coluna::Alergia && nao(&v) && !v.is_empty(),
        achadas: achadas
            .into_iter()
            .map(|d| {
                // A mesma frase que se guarda quando alguém responde, e é ela que se compara depois.
                let frase = frases_com(linha, &d.nome)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| palavras(linha).join(" "));
                Achada { nome: com_maiuscula(&d.nome), trecho: trecho.clone(), frase: resumo_da(&frase) }
            })
            .collect(),
    })
}

/// `bloco`: o texto é de colunas, e o nome de remédio com interrogação também é pergunta de alergia.
pub(crate) fn le(texto: &str, bloco: bool, c: &Catalogo) -> Lido {
    let mut lido = Lido::default();
    let mut resto = String::with_capacity(texto.len());
    for linha in texto.split('\n') {
        // A linha de coluna sai do texto corrido: "Alergia a dipirona: N" lida como frase diria o contrário.
        match da_linha(linha, bloco, c) {
            Some(l) => {
                lido.achadas.extend(l.achadas);
                lido.nega |= l.nega;
            }
            None => resto.push_str(linha),
        }
        resto.push('\n');
    }
    let t = Texto::novo(&resto);
    lido.achadas.extend(ditas(&t, c).into_iter().map(|d| Achada {
        nome: d.nome,
        trecho: d.trecho,
        frase: resumo_da(&d.frase),
    }));
    lido.nega = lido.achadas.is_empty() && (lido.nega || nega_todas(&t));
    lido
}

#[cfg(test)]
mod testes {
    use super::*;

    fn nomes(t: &str) -> Vec<String> {
        le(t, true, &crate::avisos::testes::de_verdade()).achadas.into_iter().map(|a| a.nome).collect()
    }

    /// Como a planilha de outro sistema chega: o nome da coluna faz parte do que se diz.
    #[test]
    fn o_nome_da_coluna_se_le_com_o_valor() {
        for (t, quais) in [
            ("Empolou com: dipirona", &["Dipirona"][..]),
            ("Alergia a penicilina: S", &["Penicilina"]),
            (
                "Dados de saúde, Alergia a penicilina: S\nDados de saúde, Alergia a dipirona: N\nAlergia a látex: N",
                &["Penicilina"],
            ),
            ("Choque c/: contraste", &["Contraste"]),
            ("Dados de saúde \u{203a} Alergia a penicilina: S", &["Penicilina"]),
            ("Saúde \u{203a} Penicilina?: sim", &["Penicilina"]),
            ("Saúde | Empolou com: dipirona", &["Dipirona"]),
            ("Penicilina?: sim", &["Penicilina"]),
            ("Penicilina?: não", &[]),
            ("Losartana?: sim", &[]),
            ("Sensível a: AAS", &["AAS"]),
            ("CI medicamentosa: sulfa", &["Sulfa"]),
            ("Inchou com: AAS e dipirona", &["AAS", "Dipirona"]),
            ("Problema com remédio: Bactrim", &["Bactrim"]),
            ("Não pode tomar: novalgina", &["Novalgina"]),
            ("ALERGIAS: DIPIRONA", &["DIPIRONA"]),
            ("Alergias: penicilina e AAS", &["Penicilina", "AAS"]),
            ("Alergia: Sim, dipirona", &["Dipirona"]),
            ("Tem alergia?: sim - dipirona", &["Dipirona"]),
            ("Alergia: teve urticária com amoxicilina", &["Amoxicilina"]),
            ("Alergia: fulanol", &["Fulanol"]),
            ("Alergia a penicilina: desde criança", &["Penicilina"]),
            ("Alergias: nega", &[]),
            ("Alergias: não", &[]),
            ("Alergias: não; mas empolou com AAS", &["AAS"]),
            ("Alergia na família: dipirona", &[]),
            ("Rinite alérgica: sim, usa dipirona", &[]),
            ("Sensibilidade: preservada", &[]),
            ("Reação: pupilas normais", &[]),
            ("Evitar: esforço, sol", &[]),
            ("Medicamentos em uso: losartana, dipirona", &[]),
            ("Tem alergia?: Sim", &[]),
            ("Profissão: professora\nEmpolou com: novalgina\nConvênio: Unimed", &["Novalgina"]),
        ] {
            assert_eq!(nomes(t), quais, "{t}");
        }
    }

    #[test]
    fn a_negacao_de_todas_se_reconhece() {
        let c = crate::avisos::testes::de_verdade();
        for t in [
            "Nega alergias.",
            "Dor lombar. Sem alergias medicamentosas.",
            "Alergias: nenhuma",
            "NKDA",
            "Nega tabagismo e alergias",
            "ALERGIAS: NEGA",
        ] {
            assert!(le(t, false, &c).nega, "{t}");
        }
        for t in [
            "Nega alergia a dipirona",
            "Dor de garganta",
            "Alergia a dipirona. Nega outras alergias.",
            "Rinite alérgica",
            "Mãe sem alergias",
            "Nega alergias, exceto dipirona",
        ] {
            assert!(!le(t, false, &c).nega, "{t}");
        }
    }

    /// O que se mostra é a frase da pessoa, com as letras dela.
    #[test]
    fn a_frase_vem_como_foi_escrita() {
        let c = crate::avisos::testes::de_verdade();
        let l = le("PA 130x80.\nRefere alergia à Dipirona, desde menina. Retorno.", false, &c);
        assert_eq!(l.achadas[0].trecho, "Refere alergia à Dipirona, desde menina");
    }

    #[test]
    fn texto_estranho_nao_derruba_a_leitura() {
        let c = crate::avisos::testes::de_verdade();
        for t in [
            "",
            ":",
            "alergia:",
            "alergia: ",
            ":dipirona",
            "?:?",
            "Alergia:ç",
            "alergia: sim",
            "alergia: x",
            "alergia: -",
            "a:b:c",
            "Alergia,: S,",
        ] {
            let _ = (le(t, true, &c), le(t, false, &c));
        }
    }

    /// Texto sem ponto nem linha, do tamanho que a importação aceita, não prende a máquina.
    #[test]
    fn texto_enorme_sem_ponto_termina() {
        let c = crate::avisos::testes::de_verdade();
        let t = "paciente refere dor com dipirona e alergia ".repeat(9000);
        let agora = std::time::Instant::now();
        let _ = le(&t, true, &c);
        assert!(agora.elapsed().as_secs() < 20, "{:?}", agora.elapsed());
    }
}
