//! Escuta o que o próprio servidor escreve no registro. Aviso e erro que não são de um pedido, como a fila que não
//! andou, vão também para o painel. O que é de pedido já chega lá pelas medidas.

use std::fmt::{Debug, Write as _};

use tracing::{
    Event, Level, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context, registry::LookupSpan};

#[derive(Default)]
struct Texto {
    fala: String,
    erro: String,
    clinica: String,
}
impl Texto {
    fn onde(&mut self, campo: &Field) -> Option<&mut String> {
        match campo.name() {
            "message" => Some(&mut self.fala),
            // Do banco vem a consulta resumida; o texto inteiro e os outros campos ficam de fora. `porque` é o motivo já
            // em palavras nossas, como o da cobrança que não passou.
            "erro" | "summary" | "error" | "porque" => Some(&mut self.erro),
            "clinica" => Some(&mut self.clinica),
            _ => None,
        }
    }
}
impl Visit for Texto {
    // Sem as aspas de fora, para a limpeza ver só as do próprio texto.
    fn record_str(&mut self, campo: &Field, v: &str) {
        if let Some(t) = self.onde(campo) {
            t.push_str(v);
        }
    }
    fn record_debug(&mut self, campo: &Field, v: &dyn Debug) {
        if let Some(t) = self.onde(campo) {
            // Escrever num texto em memória não falha.
            let _ = write!(t, "{v:?}");
        }
    }
}

pub struct Ouvido;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Ouvido {
    fn on_event(&self, e: &Event<'_>, cx: Context<'_, S>) {
        let m = e.metadata();
        // A partida do programa avisa como ele foi ligado, e a lotação tem conta própria.
        // Recado do banco também não: quem fecha a página no meio de um pedido deixa um "sem transação" para trás.
        if *m.level() > Level::WARN
            || matches!(m.target(), "silvea" | "nucleo::limites" | "sqlx::postgres::notice")
        {
            return;
        }
        if cx.event_scope(e).is_some_and(|mut l| l.any(|s| s.name() == "pedido")) {
            return;
        }
        let mut t = Texto::default();
        e.record(&mut t);
        let texto = if t.erro.is_empty() { t.fala } else { format!("{}: {}", t.fala, t.erro) };
        nucleo::diario::solta(*m.level() == Level::ERROR, m.target(), &texto, t.clinica.parse().ok());
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use tracing_subscriber::prelude::*;

    #[test]
    fn so_ouve_o_que_nao_e_de_pedido() {
        let _ = nucleo::diario::tira_soltos();
        tracing::subscriber::with_default(tracing_subscriber::registry().with(Ouvido), || {
            tracing::warn!(target: "teste::fila", erro = "banco \"Nair Coelho\"", "a fila não andou");
            tracing::info!(target: "teste::fila", "tudo certo");
            tracing::warn!(target: "sqlx::postgres::notice", "there is no transaction in progress");
            tracing::info_span!("pedido")
                .in_scope(|| tracing::error!(target: "teste::fila", "isto é do pedido"));
        });
        let l: Vec<_> = nucleo::diario::tira_soltos()
            .into_iter()
            .filter(|s| s.alvo.ends_with("fila") || s.alvo.ends_with("notice"))
            .collect();
        assert_eq!(l.len(), 1);
        assert!(!l[0].grave && !l[0].texto.contains("Nair"), "{}", l[0].texto);
        assert_eq!(l[0].clinica, None);
    }

    #[test]
    fn leva_a_clinica_e_o_motivo() {
        let clinica = nucleo::novo_id();
        let porque = String::from("a chave não serve: falta permissão nela");
        tracing::subscriber::with_default(tracing_subscriber::registry().with(Ouvido), || {
            tracing::warn!(target: "teste::cobranca", %clinica, %porque, usuario = "Nair", "quem cobra não respondeu direito");
        });
        let l: Vec<_> =
            nucleo::diario::tira_soltos().into_iter().filter(|s| s.alvo == "teste::cobranca").collect();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].clinica, Some(clinica));
        assert_eq!(l[0].texto, "quem cobra não respondeu direito: a chave não serve: falta permissão nela");
    }
}
