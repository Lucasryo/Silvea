//! Conferir o caixa com o extrato do banco. A tela lê o arquivo e manda as linhas; aqui cada depósito acha a conta
//! que ele paga, com o porquê. Nada muda até a pessoa confirmar, e o conjunto inteiro volta num passo só.

use std::collections::{HashMap, HashSet};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    caixa::{self, Confirmar},
    dinheiro::TETO,
    pix::{marca, simples},
    tipos::{Dia, com_historico, confere_dia, escrita, texto_certo, traduz},
};

const MUITAS: usize = 1000;
const POR_VEZ: usize = 200;
/// A última volta do `casa`, que responde por quem sobrou.
const FIM: usize = 5;

#[derive(Deserialize)]
pub struct Linha {
    /// A marca que o banco dá, com dia e valor. É a mesma se o arquivo vier de novo.
    id: String,
    dia: Dia,
    /// Positivo entrou, negativo saiu.
    valor: i64,
    texto: String,
}

#[derive(Deserialize)]
pub struct Extrato {
    itens: Vec<Linha>,
}

#[derive(Clone, FromRow, Serialize)]
pub struct Conta {
    id: Uuid,
    descricao: String,
    nome: Option<String>,
    #[serde(skip)]
    outro_nome: Option<String>,
    vence_em: Dia,
    #[serde(skip)]
    dia: Dia,
    versao: i32,
    #[serde(skip)]
    valor: i64,
    #[serde(skip)]
    espera: bool,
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
    Sem,
}

#[derive(Serialize)]
pub struct Par {
    id: String,
    jeito: Jeito,
    porque: String,
    forma: &'static str,
    opcoes: Vec<Conta>,
}

fn limpo(t: &str) -> String {
    simples(t, 400).to_lowercase()
}

/// Como o dinheiro veio, pelo que o banco escreve.
fn forma(t: &str) -> &'static str {
    let tem = |v: &[&str]| v.iter().any(|p| t.contains(p));
    if tem(&["pix"]) {
        "pix"
    } else if tem(&["debito", "visa electron", "maestro"])
        && tem(&["cielo", "rede", "stone", "getnet", "cart"])
    {
        "debito"
    } else if tem(&["cielo", "redecard", "stone", "getnet", "pagseguro", "cartao"]) {
        "credito"
    } else if tem(&["boleto", "cobranca", "titulo"]) {
        "boleto"
    } else if tem(&["dinheiro", "deposito em especie"]) {
        "dinheiro"
    } else {
        "transferencia"
    }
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

/// Cada linha acha a sua conta, e cada conta serve a uma linha só. Primeiro as certezas, depois o resto.
fn casa(linhas: &[Linha], contas: &[Conta], vistas: &HashSet<String>) -> Vec<Par> {
    let textos: Vec<String> = linhas.iter().map(|l| limpo(&l.texto)).collect();
    let mut pares: Vec<Option<Par>> = linhas.iter().map(|_| None).collect();
    let mut usada: HashSet<Uuid> = HashSet::new();
    let mut por_valor: HashMap<i64, Vec<&Conta>> = HashMap::new();
    for c in contas {
        por_valor.entry(c.valor).or_default().push(c);
    }
    let par = |i: usize, jeito, porque: &str, opcoes| Par {
        id: linhas[i].id.clone(),
        jeito,
        porque: porque.into(),
        forma: forma(&textos[i]),
        opcoes,
    };
    for volta in 0..=FIM {
        for (i, l) in linhas.iter().enumerate() {
            if pares[i].is_some() {
                continue;
            }
            if volta == 0 {
                if vistas.contains(&l.id) {
                    pares[i] = Some(par(i, Jeito::Ja, "Conferido antes", vec![]));
                }
                continue;
            }
            let livres =
                por_valor.get(&l.valor).into_iter().flatten().filter(|c| !usada.contains(&c.id)).copied();
            let palavras: HashSet<&str> = textos[i].split([' ', '.', '-']).collect();
            let de = |c: &Conta, f: fn(&HashSet<&str>, &str) -> bool| {
                [&c.nome, &c.outro_nome].into_iter().flatten().any(|n| f(&palavras, n))
            };
            let no_dia = |c: &Conta| !c.espera && dias(c.dia, l.dia) <= 3;
            let perto = |c: &Conta| c.espera && dias(c.vence_em, l.dia) <= 45;
            let (jeito, porque, mut achou): (_, _, Vec<&Conta>) = match volta {
                1 => (
                    Jeito::Certo,
                    "O código do Pix é desta cobrança",
                    livres.filter(|c| c.espera && textos[i].contains(&marca(c.id).to_lowercase())).collect(),
                ),
                // Antes das certezas: quem paga todo mês não pode casar com a parcela do mês que vem.
                2 => (
                    Jeito::Ja,
                    "Já estava no caixa",
                    livres.filter(|c| no_dia(c) && (de(c, tem_o_nome) || de(c, lembra))).collect(),
                ),
                3 => (
                    Jeito::Certo,
                    "Mesmo nome e mesmo valor",
                    livres.filter(|c| perto(c) && de(c, tem_o_nome)).collect(),
                ),
                // Sem nome que ajude. Se também há conta vencida igual, quem sabe é a pessoa.
                4 => {
                    let v: Vec<_> = livres.collect();
                    let vencida = v.iter().any(|c| perto(c) && c.vence_em.0 <= l.dia.0);
                    (
                        Jeito::Ja,
                        "Mesmo valor, no mesmo dia",
                        v.into_iter().filter(|c| !vencida && no_dia(c)).collect(),
                    )
                }
                _ => (
                    Jeito::Provavel,
                    "A única conta deste valor por perto",
                    livres.filter(|c| perto(c)).collect(),
                ),
            };
            achou.sort_by_key(|c| {
                (!de(c, lembra), dias(if c.espera { c.vence_em } else { c.dia }, l.dia), c.id)
            });
            pares[i] = match achou.first() {
                None if volta < FIM => None,
                None => Some(par(i, Jeito::Sem, "Nenhuma conta com este valor", vec![])),
                Some(_) if jeito == Jeito::Provavel && achou.len() > 1 => {
                    let v = achou.iter().take(8).map(|c| (*c).clone()).collect();
                    let diz = if de(achou[0], lembra) {
                        "A primeira tem o mesmo sobrenome"
                    } else {
                        "Mais de uma conta com este valor"
                    };
                    Some(par(i, Jeito::Duvida, diz, v))
                }
                Some(c) => {
                    usada.insert(c.id);
                    Some(par(i, jeito, porque, vec![(*c).clone()]))
                }
            };
        }
    }
    pares.into_iter().flatten().collect()
}

