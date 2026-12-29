//! Catálogo de medicamentos em memória. É igual para todas as clínicas, não tem dado de ninguém e quase não
//! muda: a busca a cada tecla e a conferência da receita não vão ao banco.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
    time::Duration,
};

use axum::{Json, extract::State};
use moka::future::Cache;
use nucleo::{App, Permissao, Resposta, Sessao, erro::Busca, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    avisos,
    forma::{Forma, forma},
    texto::{limpa, palavras},
};

/// Em que folha o remédio sai. A ordem é do mais simples ao mais cuidadoso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Folha {
    #[default]
    Simples,
    Antibiotico,
    Controlado,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Remedio {
    pub id: Uuid,
    pub nome: String,
    pub unidade: String,
    pub tipo: Folha,
    /// Da Portaria 344: `C1`, `B1`. Vazio no que não é controlado, ou quando o catálogo ainda não diz.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lista: Option<String>,
    /// A primeira é o remédio; as outras são companheiras ou a família.
    #[serde(skip)]
    pub substancias: Vec<String>,
    #[serde(skip)]
    #[sqlx(skip)]
    nome_limpo: String,
}

#[derive(Debug, Default)]
pub struct Catalogo {
    /// Em ordem de nome.
    remedios: Vec<Remedio>,
    por_id: HashMap<Uuid, usize>,
    /// Primeira substância, e o remédio mais simples que a leva.
    por_substancia: HashMap<String, usize>,
}

impl Catalogo {
    #[must_use]
    pub fn novo(mut remedios: Vec<Remedio>) -> Self {
        for r in &mut remedios {
            r.nome_limpo = limpa(&r.nome);
            for s in &mut r.substancias {
                *s = palavras(s).join(" ");
            }
        }
        remedios.sort_by(|a, b| a.nome_limpo.cmp(&b.nome_limpo));
        let por_id = remedios.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
        let mut por_substancia: HashMap<String, usize> = HashMap::new();
        for (i, r) in remedios.iter().enumerate() {
            if let Some(s) = r.substancias.first() {
                let j = por_substancia.entry(s.clone()).or_insert(i);
                if r.substancias.len() < remedios[*j].substancias.len() {
                    *j = i;
                }
            }
        }
        Self { remedios, por_id, por_substancia }
    }

    pub fn acha(&self, id: Uuid) -> Option<&Remedio> {
        self.por_id.get(&id).map(|i| &self.remedios[*i])
    }

    #[cfg(test)]
    pub fn do_nome(&self, nome: &str) -> Option<&Remedio> {
        self.remedios.iter().find(|r| r.nome == nome)
    }

    /// É o nome inteiro de uma substância do catálogo?
    pub fn e_substancia(&self, nome: &str) -> bool {
        self.por_substancia.contains_key(nome)
    }

    /// Remédios do catálogo citados num nome escrito à mão, por substância de até três palavras.
    pub fn citados<'a>(&'a self, p: &'a [String]) -> impl Iterator<Item = &'a Remedio> {
        (1..=3)
            .flat_map(|n| p.windows(n))
            .filter_map(|j| self.por_substancia.get(&j.join(" ")).map(|i| &self.remedios[*i]))
    }

    /// Cada palavra da busca é começo de alguma palavra do nome. Quem começa pela busca vem antes.
    fn busca(&self, texto: &str) -> Vec<&Remedio> {
        self.acham(texto).take(20).collect()
    }

    /// A mesma busca com os injetáveis na frente. Na infusão, a dipirona de injetar não pode ficar atrás de nove de boca.
    fn busca_injetavel(&self, texto: &str) -> Vec<&Remedio> {
        let (antes, depois): (Vec<_>, Vec<_>) =
            self.acham(texto).partition(|r| forma(&r.nome, Some(&r.unidade)) == Some(Forma::Injetavel));
        antes.into_iter().chain(depois).take(20).collect()
    }

    fn acham(&self, texto: &str) -> impl Iterator<Item = &Remedio> {
        let (inteira, busca) = (limpa(texto.trim()), palavras(texto));
        let serve = move |r: &&Remedio| {
            busca.iter().all(|b| {
                r.nome_limpo.split(|c: char| !c.is_alphanumeric()).any(|p| p.starts_with(b.as_str()))
            })
        };
        let (primeiros, outros): (Vec<_>, Vec<_>) =
            self.remedios.iter().filter(serve).partition(|r| r.nome_limpo.starts_with(&inteira));
        primeiros.into_iter().chain(outros)
    }
}

impl Catalogo {
    /// O que a pessoa disse, pelo nome do catálogo ou pela marca. O tamanho dito ("de 500") não esconde os outros.
    pub fn do_nome_ou_marca(&self, texto: &str) -> Vec<&Remedio> {
        let p = palavras(texto);
        if p.is_empty() {
            return vec![];
        }
        let v = self.busca(texto);
        if !v.is_empty() {
            return v;
        }
        let nome: Vec<_> =
            p.iter().filter(|w| !w.starts_with(|c: char| c.is_ascii_digit())).cloned().collect();
        let leva = avisos::da_marca(&nome).and_then(|l| l.first().copied());
        self.busca(leva.map_or_else(|| nome.join(" "), str::to_owned).as_str())
    }
}

