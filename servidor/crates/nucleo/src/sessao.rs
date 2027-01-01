//! Quem está falando. O cookie leva um segredo sorteado; o banco guarda só o resumo dele.

use std::sync::Arc;

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, Method, header, request::Parts},
};
use sha2::{Digest, Sha256};
use sqlx::AssertSqlSafe;
use uuid::Uuid;

use crate::{
    App, Cargo, Erro, Permissao, Resposta, areas,
    clinica::{Clinica, DoEndereco},
    medidas::Marca,
    modulos::{self, Ajustes},
    permissao::Permissoes,
    prova::{FALTA_PROVA, falta_prova},
};

pub const COOKIE: &str = "silvea_sessao";
/// Uma jornada. Passou disso, entra de novo.
pub const HORAS: i64 = 12;

#[derive(Debug)]
pub struct Sessao {
    pub clinica: Arc<Clinica>,
    pub usuario: Uuid,
    pub nome: String,
    pub email: String,
    pub cargo: Cargo,
    /// Existe quando a pessoa atende: é o dono da agenda e de quem assina.
    pub profissional: Option<Uuid>,
    /// A profissão de quem atende, só em clínica de duas ou mais. Vazia, a pessoa usa o que a clínica tem.
    pub area: Option<&'static str>,
    pub permissoes: Permissoes,
    /// O que é dela e fica fechado até ela provar que é ela. Vazio, não falta nada.
    pub presas: Permissoes,
    pub resumo_token: [u8; 32],
    /// Outra pessoa deu a senha com que ela entrou, e ela ainda não escolheu a própria.
    pub senha_provisoria: bool,
}

#[derive(sqlx::FromRow)]
struct Linha {
    usuario_id: Uuid,
    nome: String,
    email: String,
    cargo: Cargo,
    permissoes_mais: i64,
    permissoes_menos: i64,
    profissional_id: Option<Uuid>,
    area_dita: Option<String>,
    conselho: Option<String>,
    areas: Vec<String>,
    senha_provisoria: bool,
    falta_prova: bool,
}

/// O prontuário, de qualquer lado que se chegue a ele: ler, escrever, assinar e checar. Permissão clínica nova entra
/// aqui, e toda rota que a cobra passa a pedir a prova junto.
pub const CLINICAS: Permissoes = Permissoes::de(&[
    Permissao::VerProntuario,
    Permissao::EditarProntuario,
    Permissao::Prescrever,
    Permissao::ChecarInfusao,
]);

impl Sessao {
    /// # Errors
    /// `SemAcesso` quando a pessoa não tem a permissão, e `prove_que_e_voce` quando tem e falta dizer que é ela.
    pub fn exige(&self, p: Permissao) -> Resposta<()> {
        if self.permissoes.tem(p) {
            Ok(())
        } else if self.presas.tem(p) {
            Err(falta_prova())
        } else {
            Err(Erro::SemAcesso)
        }
    }
    /// Id do profissional, para quem escreve no prontuário ou assina.
    ///
    /// # Errors
    /// `SemAcesso` quando a pessoa não atende, e `prove_que_e_voce` quando falta dizer que é ela.
    pub fn exige_profissional(&self) -> Resposta<Uuid> {
        if self.presas == Permissoes::default() {
            self.profissional.ok_or(Erro::SemAcesso)
        } else {
            Err(falta_prova())
        }
    }
    /// Tudo o que é dela, com o que espera a prova: é o que a tela mostra no menu.
    #[must_use]
    pub const fn todas(&self) -> Permissoes {
        Permissoes(self.permissoes.0 | self.presas.0)
    }
    /// Quem escreve no prontuário e a enfermagem: alergia, vacina, sinais, peso e triagem.
    ///
    /// # Errors
    /// `SemAcesso` quando a pessoa não cuida de ninguém.
    pub fn exige_cuidado(&self) -> Resposta<()> {
        let p = Permissao::ChecarInfusao;
        self.exige(if self.todas().tem(p) { p } else { Permissao::EditarProntuario })
    }
    /// Este módulo funciona para esta pessoa? A tela e as rotas perguntam aqui.
    #[must_use]
    pub fn usa(&self, ajustes: &Ajustes, modulo: &str) -> bool {
        modulos::ligado(ajustes, modulo, self.clinica.id, self.usuario, self.cargo, self.area)
    }
}

/// Segredo novo e o resumo que vai para o banco.
///
/// # Errors
/// Quando o sistema não consegue sortear.
pub fn novo_token() -> Resposta<(String, [u8; 32])> {
    let mut bruto = [0u8; 32];
    getrandom::fill(&mut bruto).map_err(|e| Erro::Interno(format!("sorteio: {e}")))?;
    let texto: String = bruto.iter().flat_map(|b| [b >> 4, b & 15]).map(hexa).collect();
    let resumo = resume(&texto);
    Ok((texto, resumo))
}

fn hexa(n: u8) -> char {
    char::from(if n < 10 { b'0' + n } else { b'a' + n - 10 })
}

#[must_use]
pub fn resume(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

pub(crate) fn token_do_cookie(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE && v.len() == 64)
        .map(|(_, v)| v)
}

impl App {
    /// # Errors
    /// Quando o banco não responde.
    pub async fn modulo_ligado(&self, s: &Sessao, id: &str) -> Resposta<bool> {
        Ok(s.usa(&*self.ajustes(s.clinica.id).await?, id))
    }
    /// # Errors
    /// `ModuloDesligado` quando a clínica não usa.
    pub async fn exige_modulo(&self, s: &Sessao, id: &str) -> Resposta<()> {
        if self.modulo_ligado(s, id).await? { Ok(()) } else { Err(Erro::ModuloDesligado) }
    }