fn confere(id: &str, dia: Dia, valor: i64) -> Resposta<()> {
    confere_dia(Some(dia))?;
    if id.is_empty() || id.chars().count() > 160 || valor == 0 || valor.abs() > TETO {
        return Err(Erro::invalido("extrato_invalido", "Este arquivo tem linhas que não deu para ler."));
    }
    Ok(())
}

/// `POST /caixa/extrato`: só lê. Diz que conta cada linha paga.
pub async fn le(State(app): State<App>, Quem(s): Quem, Corpo(e): Corpo<Extrato>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if e.itens.is_empty() || e.itens.len() > MUITAS {
        return Err(Erro::invalido(
            "extrato_invalido",
            "Traga um extrato de 1 a 1.000 linhas, um mês por vez.",
        ));
    }
    for l in &e.itens {
        confere(&l.id, l.dia, l.valor)?;
    }
    let mut tx = app.tx(&s).await?;
    let vistas: Vec<String> =
        sqlx::query_scalar("select banco_id from extrato_linhas where banco_id = any($1)")
            .bind(e.itens.iter().map(|l| l.id.clone()).collect::<Vec<_>>())
            .fetch_all(&mut *tx)
            .await?;
    let (de, ate) =
        e.itens.iter().fold((e.itens[0].dia, e.itens[0].dia), |(a, b), l| (a.min(l.dia), b.max(l.dia)));
    let contas: Vec<Conta> = sqlx::query_as(
        "select l.id, l.descricao, coalesce(p.nome_social, p.nome, c.nome) as nome, \
             case when p.nome_social is not null then p.nome end as outro_nome, l.vence_em, l.dia, l.versao, \
             case l.tipo when 'saida' then -l.valor else l.valor end as valor, l.situacao = 'previsto' as espera \
         from lancamentos l left join pacientes p on p.id = l.paciente_id left join convenios c on c.id = l.convenio_id \
         where l.situacao in ('previsto','confirmado') and l.valor = any($1) \
           and l.dia between $2::date - 180 and $3::date + 180 \
           and not exists (select 1 from extrato_linhas x where x.lancamento_id = l.id) \
         order by l.dia desc, l.id limit 5000",
    )
    .bind(e.itens.iter().map(|l| l.valor.abs()).collect::<Vec<_>>())
    .bind(de)
    .bind(ate)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": casa(&e.itens, &contas, &vistas.into_iter().collect()) })))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Uuid,
    descricao: String,
    categoria: String,
}

#[derive(Deserialize)]
pub struct Certa {
    id: String,
    dia: Dia,
    valor: i64,
    forma: String,
    lancamento_id: Option<Uuid>,
    versao: Option<i32>,
    /// Dinheiro que ninguém esperava: nasce no caixa já confirmado.
    novo: Option<Novo>,
}

#[derive(Deserialize)]
pub struct Certas {
    itens: Vec<Certa>,
}

