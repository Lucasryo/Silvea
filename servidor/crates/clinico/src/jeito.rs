//! De onde sai a frase do papel, e a que trecho da evolução o item está preso. Ou a frase é da pessoa, letra por letra,
//! ou é montada pelos campos que ela tocou. Nunca as duas, e a leitura nunca escreve: ela só confere e conta a caixa.

use nucleo::Erro;
use serde::Serialize;

use crate::{
    avisos::{Item, Jeito},
    catalogo::Folha,
    cobre::Texto,
    farmacia,
    gramatica::{self, CONTAVEIS, Lido},
    papel,
};

/// "40 mg por dia" é quanto, e não quantos comprimidos.
fn e_peso(l: &Lido) -> bool {
    matches!(l.unidade, Some("mg" | "mcg" | "g"))
}

/// Quanto a caixa precisa ter. Só do que se conta inteiro e com prazo: gota e jato ninguém compra por número.
#[must_use]
pub fn conta(i: &Item, l: &Lido) -> Option<f64> {
    if !CONTAVEIS.contains(&i.unidade.to_lowercase().as_str()) {
        return None;
    }
    let por_dia = match i.jeito {
        Some(Jeito::Texto) if e_peso(l) || !l.inteira => return None,
        // "Azitromicina 500 mg 1x ao dia": o nome já diz o tamanho de cada um.
        Some(Jeito::Texto)
            if l.doses.is_empty() && i.unidade != "ml" && i.nome.contains(|c: char| c.is_ascii_digit()) =>
        {
            f64::from(l.vezes?)
        }
        Some(Jeito::Texto) => l.por_dia?,
        _ => i.dose? * f64::from(i.vezes?),
    };
    let dias = if l.inteira && i.jeito == Some(Jeito::Texto) { l.prazos.first().copied()? } else { i.dias? };
    Some((por_dia * f64::from(dias) - 0.001).ceil()).filter(|v| (1.0..=2000.0).contains(v))
}

/// Assenta o item num dos dois jeitos e refaz o que é do servidor. Repetir não muda nada.
pub fn assenta(i: &mut Item) {
    let l = gramatica::le(&i.instrucao);
    let tocou = i.dose.is_some() || i.vezes.is_some() || i.dias.is_some();
    let diz = !(l.doses.is_empty() && l.ritmos.is_empty() && l.prazos.is_empty() && !l.certos_dias);
    // Quem manda os dois sem dizer o jeito: a dose que só está no campo não pode sumir do papel.
    let so_no_campo = i.dose.is_some() && l.doses.is_empty();
    let campos = i.instrucao.is_empty() || so_no_campo || (tocou && !diz);
    let jeito = i.jeito.unwrap_or(if campos { Jeito::Campos } else { Jeito::Texto });
    i.jeito = Some(jeito);
    if jeito == Jeito::Texto {
        if let Some(u) = l.unidade.filter(|_| !e_peso(&l)) {
            u.clone_into(&mut i.unidade);
        }
        // Campo de item do texto serve para conferir: o que a leitura não entendeu inteiro fica vazio.
        i.dose = l.dose.filter(|d| *d <= 1000.0 && !e_peso(&l));
        (i.vezes, i.dias, i.se_precisar, i.continuo) =
            (l.vezes, l.dias.filter(|d| *d <= 365), l.se_precisar, l.continuo);
    }
    if i.unidade.is_empty() {
        gramatica::unidade_do_nome(&i.nome).clone_into(&mut i.unidade);
    }
    if i.quantidade.is_none() {
        let dito = l.total.filter(|_| jeito == Jeito::Texto);
        #[expect(clippy::cast_possible_truncation, reason = "a conta já ficou entre 1 e 2000")]
        let conta = || conta(i, &l).map(|v| v as i32);
        i.quantidade = dito.or_else(conta);
    }
    i.no_papel = if jeito == Jeito::Campos { papel::monta(i) } else { String::new() };
}

/// O que falta para o papel valer. Só o que a norma exige, ou sem o que a frase não se entende.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Falta {
    pub item: usize,
    pub oque: &'static str,
    pub texto: String,
}

impl Falta {
    /// A mesma falta, na resposta de quem tentou assinar.
    #[must_use]
    pub fn erro(&self) -> Erro {
        let codigo = match self.oque {
            "total" => "falta_quantidade",
            "unidade" => "falta_unidade",
            "tipo" => "falta_tipo",
            "talonario" => "falta_talonario",
            _ => "falta_como_tomar",
        };
        Erro::invalido(codigo, format!("Item {}: {}", self.item + 1, self.texto))
    }
}

