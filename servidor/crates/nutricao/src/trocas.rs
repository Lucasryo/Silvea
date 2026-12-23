//! Trocar um alimento por outro do mesmo grupo, na quantidade que dá a mesma energia. É só conta: quem escolhe é a
//! pessoa.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    alimentos::peso,
    despensa::{Alimento, Despensa},
    nutrientes::{MACROS, Nutriente, Valores, arredonda},
};

const QUANTAS: usize = 24;

#[derive(Debug, Serialize)]
pub struct Troca {
    alimento: Alimento,
    gramas: f64,
    medida: Option<String>,
    quantidade: Option<f64>,
    /// O que muda, para mais ou para menos. Falta a chave quando um dos dois não tem o número.
    diferenca: Valores,
    #[serde(skip)]
    longe: f64,
}

/// Do mais parecido para o menos: a distância é a soma, em gramas, do que muda de proteína, carboidrato e gordura.
/// Quem não tem um dos números conta como se ele fosse zero só na ordem da lista, nunca na diferença mostrada.
pub fn trocas(de: &Alimento, gramas: f64, outros: impl Iterator<Item = Alimento>) -> Resposta<Vec<Troca>> {
    let energia = de.por_100g.de(Nutriente::Kcal).filter(|k| *k > 0.0).ok_or_else(|| {
        Erro::conflito("sem_energia", "Este alimento não tem a caloria anotada, e a troca depende dela.")
    })? * gramas
        / 100.0;
    let antes = de.por_100g.vezes(gramas / 100.0);
    let mut l: Vec<Troca> = outros
        .filter(|a| a.id != de.id && !a.fora_da_busca)
        .filter_map(|a| {
            let g = energia / a.por_100g.de(Nutriente::Kcal).filter(|k| *k > 0.0)? * 100.0;
            let agora = a.por_100g.vezes(g / 100.0);
            let mut diferenca = Valores::default();
            let mut longe = 0.0;
            for n in std::iter::once(Nutriente::Kcal).chain(MACROS) {
                let (x, y) = (antes.de(n), agora.de(n));
                if let (Some(x), Some(y)) = (x, y) {
                    diferenca.0.insert(n, arredonda(y - x, n.casas()));
                }
                if n != Nutriente::Kcal {
                    longe += (y.unwrap_or(0.0) - x.unwrap_or(0.0)).powi(2);
                }
            }
            let gramas = arredonda(g, 0).max(1.0);
            let m = a.medidas.first().cloned();
            Some(Troca {
                gramas,
                quantidade: m.as_ref().map(|m| arredonda(g / m.gramas, 1)).filter(|q| *q > 0.0),
                medida: m.map(|m| m.nome),
                diferenca,
                longe: longe.sqrt(),
                alimento: a,
            })
        })
        .collect();
    l.sort_by(|a, b| a.longe.total_cmp(&b.longe).then_with(|| a.alimento.nome.cmp(&b.alimento.nome)));
    l.truncate(QUANTAS);
    Ok(l)
}

#[derive(Deserialize)]
pub struct Quanto {
    #[serde(default = "cem")]
    gramas: f64,
}
fn cem() -> f64 {
    100.0
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Quanto>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, "nutricao").await?;
    peso(q.gramas)?;
    let mut tx = app.tx(&s).await?;
    let mut d = Despensa::busca(&mut tx, &[id].into()).await?;
    let de = d.0.remove(&id).ok_or(Erro::NaoEncontrado)?;
    let ids: Vec<Uuid> = sqlx::query_scalar("select id from acha_alimentos('{}', $1, null, 1000)")
        .bind(&de.grupo)
        .fetch_all(&mut *tx)
        .await?;
    let outros = Despensa::busca(&mut tx, &ids.into_iter().collect()).await?;
    tx.commit().await?;
    let mut l = trocas(&de, q.gramas, outros.0.into_values())?;
    for t in &mut l {
        t.alimento.por_100g = t.alimento.por_100g.na_tela();
    }
    Ok(Json(json!({ "itens": l })))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::{
        despensa::{Medida, testes::alimento},
        nutrientes::Nutriente::{Carbo, Gordura, Kcal, Proteina},
    };

    #[test]
    fn mesma_energia_do_mais_parecido() {
        let arroz =
            alimento(1, "Arroz", "C", &[(Kcal, 128.0), (Proteina, 2.5), (Carbo, 28.1), (Gordura, 0.2)]);
        let mut pao =
            alimento(2, "Pão", "C", &[(Kcal, 300.0), (Proteina, 8.0), (Carbo, 58.6), (Gordura, 3.1)]);
        pao.medidas = vec![Medida { nome: "unidade".into(), gramas: 50.0 }];
        let bolo =
            alimento(3, "Bolo", "C", &[(Kcal, 410.0), (Proteina, 6.2), (Carbo, 54.7), (Gordura, 18.5)]);
        let sem = alimento(4, "Sem caloria", "C", &[(Carbo, 10.0)]);
        let l = trocas(&arroz, 150.0, vec![bolo, sem, pao, arroz.clone()].into_iter()).unwrap();
        // 150 g de arroz são 192 kcal: 64 g de pão ou 47 g de bolo.
        assert_eq!(
            l.iter().map(|t| (t.alimento.nome.as_str(), t.gramas)).collect::<Vec<_>>(),
            [("Pão", 64.0), ("Bolo", 47.0)]
        );
        assert_eq!((l[0].medida.as_deref(), l[0].quantidade), (Some("unidade"), Some(1.3)));
        let d = &l[0].diferenca;
        assert_eq!((d.de(Kcal), d.de(Proteina), d.de(Carbo)), (Some(0.0), Some(1.4), Some(-4.6)));
        let l = trocas(&alimento(5, "Sal", "T", &[]), 1.0, std::iter::empty());
        assert!(matches!(l, Err(Erro::Conflito { codigo: "sem_energia", .. })));
    }

    #[test]
    fn numero_que_falta_nao_vira_diferenca() {
        let maca = alimento(1, "Maçã", "F", &[(Kcal, 56.0), (Proteina, 0.3), (Carbo, 15.2)]);
        let pera = alimento(2, "Pera", "F", &[(Kcal, 53.0), (Proteina, 0.6), (Carbo, 14.0), (Gordura, 0.1)]);
        let l = trocas(&maca, 100.0, std::iter::once(pera)).unwrap();
        assert_eq!(l[0].gramas, 106.0);
        assert_eq!(l[0].diferenca.de(Gordura), None);
    }
}
