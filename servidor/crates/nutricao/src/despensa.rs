//! O alimento, venha do catálogo, da clínica ou de uma receita, já com a conta feita.

use std::collections::{BTreeSet, HashMap};

use nucleo::{Erro, Resposta, banco::Tx};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use uuid::Uuid;

use crate::nutrientes::{Nutriente, Soma, Valores, arredonda};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Medida {
    pub nome: String,
    pub gramas: f64,
}

/// O que entra numa receita.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ingrediente {
    pub alimento_id: Uuid,
    #[serde(default)]
    pub nome: String,
    pub gramas: f64,
    pub medida: Option<String>,
    pub quantidade: Option<f64>,
}

/// Um ingrediente com o que a lista de compras precisa: não depende mais de outra consulta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Parte {
    #[serde(flatten)]
    pub ingrediente: Ingrediente,
    pub grupo: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DaReceita {
    pub porcoes: f64,
    pub gramas: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preparo: String,
    pub minutos: Option<i16>,
    pub alergenos: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Alimento {
    pub id: Uuid,
    pub nome: String,
    pub grupo: String,
    pub fonte: String,
    pub por_100g: Valores,
    /// Só na receita: o que algum ingrediente não tem. No alimento simples basta faltar em `por_100g`.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub sem_dado: BTreeSet<Nutriente>,
    #[serde(default)]
    pub medidas: Vec<Medida>,
    pub proprio: bool,
    /// Só na receita de cozinha.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receita: Option<DaReceita>,
    /// Quanto a receita inteira pesa pronta, e do que ela é feita.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rende_g: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partes: Vec<Parte>,
    /// Só no que é da clínica: é com ela que se muda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub versao: Option<i32>,
    #[serde(skip)]
    pub fora_da_busca: bool,
}

impl Alimento {
    pub fn falta(&self) -> BTreeSet<Nutriente> {
        if self.receita.is_some() {
            // Sem nenhum ingrediente medido a chave nem existe.
            &self.sem_dado | &self.por_100g.faltam()
        } else {
            self.por_100g.faltam()
        }
    }
    pub fn na_tela(mut self) -> Self {
        self.por_100g = self.por_100g.na_tela();
        // Na busca basta saber que é receita: o preparo e os ingredientes estão na folha dela.
        self.partes.clear();
        if let Some(r) = &mut self.receita {
            r.preparo.clear();
        }
        self
    }
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    nome: String,
    grupo: String,
    fonte: String,
    por_100g: Json<Valores>,
    medidas: Json<Vec<Medida>>,
    origem: String,
    ativo: bool,
    porcoes: Option<f64>,
    gramas: Option<f64>,
    ingredientes: Option<Json<Vec<Ingrediente>>>,
    preparo: Option<String>,
    minutos: Option<i16>,
    alergenos: Vec<String>,
    versao: Option<i32>,
}

/// Quanto a receita rende em gramas, quanto pesa a porção e o que cada uma leva.
#[derive(Debug, PartialEq)]
pub struct Conta {
    pub peso: f64,
    pub porcao: f64,
    pub por_100g: Valores,
    pub por_porcao: Valores,
    pub sem_dado: BTreeSet<Nutriente>,
}

/// `gramas` é o peso pronto. Sem ele, o peso é a soma do que entrou, cru e com a água: a tela diz.
pub fn conta(ingredientes: &[Ingrediente], d: &Despensa, porcoes: f64, gramas: Option<f64>) -> Conta {
    let mut soma = Soma::default();
    for i in ingredientes {
        if let Some(a) = d.0.get(&i.alimento_id) {
            soma.junta(&a.por_100g, &a.falta(), i.gramas);
        }
    }
    let peso = gramas.unwrap_or_else(|| ingredientes.iter().map(|i| i.gramas).sum());
    Conta {
        peso,
        porcao: arredonda(peso / porcoes, 1),
        por_100g: soma.valores.vezes(100.0 / peso),
        por_porcao: soma.valores.vezes(1.0 / porcoes).na_tela(),
        sem_dado: soma.sem_dado,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Despensa(pub HashMap<Uuid, Alimento>);

impl Despensa {
    /// Os alimentos destes ids, receitas já calculadas. Quem não é desta clínica simplesmente não vem.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn busca(tx: &mut Tx, ids: &BTreeSet<Uuid>) -> Resposta<Self> {
        if ids.is_empty() {
            return Ok(Self::default());
        }
        let linhas = Self::linhas(tx, ids).await?;
        let dentro: BTreeSet<Uuid> = linhas
            .iter()
            .filter_map(|l| l.ingredientes.as_ref())
            .flat_map(|i| i.iter().map(|i| i.alimento_id))
            .collect();
        // Receita não entra em receita: uma volta só basta.
        let base = if dentro.is_empty() {
            Self::default()
        } else {
            Self(Self::linhas(tx, &dentro).await?.into_iter().map(|l| (l.id, monta(l, None))).collect())
        };
        Ok(Self(linhas.into_iter().map(|l| (l.id, monta(l, Some(&base)))).collect()))
    }

    async fn linhas(tx: &mut Tx, ids: &BTreeSet<Uuid>) -> Resposta<Vec<Linha>> {
        Ok(sqlx::query_as("select * from alimentos_por_id($1)")
            .bind(ids.iter().copied().collect::<Vec<_>>())
            .fetch_all(&mut **tx)
            .await?)
    }

    pub fn acha(&self, id: Uuid) -> Resposta<&Alimento> {
        self.0.get(&id).ok_or_else(|| {
            Erro::invalido("alimento_desconhecido", "Um dos alimentos não existe mais. Escolha outro.")
        })
    }

    /// Com os números do tamanho da tela.
    pub fn tira(&mut self, id: Uuid) -> Option<Alimento> {
        self.0.remove(&id).map(Alimento::na_tela)
    }
}

fn monta(l: Linha, base: Option<&Despensa>) -> Alimento {
    let mut a = Alimento {
        id: l.id,
        nome: l.nome,
        grupo: l.grupo,
        fonte: l.fonte,
        por_100g: l.por_100g.0,
        sem_dado: BTreeSet::new(),
        medidas: Vec::new(),
        proprio: l.origem != "catalogo",
        receita: (l.origem == "receita").then(|| DaReceita {
            porcoes: l.porcoes.unwrap_or(1.0),
            gramas: l.gramas,
            preparo: l.preparo.unwrap_or_default(),
            minutos: l.minutos,
            alergenos: l.alergenos,
        }),
        rende_g: None,
        partes: Vec::new(),
        versao: l.versao,
        fora_da_busca: !l.ativo,
    };
    // A medida da própria clínica vem antes, e a que ela usou por último não repete.
    for m in l.medidas.0 {
        if !a.medidas.iter().any(|x| x.nome == m.nome) {
            a.medidas.push(m);
        }
    }
    if let (Some(i), Some(porcoes), Some(base)) = (l.ingredientes, l.porcoes, base) {
        let c = conta(&i, base, porcoes, l.gramas);
        a.medidas.push(Medida { nome: "porção".into(), gramas: c.porcao });
        a.por_100g = c.por_100g;
        a.sem_dado = c.sem_dado;
        a.rende_g = Some(c.peso);
        a.partes =
            i.0.into_iter()
                .map(|i| {
                    let de = base.0.get(&i.alimento_id);
                    Parte {
                        grupo: de.map(|d| d.grupo.clone()).unwrap_or_default(),
                        ingrediente: Ingrediente { nome: de.map_or(i.nome, |d| d.nome.clone()), ..i },
                    }
                })
                .collect();
    }
    a
}

#[cfg(test)]
pub mod testes {
    use super::*;
    use crate::nutrientes::Nutriente::{Carbo, Gordura, Kcal, Proteina, Sodio};

    pub fn alimento(n: u128, nome: &str, grupo: &str, v: &[(Nutriente, f64)]) -> Alimento {
        Alimento {
            id: Uuid::from_u128(n),
            nome: nome.into(),
            grupo: grupo.into(),
            fonte: "Exemplo".into(),
            por_100g: Valores(v.iter().copied().collect()),
            sem_dado: BTreeSet::new(),
            medidas: vec![],
            proprio: false,
            receita: None,
            rende_g: None,
            partes: vec![],
            versao: None,
            fora_da_busca: false,
        }
    }
    pub fn despensa(l: Vec<Alimento>) -> Despensa {
        Despensa(l.into_iter().map(|a| (a.id, a)).collect())
    }
    fn vai(n: u128, gramas: f64) -> Ingrediente {
        Ingrediente {
            alimento_id: Uuid::from_u128(n),
            nome: String::new(),
            gramas,
            medida: None,
            quantidade: None,
        }
    }

    #[test]
    fn receita_divide_pelo_peso_pronto() {
        let d = despensa(vec![
            alimento(
                1,
                "Farinha",
                "Cereais",
                &[(Kcal, 360.0), (Proteina, 10.0), (Carbo, 75.0), (Gordura, 1.0)],
            ),
            alimento(2, "Óleo", "Gorduras", &[(Kcal, 884.0), (Gordura, 100.0)]),
        ]);
        let i = [vai(1, 200.0), vai(2, 50.0)];
        // 720 + 442 = 1162 kcal. Assado, o bolo perde água e pesa 200 g.
        let c = conta(&i, &d, 4.0, Some(200.0));
        assert_eq!(c.por_porcao.de(Kcal), Some(291.0));
        assert_eq!(c.por_100g.de(Kcal), Some(581.0));
        assert_eq!(c.porcao, 50.0);
        assert_eq!(c.por_porcao.de(Gordura), Some(13.0));
        // O óleo não diz proteína nem carboidrato: a conta soma a farinha e avisa.
        assert!(c.sem_dado.contains(&Proteina) && c.sem_dado.contains(&Sodio) && !c.sem_dado.contains(&Kcal));
        assert_eq!(c.por_porcao.de(Sodio), None);
        // Sem o peso pronto, vale o que entrou.
        let c = conta(&i, &d, 4.0, None);
        assert_eq!((c.peso, c.porcao), (250.0, 62.5));
        assert!((c.por_100g.de(Kcal).unwrap() - 464.8).abs() < 1e-9);
        assert_eq!(c.por_porcao.de(Kcal), Some(291.0), "a porção não muda com o peso");
    }
}