    pub(crate) async fn acha_sessao(&self, clinica: Arc<Clinica>, resumo: [u8; 32]) -> Resposta<Arc<Sessao>> {
        let chave = (clinica.id, resumo);
        if let Some(s) = self.sessoes.get(&chave).await {
            return Ok(s);
        }
        let epoca = self.epoca();
        let mut tx = self.tx_da_clinica(clinica.id).await?;
        let l = sqlx::query_as::<_, Linha>(AssertSqlSafe(format!(
            // Anota a visita de cinco em cinco minutos. A cada leitura, os pedidos juntos de quem acabou de
            // abrir a tela esperariam um pelo outro para escrever na mesma linha.
            "with v as (update sessoes set vista_em = now() \
                        where token_hash = $1 and vista_em < now() - interval '5 minutes') \
             select s.usuario_id, u.nome, u.email, u.cargo, u.permissoes_mais, u.permissoes_menos, \
                    p.id as profissional_id, p.area as area_dita, coalesce(f.conselho, p.conselho) as conselho, \
                    coalesce((select c.areas from clinica_areas c where c.clinica_id = s.clinica_id), '{{}}') as areas, \
                    exists (select from senhas_provisorias x where x.usuario_id = u.id) as senha_provisoria, \
                    exists ({FALTA_PROVA} and usuario_id = u.id) as falta_prova \
             from sessoes s join usuarios u on u.clinica_id = s.clinica_id and u.id = s.usuario_id and u.ativo \
             left join profissionais p on p.clinica_id = u.clinica_id and p.usuario_id = u.id and p.ativo \
             left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
             where s.token_hash = $1 and s.expira_em > now()",
        )))
        .bind(resumo.as_slice())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::SemSessao)?;
        tx.commit().await?;
        let area = (l.profissional_id.is_some() && areas::da_clinica(&l.areas).len() > 1)
            .then(|| areas::da_pessoa(l.area_dita.as_deref(), l.conselho.as_deref(), &l.areas).id);
        let todas = l.cargo.permissoes(l.permissoes_mais, l.permissoes_menos, l.profissional_id.is_some());
        let presas = if l.falta_prova { Permissoes(todas.0 & CLINICAS.0) } else { Permissoes::default() };
        let s = Arc::new(Sessao {
            permissoes: Permissoes(todas.0 & !presas.0),
            presas,
            clinica,
            usuario: l.usuario_id,
            nome: l.nome,
            email: l.email,
            cargo: l.cargo,
            profissional: l.profissional_id,
            area,
            resumo_token: resumo,
            senha_provisoria: l.senha_provisoria,
        });
        self.guarda(&self.sessoes, chave, s.clone(), epoca).await;
        Ok(s)
    }

    /// Confere de novo a sessão de uma tela aberta há tempo. A clínica pode ter mudado desde então, como a que
    /// abriu a tela sem pagar e já pagou: a de agora é que volta à memória, e não a que a tela guardou.
    pub(crate) async fn confere_sessao(&self, s: &Sessao) -> Resposta<Arc<Sessao>> {
        let onde = format!("{}.{}", s.clinica.slug, self.config.dominio_base);
        let clinica = self.clinica_do_endereco(onde).await?.unwrap_or_else(|| s.clinica.clone());
        self.acha_sessao(clinica, s.resumo_token).await
    }
}

/// O que dá para fazer com a senha que outra pessoa deu: saber quem é, escolher a própria e sair.
const COM_PROVISORIA: [(&Method, &str); 3] =
    [(&Method::GET, "/eu"), (&Method::PUT, "/eu/senha"), (&Method::POST, "/sair")];

/// Extrator das rotas com sessão: `Quem(s): Quem`.
#[derive(Clone)]
pub struct Quem(pub Arc<Sessao>);

impl FromRequestParts<App> for Quem {
    type Rejection = Erro;
    async fn from_request_parts(p: &mut Parts, app: &App) -> Resposta<Self> {
        exige_marca(&p.method, &p.headers)?;
        let resumo = resume(token_do_cookie(&p.headers).ok_or(Erro::SemSessao)?);
        let DoEndereco(clinica) = DoEndereco::from_request_parts(p, app).await?;
        let s = app.acha_sessao(clinica, resumo).await?;
        if let Some(m) = p.extensions.get::<Arc<Marca>>() {
            let _ = m.usuario.set(s.usuario);
        }
        // Aqui passa todo pedido com sessão: rota nova já nasce fechada para a senha provisória.
        if s.senha_provisoria && !COM_PROVISORIA.contains(&(&p.method, p.uri.path())) {
            return Err(Erro::TroqueASenha);
        }
        Ok(Self(s))
    }
}

/// Outro site não consegue mandar este cabeçalho sem passar pelo CORS, que não abrimos.
///
/// # Errors
/// `SemAcesso` em escrita sem o cabeçalho `x-silvea`.
pub fn exige_marca(metodo: &Method, h: &HeaderMap) -> Resposta<()> {
    if metodo.is_safe() || h.contains_key("x-silvea") { Ok(()) } else { Err(Erro::SemAcesso) }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn token_tem_64_letras_e_nao_repete() {
        let (a, ra) = novo_token().unwrap();
        let (b, rb) = novo_token().unwrap();
        assert_eq!(a.len(), 64);
        assert!(a != b && ra != rb && ra == resume(&a));
    }

    #[test]
    fn acha_o_cookie_no_meio_dos_outros() {
        let (t, _) = novo_token().unwrap();
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, format!("a=1; {COOKIE}={t}; b=2").parse().unwrap());
        assert_eq!(token_do_cookie(&h), Some(t.as_str()));
    }
}
