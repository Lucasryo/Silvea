//! Qual clínica é, pelo endereço: `lumiar.silvea.app` ou o domínio próprio dela.

use std::sync::Arc;

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, Method, header, request::Parts},
};
use serde::Serialize;
use uuid::Uuid;

use crate::{App, Erro, Resposta, medidas::Marca, sessao::token_do_cookie};

/// `painel.<base>` é a plataforma. Nenhuma clínica pode ter este endereço, e o banco também recusa.
pub const PAINEL: &str = "painel";
/// `abrir.<base>` é onde a clínica nova nasce. Também não é de clínica nenhuma.
pub const ABRIR: &str = "abrir";
/// O que a equipe ainda faz com a clínica suspensa, além de ler: entrar, sair, cuidar do próprio acesso e levar os
/// dados, que são dela, inclusive a pasta do contador, e pagar. Levar é `POST` só porque pede o PIN.
const LIVRES: &[&str] = &[
    "/entrar",
    "/entrar/chegada",
    "/entrar/ligar",
    "/entrar/codigo",
    "/entrar/esqueci",
    "/entrar/nova-senha",
    "/sair",
    "/eu/senha",
    // Tela travada se destrava com o PIN ou a senha, também em quem só lê.
    "/eu/conferir",
    // Quem parou no pagamento chega pelo link do e-mail.
    "/eu/email/link",
    "/acessos/encerrar",
    "/levar",
    // O PIN abre a senha do arquivo que a clínica levou, e quem nunca teve um precisa poder criar.
    "/eu/pin",
    "/contador",
    "/assinatura",
    "/assinatura/pagar",
    "/assinatura/conferir",
    "/assinatura/portal",
    "/assinatura/cupom",
    // De quem é a nota se diz antes de pagar, e o e-mail errado também se corrige ali.
    "/assinatura/nota",
    "/assinatura/email",
    // As três respostas se dão antes do pagamento, e as cartas param para quem não quer mais.
    "/primeiros-passos",
    "/cartas/parar",
    // O paciente relê o que já é dele. Só é `POST` porque leva a data de nascimento.
    "/p/abrir",
];

fn livre(metodo: &Method, rota: &str) -> bool {
    // Quem está suspensa é quem mais precisa falar com a Silvea.
    LIVRES.contains(&rota)
        || rota == "/ajuda"
        || rota.starts_with("/ajuda/")
        || rota.starts_with("/levar/senhas/")
        || (rota.starts_with("/pacientes/") && rota.ends_with("/levar"))
        // Tirar de si o poder de assinar. Dar, pelo mesmo caminho, não.
        || (rota == "/eu/nuvem" && metodo == Method::DELETE)
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Clinica {
    pub id: Uuid,
    pub slug: String,
    pub nome: String,
    pub fuso: String,
    /// A equipe lê e baixa os dados, mas não escreve. Vem do contrato, na plataforma.
    pub suspensa: bool,
}

/// Extrator para rotas sem sessão, como a tela de entrar.
pub struct DoEndereco(pub Arc<Clinica>);

impl FromRequestParts<App> for DoEndereco {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Resposta<Self> {
        let endereco = endereco(&p.headers).ok_or(Erro::NaoEncontrado)?;
        let c = app.clinica_do_endereco(endereco).await?.ok_or(Erro::NaoEncontrado)?;
        if let Some(m) = p.extensions.get::<Arc<Marca>>() {
            let _ = m.clinica.set(c.id);
        }
        // Aqui passa todo pedido de clínica, com ou sem sessão: rota nova já nasce parada junto.
        if c.suspensa && !p.method.is_safe() && !livre(&p.method, p.uri.path()) {
            // O porquê é assunto da equipe. Paciente e visitante sabem só que agora não dá.
            return Err(if token_do_cookie(&p.headers).is_some() {
                Erro::conflito(
                    "clinica_suspensa",
                    "A clínica está só para leitura. Dá para ver e baixar tudo, mas não mudar.",
                )
            } else {
                Erro::conflito("agora_nao", "Isto não está disponível agora. Fale com a clínica.")
            });
        }
        Ok(Self(c))
    }
}

fn da_silvea(slug: &str) -> bool {
    slug == PAINEL || slug == ABRIR
}

pub(crate) fn endereco(h: &HeaderMap) -> Option<String> {
    limpo(h.get(header::HOST)?.to_str().ok()?)
}

fn limpo(h: &str) -> Option<String> {
    let nome = h.rsplit_once(':').map_or(h, |(nome, _)| nome).trim_end_matches('.').to_ascii_lowercase();
    let vale =
        nome.len() <= 253 && nome.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    vale.then_some(nome)
}

impl App {
    /// O pedido veio para `painel.<base>`, o endereço da plataforma?
    #[must_use]
    pub fn no_painel(&self, h: &HeaderMap) -> bool {
        endereco(h).is_some_and(|e| self.slug(&e) == Some(PAINEL))
    }

    /// O pedido veio para `abrir.<base>`, a página de abrir a clínica?
    #[must_use]
    pub fn na_abertura(&self, h: &HeaderMap) -> bool {
        endereco(h).is_some_and(|e| self.slug(&e) == Some(ABRIR))
    }

    /// O pedido veio para o próprio domínio, onde mora o site?
    #[must_use]
    pub fn na_raiz(&self, h: &HeaderMap) -> bool {
        endereco(h).is_some_and(|e| e == self.config.dominio_base)
    }

    /// Alguém atende neste endereço? Quem pergunta é a porta de https, antes de pedir um certificado novo.
    pub async fn atende(&self, onde: &str) -> Resposta<bool> {
        let Some(onde) = limpo(onde) else { return Ok(false) };
        Ok(self.slug(&onde).is_some_and(da_silvea) || self.clinica_do_endereco(onde).await?.is_some())
    }

    fn slug<'a>(&self, endereco: &'a str) -> Option<&'a str> {
        endereco.strip_suffix(self.config.dominio_base.as_str()).and_then(|s| s.strip_suffix('.'))
    }

    pub async fn clinica_do_endereco(&self, endereco: String) -> Resposta<Option<Arc<Clinica>>> {
        if let Some(c) = self.clinicas.get(&endereco).await {
            return Ok(c);
        }
        let slug = self.slug(&endereco);
        if slug.is_some_and(da_silvea) {
            return Ok(None);
        }
        let epoca = self.epoca();
        let achada: Option<Arc<Clinica>> = sqlx::query_as::<_, Clinica>(
            "select id, slug, nome, fuso, suspensa from clinica_por_endereco($1, $2)",
        )
        .bind(slug)
        .bind(&endereco)
        .fetch_optional(&self.banco)
        .await?
        .map(Arc::new);
        // Guarda também o "não existe": endereço inventado não pode virar carga no banco.
        self.guarda(&self.clinicas, endereco, achada.clone(), epoca).await;
        Ok(achada)
    }
}
