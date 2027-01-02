//! A alergia que um texto livre encosta: o cuidado da internação, o recado do box. É a mesma regra da receita, e aqui
//! só destaca. Não trava nem diz dose.

use std::sync::Arc;

use nucleo::{App, Resposta, Sessao, areas, banco::Tx};
use uuid::Uuid;

use crate::{
    avisos::{self, Alergia},
    catalogo::{self, Catalogo},
    passado::Passado,
};

pub struct Cita(Arc<Catalogo>);

impl Cita {
    /// Chame antes de abrir a transação: o catálogo pode ir ao banco.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn le(app: &App, s: &Sessao) -> Resposta<Self> {
        Ok(Self(catalogo::do_banco(app, s).await?))
    }

    /// As alergias escritas em algum texto da pessoa e que a ficha não tem.
    ///
    /// # Errors
    /// Quando o banco não responde.
    pub async fn escritas(&self, tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<Vec<String>> {
        let outra = areas::de_outra(tx, s).await?;
        let p = Passado::le(tx, s, &self.0, paciente, None, &outra).await?;
        Ok(p.escritas.into_iter().map(|e| e.substancia).collect())
    }

    /// Quais destas alergias o texto cita, pelo nome, pela marca ou pela família.
    #[must_use]
    pub fn em<'a>(&self, texto: &str, alergias: &[&'a str]) -> Vec<&'a str> {
        let cita = |a: &&&str| {
            let a = Alergia { id: Uuid::nil(), substancia: (**a).to_owned(), informada: false };
            avisos::encosta(&a, texto, &self.0)
        };
        alergias.iter().filter(cita).copied().collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_cuidado_que_cita_a_alergia_aparece() {
        let c = Cita(Arc::new(crate::catalogo::testes::exemplo()));
        let a = ["Dipirona", "Penicilina", "Frango"];
        assert_eq!(c.em("Aplicar dipirona 25 mg/kg", &a), ["Dipirona"]);
        assert_eq!(c.em("NOVALGINA gotas às 8", &a), ["Dipirona"]);
        assert_eq!(c.em("amoxicilina com a comida de frango", &a), ["Penicilina", "Frango"]);
        for t in ["Temperatura", "Olhar o soro", "Trocar a água"] {
            assert!(c.em(t, &a).is_empty(), "{t}");
        }
    }
}
