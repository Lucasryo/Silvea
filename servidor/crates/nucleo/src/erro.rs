use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::{
    chave::Chave,
    diario::{Codigo, Falha},
};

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
    /// Recusa a outro programa, que decide pelo número da resposta. `espera` é em segundos.
    #[error("{codigo}: {mensagem}")]
    Recusa { status: StatusCode, codigo: &'static str, mensagem: String, espera: Option<i64> },
    /// Pedido errado. `codigo` é estável, a tela usa para decidir o que mostrar.
    #[error("{codigo}: {mensagem}")]
    Invalido { codigo: &'static str, mensagem: String },
    /// O estado atual não permite: horário ocupado, já assinado.
    #[error("{codigo}: {mensagem}")]
    Conflito { codigo: &'static str, mensagem: String },
    /// O link do celular não abriu. Diz o que a tela deve perguntar, e nada sobre de quem ele é. `esgotou`: errou as
    /// vezes que podia, e o link fechou de vez.
    #[error("link fechado")]
    LinkFechado { chave: Chave, esgotou: bool },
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
    /// Duas gravações se travaram, ou uma esperou demais pela outra. O banco desfez esta inteira: repetir é seguro.
    fn esbarrou(&self) -> bool {
        matches!(self, Self::Banco(sqlx::Error::Database(e))
            if matches!(e.code().as_deref(), Some("40P01" | "40001" | "55P03")))
    }
}

/// Quanto falta, como gente diz: `40 segundos`, `20 minutos`, `5 horas e 20 minutos`. Arredonda para cima, para ninguém
/// voltar cedo demais.
#[must_use]
pub fn espera_de_gente(segundos: i64) -> String {
    let conta = |n: i64, um: &str| format!("{n} {um}{}", if n == 1 { "" } else { "s" });
    let s = segundos.max(1);
    let m = (s + 59) / 60;
    match (s, m / 60, m % 60) {
        (..=90, ..) => conta(s, "segundo"),
        (_, 0, _) => conta(m, "minuto"),
        (_, h, 0) => conta(h, "hora"),
        (_, h, m) => format!("{} e {}", conta(h, "hora"), conta(m, "minuto")),
    }
}

/// Quem já assinou continua com a ficha. Dito igual na tela e no desfazer.
pub(crate) const FICHA_TEM_DONA: &str = "Esta ficha já escreveu no prontuário e não muda de conta. Para outra pessoa, crie uma \
     ficha nova. Se é a mesma pessoa em outra conta, ela confirma antes, na conta de hoje, que vai trocar.";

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
                (StatusCode::FORBIDDEN, "modulo_desligado", "A clínica não usa este recurso.".into())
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
                format!("Muitas tentativas. Espere {}.", espera_de_gente(*segundos)),
            ),
            Self::Invalido { codigo, mensagem } => {
                (StatusCode::UNPROCESSABLE_ENTITY, *codigo, mensagem.clone())
            }
            Self::Recusa { status, codigo, mensagem, .. } => (*status, *codigo, mensagem.clone()),
            Self::Conflito { codigo, mensagem } => (StatusCode::CONFLICT, *codigo, mensagem.clone()),
            Self::LinkFechado { esgotou: true, .. } => (
                StatusCode::TOO_MANY_REQUESTS,
                "muitas_tentativas",
                "Foram cinco erros, e este link fechou. Peça outro à clínica.".into(),
            ),
            Self::LinkFechado { chave, .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "link_fechado",
                format!(
                    "Não deu para abrir. Confira {}. Se continuar, peça outro link à clínica.",
                    match chave {
                        Chave::Nascimento => "a data de nascimento",
                        Chave::Telefone => "os 4 últimos números do telefone",
                    }
                ),
            ),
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
            // O plano acabou. A frase vem pronta do banco e só leva o número do teto.
            Self::Banco(sqlx::Error::Database(e))
                if e.constraint().is_some_and(|r| r.starts_with("limite_")) && e.table().is_none() =>
            {
                (StatusCode::CONFLICT, "limite_do_plano", e.message().to_owned())
            }
            // Vale em toda rota que escreve na ficha: a regra é do banco, e a frase é uma só.
            Self::Banco(sqlx::Error::Database(e)) if e.constraint() == Some("paciente_faleceu") => (
                StatusCode::CONFLICT,
                "paciente_faleceu",
                "Esta ficha tem óbito registrado e fica só para leitura.".into(),
            ),
            // A ficha de quem atende é de uma conta só, e o registro, de uma ficha só. Vale para a tela, o lote e o desfazer.
            Self::Banco(sqlx::Error::Database(e)) if e.constraint() == Some("ficha_tem_dona") => {
                (StatusCode::CONFLICT, "ficha_tem_dona", FICHA_TEM_DONA.into())
            }
            Self::Banco(sqlx::Error::Database(e)) if e.constraint() == Some("registro_de_outra_ficha") => (
                StatusCode::CONFLICT,
                "registro_repetido",
                "Este registro já é de outra ficha desta clínica. Se a pessoa voltou a atender, religue a ficha dela.".into(),
            ),
            Self::Banco(sqlx::Error::Database(e)) if e.constraint() == Some("assina_quem_esta_na_ficha") => (
                StatusCode::CONFLICT,
                "ficha_mudou",
                "A ficha de quem atende mudou de conta. Entre de novo antes de assinar.".into(),
            ),
            // Letra que o banco não guarda, como a nula, ou data fora do calendário: o erro é do que veio.
            Self::Banco(sqlx::Error::Database(e))
                if matches!(e.code().as_deref(), Some("22021" | "22P05" | "22008")) =>
            {
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "pedido_invalido",
                    "Há uma letra ou uma data que não dá para guardar. Escreva de novo.".into(),
                )
            }
            // O mesmo envio chegou duas vezes ao mesmo tempo, e o primeiro ganhou. A tela tenta de novo sozinha, e aí a
            // rota responde com o que já está guardado.
            Self::Banco(sqlx::Error::Database(e))
                if e.is_unique_violation() && e.constraint().is_some_and(|r| r.ends_with("_pkey")) =>
            {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "cheio",
                    "Isto já está guardado. Atualize a tela para ver.".into(),
                )
            }
            _ if self.esbarrou() => {
                tracing::warn!(erro = %self, "duas gravações se esbarraram");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "cheio",
                    "Outra pessoa está gravando isto agora. Tente de novo em instantes.".into(),
                )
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
        if let Self::LinkFechado { chave, .. } = &self {
            corpo["erro"]["chave"] = chave.nome().into();
        }
        let mut r = (status, Json(corpo)).into_response();
        let espera = match &self {
            Self::MuitasTentativas { segundos }
            | Self::FilaCheia { segundos }
            | Self::Recusa { espera: Some(segundos), .. } => Some((*segundos).max(1)),
            _ if status == StatusCode::SERVICE_UNAVAILABLE => Some(1),
            _ => None,
        };
        if let Some(s) = espera {
            r.headers_mut().insert(header::RETRY_AFTER, s.into());
        }
        // Para quem mede, do lado de fora: a tela não vê.
        r.extensions_mut().insert(Codigo(codigo));
        if status == StatusCode::INTERNAL_SERVER_ERROR || self.esbarrou() {
            r.extensions_mut().insert(Falha(self.to_string()));
        }
        r
    }
}