/// `POST /caixa/extrato/confirmar`: tudo ou nada, num passo só.
pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Certas>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if e.itens.is_empty() || e.itens.len() > POR_VEZ {
        return Err(Erro::invalido("extrato_invalido", "Confirme de 1 a 200 linhas por vez."));
    }
    let mut tx = app.tx(&s).await?;
    let hoje: Dia = sqlx::query_scalar("select (now() at time zone $1)::date")
        .bind(&s.clinica.fuso)
        .fetch_one(&mut *tx)
        .await?;
    let mut primeiro = true;
    let (mut entrou, mut saiu) = (0, 0);
    for c in e.itens {
        confere(&c.id, c.dia, c.valor)?;
        if c.dia > hoje {
            return Err(Erro::invalido("extrato_invalido", "O extrato tem um dia que ainda não chegou."));
        }
        let jeito = Confirmar::nova(c.versao.unwrap_or(1), c.forma, 0);
        jeito.confere()?;
        let id = match (c.lancamento_id, &c.novo) {
            (Some(id), None) => id,
            (None, Some(n)) => n.id,
            _ => return Err(Erro::invalido("extrato_invalido", "Diga que conta esta linha paga.")),
        };
        if primeiro {
            sqlx::query("select nomeia_passo('conciliou', 'caixa', $1)").bind(id).execute(&mut *tx).await?;
            primeiro = false;
        }
        if let Some(n) = c.novo {
            escrita(
                concat!(
                    "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, criado_por) \
                                values ($1, $3, $4, $5, $6, $7, $8, $8, $2) on conflict (clinica_id, id) do nothing \
                                returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em) as detalhe)",
                    com_historico!("lancou", "caixa")
                ),
                &s,
            )
            .bind(n.id)
            .bind(if c.valor > 0 { "entrada" } else { "saida" })
            .bind(texto_certo(n.descricao, 2, 200, "Descrição")?)
            .bind(texto_certo(n.categoria, 2, 40, "Categoria")?)
            .bind(c.valor.abs())
            .bind(c.dia)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| traduz(e.into()))?;
        }
        let l = caixa::confirma_em(&mut tx, &s, id, &jeito, Some(c.dia)).await?;
        if l.do_extrato() != c.valor {
            return Err(Erro::conflito(
                "valor_diferente",
                "O valor desta conta mudou. Leia o extrato de novo.",
            ));
        }
        sqlx::query("insert into extrato_linhas (clinica_id, banco_id, lancamento_id) values ($1, $2, $3)")
            .bind(s.clinica.id)
            .bind(&c.id)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| match Erro::from(e) {
                e if e.regra() == Some("extrato_linhas_pkey") => {
                    Erro::conflito("ja_conferido", "Esta linha do extrato já foi conferida.")
                }
                e => traduz(e),
            })?;
        if c.valor > 0 { entrou += c.valor } else { saiu -= c.valor }
    }
    tx.commit().await?;
    Ok(Json(json!({ "entrou": entrou, "saiu": saiu })))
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
        }
    }
    fn linha(id: &str, valor: i64, texto: &str) -> Linha {
        Linha { id: id.into(), dia: Dia(date!(2026 - 12 - 21)), valor, texto: texto.into() }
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
        let l = [
            linha("a", 40_000, "PIX RECEBIDO IRACEMA ANTAO DE SOUZA"),
            linha("b", 40_000, &format!("PIX {}", marca(c[0].id))),
            linha("c", 25_000, "TED 033 MARIA"),
            linha("d", -100_000, "PAGTO BOLETO IMOB"),
            linha("e", 15_000, "DEPOSITO"),
            linha("f", 70_000, "TED"),
            linha("g", 1, "RENDIMENTO"),
        ];
        let r = casa(&l, &c, &HashSet::from(["g".to_owned()]));
        let v: Vec<_> = r.iter().map(|p| (p.jeito, p.forma, p.opcoes.first().map(|o| o.id))).collect();
        assert_eq!(
            v,
            [
                (Jeito::Certo, "pix", Some(c[1].id)),
                (Jeito::Certo, "pix", Some(c[0].id)),
                (Jeito::Provavel, "transferencia", Some(c[2].id)),
                (Jeito::Provavel, "boleto", Some(c[3].id)),
                (Jeito::Ja, "transferencia", Some(c[4].id)),
                (Jeito::Sem, "transferencia", None),
                (Jeito::Ja, "transferencia", None),
            ]
        );
    }

    #[test]
    fn duas_contas_iguais_quem_decide_e_a_pessoa() {
        let d = date!(2026 - 12 - 20);
        let c = [conta("Nair Coelho", 40_000, d, true), conta("Rui Matos", 40_000, d, true)];
        let r = casa(&[linha("a", 40_000, "PIX JOANA COELHO")], &c, &HashSet::new());
        assert_eq!((r[0].jeito, r[0].opcoes.len()), (Jeito::Duvida, 2), "só o sobrenome não basta");
        assert_eq!(r[0].opcoes[0].id, c[0].id, "mas ele vem primeiro");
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
        let l = [linha("a", 18_900, "PIX CAIO BASTOS"), linha("b", 18_900, "TED VIANA E FILHOS")];
        let r = casa(&l, &c, &HashSet::new());
        assert_eq!((r[0].jeito, r[0].opcoes[0].id), (Jeito::Ja, c[0].id), "o de dezembro já entrou");
        assert_eq!(
            (r[1].jeito, r[1].opcoes[0].id),
            (Jeito::Duvida, c[2].id),
            "a conta vencida não some atrás da de outra pessoa"
        );
    }
}
