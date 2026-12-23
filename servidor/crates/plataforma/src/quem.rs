use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use nucleo::{
    Erro, Resposta,
    medidas::aparelho,
    sessao::{exige_marca, resume},
};
use uuid::Uuid;

use crate::Casa;

/// Outro nome e outra tabela: o cookie da clínica não abre a plataforma, nem o contrário.
pub const COOKIE: &str = "silvea_plataforma";

/// O que cada um da equipe pode mudar. Ver, todos veem: aqui não há dado de paciente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    /// Tudo, e só ele põe gente, muda papel e cria chave.
    Dono,
    /// O sistema de pé: recursos, erros, alertas e incidentes.
    Operacao,
    /// As clínicas: cadastro, chegada, recados e o que cada uma ganha à parte.
    Atendimento,
    /// Planos, preços e mensalidades.
    Financeiro,
    Leitura,
}
pub const PAPEIS: [&str; 5] = ["dono", "operacao", "atendimento", "financeiro", "leitura"];

impl From<String> for Papel {
    /// Nome que não se conhece só olha.
    fn from(t: String) -> Self {
        match t.as_str() {
            "dono" => Self::Dono,
            "operacao" => Self::Operacao,
            "atendimento" => Self::Atendimento,
            "financeiro" => Self::Financeiro,
            _ => Self::Leitura,
        }
    }
}
impl Papel {
    #[must_use]
    pub fn nome(self) -> &'static str {
        PAPEIS[self as usize]
    }
}

/// Quem trabalha no Silvea. Sem memória no servidor: é pouca gente, e o corte vale no pedido seguinte.
#[derive(sqlx::FromRow)]
pub struct Quem {
    pub id: Uuid,
    pub nome: String,
    pub email: String,
    #[sqlx(try_from = "String")]
    pub papel: Papel,
    pub sessao: Uuid,
    #[sqlx(skip)]
    pub resumo: [u8; 32],
    /// De onde e com o quê: vai para o histórico junto do que a pessoa fizer.
    #[sqlx(skip)]
    pub origem: Option<String>,
    #[sqlx(skip)]
    pub aparelho: Option<String>,
}

/// O endereço de quem pede, como a porta de entrada escreveu.
pub fn origem(h: &HeaderMap) -> Option<String> {
    let ip: std::net::IpAddr = h.get("x-real-ip")?.to_str().ok()?.trim().parse().ok()?;
    Some(ip.to_string())
}

fn token(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && v.len() == 64)
        .map(|(_, v)| v)
}

impl FromRequestParts<Casa> for Quem {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, casa: &Casa) -> Resposta<Self> {
        no_painel(casa, &p.headers)?;
        exige_marca(&p.method, &p.headers)?;
        let resumo = resume(token(&p.headers).ok_or(Erro::SemSessao)?);
        let q: Option<Self> = sqlx::query_as(
            "with vista as (update plataforma_sessoes set vista_em = now() \
               where token_hash = $1 and expira_em > now() and vista_em < now() - interval '1 minute') \
             select u.id, u.nome, u.email, u.papel, s.id as sessao from plataforma_sessoes s \
             join plataforma_usuarios u on u.id = s.usuario_id and u.ativo \
             where s.token_hash = $1 and s.expira_em > now()",
        )
        .bind(resumo.as_slice())
        .fetch_optional(&casa.banco)
        .await?;
        q.map(|q| Self { resumo, origem: origem(&p.headers), aparelho: aparelho(&p.headers), ..q })
            .ok_or(Erro::SemSessao)
    }
}

/// Segunda tranca, para a rota não depender só da camada de fora.
pub fn no_painel(casa: &Casa, h: &HeaderMap) -> Resposta<()> {
    if casa.app.no_painel(h) { Ok(()) } else { Err(Erro::NaoEncontrado) }
}

/// O pedido de quem pode fazer aquilo. A rota diz no próprio tipo o que exige.
macro_rules! so {
    ($($(#[$doc:meta])* $nome:ident: $($papel:ident)|+;)+) => {$(
        $(#[$doc])*
        pub struct $nome(pub Quem);
        impl FromRequestParts<Casa> for $nome {
            type Rejection = Erro;
            async fn from_request_parts(p: &mut Parts, casa: &Casa) -> Resposta<Self> {
                let q = Quem::from_request_parts(p, casa).await?;
                if matches!(q.papel, $(Papel::$papel)|+) { Ok(Self(q)) } else { Err(Erro::SemAcesso) }
            }
        }
    )+};
}
so! {
    Manda: Dono;
    Opera: Dono | Operacao;
    Atende: Dono | Atendimento;
    Cobra: Dono | Financeiro;
    /// Cadastro de clínica: quem atende muda tudo, quem cobra muda o que é de cobrança.
    AtendeOuCobra: Dono | Atendimento | Financeiro;
    /// O que uma clínica ganha ou perde à parte.
    AtendeOuOpera: Dono | Atendimento | Operacao;
    /// O combinado da equipe: todos menos quem só olha.
    Equipe: Dono | Operacao | Atendimento | Financeiro;
}
