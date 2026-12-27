//! O caminho de um compromisso no dia, do marcado ao finalizado.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub enum Situacao {
    Marcado,
    Confirmado,
    Chegou,
    Atendimento,
    Finalizado,
    Faltou,
    Cancelado,
}

use Situacao::{Atendimento, Cancelado, Chegou, Confirmado, Faltou, Finalizado, Marcado};

impl Situacao {
    pub const TODAS: [Self; 7] = [Marcado, Confirmado, Chegou, Atendimento, Finalizado, Faltou, Cancelado];

    pub fn nome(self) -> &'static str {
        match self {
            Marcado => "marcado",
            Confirmado => "confirmado",
            Chegou => "chegou",
            Atendimento => "atendimento",
            Finalizado => "finalizado",
            Faltou => "faltou",
            Cancelado => "cancelado",
        }
    }
}

/// Todo toque errado no balcão se desfaz com um passo para trás. `finalizado` volta enquanto não houver evolução
/// encerrada: isso quem confere é o banco, no mesmo comando.
/// `edita` é quem tem `EditarAgenda`: só essa pessoa cancela e reabre o cancelado.
pub fn pode(de: Situacao, para: Situacao, edita: bool) -> bool {
    match (de, para) {
        (Marcado, Confirmado | Chegou | Atendimento | Faltou)
        | (Confirmado, Marcado | Chegou | Atendimento | Faltou)
        | (Chegou, Marcado | Confirmado | Atendimento | Faltou)
        | (Atendimento, Chegou | Finalizado)
        | (Finalizado, Atendimento)
        // Chegou atrasado, ou a falta foi engano.
        | (Faltou, Marcado | Chegou) => true,
        (Marcado | Confirmado | Chegou | Faltou, Cancelado) | (Cancelado, Marcado) => edita,
        _ => false,
    }
}

/// O nome do que a pessoa fez, para o histórico e para o desfazer.
pub fn acao(de: Situacao, para: Situacao) -> &'static str {
    match (de, para) {
        (Cancelado, _) => "reabriu",
        (Atendimento, Chegou) | (Finalizado, _) | (_, Marcado) => "voltou",
        (_, Confirmado) => "confirmou",
        (_, Chegou) => "chegou",
        (_, Atendimento) => "comecou",
        (_, Finalizado) => "finalizou",
        (_, Faltou) => "faltou",
        (_, Cancelado) => "cancelou",
    }
}

/// O passo tira a visita do caminho, ou volta a chegada: o que a pessoa pagou não vai junto.
pub fn deixa_dinheiro(de: Situacao, para: Situacao) -> bool {
    matches!(para, Cancelado | Faltou)
        || matches!((de, para), (Chegou, Marcado | Confirmado) | (Cancelado | Faltou, Marcado | Chegou))
}

/// Passo para a frente que só existe no dia do horário. Voltar um passo dado por engano vale em qualquer dia.
pub fn so_no_dia(de: Situacao, para: Situacao) -> bool {
    matches!(para, Chegou | Atendimento | Finalizado | Faltou)
        && !matches!((de, para), (Atendimento, Chegou) | (Finalizado, Atendimento))
}

/// De onde o passo até `para` só vale no dia do horário.
pub fn origens_do_dia(para: Situacao) -> Vec<&'static str> {
    Situacao::TODAS.into_iter().filter(|de| so_no_dia(*de, para)).map(Situacao::nome).collect()
}

/// De onde se chega a `para`. O banco confere no mesmo comando que muda.
pub fn origens(para: Situacao, edita: bool) -> Vec<&'static str> {
    Situacao::TODAS.into_iter().filter(|de| pode(*de, para, edita)).map(Situacao::nome).collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_no_dia_o_que_anda_para_a_frente() {
        assert_eq!(origens_do_dia(Finalizado).len(), 7);
        assert!(!origens_do_dia(Chegou).contains(&"atendimento"), "voltar um passo vale sempre");
        assert!(!origens_do_dia(Atendimento).contains(&"finalizado"));
        for para in [Marcado, Confirmado, Cancelado] {
            assert!(origens_do_dia(para).is_empty(), "{para:?}");
        }
    }

    #[test]
    fn dia_comum_vai_ate_o_fim() {
        for (de, para) in
            [(Marcado, Confirmado), (Confirmado, Chegou), (Chegou, Atendimento), (Atendimento, Finalizado)]
        {
            assert!(pode(de, para, false), "{de:?} para {para:?}");
        }
    }

    #[test]
    fn finalizado_so_volta_para_o_atendimento_e_ninguem_vai_para_onde_ja_esta() {
        for s in Situacao::TODAS {
            assert_eq!(pode(Finalizado, s, true), s == Atendimento, "{s:?}");
            assert!(!pode(s, s, true), "{s:?}");
        }
    }

    #[test]
    fn nao_pula_o_atendimento_nem_cancela_no_meio_dele() {
        assert_eq!(origens(Finalizado, true), ["atendimento"]);
        assert_eq!(acao(Atendimento, Chegou), "voltou");
        assert_eq!(acao(Marcado, Chegou), "chegou");
        assert!(!pode(Atendimento, Cancelado, true) && !pode(Atendimento, Faltou, true));
    }

    #[test]
    fn cancelar_e_reabrir_e_so_de_quem_edita_a_agenda() {
        assert!(origens(Cancelado, false).is_empty());
        assert_eq!(origens(Cancelado, true), ["marcado", "confirmado", "chegou", "faltou"]);
        assert!(!pode(Cancelado, Marcado, false) && pode(Cancelado, Marcado, true));
        assert!(!pode(Cancelado, Chegou, true), "reabre primeiro");
    }

    #[test]
    fn nome_e_o_mesmo_no_banco_no_json_e_aqui() {
        for s in Situacao::TODAS {
            assert_eq!(serde_json::to_value(s).unwrap(), s.nome());
        }
    }
}
