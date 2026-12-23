//! A lista de compras: tudo o que o plano pede em tantos dias, somado por alimento, com a receita aberta em
//! ingredientes. As trocas ficam de fora: são ou uma, ou outra.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    despensa::Despensa,
    nutrientes::arredonda,
    planos::{self, Refeicao},
    tipos::limpa,
};

pub const DA_SEMANA: u8 = 7;

#[derive(Debug, PartialEq, Serialize)]
pub struct Compra {
    pub nome: String,
    pub gramas: f64,
    pub medida: Option<String>,
    pub quantidade: Option<f64>,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Grupo {
    pub nome: String,
    pub itens: Vec<Compra>,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Compras {
    pub grupos: Vec<Grupo>,
}

struct Vai<'a> {
    nome: &'a str,
    grupo: &'a str,
    gramas: f64,
    /// Só existe enquanto todas as vezes usaram a mesma medida.
    medida: Option<(&'a str, f64)>,
}

pub fn compras(refeicoes: &[Refeicao], d: &Despensa, dias: u8) -> Compras {
    let mut soma: BTreeMap<Uuid, Vai> = BTreeMap::new();
    let mut poe = |id: Uuid, nome, grupo, gramas: f64, medida: Option<(_, f64)>| {
        soma.entry(id)
            .and_modify(|v| {
                v.gramas += gramas;
                v.medida = match (v.medida, medida) {
                    (Some((a, x)), Some((b, y))) if a == b => Some((a, x + y)),
                    _ => None,
                };
            })
            .or_insert(Vai { nome, grupo, gramas, medida });
    };
    for i in refeicoes.iter().flat_map(|r| &r.itens) {
        let Some(a) = d.0.get(&i.alimento_id) else { continue };
        if let Some(rende) = a.rende_g {
            let parte = i.gramas / rende;
            for p in &a.partes {
                let g = &p.ingrediente;
                poe(
                    g.alimento_id,
                    g.nome.as_str(),
                    p.grupo.as_str(),
                    g.gramas * parte,
                    g.medida.as_deref().zip(g.quantidade.map(|q| q * parte)),
                );
            }
        } else {
            poe(i.alimento_id, &a.nome, &a.grupo, i.gramas, i.medida.as_deref().zip(i.quantidade));
        }
    }
    let vezes = f64::from(dias);
    let mut grupos: BTreeMap<String, Grupo> = BTreeMap::new();
    for v in soma.into_values() {
        grupos
            .entry(limpa(v.grupo))
            .or_insert_with(|| Grupo { nome: v.grupo.to_owned(), itens: vec![] })
            .itens
            .push(Compra {
                nome: v.nome.to_owned(),
                gramas: arredonda(v.gramas * vezes, 0).max(1.0),
                medida: v.medida.map(|m| m.0.to_owned()),
                quantidade: v.medida.map(|m| arredonda(m.1 * vezes, 1)),
            });
    }
    let mut grupos: Vec<Grupo> = grupos.into_values().collect();
    for g in &mut grupos {
        g.itens.sort_by_cached_key(|i| limpa(&i.nome));
    }
    Compras { grupos }
}

#[derive(Deserialize)]
pub struct Quantos {
    dias: Option<u8>,
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Quantos>,
) -> Resposta<Json<Compras>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    let dias = q.dias.unwrap_or(DA_SEMANA);
    if !(1..=31).contains(&dias) {
        return Err(Erro::invalido("dias_invalidos", "Escolha de 1 a 31 dias."));
    }
    let mut tx = app.tx(&s).await?;
    let l = planos::busca(&mut tx, &s, id).await?;
    let d = l.despensa(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(compras(&l.refeicoes, &d, dias)))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::{
        despensa::{
            Ingrediente, Parte,
            testes::{alimento, despensa},
        },
        planos::testes::{item, refeicao},
    };

    #[test]
    fn soma_abre_a_receita_e_multiplica_pelos_dias() {
        let mut bolo = alimento(9, "Bolo", "Preparados", &[]);
        bolo.receita = Some(crate::despensa::DaReceita::default());
        bolo.rende_g = Some(500.0);
        let parte = |n, nome: &str, gramas, medida: Option<&str>, quantidade| Parte {
            grupo: "Mercearia".into(),
            ingrediente: Ingrediente {
                alimento_id: Uuid::from_u128(n),
                nome: nome.into(),
                gramas,
                medida: medida.map(Into::into),
                quantidade,
            },
        };
        bolo.partes = vec![
            parte(1, "Farinha", 300.0, Some("xícara"), Some(2.5)),
            parte(2, "Ovo", 100.0, Some("unidade"), Some(2.0)),
        ];
        let d = despensa(vec![
            bolo,
            alimento(2, "Ovo", "Ovos", &[]),
            alimento(3, "Maçã", "Frutas", &[]),
            alimento(4, "Ameixa", "Frutas", &[]),
        ]);
        let mut com_troca = item(3, 130.0, Some(("unidade", 1.0)));
        com_troca.trocas = vec![item(4, 100.0, None).troca()];
        let r = vec![
            refeicao("Café", vec![item(9, 50.0, None), item(2, 50.0, Some(("unidade", 1.0)))]),
            refeicao("Lanche", vec![com_troca, item(3, 65.0, Some(("xícara", 0.5)))]),
        ];
        let c = compras(&r, &d, 7);
        let v: Vec<(String, String, f64, Option<f64>)> = c
            .grupos
            .into_iter()
            .flat_map(|g| g.itens.into_iter().map(move |i| (g.nome.clone(), i.nome, i.gramas, i.quantidade)))
            .collect();
        // 50 g de um bolo de 500 g levam um décimo de tudo: 30 g de farinha e 10 g de ovo por dia.
        assert_eq!(
            v,
            [
                ("Frutas".into(), "Maçã".into(), 1365.0, None),
                ("Mercearia".into(), "Farinha".into(), 210.0, Some(1.8)),
                ("Mercearia".into(), "Ovo".into(), 420.0, Some(8.4)),
            ]
        );
    }
}