/// `sem_tipo`: ninguém conhece o nome, e a pessoa ainda não disse em que folha ele sai.
#[must_use]
pub fn falta(item: usize, i: &Item, sem_tipo: bool) -> Option<Falta> {
    let l = gramatica::le(&i.instrucao);
    let campos = i.jeito == Some(Jeito::Campos);
    let passa = i.unidade == "aplicação";
    // Antimicrobiano: RDC 471/2021. Controlado: Portaria 344/1998. Retido: RDC 973/2025.
    let pede_total = i.folha != Folha::Simples || farmacia::retido(&i.nome);
    let (oque, texto) = if !campos && i.instrucao.is_empty() {
        ("como", "diga como tomar.")
    } else if campos && i.dose.is_none() && !passa {
        ("dose", "diga quanto tomar.")
    } else if campos && i.vezes.is_none() && !i.se_precisar {
        ("vezes", "diga quantas vezes por dia.")
    } else if i.unidade.is_empty()
        && (i.quantidade.is_some() || l.sem_unidade || (campos && i.dose.is_some()))
    {
        ("unidade", "diga a unidade, como comprimido, gota ou mL.")
    } else if sem_tipo {
        ("tipo", "não conheço este nome. Diga se é receita simples, antibiótico ou controlado.")
    } else if pede_total && i.quantidade.is_none() && !l.embalagem {
        ("total", "esta receita fica na farmácia e precisa da quantidade. Diga quantos entregar.")
    } else if i.pede_notificacao() && i.talonario.is_none() {
        (
            "talonario",
            "este remédio pede notificação. Preencha o talonário à mão e escreva aqui o número dele.",
        )
    } else {
        return None;
    };
    Some(Falta { item, oque, texto: texto.into() })
}

/* ---------- preso ao trecho ---------- */

/// Espaço a mais e quebra de linha do editor não são mudança.
fn corrido(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for l in t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()) {
        if !s.is_empty() {
            s.push('\n');
        }
        s.push_str(&l);
    }
    s
}

/// A frase inteira ainda está no texto, sem nada posto antes nem depois dela?
fn esta_em(trecho: &str, texto: &str) -> bool {
    let acaba = |c: char| matches!(c, '.' | ';' | '!' | '?' | '\n');
    texto.match_indices(trecho).any(|(n, _)| {
        let (antes, depois) =
            (texto[..n].trim_end_matches(' '), texto[n + trecho.len()..].trim_start_matches(' '));
        let marca = antes
            .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '-' | '•' | '*' | ')' | ' ' | '.'));
        (antes.is_empty()
            || antes.ends_with(acaba)
            || antes.ends_with(':')
            || marca.is_empty()
            || marca.ends_with('\n'))
            && (depois.is_empty() || depois.starts_with(acaba) || trecho.ends_with(acaba))
    })
}

/// Posições dos itens cuja frase mudou ou sumiu da evolução. `texto` vazio é receita sem consulta.
#[must_use]
pub fn soltos(itens: &[Item], texto: &str) -> Vec<usize> {
    if itens.iter().all(|i| i.trecho.is_empty()) {
        return vec![];
    }
    let (cortado, texto) = (Texto::novo(texto, None), corrido(texto));
    // O pedaço cortado por aqui começa e acaba num corte, e não numa frase inteira. Nos dois casos, o que se escreveu
    // depois e é do mesmo remédio solta o item: "Suspender se…" não some do papel calado.
    let solto = |i: &Item| {
        let t = corrido(&i.trecho);
        !t.is_empty() && !cortado.preso(&i.trecho) && (!esta_em(&t, &texto) || cortado.mais_que(&i.trecho))
    };
    itens.iter().enumerate().filter(|(_, i)| solto(i)).map(|(n, _)| n).collect()
}

