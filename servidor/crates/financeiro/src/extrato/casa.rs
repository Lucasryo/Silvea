//! Cada linha do extrato acha a conta do caixa que ela paga, com o porquê. Aqui só se sugere: quem fecha é a pessoa.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

use crate::{leitor::minusculo as limpo, pix::marca, tipos::Dia};

/// A última volta do `casa`, que responde por quem sobrou.
const FIM: usize = 6;

/// O que interessa de cada linha para achar a conta.
pub struct Linha<'a> {
    pub id: Uuid,
    pub dia: Dia,
    /// Positivo entrou, negativo saiu.
    pub valor: i64,
    pub texto: &'a str,
    pub grupo: &'a str,
}

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Conta {
    pub id: Uuid,
    pub descricao: String,
    pub nome: Option<String>,
    #[serde(skip)]
    pub outro_nome: Option<String>,
    pub vence_em: Dia,
    #[serde(skip)]
    pub dia: Dia,
    pub versao: i32,
    pub valor: i64,
    #[serde(skip)]
    pub espera: bool,
    /// Conta que se repete: quem sai do banco com este grupo é ela, mesmo com outro valor.
    #[serde(skip)]
    pub grupo: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Jeito {
    /// O código da cobrança ou o nome de quem paga está no extrato, com o valor certo.
    Certo,
    /// É a única conta com este valor por perto.
    Provavel,
    /// Há mais de uma, e a pessoa escolhe.
    Duvida,
    /// Já está no caixa.
    Ja,
}

#[derive(Debug)]
pub struct Par {
    pub jeito: Jeito,
    pub porque: String,
    pub opcoes: Vec<Conta>,
}

/// Este texto do banco traz o nome de quem pagou?
pub fn paga_por(texto: &str, nome: &str) -> bool {
    tem_o_nome(&limpo(texto).split([' ', '.', '-']).collect(), nome)
}

/// O primeiro nome e mais um, inteiros, no texto do banco.
fn tem_o_nome(t: &HashSet<&str>, nome: &str) -> bool {
    let n = limpo(nome);
    let v: Vec<&str> = n.split(' ').filter(|p| p.len() > 2).collect();
    v.len() > 1 && t.contains(v[0]) && v[1..].iter().any(|p| t.contains(p))
}

/// Um sobrenome já é pista, não certeza: a conta pode ser da família ou da empresa.
fn lembra(t: &HashSet<&str>, nome: &str) -> bool {
    limpo(nome).split(' ').any(|p| p.len() > 3 && t.contains(p))
}

fn dias(a: Dia, b: Dia) -> i64 {
    (a.0 - b.0).whole_days().abs()
}

/// Cada linha acha a sua conta, e cada conta serve a uma linha só. Primeiro as certezas, depois o resto. Quem não achou
/// nenhuma não aparece.
pub fn casa(linhas: &[Linha], contas: &[Conta]) -> HashMap<Uuid, Par> {
    let textos: Vec<String> = linhas.iter().map(|l| limpo(l.texto)).collect();
    let palavras: Vec<HashSet<&str>> = textos.iter().map(|t| t.split([' ', '.', '-']).collect()).collect();
    let mut pares: HashMap<Uuid, Par> = HashMap::new();
    let mut usada: HashSet<Uuid> = HashSet::new();
    let mut por_valor: HashMap<i64, Vec<&Conta>> = HashMap::new();
    let mut por_grupo: HashMap<&str, Vec<&Conta>> = HashMap::new();
    for c in contas {
        por_valor.entry(c.valor).or_default().push(c);
        if let Some(g) = c.grupo.as_deref().filter(|_| c.espera) {
            por_grupo.entry(g).or_default().push(c);
        }
    }
    let tem = |l: &&Linha| por_valor.contains_key(&l.valor) || por_grupo.contains_key(l.grupo);
    let vao: Vec<(usize, &Linha)> = linhas.iter().enumerate().filter(|(_, l)| tem(l)).collect();
    for volta in 1..=FIM {
        for &(i, l) in &vao {
            if pares.contains_key(&l.id) {
                continue;
            }
            let livres =
                por_valor.get(&l.valor).into_iter().flatten().filter(|c| !usada.contains(&c.id)).copied();
            let de = |c: &Conta, f: fn(&HashSet<&str>, &str) -> bool| {
                [&c.nome, &c.outro_nome].into_iter().flatten().any(|n| f(&palavras[i], n))
            };
            let no_dia = |c: &Conta| !c.espera && dias(c.dia, l.dia) <= 3;
            // A que se repete tem vizinha todo mês: a de janeiro não é a que dezembro pagou.
            let perto =
                |c: &Conta| c.espera && dias(c.vence_em, l.dia) <= if c.grupo.is_some() { 12 } else { 45 };
            let (jeito, porque, mut achou): (_, _, Vec<&Conta>) = match volta {
                1 => (
                    Jeito::Certo,
                    "O código do Pix é desta cobrança".to_owned(),
                    livres.filter(|c| c.espera && textos[i].contains(&marca(c.id).to_lowercase())).collect(),
                ),
                // Luz e telefone mudam de valor todo mês: aqui quem manda é o nome, e o dia por perto.
                2 => (
                    Jeito::Certo,
                    "É a conta que se repete".to_owned(),
                    por_grupo
                        .get(l.grupo)
                        .into_iter()
                        .flatten()
                        .copied()
                        .filter(|c| !usada.contains(&c.id) && dias(c.vence_em, l.dia) <= 12)
                        .collect(),
                ),
                // Antes das certezas: quem paga todo mês não pode casar com a parcela do mês que vem.
                3 => (
                    Jeito::Ja,
                    "Já estava no caixa".to_owned(),
                    livres.filter(|c| no_dia(c) && (de(c, tem_o_nome) || de(c, lembra))).collect(),
                ),
                4 => (
                    Jeito::Certo,
                    "Mesmo nome e mesmo valor".to_owned(),
                    livres.filter(|c| perto(c) && de(c, tem_o_nome)).collect(),
                ),
                // Sem nome que ajude. Se também há conta vencida igual, quem sabe é a pessoa.
                5 => {
                    let v: Vec<_> = livres.collect();
                    let vencida = v.iter().any(|c| perto(c) && c.vence_em.0 <= l.dia.0);
                    (
                        Jeito::Ja,
                        "Mesmo valor, no mesmo dia".to_owned(),
                        v.into_iter().filter(|c| !vencida && no_dia(c)).collect(),
                    )
                }
                _ => (
                    Jeito::Provavel,
                    "A única conta deste valor por perto".to_owned(),
                    livres.filter(|c| perto(c)).collect(),
                ),
            };
            achou.sort_by_key(|c| {
                (!de(c, lembra), dias(if c.espera { c.vence_em } else { c.dia }, l.dia), c.id)
            });
            let par = match achou.first() {
                None => continue,
                Some(_) if jeito == Jeito::Provavel && achou.len() > 1 => {
                    let v = achou.iter().take(8).map(|c| (*c).clone()).collect();
                    let porque = if de(achou[0], lembra) {
                        "A primeira tem o mesmo sobrenome"
                    } else {
                        "Mais de uma conta com este valor"
                    };
                    Par { jeito: Jeito::Duvida, porque: porque.into(), opcoes: v }
                }
                Some(c) => {
                    usada.insert(c.id);
                    Par { jeito, porque, opcoes: vec![(*c).clone()] }
                }
            };
            pares.insert(l.id, par);
        }
    }
    pares
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    fn conta(nome: &str, valor: i64, vence: time::Date, espera: bool) -> Conta {
        Conta {
            id: Uuid::now_v7(),
            descricao: "Consulta".into(),
            nome: Some(nome.into()),
            outro_nome: None,
            vence_em: Dia(vence),
            dia: Dia(vence),
            versao: 1,
            valor,
            espera,
            grupo: None,
        }
    }
    fn linha(valor: i64, texto: &str) -> Linha<'_> {
        Linha { id: Uuid::now_v7(), dia: Dia(date!(2026 - 12 - 21)), valor, texto, grupo: "-energia" }
    }
    fn ve(l: &[Linha], c: &[Conta]) -> Vec<Option<(Jeito, Uuid)>> {
        let r = casa(l, c);
        l.iter().map(|l| r.get(&l.id).map(|p| (p.jeito, p.opcoes[0].id))).collect()
    }

    #[test]
    fn cada_deposito_acha_a_sua_conta() {
        let d = date!(2026 - 12 - 20);
        let c = [
            conta("Nair Coelho", 40_000, d, true),
            conta("Iracema Antão", 40_000, d, true),
            conta("Otávio Lemos", 25_000, d, true),
            conta("Aluguel", -100_000, d, true),
            conta("Célia Prado", 15_000, d, false),
            conta("Longe Demais", 70_000, date!(2026 - 9 - 1), true),
        ];
        let com_codigo = format!("PIX {}", marca(c[0].id));
        let l = [
            linha(40_000, "PIX RECEBIDO IRACEMA ANTAO DE SOUZA"),
            linha(40_000, &com_codigo),
            linha(25_000, "TED 033 MARIA"),
            linha(-100_000, "PAGTO BOLETO IMOB"),
            linha(15_000, "DEPOSITO"),
            linha(70_000, "TED"),
            linha(1, "RENDIMENTO"),
        ];
        assert_eq!(
            ve(&l, &c),
            [
                Some((Jeito::Certo, c[1].id)),
                Some((Jeito::Certo, c[0].id)),
                Some((Jeito::Provavel, c[2].id)),
                Some((Jeito::Provavel, c[3].id)),
                Some((Jeito::Ja, c[4].id)),
                None,
                None,
            ]
        );
    }

    #[test]
    fn duas_contas_iguais_quem_decide_e_a_pessoa() {
        let d = date!(2026 - 12 - 20);
        let c = [conta("Nair Coelho", 40_000, d, true), conta("Rui Matos", 40_000, d, true)];
        let l = [linha(40_000, "PIX JOANA COELHO")];
        let r = casa(&l, &c);
        let p = &r[&l[0].id];
        assert_eq!((p.jeito, p.opcoes.len()), (Jeito::Duvida, 2), "só o sobrenome não basta");
        assert_eq!(p.opcoes[0].id, c[0].id, "mas ele vem primeiro");
    }

    #[test]
    fn quem_paga_todo_mes_nao_troca_de_mes() {
        let (hoje, depois) = (date!(2026 - 12 - 20), date!(2027 - 1 - 20));
        let c = [
            conta("Caio Bastos", 18_900, hoje, false),
            conta("Caio Bastos", 18_900, depois, true),
            conta("Úrsula Viana", 18_900, date!(2026 - 12 - 5), true),
            conta("Olga Sarmento", 18_900, hoje, false),
        ];
        let l = [linha(18_900, "PIX CAIO BASTOS"), linha(18_900, "TED VIANA E FILHOS")];
        let r = ve(&l, &c);
        assert_eq!(r[0], Some((Jeito::Ja, c[0].id)), "o de dezembro já entrou");
        assert_eq!(r[1], Some((Jeito::Duvida, c[2].id)), "a conta vencida não some atrás da de outra pessoa");
    }

    #[test]
    fn conta_que_se_repete_acha_a_dela_com_outro_valor() {
        let mut luz = conta("Energia", -48_000, date!(2026 - 12 - 18), true);
        luz.grupo = Some("-energia".into());
        let l = [linha(-51_230, "CONTA DE ENERGIA"), linha(-49_000, "CONTA DE ENERGIA")];
        assert_eq!(ve(&l, &[luz.clone()]), [Some((Jeito::Certo, luz.id)), None]);
        // Mesmo valor, mas do mês que vem: dezembro não paga janeiro.
        (luz.vence_em, luz.valor) = (Dia(date!(2027 - 1 - 18)), -51_230);
        assert_eq!(ve(&l, &[luz]), [None, None]);
    }
}
