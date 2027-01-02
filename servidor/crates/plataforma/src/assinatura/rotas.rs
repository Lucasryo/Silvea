//! Meu plano, por dentro da clínica: o que ela tem, o que pode assinar e onde paga. Só para quem cuida do sistema, e
//! vale também com a clínica só para leitura, que é quando mais precisa pagar.
//!
//! O papel do banco aqui é o da Silvea, que enxerga todas as clínicas: toda conta leva o número da clínica da SESSÃO.

use std::time::Duration;

use axum::{Extension, Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    diario::minuto_de_agora,
    erro::Corpo,
    novo_id,
    sessao::{Quem, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{Date, OffsetDateTime, Time, UtcOffset};
use uuid::Uuid;

use super::{
    Conta, anota, aumento, conta,
    cupons::{self, Cupom, Desconto, vezes},
    fornecedor::{ComoFicou, Falha, NovoCliente, Pedido},
    nota, stripe,
    trabalha::{Deu, pergunta, ve_pagina, venceu},
};
use crate::{Casa, recursos::hoje, termos};

/// Conferir e pagar, por clínica. Acima disto é tela em laço.
const POR_MINUTO: u16 = 20;
/// O pedido inteiro tem dez segundos. Passou disto, a pessoa ouve que não deu e o próximo toque continua do ponto.
pub(super) const PRAZO: Duration = Duration::from_secs(8);
/// Não gostou, a Silvea devolve tudo até tantos dias depois do primeiro pagamento. Quem devolve é uma pessoa.
const DIAS_PARA_DEVOLVER: i32 = 7;
/// O fornecedor não marca cobrança mais perto que isto.
const FOLGA: time::Duration = time::Duration::hours(48);

pub(super) fn brasilia() -> UtcOffset {
    UtcOffset::from_hms(-3, 0, 0).unwrap_or(UtcOffset::UTC)
}

/// O dia da primeira cobrança de quem ainda está em teste: o seguinte ao último do teste. Perto demais, cobra na hora.
fn comeca(teste_ate: Option<Date>, agora: OffsetDateTime) -> Option<Date> {
    let dia = teste_ate?.next_day()?;
    (dia.midnight().assume_offset(brasilia()) - agora > FOLGA).then_some(dia)
}

/// De manhã, para o dia ser o mesmo em Brasília e lá fora.
fn de_manha(dia: Date) -> OffsetDateTime {
    dia.with_time(Time::MIDNIGHT).assume_offset(brasilia()) + time::Duration::hours(9)
}

#[derive(FromRow)]
struct Quadro {
    nome: String,
    slug: String,
    dominio: Option<String>,
    /// Sem contrato não há o que assinar: é clínica da própria Silvea.
    contrato: Option<String>,
    plano: Option<J<Value>>,
    /// Nasceu pelo site e ainda não fez o primeiro pagamento.
    a_pagar: bool,
    teste_ate: Option<Date>,
    email: Option<String>,
    pessoas: i64,
    ligada: bool,
    cliente: Option<String>,
    fora: Option<String>,
    situacao: Option<String>,
    cancela_em: Option<Date>,
    abertas: bool,
    a_mais: i32,
    do_plano: Option<i32>,
    /// A troca de plano que ainda não terminou: `aberta` ou `marcada`.
    viva: Option<String>,
}

impl Quadro {
    /// O endereço que a clínica usa todo dia. A porta só aparece no computador de quem desenvolve.
    fn endereco(&self, app: &App) -> String {
        let c = &app.config;
        let casa = self.dominio.clone().unwrap_or_else(|| format!("{}.{}", self.slug, c.dominio_base));
        if c.cookie_seguro { format!("https://{casa}") } else { format!("http://{casa}:{}", c.porta) }
    }
    /// Já há uma assinatura valendo, ou uma esperando o boleto.
    fn assina(&self) -> bool {
        self.fora.is_some() && self.situacao.as_deref() != Some("cancelada")
    }
    /// Dá para trocar de plano agora?
    fn muda(&self) -> bool {
        self.ligada
            && matches!(self.situacao.as_deref(), Some("ativa" | "marcada"))
            && !matches!(self.contrato.as_deref(), None | Some("suspensa" | "encerrada"))
            && self.cancela_em.is_none()
            && self.viva.is_none()
    }
}

async fn quadro(casa: &Casa, clinica: Uuid) -> Resposta<Quadro> {
    let q: Option<Quadro> = sqlx::query_as(
        "select c.nome, c.slug, c.dominio, k.situacao as contrato, \
           case when p.id is not null then jsonb_build_object('id', p.id, 'nome', p.nome) end as plano, \
           coalesce(k.a_pagar, false) as a_pagar, k.teste_ate, k.email, (select u.usuarios from uso_da_clinica(c.id) u) as pessoas, \
           exists (select 1 from plataforma_provedores where id = 'cobranca' and ligado) as ligada, \
           a.cliente, a.fora, a.situacao, a.cancela_em, coalesce(k.a_mais, 0) as a_mais, \
           case when x.teto is null then limite_do_contrato(k, p, 'pessoas') else (x.teto #>> '{}')::int end as do_plano, \
           (select m.situacao from assinatura_mudancas m where m.clinica_id = c.id and m.situacao in ('aberta', 'marcada')) as viva, \
           exists (select 1 from assinatura_tentativas t where t.clinica_id = c.id and t.situacao = 'aberta' and t.fora is not null) as abertas \
         from clinicas c left join contratos k on k.clinica_id = c.id left join planos p on p.id = k.plano_id \
         left join assinaturas a on a.clinica_id = c.id, lateral limite_a_parte(c.id, 'pessoas') as x(teto) where c.id = $1",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    q.ok_or(Erro::NaoEncontrado)
}

struct Plano {
    id: String,
    nome: String,
    /// Sem desconto nenhum, e no plano da clínica já com as pessoas a mais que ela tem.
    cheio: i64,
    ate: Option<i32>,
    /// O plano sozinho, e quanto custa cada pessoa a mais nele.
    so_plano: i64,
    pessoa: Option<i64>,
    /// Os recursos que ele não leva.
    fora: Vec<String>,
    desconto: Option<Desconto>,
}
impl Plano {
    /// O que sai na primeira cobrança.
    fn valor(&self) -> i64 {
        self.cheio - self.desconto.as_ref().map_or(0, |d| d.valor)
    }
    fn cabe(&self, pessoas: i64) -> bool {
        self.ate.is_none_or(|a| pessoas <= i64::from(a))
    }
}

/// O que esta clínica pagaria em cada plano, com a primeira cobrança em `dia`. No dela vale o que ela já paga, ou o que foi
/// combinado, e o desconto que alguém da Silvea deu não soma com o cupom. O limite combinado à parte vale em todos.
async fn planos(casa: &Casa, clinica: Uuid, dia: Date, cupom: Option<&Cupom>) -> Resposta<Vec<Plano>> {
    type Linha =
        (String, String, Option<i32>, i64, Option<i64>, Option<Date>, i32, i64, Option<i64>, Vec<String>);
    let l: Vec<Linha> = sqlx::query_as(
        "select p.id, p.nome, l.ate, case when p.id = k.plano_id then coalesce(a.paga - k.a_mais_valor, case when k.valor_de_antes then least(k.valor, p.preco) else k.valor end, p.preco) else p.preco end, \
           case when p.id = k.plano_id and k.desconto_ate >= $2 then k.desconto end, k.desconto_ate, \
           case when p.id = k.plano_id then k.a_mais else 0 end, case when p.id = k.plano_id then k.a_mais_valor else 0 end, \
           case when l.ate is not null then p.pessoa_a_mais end, fora_do_contrato(k, p) \
         from planos p left join contratos k on k.clinica_id = $1 \
           left join (select x.clinica_id, coalesce(case when m.id is not null then coalesce(m.de_volta_para, m.de_valor) end, x.volta_para, x.valor) as paga \
             from assinaturas x left join assinatura_mudancas m on m.clinica_id = x.clinica_id and m.situacao = 'marcada' \
             where x.fora is not null and x.situacao in ('marcada', 'ativa', 'atrasada')) a on a.clinica_id = k.clinica_id, \
           limite_a_parte($1, 'pessoas') as x(teto), \
           lateral (select case when x.teto is null then limite_do_contrato(k, p, 'pessoas') else (x.teto #>> '{}')::int end as ate) l \
         where p.no_site or p.id = k.plano_id \
         order by p.ordem, p.usuarios_ate nulls last, p.preco",
    )
    .bind(clinica)
    .bind(dia)
    .fetch_all(&casa.banco)
    .await?;
    Ok(l.into_iter()
        .map(|(id, nome, ate, so_plano, dado, dado_ate, a_mais, a_mais_valor, pessoa, fora)| {
            let (ate, cheio) = (ate.map(|n| n + a_mais), so_plano + a_mais_valor);
            let desconto = match (dado, dado_ate) {
                (Some(valor), Some(ate)) => Some(Desconto { valor, ate, cupom: None }),
                _ => cupom.and_then(|c| c.em(cheio, dia)),
            };
            Plano { id, nome, cheio, ate, so_plano, pessoa, fora, desconto }
        })
        .filter(|p| p.valor() > 0)
        .collect())
}

pub(super) async fn monta(casa: &Casa, s: &Sessao) -> Resposta<Value> {
    let clinica = s.clinica.id;
    let q = quadro(casa, clinica).await?;
    let hoje = hoje();
    let comeca = comeca(q.teste_ate, OffsetDateTime::now_utc()).filter(|_| !q.assina());
    let primeira = comeca.unwrap_or(hoje);
    let cupom = if q.assina() { None } else { cupons::guardado(&casa.banco, clinica).await? };
    let planos: Vec<Value> = planos(casa, clinica, primeira, cupom.as_ref())
        .await?
        .iter()
        .map(|p| {
            json!({ "id": p.id, "nome": p.nome, "valor": p.valor(), "cheio": p.cheio, "ate": p.ate, "cabe": p.cabe(q.pessoas),
                "so_plano": p.so_plano, "pessoa": p.pessoa, "fora": p.fora,
                "desconto": p.desconto.as_ref().map(|d| json!({ "vezes": vezes(primeira, d.ate), "do_cupom": d.cupom.is_some() })) })
        })
        .collect();
    // Os dias saem do banco já no formato da tela.
    let assinatura: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('situacao', a.situacao, 'plano', jsonb_build_object('id', p.id, 'nome', p.nome), \
           'valor', coalesce(m.de_valor, a.valor), 'como', a.como, 'final', a.final, 'cobra_em', a.cobra_em, 'pago_ate', a.pago_ate, \
           'cancela_em', a.cancela_em, 'atrasada_desde', a.atrasada_desde, 'leitura_em', a.leitura_em, 'versao', a.versao, \
           'volta', case when a.volta_em is not null and a.situacao <> 'cancelada' then jsonb_build_object('valor', coalesce(m.de_volta_para, a.volta_para), 'em', a.volta_em) end, \
           'devolve_ate', (select max(x.ate) from (select (min(f.paga_em) + $2) as ate from assinatura_faturas f \
              where f.clinica_id = a.clinica_id and f.situacao = 'paga') x where x.ate >= $3), \
           'pediu', (select jsonb_build_object('id', h.id, 'em', h.criado_em, 'ate', h.prazo_em, 'respondeu', h.situacao = 'espera_clinica') \
              from ajuda_chamados h where h.clinica_id = a.clinica_id and h.devolver and h.situacao <> 'resolvido' \
                and not exists (select from assinatura_devolucoes d where d.clinica_id = h.clinica_id and d.situacao = 'feita' and d.pedida_em >= h.criado_em) \
              order by h.n desc limit 1)) \
         from assinaturas a join planos p on p.id = a.plano_id \
           left join assinatura_mudancas m on m.clinica_id = a.clinica_id and m.situacao = 'marcada' where a.clinica_id = $1 and a.situacao <> 'espera'",
    )
    .bind(clinica)
    .bind(DIAS_PARA_DEVOLVER)
    .bind(hoje)
    .fetch_optional(&casa.banco)
    .await?;
    // A descida já marcada: até o dia dela, tudo o que a tela mostra é o plano de agora.
    let troca: Option<J<Value>> = sqlx::query_scalar(
        "select jsonb_build_object('plano', jsonb_build_object('id', p.id, 'nome', p.nome), 'a_mais', m.a_mais, 'valor', m.valor, \
           'em', m.vale_em, 'ate', case when x.teto is null then limite_da_troca(m, k, p, 'pessoas') else (x.teto #>> '{}')::int end + m.a_mais) \
         from assinatura_mudancas m join planos p on p.id = m.plano_id join contratos k on k.clinica_id = m.clinica_id, lateral limite_a_parte(m.clinica_id, 'pessoas') as x(teto) where m.clinica_id = $1 and m.situacao = 'marcada'",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let faturas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', f.fora, 'valor', f.valor, 'situacao', f.situacao, 'de', f.de, \
           'ate', f.ate, 'paga_em', f.paga_em, 'ver', f.ver, 'devolvido', coalesce(f.devolvido, 0)) order by f.de desc, f.fora desc), '[]') \
         from (select * from assinatura_faturas where clinica_id = $1 order by de desc, fora desc limit 24) f",
    )
    .bind(clinica)
    .fetch_one(&casa.banco)
    .await?;
    let mut tx = casa.app.tx(s).await?;
    let email: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('endereco', u.email, 'confirmado', x.sim, 'corrige', not x.sim) from usuarios u, \
           lateral (select exists (select from emails_confirmados e where e.usuario_id = u.id and e.email = u.email) as sim) x where u.id = $1",
    )
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    // O plano da última ida ao pagamento que não terminou: é o que a pessoa marcou por último.
    let marcado: Option<String> = sqlx::query_scalar(
        "select t.plano_id from (select plano_id, situacao from assinatura_tentativas where clinica_id = $1 order by criada_em desc, id desc limit 1) t \
         where t.situacao <> 'paga'",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?;
    let solta_em: Option<Date> = sqlx::query_scalar(
        "select v.solta_em from abertura_visitas v join contratos k on k.clinica_id = v.clinica_id \
         where v.clinica_id = $1 and k.a_pagar and v.soltou_em is null",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?
    .flatten();
    Ok(json!({
        "ligada": q.ligada && q.contrato.is_some(),
        "so_leitura": q.contrato.as_deref() == Some("suspensa"),
        "a_pagar": q.a_pagar,
        "cupom": cupom.as_ref().map(Cupom::diz),
        "teste": q.teste_ate.map(|t| json!({ "ate": t.to_string(), "dias": (t - hoje).whole_days() })),
        "plano": q.plano,
        "pessoas": q.pessoas,
        "assinatura": assinatura,
        "planos": planos,
        "muda": q.muda(),
        "mudando": q.viva.as_deref() == Some("aberta"),
        "troca": troca,
        "a_mais": { "tem": q.a_mais, "ate": q.do_plano },
        "comeca_em": comeca.map(|d| d.to_string()),
        "abertas": q.abertas,
        "marcado": marcado,
        "faturas": faturas,
        "termos": { "versao": termos::versao(), "partes": &termos::termos().partes },
        "nota": nota::da_clinica(&casa.banco, clinica).await?,
        "aumento": aumento::da_clinica(&casa.banco, clinica).await?,
        "email": email.0,
        "solta_em": solta_em.map(|d| d.to_string()),
    }))
}

/// `GET /assinatura`
pub async fn le(Extension(casa): Extension<Casa>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    Ok(Json(monta(&casa, &s).await?))
}

fn freia(app: &App, s: &Sessao, o_que: &str) -> Resposta<()> {
    freia_em(app, s, o_que, POR_MINUTO)
}

pub(super) fn freia_em(app: &App, s: &Sessao, o_que: &str, por_minuto: u16) -> Resposta<()> {
    let r = resume(&format!("assinatura:{o_que}:{}", s.clinica.id));
    let mut marca = [0u8; 16];
    marca.copy_from_slice(&r[..16]);
    if app.freios.passa(Uuid::from_bytes(marca), minuto_de_agora(), por_minuto) {
        return Ok(());
    }
    let agora = OffsetDateTime::now_utc();
    Err(Erro::MuitasTentativas { segundos: 60 - i64::from(agora.second()) })
}

/// `POST /assinatura/conferir`: pergunta agora. Fornecedor fora do ar, sai o que já se sabe.
pub async fn confere(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    freia(&app, &s, "conferir")?;
    if let Ok(r) = tokio::time::timeout(PRAZO, pergunta(&casa, s.clinica.id)).await {
        r?;
    }
    Ok(Json(monta(&casa, &s).await?))
}

fn fora_do_ar() -> Erro {
    Erro::Recusa {
        status: StatusCode::SERVICE_UNAVAILABLE,
        codigo: "cobranca_fora",
        mensagem: "A página de pagamento não abriu. Nada foi cobrado. Tente de novo em instantes.".into(),
        espera: None,
    }
}

/// O que falhou lá fora fica no painel, e a pessoa ouve só o que serve a ela.
pub(super) async fn conta_a_falha<T>(casa: &Casa, s: &Sessao, r: Result<T, Deu>) -> Resposta<T> {
    match r {
        Ok(v) => Ok(v),
        Err(Deu::Aqui(e)) => Err(e),
        Err(Deu::La(f)) => {
            tracing::warn!(clinica = %s.clinica.id, porque = %f.porque, "a página de pagamento não abriu");
            anota(casa, Some(&f.porque)).await?;
            Err(fora_do_ar())
        }
    }
}

fn ja_assina(q: &Quadro) -> Erro {
    let esperando = q.fora.is_some() && q.situacao.as_deref() == Some("espera");
    Erro::conflito(
        "ja_assina",
        if esperando {
            "Há um pagamento esperando. Veja em Meu plano."
        } else {
            "A clínica já tem uma assinatura. Para trocar de plano, use Mudar o plano."
        },
    )
}

pub(super) fn desligada() -> Erro {
    Erro::conflito("cobranca_desligada", "O pagamento por aqui ainda não abriu. Fale com a Silvea.")
}

#[derive(Deserialize)]
pub struct Pagar {
    plano: String,
    termos: String,
}

/// `POST /assinatura/pagar`: devolve a página do fornecedor onde a gerência paga.
pub async fn paga(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
    Corpo(p): Corpo<Pagar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let c = conta(&casa).await?.ok_or_else(desligada)?;
    let q = quadro(&casa, s.clinica.id).await?;
    if q.contrato.as_deref().is_none_or(|k| k == "encerrada") {
        return Err(desligada());
    }
    if q.assina() {
        return Err(ja_assina(&q));
    }
    if p.termos != termos::versao() {
        return Err(Erro::conflito("termos_mudaram", "Os termos mudaram. Leia de novo antes de continuar."));
    }
    let comeca = comeca(q.teste_ate, OffsetDateTime::now_utc());
    let cupom = cupons::guardado(&casa.banco, s.clinica.id).await?;
    let plano = planos(&casa, s.clinica.id, comeca.unwrap_or_else(hoje), cupom.as_ref())
        .await?
        .into_iter()
        .find(|x| x.id == p.plano)
        .ok_or_else(|| Erro::invalido("plano_desconhecido", "Este plano não está à venda."))?;
    if !plano.cabe(q.pessoas) {
        return Err(Erro::conflito(
            "plano_nao_cabe",
            format!(
                "A clínica tem {} pessoas ativas, e este plano vai até {}.",
                q.pessoas,
                plano.ate.unwrap_or(0)
            ),
        ));
    }
    // Quem paga recebe nota. Sem saber de quem ela é, a Silvea cobraria sem poder emitir.
    if nota::da_clinica(&casa.banco, s.clinica.id).await?.is_null() {
        return Err(Erro::invalido("falta_nota", "Falta dizer de quem é a nota da mensalidade."));
    }
    freia(&app, &s, "pagar")?;
    let quer = Quer { plano, comeca };
    let r = tokio::time::timeout(PRAZO, abre(&casa, &c, &s, &q, &quer)).await;
    let Ok(r) = r else {
        anota(&casa, Some("quem cobra não respondeu a tempo")).await?;
        return Err(fora_do_ar());
    };
    match conta_a_falha(&casa, &s, r).await? {
        Some(ir) => Ok(Json(json!({ "ir": ir }))),
        // Terminou de pagar enquanto a tela pedia outra vez.
        None => Err(ja_assina(&quadro(&casa, s.clinica.id).await?)),
    }
}

/// O código que a gerência digitou.
#[derive(Deserialize)]
pub struct Digitou {
    codigo: String,
}

/// `POST /assinatura/cupom`: guarda com a clínica, no lugar do que houver, e devolve os preços já com ele.
pub async fn poe_cupom(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
    Corpo(d): Corpo<Digitou>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    // Adivinhar código é tentar muitos.
    freia(&app, &s, "cupom")?;
    let q = quadro(&casa, s.clinica.id).await?;
    if q.assina() {
        return Err(Erro::conflito("ja_assina", "O cupom é para quem ainda vai assinar. Fale com a Silvea."));
    }
    let mut tx = casa.tx().await?;
    cupons::guarda(&mut tx, s.clinica.id, &d.codigo, "meu_plano").await?;
    tx.commit().await?;
    Ok(Json(monta(&casa, &s).await?))
}

/// `DELETE /assinatura/cupom`
pub async fn tira_cupom(Extension(casa): Extension<Casa>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = casa.tx().await?;
    cupons::larga(&mut tx, s.clinica.id).await?;
    tx.commit().await?;
    Ok(Json(monta(&casa, &s).await?))
}

struct Quer {
    plano: Plano,
    comeca: Option<Date>,
}
impl Quer {
    /// A página aberta diz o mesmo que a clínica acabou de ler?
    fn igual(&self, t: &Tentativa) -> bool {
        let d = self.plano.desconto.as_ref();
        t.plano_id == self.plano.id
            && t.valor == self.plano.valor()
            && t.cheio == d.map(|_| self.plano.cheio)
            && t.desconto_ate == d.map(|d| d.ate)
            && t.cupom_id == d.and_then(|d| d.cupom)
            && t.comeca_em == self.comeca
            && t.termos == termos::versao()
    }
}

#[derive(FromRow)]
struct Tentativa {
    id: Uuid,
    plano_id: String,
    plano: String,
    valor: i64,
    /// Os três do desconto, quando há.
    cheio: Option<i64>,
    desconto_ate: Option<Date>,
    cupom_id: Option<Uuid>,
    termos: String,
    comeca_em: Option<Date>,
    fora: Option<String>,
    ir: Option<String>,
    velha: bool,
}

async fn aberta(casa: &Casa, clinica: Uuid) -> Resposta<Option<Tentativa>> {
    Ok(sqlx::query_as(
        "select t.id, t.plano_id, p.nome as plano, t.valor, t.cheio, t.desconto_ate, t.cupom_id, t.termos, t.comeca_em, t.fora, t.ir, t.expira_em <= now() as velha \
         from assinatura_tentativas t join planos p on p.id = t.plano_id where t.clinica_id = $1 and t.situacao = 'aberta'",
    )
    .bind(clinica)
    .fetch_optional(&casa.banco)
    .await?)
}

/// Quem paga, no número de lá. Repetir dá o mesmo.
async fn cliente(casa: &Casa, c: &Conta, clinica: Uuid, q: &Quadro) -> Result<String, Deu> {
    if let Some(k) = &q.cliente {
        return Ok(k.clone());
    }
    let novo = NovoCliente { clinica, nome: q.nome.clone(), email: q.email.clone(), no_lugar: None };
    let k = match stripe::cria_cliente(&casa.app, c, &novo).await {
        Ok(k) => k,
        // O outro aparelho está no meio do mesmo pedido, e lá fora só anda um por vez: o dele serve aos dois.
        Err(f) if !f.de_vez => return o_do_outro(casa, clinica).await?.ok_or(Deu::La(f)),
        Err(f) => return Err(f.into()),
    };
    Ok(guarda_cliente(&casa.banco, clinica, &k).await?)
}

/// Dois aparelhos chegam aqui com o mesmo cliente, e a tabela tem duas chaves que se repetem: a da clínica e a do cliente.
/// Nomear só uma no `on conflict` deixava a outra estourar.
async fn guarda_cliente(banco: &sqlx::PgPool, clinica: Uuid, k: &str) -> sqlx::Result<String> {
    sqlx::query("insert into assinaturas (clinica_id, fornecedor, cliente) values ($1, 'stripe', $2) on conflict do nothing")
        .bind(clinica)
        .bind(k)
        .execute(banco)
        .await?;
    sqlx::query_scalar("select cliente from assinaturas where clinica_id = $1")
        .bind(clinica)
        .fetch_one(banco)
        .await
}

async fn o_do_outro(casa: &Casa, clinica: Uuid) -> Resposta<Option<String>> {
    for _ in 0..6 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let k = sqlx::query_scalar("select cliente from assinaturas where clinica_id = $1")
            .bind(clinica)
            .fetch_optional(&casa.banco)
            .await?;
        if k.is_some() {
            return Ok(k);
        }
    }
    Ok(None)
}

/// O cliente guardado não existe na conta de agora. Sem assinatura valendo, a clínica ganha outro e segue.
async fn outro_cliente(
    casa: &Casa,
    c: &Conta,
    clinica: Uuid,
    q: &Quadro,
    velho: &str,
) -> Result<String, Deu> {
    let novo =
        NovoCliente { clinica, nome: q.nome.clone(), email: q.email.clone(), no_lugar: Some(velho.into()) };
    let k = stripe::cria_cliente(&casa.app, c, &novo).await?;
    sqlx::query(
        "update assinaturas set cliente = $3 where clinica_id = $1 and cliente = $2 and (fora is null or situacao = 'cancelada')",
    )
    .bind(clinica)
    .bind(velho)
    .bind(&k)
    .execute(&casa.banco)
    .await?;
    Ok(sqlx::query_scalar("select cliente from assinaturas where clinica_id = $1")
        .bind(clinica)
        .fetch_one(&casa.banco)
        .await?)
}

/// A página da tentativa. A tentativa é a chave lá fora: quem pede de novo, junto ou depois de uma queda, recebe a mesma.
async fn com_pagina(
    casa: &Casa,
    c: &Conta,
    clinica: Uuid,
    q: &Quadro,
    cliente: &str,
    t: &Tentativa,
) -> Result<(String, String), Deu> {
    if let (Some(fora), Some(ir)) = (&t.fora, &t.ir) {
        return Ok((fora.clone(), ir.clone()));
    }
    let onde = q.endereco(&casa.app);
    let pedido = Pedido {
        tentativa: t.id,
        cliente: cliente.into(),
        plano: t.plano.clone(),
        valor: t.valor,
        desconto: t
            .cheio
            .zip(t.desconto_ate)
            .map(|(cheio, ate)| (vezes(t.comeca_em.unwrap_or_else(hoje), ate), cheio)),
        comeca: t.comeca_em.map(de_manha),
        deu_certo: format!("{onde}/meu-plano?pagou=sim"),
        desistiu: format!("{onde}/meu-plano?pagou=nao"),
    };
    let feita = match stripe::abre_pagina(&casa.app, c, &pedido).await {
        Ok(p) => p,
        // O outro clique pode estar no meio do mesmo pedido: a página dele serve aos dois.
        Err(f) => {
            if let Some(p) = a_do_outro(casa, t.id).await? {
                return Ok(p);
            }
            // Com esta chave a resposta será sempre a mesma: o próximo toque começa outra.
            if f.de_vez {
                venceu(casa, t.id).await?;
            }
            return Err(f.into());
        }
    };
    // A assinatura antes da tentativa, como em `nova` e em `aplica`: na ordem contrária um espera o outro para sempre.
    sqlx::query(
        "with a as materialized (select 1 from assinaturas where clinica_id = $5 for update), \
           t as (update assinatura_tentativas set fora = $2, ir = $3, expira_em = $4 \
             where id = $1 and fora is null and exists (select 1 from a) returning 1) \
         update assinaturas set proxima_em = least(proxima_em, now() + interval '20 seconds') \
         where clinica_id = $5 and exists (select 1 from t)",
    )
    .bind(t.id)
    .bind(&feita.fora)
    .bind(&feita.ir)
    .bind(feita.expira_em)
    .bind(clinica)
    .execute(&casa.banco)
    .await?;
    Ok((feita.fora, feita.ir))
}

async fn a_do_outro(casa: &Casa, tentativa: Uuid) -> Resposta<Option<(String, String)>> {
    for _ in 0..6 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let p: Option<(String, String)> = sqlx::query_as(
            "select fora, ir from assinatura_tentativas where id = $1 and fora is not null and ir is not null",
        )
        .bind(tentativa)
        .fetch_optional(&casa.banco)
        .await?;
        if p.is_some() {
            return Ok(p);
        }
    }
    Ok(None)
}

/// O endereço da página, uma só por vez. Nulo quando a anterior já foi paga.
async fn abre(casa: &Casa, c: &Conta, s: &Sessao, q: &Quadro, quer: &Quer) -> Result<Option<String>, Deu> {
    let clinica = s.clinica.id;
    let mut k = cliente(casa, c, clinica, q).await?;
    let mut trocou = false;
    for _ in 0..5 {
        let Some(t) = aberta(casa, clinica).await? else {
            nova(casa, s, quer).await?;
            continue;
        };
        if t.fora.is_none() && t.velha {
            venceu(casa, t.id).await?;
            continue;
        }
        let mesma = quer.igual(&t);
        let recem = t.fora.is_none();
        let (fora, ir) = match com_pagina(casa, c, clinica, q, &k, &t).await {
            Err(Deu::La(f)) if f.nao_tem() && !trocou => {
                k = outro_cliente(casa, c, clinica, q, &k).await?;
                trocou = true;
                continue;
            }
            r => r?,
        };
        if mesma && recem {
            return Ok(Some(ir));
        }
        let vista = if mesma {
            stripe::pagina(&casa.app, c, &fora).await
        } else {
            // Fecha a de antes lá fora, para ninguém pagar as duas.
            stripe::fecha_pagina(&casa.app, c, &fora).await
        };
        let como = match vista {
            Ok(ComoFicou::Aberta) if !mesma => return Err(presa().into()),
            // Página que não existe mais ninguém paga.
            Err(f) if f.nao_tem() => ComoFicou::Venceu,
            r => r?,
        };
        if como == ComoFicou::Aberta {
            return Ok(Some(ir));
        }
        if ve_pagina(casa, c, clinica, t.id, como).await? {
            return Ok(None);
        }
    }
    if quadro(casa, clinica).await?.assina() { Ok(None) } else { Err(presa().into()) }
}

fn presa() -> Falha {
    Falha { porque: "a página de antes não fechou".into(), de_vez: false }
}

/// Dois cliques juntos: o índice deixa entrar um só, e o outro lê a que entrou. A trava na assinatura espera quem estiver
/// dando a de antes como paga: com uma valendo, não nasce outra.
async fn nova(casa: &Casa, s: &Sessao, quer: &Quer) -> Resposta<()> {
    let desconto = quer.plano.desconto.as_ref();
    let entrou = sqlx::query(
        "insert into assinatura_tentativas (id, clinica_id, plano_id, valor, usuario_id, termos, termos_resumo, comeca_em, cheio, desconto_ate, cupom_id, expira_em) \
         select $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, now() + interval '1 hour' from assinaturas a \
           where a.clinica_id = $2 and (a.fora is null or a.situacao = 'cancelada') for share \
         on conflict (clinica_id) where situacao = 'aberta' do nothing",
    )
    .bind(novo_id())
    .bind(s.clinica.id)
    .bind(&quer.plano.id)
    .bind(quer.plano.valor())
    .bind(s.usuario)
    .bind(termos::versao())
    .bind(termos::resumo().as_slice())
    .bind(quer.comeca)
    .bind(desconto.map(|_| quer.plano.cheio))
    .bind(desconto.map(|d| d.ate))
    .bind(desconto.and_then(|d| d.cupom))
    .execute(&casa.banco)
    .await?
    .rows_affected();
    if entrou == 1 {
        conta_na_casa(&casa.app, s, "foi_pagar_plano", json!({ "plano": quer.plano.nome })).await?;
    }
    Ok(())
}

/// Fica no histórico da clínica, com o papel dela.
pub(super) async fn conta_na_casa(app: &App, s: &Sessao, acao: &'static str, detalhe: Value) -> Resposta<()> {
    let mut tx = app.tx(s).await?;
    auditoria::registra(&mut tx, s, acao, "assinatura", Some(s.clinica.id), Some(detalhe)).await?;
    tx.commit().await?;
    Ok(())
}

/// `POST /assinatura/portal`: a página do fornecedor onde a gerência troca o cartão, vê os recibos e cancela.
pub async fn portal(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    Quem(s): Quem,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let q = quadro(&casa, s.clinica.id).await?;
    let (Some(k), Some(_)) = (&q.cliente, &q.fora) else {
        return Err(Erro::conflito("sem_assinatura", "A clínica ainda não tem assinatura."));
    };
    let c = conta(&casa).await?.ok_or_else(desligada)?;
    freia(&app, &s, "portal")?;
    // Quem cancelou ou trocou o cartão lá precisa ver isso na volta, e o aviso do fornecedor demora mais que a tela.
    let volta = format!("{}/meu-plano?conferir=1", q.endereco(&app));
    let r = tokio::time::timeout(PRAZO, stripe::portal(&app, &c, k, &volta)).await;
    let r = r
        .unwrap_or_else(|_| Err(Falha { porque: "quem cobra não respondeu a tempo".into(), de_vez: false }));
    let ir = conta_a_falha(&casa, &s, r.map_err(Deu::La)).await?;
    conta_na_casa(&app, &s, "abriu_assinatura", json!({})).await?;
    // A pessoa pode trocar o cartão ou cancelar lá: a pergunta vem logo depois.
    sqlx::query("update assinaturas set proxima_em = least(proxima_em, now() + interval '5 minutes') where clinica_id = $1")
        .bind(s.clinica.id)
        .execute(&casa.banco)
        .await?;
    Ok(Json(json!({ "ir": ir })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use time::macros::{date, datetime};

    use super::*;

    #[test]
    fn a_primeira_cobranca_e_no_dia_seguinte_ao_teste() {
        let teste = Some(date!(2027 - 01 - 13));
        // O último dia do teste vale inteiro, em Brasília.
        assert_eq!(comeca(teste, datetime!(2026-12-30 12:00 UTC)), Some(date!(2027 - 01 - 14)));
        assert_eq!(comeca(teste, datetime!(2027-01-12 02:59 UTC)), Some(date!(2027 - 01 - 14)));
        assert_eq!(comeca(teste, datetime!(2027-01-12 03:00 UTC)), None, "faltam 48 horas justas");
        assert_eq!(comeca(teste, datetime!(2027-02-01 00:00 UTC)), None);
        assert_eq!(comeca(None, datetime!(2026-12-30 12:00 UTC)), None);
        let manha = de_manha(date!(2027 - 01 - 14));
        assert_eq!(manha, datetime!(2027-01-14 12:00 UTC));
        assert!(manha - datetime!(2027-01-12 02:59 UTC) > FOLGA);
    }

    /// O mesmo cliente do Stripe, gravado por dois aparelhos ao mesmo tempo. São cem voltas porque o encontro é de sorte.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn dois_aparelhos_gravam_o_mesmo_cliente(dono: sqlx::PgPool) {
        for i in 0..100 {
            let casa = nucleo::novo_id();
            sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $2)")
                .bind(casa)
                .bind(format!("casa-{i}"))
                .execute(&dono)
                .await
                .unwrap();
            let k = format!("cus_{i}");
            let (x, y) = tokio::join!(guarda_cliente(&dono, casa, &k), guarda_cliente(&dono, casa, &k));
            assert_eq!((x.unwrap(), y.unwrap()), (k.clone(), k));
        }
    }
}