/// A receita não diz mais o que a consulta diz: quem escolhe qual vale é a pessoa.
#[must_use]
pub fn solta(nome: &str) -> Erro {
    Erro::conflito(
        "receita_mudou",
        format!(
            "O texto da consulta mudou depois que {nome} foi para a receita. Escolha qual dos dois vale."
        ),
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::avisos::{arruma, posologia, testes::de_verdade};

    /// As frases escritas com a resposta certa ao lado: `nome força @total`, `@-` quando a frase não dá total, `?` quando
    /// calar também serve, e `!` quando a conta tem de avisar.
    const FRASES: &str = include_str!("../tests/evolucoes/frases.tsv");

    fn item(nome: &str, instrucao: &str) -> Item {
        Item { nome: nome.into(), instrucao: instrucao.into(), jeito: Some(Jeito::Texto), ..Item::default() }
    }

    /// Cada frase de um remédio só, com o que a resposta diz: nome, jeito de tomar, total e se tem de avisar.
    fn de_um_so() -> Vec<(String, String, String, bool)> {
        FRASES
            .lines()
            .filter_map(|l| {
                let (frase, certo) = l.split_once('\t')?;
                if certo.starts_with("nada") || certo.contains('|') || frase.contains("\\n") {
                    return None;
                }
                let (nome, resto) = certo.split_once(" @")?;
                let (_, forca) = nome.rsplit_once(' ')?;
                // O jeito de tomar começa depois da força.
                let (_, depois) = frase.split_once(&format!(" {forca}"))?;
                let depois =
                    depois.trim_start_matches(|c: char| c.is_alphabetic() || matches!(c, '/' | ' ' | ','));
                let fim = frase.len() - depois.len();
                // Devolve a palavra que a limpeza comeu, se não era a unidade da força.
                let unidade = ["mg", "mcg", "g", "UI", "ui", "%"];
                let comeu = &frase[frase.find(&format!(" {forca}"))? + forca.len() + 1..fim];
                let volta = comeu.trim_start();
                let u = unidade.iter().find(|u| volta.starts_with(**u)).map_or(0, |u| u.len());
                let como = format!("{}{depois}", volta[u..].trim_start_matches(','));
                // "875/125 mg", "500 + codeína 30 mg": a força tem duas partes.
                let como = match como.trim_start().strip_prefix(['/', '+']).and_then(|c| c.split_once("mg "))
                {
                    Some((_, c)) => c.to_owned(),
                    None => como,
                };
                if nome.contains("clavulanato") {
                    return None;
                }
                let total = resto.split(' ').next()?.to_owned();
                Some((nome.to_owned(), como.trim().to_owned(), total, certo.contains(" !")))
            })
            .collect()
    }

    #[test]
    fn o_papel_leva_a_frase_da_pessoa_letra_por_letra() {
        let c = de_verdade();
        for l in FRASES.lines() {
            let frase = l.split('\t').next().unwrap().replace("\\n", "\n");
            let mut itens = [item("Dipirona", &frase)];
            if arruma(&mut itens, &c).is_err() {
                continue;
            }
            let (p, sem_desvio) = (papel::item_no_papel(&itens[0], false), itens[0].clone());
            assert_eq!(p.instrucao, frase.trim());
            assert_eq!(p.nota, None, "{frase}");
            assert_eq!(itens[0].no_papel, "", "{frase}");
            // Assentar de novo não muda nada: o que a tela mostrou é o que se assina.
            arruma(&mut itens, &c).unwrap();
            assert_eq!(serde_json::to_value(&itens[0]).unwrap(), serde_json::to_value(&sem_desvio).unwrap());
        }
    }

    #[test]
    fn remedio_da_semana_todo_dia_segura() {
        let c = de_verdade();
        let trava = |mut i: Item| {
            arruma(std::slice::from_mut(&mut i), &c).unwrap();
            posologia(&[i], &c).iter().any(|a| a.id.starts_with("semanal:") && a.trava)
        };
        assert!(trava(item("Metotrexato 2,5 mg", "1 comprimido por dia por 30 dias")));
        assert!(trava(item("Metotrexato 2,5 mg", "6 comprimidos")));
        assert!(trava(Item {
            dose: Some(6.0),
            vezes: Some(1),
            jeito: None,
            ..item("Metotrexato 2,5 mg", "")
        }));
        assert!(trava(item("Vitamina D 50.000 UI", "1 cápsula ao dia por 8 semanas")));
        assert!(!trava(item("Vitamina D 7.000 UI", "1 cápsula ao dia")));
        assert!(!trava(item("Metotrexato 2,5 mg", "6 comprimidos uma vez por semana, às sextas")));
        assert!(!trava(item("Alendronato de sódio 10 mg", "1 comprimido em jejum")));
        // Os campos dizem todo dia, e a observação, uma vez por semana.
        assert!(trava(Item {
            jeito: Some(Jeito::Campos),
            dose: Some(1.0),
            vezes: Some(1),
            ..item("Fluoxetina 20 mg", "só às segundas")
        }));
    }

    #[test]
    fn a_frase_dos_campos_e_a_do_papel_e_a_observacao_vai_embaixo() {
        let c = de_verdade();
        let sai = |mut i: Item| {
            arruma(std::slice::from_mut(&mut i), &c).unwrap();
            let p = papel::item_no_papel(&i, false);
            assert_eq!(p.instrucao, i.no_papel);
            (p.instrucao, p.nota, i.quantidade)
        };
        let campos = |nome: &str, un: &str| Item {
            jeito: Some(Jeito::Campos),
            dose: Some(1.0),
            vezes: Some(3),
            dias: Some(7),
            unidade: un.into(),
            ..item(nome, "")
        };
        let (frase, nota, total) = sai(Item {
            instrucao: "com um copo de água".into(),
            ..campos("Amoxicilina 500 mg", "cápsula")
        });
        assert_eq!(
            (frase.as_str(), nota.as_deref(), total),
            ("1 cápsula de 8 em 8 horas, por 7 dias.", Some("com um copo de água"), Some(21))
        );
        let (frase, nota, total) = sai(campos("Cetoconazol creme", ""));
        assert_eq!((frase.as_str(), nota, total), ("Aplicar de 8 em 8 horas, por 7 dias.", None, None));
    }

    #[test]
    fn o_item_se_solta_quando_a_frase_dele_muda() {
        let i = |t: &str| Item { trecho: t.into(), ..item("Dipirona 1 g", "1 comprimido de 6/6h") };
        let t = "Prescrevo dipirona 1 g 1 comprimido de 6/6h";
        for texto in [
            "Dor há dois dias. Prescrevo dipirona 1 g 1 comprimido de 6/6h. Retorno em 7 dias.",
            "CD:\n- Prescrevo dipirona 1 g  1 comprimido de 6/6h\n- retorno",
            "Conduta: Prescrevo dipirona 1 g 1 comprimido de 6/6h",
        ] {
            assert!(soltos(&[i(t)], texto).is_empty(), "{texto}");
        }
        for texto in [
            "",
            "Não prescrevo dipirona 1 g 1 comprimido de 6/6h.",
            "Se febre, Prescrevo dipirona 1 g 1 comprimido de 6/6h.",
            "Prescrevo dipirona 1 g 1 comprimido de 6/6h por 3 dias.",
            "Prescrevo dipirona 1 g 1 comprimido de 8/8h.",
        ] {
            assert_eq!(soltos(&[i(t)], texto), [0], "{texto}");
        }
        assert!(soltos(&[i("")], "").is_empty(), "item escrito à mão não está preso a nada");
    }

    #[test]
    fn o_total_e_o_que_a_frase_da_ou_nenhum() {
        let (mut erros, mut contou, mut calou) = (vec![], 0, vec![]);
        for (nome, como, total, para) in de_um_so() {
            let c = de_verdade();
            let mut itens = [item(&format!("{nome} mg"), &como)];
            arruma(&mut itens, &c).unwrap();
            let tem = itens[0].quantidade;
            let (t, talvez) = (total.trim_end_matches('?'), total.ends_with('?'));
            match (tem, t) {
                (None, "-") => {}
                (None, _) if talvez => {}
                (None, _) => calou.push(format!("{nome}: {como} @{t}")),
                (Some(q), "-") if itens[0].continuo => contou += i32::from(q > 0),
                (Some(q), _) if q.to_string() == t => contou += 1,
                (Some(q), _) => erros.push(format!("{nome}: {como} deu {q}, certo {total}")),
            }
            if para && posologia(&itens, &c).is_empty() {
                erros.push(format!("{nome}: {como} tinha de avisar"));
            }
            if !para && posologia(&itens, &c).iter().any(|a| !a.id.starts_with("forca")) {
                erros.push(format!("{nome}: {como} avisou à toa: {:?}", posologia(&itens, &c)[0].texto));
            }
        }
        eprintln!("contou {contou}, calou {}: {calou:#?}", calou.len());
        assert!(erros.is_empty(), "{erros:#?}");
    }
}