/// Só código, tabela e regra. Mensagem do banco e erro de leitura de coluna podem repetir o valor da linha.
fn do_banco(e: &sqlx::Error) -> String {
    crate::banco::anota_queda(e);
    match e {
        sqlx::Error::Database(e) => {
            let codigo = e.code().unwrap_or_default();
            let mut t = format!("Banco: {}, código \"{codigo}\"", que_foi(&codigo));
            for (nome, v) in [("tabela", e.table()), ("regra", e.constraint())] {
                if let Some(v) = v {
                    t += &format!(", {nome} {v}");
                }
            }
            t
        }
        e => format!("Banco: {}", tipo(e)),
    }
}

/// O código do banco em palavras, para quem abre o erro no painel não precisar da tabela dele.
fn que_foi(codigo: &str) -> &'static str {
    match codigo {
        "57014" => "a consulta demorou demais e parou",
        "40P01" => "duas gravações se travaram",
        "40001" => "duas gravações ao mesmo tempo",
        "55P03" => "esperou demais por uma linha presa",
        "23505" => "registro repetido",
        "23503" => "aponta para algo que não existe",
        "23514" => "valor fora da regra",
        "23502" => "faltou um valor obrigatório",
        "22001" => "texto maior que o campo",
        "42501" => "sem permissão",
        "42883" => "função ou tipo que não combina",
        "42703" => "coluna que não existe",
        "42P01" => "tabela que não existe",
        "53300" => "sem conexão livre",
        "53100" => "disco cheio",
        "P0001" => "recusado por uma regra nossa",
        c => match c.get(..2).unwrap_or_default() {
            "08" => "caiu a conexão",
            "22" => "valor que não serve",
            "42" => "consulta escrita errada",
            "53" => "sem recurso no servidor",
            "57" => "banco fechando ou reiniciando",
            _ => "recusou o pedido",
        },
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
    use super::{Erro, espera_de_gente};

    #[test]
    fn a_espera_e_dita_como_gente_diz() {
        for (s, t) in [
            (0, "1 segundo"),
            (60, "60 segundos"),
            (91, "2 minutos"),
            (300, "5 minutos"),
            (3_600, "1 hora"),
            (3_601, "1 hora e 1 minuto"),
            (19_200, "5 horas e 20 minutos"),
        ] {
            assert_eq!(espera_de_gente(s), t);
        }
    }

    #[test]
    fn o_registro_nao_repete_o_valor_da_linha() {
        let e = Erro::from(sqlx::Error::ColumnDecode {
            index: "\"nota\"".into(),
            source: "Nair Coelho, penicilina".into(),
        });
        assert_eq!(e.to_string(), "Banco: leitura da coluna \"nota\"");
        assert_eq!(Erro::from(sqlx::Error::Decode("Nair".into())).to_string(), "Banco: leitura");
    }
}
