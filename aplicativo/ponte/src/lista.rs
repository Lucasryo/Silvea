//! A lista do dia guardada: o aparelho recebe os pacientes mesmo sem internet, e a tela diz de quando ela é.

use std::collections::BTreeMap;

use chrono::{DateTime, Days, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::lugar::{self, Lugar};
use crate::nuvem::{ItemLista, Lista};

/// A partir daqui a lista é "de antes", e o aparelho que pede observação fica sabendo.
const VELHA_MIN: i64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Dia {
    versao: serde_json::Value,
    conferida_em: DateTime<Utc>,
    itens: Vec<ItemLista>,
}

#[derive(Debug, Default)]
pub struct Listas {
    dias: BTreeMap<NaiveDate, Dia>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResumoLista {
    pub quantos: usize,
    pub conferida_em: DateTime<Utc>,
}

impl Listas {
    pub fn abre(lugar: &Lugar) -> Self {
        Self { dias: lugar::le_json(&lugar.arquivo("lista.json")).unwrap_or_default() }
    }

    /// A Silvea disse que a lista do dia continua esta: vale como conferida agora, sem baixar de novo.
    pub fn confere(&mut self, dia: NaiveDate, versao: &serde_json::Value) -> bool {
        match self.dias.get_mut(&dia) {
            Some(d) if d.versao == *versao && !versao.is_null() => {
                d.conferida_em = Utc::now();
                true
            }
            _ => false,
        }
    }

    pub fn poe(&mut self, dia: NaiveDate, l: Lista) {
        self.dias.insert(dia, Dia { versao: l.versao, conferida_em: Utc::now(), itens: l.itens });
    }

    pub fn idade_min(&self, dia: NaiveDate) -> Option<i64> {
        Some((Utc::now() - self.dias.get(&dia)?.conferida_em).num_minutes())
    }

    /// Só hoje e amanhã ficam no disco: a lista tem nome de paciente.
    pub fn guarda(&mut self, lugar: &Lugar) -> std::io::Result<()> {
        let hoje = Local::now().date_naive();
        self.dias.retain(|d, _| *d >= hoje && *d <= hoje.checked_add_days(Days::new(1)).unwrap_or(hoje));
        lugar::grava_json(&lugar.arquivo("lista.json"), &self.dias)
    }

    /// Tudo o que há para hoje e amanhã, e a hora da lista de hoje se ela já passou de velha.
    pub fn de_agora(&self) -> Option<(Vec<ItemLista>, Option<DateTime<Local>>)> {
        let hoje = Local::now().date_naive();
        let de_hoje = self.dias.get(&hoje)?;
        let velha = (Utc::now() - de_hoje.conferida_em).num_minutes() >= VELHA_MIN;
        let das = velha.then(|| de_hoje.conferida_em.with_timezone(&Local));
        let itens = self.dias.range(hoje..).flat_map(|(_, d)| d.itens.iter().cloned()).collect();
        Some((itens, das))
    }

    pub fn resumo(&self) -> Option<ResumoLista> {
        let d = self.dias.get(&Local::now().date_naive())?;
        Some(ResumoLista { quantos: d.itens.len(), conferida_em: d.conferida_em })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn guarda_so_hoje_e_amanha_e_volta_depois_de_religar() {
        let l =
            Lugar::abre(&std::env::temp_dir().join(format!("ponte-lista-{}", uuid::Uuid::now_v7()))).unwrap();
        let hoje = Local::now().date_naive();
        let lista = |n: usize| Lista { versao: json!("v1"), itens: vec![ItemLista::default(); n] };
        let mut a = Listas::default();
        assert!(a.de_agora().is_none(), "sem lista não se responde lista vazia");
        a.poe(hoje - Days::new(1), lista(9));
        a.poe(hoje, lista(2));
        a.poe(hoje + Days::new(1), lista(1));
        a.guarda(&l).unwrap();
        let mut b = Listas::abre(&l);
        let (itens, das) = b.de_agora().unwrap();
        assert_eq!((itens.len(), das), (3, None));
        assert!(b.confere(hoje, &json!("v1")) && !b.confere(hoje, &json!("v2")));
        b.dias.get_mut(&hoje).unwrap().conferida_em -= chrono::Duration::minutes(20);
        assert!(b.de_agora().unwrap().1.is_some());
        std::fs::remove_dir_all(l.raiz).unwrap();
    }
}
