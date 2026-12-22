use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

pub type Resposta<T> = Result<T, Erro>;

/// Todo erro que chega à tela. O texto é para a pessoa: curto, sem jargão e com saída.
#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("sem sessão")]
    SemSessao,
    #[error("sem acesso")]
    SemAcesso,
    /// Entrou com a senha que outra pessoa deu: antes de tudo, escolhe a própria.
    #[error("senha provisória")]
    TroqueASenha,
    #[error("módulo desligado")]
    ModuloDesligado,
    #[error("não encontrado")]
    NaoEncontrado,
    #[error("versão antiga")]
    VersaoAntiga,
    #[error("sistema cheio")]
    Cheio,
    /// Muita gente entrando ao mesmo tempo. Leva o tempo para tentar de novo.
    #[error("fila cheia")]
    FilaCheia { segundos: i64 },
    #[error("muitas tentativas")]
    MuitasTentativas { segundos: i64 },
    /// Pedido errado. `codigo` é estável, a tela usa para decidir o que mostrar.
    #[error("{codigo}: {mensagem}")]
    Invalido { codigo: &'static str, mensagem: String },
    /// O estado atual não permite: horário ocupado, já assinado.
    #[error("{codigo}: {mensagem}")]
    Conflito { codigo: &'static str, mensagem: String },
    /// Algo mudou entre a prévia do desfazer e o sim. Leva a prévia nova, para a pessoa conferir ali mesmo.
    #[error("prévia velha")]
    PreviaVelha(Box<serde_json::Value>),
    /// Sem os valores da linha: o texto cai no registro do servidor, e pode haver dado de paciente no meio.
    #[error("{}", do_banco(.0))]
    Banco(#[from] sqlx::Error),
    #[error("interno: {0}")]
    Interno(String),
}

impl Erro {
    pub fn invalido(codigo: &'static str, mensagem: impl Into<String>) -> Self {
        Self::Invalido { codigo, mensagem: mensagem.into() }
    }
    pub fn conflito(codigo: &'static str, mensagem: impl Into<String>) -> Self {
        Self::Conflito { codigo, mensagem: mensagem.into() }
    }
    /// Nome da regra do banco que barrou, para trocar por um recado claro.
    #[must_use]
    pub fn regra(&self) -> Option<&str> {
        match self {
            Self::Banco(sqlx::Error::Database(e)) => e.constraint(),
            _ => None,
        }
    }
}

impl IntoResponse for Erro {
    fn into_response(self) -> Response {
        let (status, codigo, mensagem) = match &self {
            Self::SemSessao => {
                (StatusCode::UNAUTHORIZED, "sem_sessao", "Entre de novo para continuar.".into())
            }
            Self::SemAcesso => {
                (StatusCode::FORBIDDEN, "sem_acesso", "Seu acesso não inclui esta ação.".into())
            }
            Self::TroqueASenha => (
                StatusCode::FORBIDDEN,
                "troque_a_senha",
                "Escolha a sua senha para continuar. A de agora foi dada por outra pessoa.".into(),
            ),
            Self::ModuloDesligado => {
                (StatusCode::FORBIDDEN, "modulo_desligado", "A clínica não usa este módulo.".into())
            }
            Self::NaoEncontrado => (StatusCode::NOT_FOUND, "nao_encontrado", "Isto não existe mais.".into()),
            Self::VersaoAntiga => (
                StatusCode::CONFLICT,
                "versao_antiga",
                "Outra pessoa mudou isto agora. Confira antes de salvar.".into(),
            ),
            Self::Cheio => (
                StatusCode::SERVICE_UNAVAILABLE,
                "cheio",
                "Muita gente ao mesmo tempo. Tentando de novo em instantes.".into(),
            ),
            Self::FilaCheia { segundos } => (
                StatusCode::SERVICE_UNAVAILABLE,
                "cheio",
                format!("Muita gente entrando agora. Tentando de novo em {segundos} segundos."),
            ),
            Self::MuitasTentativas { segundos } => (
                StatusCode::TOO_MANY_REQUESTS,
                "muitas_tentativas",
                format!("Muitas tentativas. Espere {segundos} segundos."),
            ),
            Self::Invalido { codigo, mensagem } => {
                (StatusCode::UNPROCESSABLE_ENTITY, *codigo, mensagem.clone())
            }
            Self::Conflito { codigo, mensagem } => (StatusCode::CONFLICT, *codigo, mensagem.clone()),
            Self::PreviaVelha(_) => (
                StatusCode::CONFLICT,
                "previa_velha",
                "Isto mudou enquanto você olhava. Confira de novo.".into(),
            ),
            Self::Banco(sqlx::Error::PoolTimedOut) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "cheio",
                "Muita gente ao mesmo tempo. Tente de novo.".into(),
            ),
            Self::Banco(sqlx::Error::RowNotFound) => {
                (StatusCode::NOT_FOUND, "nao_encontrado", "Isto não existe mais.".into())
            }
            Self::Banco(_) | Self::Interno(_) => {
                // O detalhe fica no registro do servidor. Mensagem do banco pode citar dado de paciente.
                tracing::error!(erro = %self, "erro interno");
                (StatusCode::INTERNAL_SERVER_ERROR, "interno", "Algo falhou aqui. Nada foi salvo.".into())
            }
        };
        let mut corpo = json!({ "erro": { "codigo": codigo, "mensagem": mensagem } });
        if let Self::PreviaVelha(p) = &self {
            corpo["previa"] = (**p).clone();
        }
        let mut r = (status, Json(corpo)).into_response();
        let espera = match &self {
            Self::MuitasTentativas { segundos } | Self::FilaCheia { segundos } => Some((*segundos).max(1)),
            _ if status == StatusCode::SERVICE_UNAVAILABLE => Some(1),
            _ => None,
        };
        if let Some(s) = espera {
            r.headers_mut().insert(header::RETRY_AFTER, s.into());
        }
        r
    }
}

/// Só código, tabela e regra. Mensagem do banco e erro de leitura de coluna podem repetir o valor da linha.
fn do_banco(e: &sqlx::Error) -> String {
    match e {
        sqlx::Error::Database(e) => {
            format!("banco {:?} tabela {:?} regra {:?}", e.code(), e.table(), e.constraint())
        }
        e => format!("banco {}", tipo(e)),
    }
}

fn tipo(e: &sqlx::Error) -> String {
    match e {
        sqlx::Error::Io(e) => format!("sem conexão: {}", e.kind()),
        sqlx::Error::ColumnDecode { index, .. } => format!("leitura da coluna {index}"),
        sqlx::Error::ColumnNotFound(c) => format!("coluna {c} não existe"),
        sqlx::Error::PoolClosed => "grupo fechado".into(),
        sqlx::Error::Decode(_) => "leitura".into(),
        sqlx::Error::Protocol(_) => "protocolo".into(),
        sqlx::Error::Tls(_) => "tls".into(),
        _ => "outro".into(),
    }
}

impl From<JsonRejection> for Erro {
    fn from(r: JsonRejection) -> Self {
        // Só o tipo do erro: o texto completo repete o valor que veio, que pode ser nome ou CPF.
        tracing::debug!(motivo = r.status().as_u16(), "corpo recusado");
        Self::invalido("pedido_invalido", "O pedido veio incompleto.")
    }
}
impl From<QueryRejection> for Erro {
    fn from(_: QueryRejection) -> Self {
        Self::invalido("pedido_invalido", "O endereço veio incompleto.")
    }
}
impl From<PathRejection> for Erro {
    fn from(_: PathRejection) -> Self {
        Self::NaoEncontrado
    }
}

/// `Json` e `Query` que devolvem o nosso formato de erro. Use sempre estes nas rotas.
#[derive(axum::extract::FromRequest)]
#[from_request(via(axum::Json), rejection(Erro))]
pub struct Corpo<T>(pub T);

#[derive(axum::extract::FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(Erro))]
pub struct Busca<T>(pub T);

#[derive(axum::extract::FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(Erro))]
pub struct Caminho<T>(pub T);

#[cfg(test)]
mod testes {
    use super::Erro;

    #[test]
    fn o_registro_nao_repete_o_valor_da_linha() {
        let e = Erro::from(sqlx::Error::ColumnDecode {
            index: "\"nota\"".into(),
            source: "Nair Coelho, penicilina".into(),
        });
        assert_eq!(e.to_string(), "banco leitura da coluna \"nota\"");
        assert_eq!(Erro::from(sqlx::Error::Decode("Nair".into())).to_string(), "banco leitura");
    }
}