/// Uma entrada por banco. O catálogo só muda em migração, então cinco minutos de atraso não atrapalham.
static CATALOGOS: LazyLock<Cache<String, Arc<Catalogo>>> =
    LazyLock::new(|| Cache::builder().max_capacity(64).time_to_live(Duration::from_secs(300)).build());

/// # Errors
/// Quando o banco não responde.
pub async fn do_banco(app: &App, s: &Sessao) -> Resposta<Arc<Catalogo>> {
    if let Some(c) = CATALOGOS.get(app.config.banco_url.as_str()).await {
        return Ok(c);
    }
    let mut tx = app.tx(s).await?;
    let lista =
        sqlx::query_as::<_, Remedio>("select id, nome, unidade, tipo, lista, substancias from medicamentos")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    let c = Arc::new(Catalogo::novo(lista));
    CATALOGOS.insert(app.config.banco_url.clone(), c.clone()).await;
    Ok(c)
}

#[derive(Deserialize)]
pub struct Procura {
    #[serde(default)]
    busca: String,
    /// A folha de infusão pede: os de injetar vêm antes.
    #[serde(default)]
    injetavel: bool,
}

pub async fn busca(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Procura>) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    let c = do_banco(&app, &s).await?;
    // Ninguém digita nome de remédio com mais de 80 letras.
    let texto: String = p.busca.chars().take(80).collect();
    let itens = if p.injetavel { c.busca_injetavel(&texto) } else { c.busca(&texto) };
    Ok(Json(json!({ "itens": itens })))
}

#[cfg(test)]
pub mod testes {
    use super::*;

    pub fn remedio(n: u128, nome: &str, tipo: Folha, substancias: &[&str]) -> Remedio {
        Remedio {
            lista: None,
            id: Uuid::from_u128(n),
            nome: nome.into(),
            unidade: "comprimido".into(),
            tipo,
            substancias: substancias.iter().map(ToString::to_string).collect(),
            nome_limpo: String::new(),
        }
    }

    pub fn exemplo() -> Catalogo {
        use Folha::{Antibiotico, Controlado, Simples};
        Catalogo::novo(vec![
            remedio(1, "Paracetamol 500 mg", Simples, &["paracetamol"]),
            remedio(2, "Losartana 50 mg", Simples, &["losartana"]),
            remedio(3, "Ibuprofeno 400 mg", Simples, &["ibuprofeno", "anti-inflamatorio"]),
            remedio(
                4,
                "Amoxicilina com clavulanato 875 mg",
                Antibiotico,
                &["amoxicilina", "penicilina", "acido clavulanico"],
            ),
            remedio(5, "Amoxicilina 500 mg", Antibiotico, &["amoxicilina", "penicilina"]),
            remedio(6, "Azitromicina 500 mg", Antibiotico, &["azitromicina", "macrolideo"]),
            remedio(7, "Claritromicina 500 mg", Antibiotico, &["claritromicina", "macrolideo"]),
            remedio(8, "Sertralina 50 mg", Controlado, &["sertralina"]),
            remedio(9, "Vitamina D 1.000 UI", Simples, &["colecalciferol"]),
            remedio(10, "Dipirona 500 mg", Simples, &["dipirona"]),
        ])
    }

    #[test]
    fn busca_por_comeco_de_palavra_sem_acento() {
        let c = exemplo();
        let nomes = |b: &str| c.busca(b).iter().map(|r| r.nome.clone()).collect::<Vec<_>>();
        assert_eq!(nomes("AMÓX"), ["Amoxicilina 500 mg", "Amoxicilina com clavulanato 875 mg"]);
        assert_eq!(nomes("clav"), ["Amoxicilina com clavulanato 875 mg"]);
        assert_eq!(nomes("cla"), ["Claritromicina 500 mg", "Amoxicilina com clavulanato 875 mg"]);
        assert_eq!(nomes("amox 875"), ["Amoxicilina com clavulanato 875 mg"]);
        assert!(nomes("micina").is_empty());
        assert_eq!(nomes("").len(), 10);
    }

    #[test]
    fn citado_prefere_o_remedio_mais_simples() {
        let c = exemplo();
        let p = palavras("Amoxicilina suspensão 250 mg");
        assert_eq!(c.citados(&p).map(|r| r.id.as_u128()).collect::<Vec<_>>(), [5]);
    }

    #[test]
    fn folha_mais_cuidadosa_e_a_maior() {
        assert!(Folha::Controlado > Folha::Antibiotico && Folha::Antibiotico > Folha::Simples);
    }
}
