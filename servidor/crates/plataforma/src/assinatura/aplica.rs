//! O que o fornecedor contou vira o que vale aqui: a assinatura, o contrato e as faturas, numa transação só. A mesma
//! foto duas vezes não muda nada, e foto tirada antes da que já valeu não vale mais.

use std::collections::{HashMap, HashSet};

use nucleo::{Erro, Resposta, banco::Tx, eventos::publica};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use super::{
    aumento, avisa, cupons, devolve,
    fornecedor::{Como, Fatura, Foto, Situacao, SituacaoDaFatura},
};
use crate::{
    Casa,
    clinicas::{avisa_plano, historia_de},
    recursos::hoje,
};

const AVISO_ATRASADA: &str = "A mensalidade da Silvea está em aberto. Abra Meu plano para acertar.";
const AVISO_CANCELADA: &str = "A assinatura da Silvea terminou. Abra Meu plano para assinar de novo.";

impl Situacao {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Espera => "espera",
            Self::Marcada => "marcada",
            Self::Ativa => "ativa",
            Self::Atrasada => "atrasada",
            Self::Cancelada => "cancelada",
        }
    }
}
impl Como {
    fn nome(self) -> &'static str {
        match self {
            Self::Cartao => "cartao",
            Self::Boleto => "boleto",
        }
    }
}
impl SituacaoDaFatura {
    fn nome(self) -> &'static str {
        match self {
            Self::Aberta => "aberta",
            Self::Paga => "paga",
            Self::Devolvida => "devolvida",
            Self::Contestada => "contestada",
            Self::Perdida => "perdida",
        }
    }
}

/// O que a cobrança pode mudar no contrato.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
struct Contrato {
    situacao: String,
    plano_id: String,
    teste_ate: Option<Date>,
    aviso: Option<String>,
    por_cobranca: bool,
}

/// O que se soube da assinatura e interessa ao contrato.
struct Visto<'a> {
    situacao: Situacao,
    /// Ela acabou de chegar a esta situação. Só na chegada a clínica pede atenção: se depois uma pessoa a pôs de volta,
    /// a próxima pergunta não desfaz.
    chegou: bool,
    /// O plano que ela passou a pagar.
    plano: Option<&'a str>,
    /// Chegou a hora que uma pessoa marcou, e o que a gerência vai ler.
    leitura: Option<&'a str>,
}

/// O contrato como fica. Clínica encerrada não muda, e a que uma pessoa parou por outro motivo continua parada.
fn decide(c: &Contrato, v: &Visto) -> Contrato {
    let mut n = c.clone();
    if c.situacao == "encerrada" {
        return n;
    }
    if let Some(p) = v.plano {
        n.plano_id = p.into();
    }
    if c.situacao == "suspensa" && !c.por_cobranca {
        return n;
    }
    match v.situacao {
        Situacao::Ativa => {
            n.teste_ate = None;
            // Atenção que uma pessoa pôs por outro motivo não atrapalha ninguém, e só ela tira.
            if c.por_cobranca || c.situacao == "implantacao" {
                n.situacao = "ativa".into();
                n.aviso = None;
                n.por_cobranca = false;
            }
        }
        Situacao::Marcada => {}
        Situacao::Espera | Situacao::Atrasada | Situacao::Cancelada => {
            let pede = v.chegou
                && v.situacao != Situacao::Espera
                && (c.situacao == "ativa" || (c.situacao == "atencao" && c.por_cobranca));
            let atrasada = v.situacao == Situacao::Atrasada;
            let novo = match v.leitura {
                Some(aviso) => Some(("suspensa", aviso)),
                None if pede => Some(("atencao", if atrasada { AVISO_ATRASADA } else { AVISO_CANCELADA })),
                None => None,
            };
            if let Some((situacao, aviso)) = novo {
                n.situacao = situacao.into();
                n.aviso = Some(aviso.into());
                n.por_cobranca = true;
            }
        }
    }
    n
}

/// Desde quando falta pagar. `terminou` é o dia em que a cancelada acabou.
fn desde(
    f: &Foto,
    antes: Option<Date>,
    terminou: Option<Date>,
    teste: Option<Date>,
    hoje: Date,
) -> Option<Date> {
    match f.situacao {
        Situacao::Marcada | Situacao::Ativa => None,
        Situacao::Espera => antes,
        Situacao::Atrasada => antes.or_else(|| {
            let falta =
                |x: &&Fatura| matches!(x.situacao, SituacaoDaFatura::Aberta | SituacaoDaFatura::Perdida);
            let da_fatura = f.faturas.iter().filter(falta).map(|x| x.de).min();
            Some(f.pago_ate.or(da_fatura).map_or(hoje, |d| d.min(hoje)))
        }),
        // Quem cancelou ainda no teste não deve nada até o teste acabar.
        Situacao::Cancelada => {
            let terminou = terminou.map_or(hoje, |d| d.min(hoje));
            match teste {
                Some(t) if t >= hoje => None,
                Some(t) => antes.or(Some(terminou.max(t.next_day().unwrap_or(t)))),
                None => antes.or(Some(terminou)),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, FromRow)]
struct Assinatura {
    fora: Option<String>,
    situacao: String,
    plano_id: Option<String>,
    valor: Option<i64>,
    como: Option<String>,
    #[sqlx(rename = "final")]
    final_do_cartao: Option<String>,
    pago_ate: Option<Date>,
    cobra_em: Option<Date>,
    cancela_em: Option<Date>,
    atrasada_desde: Option<Date>,
    leitura_em: Option<OffsetDateTime>,
    leitura_aviso: Option<String>,
}

#[derive(FromRow)]
struct Guardada {
    #[sqlx(flatten)]
    a: Assinatura,
    vencida: bool,
    visto_em: Option<OffsetDateTime>,
}

#[derive(FromRow)]
struct Combinado {
    #[sqlx(flatten)]
    c: Contrato,
    valor: Option<i64>,
    /// `valor` é o preço que ela já tinha, e não um combinado de alguém com ela.
    valor_de_antes: bool,
    a_mais: i32,
    a_mais_valor: i64,
}

/// Uma troca de plano que ainda não terminou.
#[derive(Debug, Clone, FromRow)]
struct Mudanca {
    id: Uuid,
    situacao: String,
    plano_id: String,
    a_mais: i32,
    a_mais_valor: i64,
    cheio: i64,
    /// O preço de antes dela, sem desconto.
    de_cheio: i64,
    vale_em: Option<Date>,
    /// Ninguém espera mais por ela: se o fornecedor não sabe dela até agora, não vai saber.
    velha: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Passo {
    Espera,
    /// O fornecedor já sabe, e aqui vale mais adiante.
    Marca,
    Vale,
    Desistiu,
    Caiu,
}

/// O que a foto diz da troca. O número dela escrito na assinatura é a única prova: vale para a resposta que se perdeu e
/// para o servidor que caiu no meio.
fn passo(m: &Mudanca, f: &Foto) -> Passo {
    let la = f.mudanca == Some(m.id);
    let virou = m.vale_em.is_none_or(|v| f.vira_em.is_some_and(|x| x > v));
    match (m.situacao == "marcada", la) {
        _ if f.situacao == Situacao::Cancelada => Passo::Caiu,
        (_, true) if virou => Passo::Vale,
        (false, true) => Passo::Marca,
        (true, true) => Passo::Espera,
        (true, false) => Passo::Desistiu,
        (false, false) if m.velha => Passo::Caiu,
        (false, false) => Passo::Espera,
    }
}

/// Já entrou dinheiro por ela?
fn pagou(f: &Foto) -> bool {
    use SituacaoDaFatura::{Contestada, Devolvida, Paga};
    f.faturas.iter().any(|x| x.valor > 0 && matches!(x.situacao, Paga | Devolvida | Contestada))
}

/// A assinatura como fica. `do_pedido` é o plano e o valor da página que a pessoa acabou de terminar.
fn como_fica(
    a: &Assinatura,
    f: &Foto,
    do_pedido: Option<&(String, i64)>,
    teste: Option<Date>,
    hoje: Date,
) -> Assinatura {
    // Boleto que ninguém pagou não é assinatura que terminou: ela nunca começou.
    let nunca_valeu = f.situacao == Situacao::Cancelada
        && a.situacao == Situacao::Espera.nome()
        && a.atrasada_desde.is_none()
        && !pagou(f);
    if nunca_valeu {
        return Assinatura {
            fora: None,
            plano_id: None,
            valor: None,
            como: None,
            final_do_cartao: None,
            pago_ate: None,
            cobra_em: None,
            cancela_em: None,
            ..a.clone()
        };
    }
    let em_dia = matches!(f.situacao, Situacao::Marcada | Situacao::Ativa);
    let terminou = (f.situacao == Situacao::Cancelada).then(|| a.cancela_em.map_or(hoje, |d| d.min(hoje)));
    let cancela_em = f.cancela_em.or(terminou);
    Assinatura {
        fora: Some(f.fora.clone()),
        situacao: f.situacao.nome().into(),
        plano_id: do_pedido.map(|p| p.0.clone()).or_else(|| a.plano_id.clone()),
        valor: Some(f.valor).filter(|v| *v > 0).or(do_pedido.map(|p| p.1)).or(a.valor),
        como: f.como.map(|c| c.nome().into()),
        final_do_cartao: f.final_do_cartao.as_ref().map(|t| t.chars().take(4).collect()),
        pago_ate: f.pago_ate,
        cobra_em: f.cobra_em,
        cancela_em,
        atrasada_desde: desde(f, a.atrasada_desde, cancela_em, teste, hoje),
        leitura_em: a.leitura_em.filter(|_| !em_dia),
        leitura_aviso: a.leitura_aviso.clone().filter(|_| !em_dia),
    }
}

/// O desconto da página que a clínica pagou.
#[derive(FromRow)]
struct Prometido {
    valor: i64,
    cheio: i64,
    ate: Date,
    cupom: Option<Uuid>,
}

/// Começou a valer: o que a página prometeu vira o desconto do contrato, e a assinatura guarda para quanto e quando volta.
/// Boleto é pago dias depois, por isso vale a última página terminada, e não só a de agora.
async fn prometido(tx: &mut Tx, clinica: Uuid) -> Resposta<Option<(Prometido, Option<String>)>> {
    // Quem já trocou de plano depois dela segue no que combinou na troca: tirar o cartão e pôr outro não é começar.
    let ja_trocou: bool = sqlx::query_scalar(
        "select exists (select from assinatura_mudancas m where m.clinica_id = $1 and m.situacao = 'feita' and m.criada_em > \
           (select max(t.criada_em) from assinatura_tentativas t where t.clinica_id = $1 and t.situacao = 'paga'))",
    )
    .bind(clinica)
    .fetch_one(&mut **tx)
    .await?;
    if ja_trocou {
        return Ok(None);
    }
    let p: Option<Prometido> = sqlx::query_as(
        "select valor, cheio, desconto_ate as ate, cupom_id as cupom from ( \
           select * from assinatura_tentativas where clinica_id = $1 and situacao = 'paga' order by criada_em desc limit 1) t \
         where cheio is not null",
    )
    .bind(clinica)
    .fetch_optional(&mut **tx)
    .await?;
    sqlx::query("update assinaturas set volta_para = $2, volta_em = $3 where clinica_id = $1")
        .bind(clinica)
        .bind(p.as_ref().map(|p| p.cheio))
        .bind(p.as_ref().map(|p| p.ate))
        .execute(&mut **tx)
        .await?;
    let Some(p) = p else { return Ok(None) };
    let codigo = match p.cupom {
        Some(c) => Some(cupons::usou(tx, clinica, c).await?),
        None => None,
    };
    Ok(Some((p, codigo)))
}

/// Deixa tudo como a foto diz. `tentativa` é a página que a pessoa terminou, quando foi por ela que se chegou aqui, e
/// `perguntada_em` é a hora do banco antes de a pergunta sair.
pub async fn aplica(
    casa: &Casa,
    clinica: Uuid,
    foto: &Foto,
    tentativa: Option<Uuid>,
    perguntada_em: OffsetDateTime,
) -> Resposta<()> {
    let mut tx = casa.tx().await?;
    // Quem muda um plano segura o plano e depois os contratos dele. Aqui é a mesma ordem, e o preço não muda no meio da conta.
    sqlx::query(
        "select 1 from planos where id in (select plano_id from contratos where clinica_id = $1 \
           union select plano_id from assinatura_mudancas where clinica_id = $1 and situacao in ('aberta', 'marcada') \
           union select plano_id from assinatura_tentativas where clinica_id = $1) order by id for share",
    )
    .bind(clinica)
    .execute(&mut *tx)
    .await?;
    // Sempre nesta ordem: contrato e depois assinatura.
    let k: Combinado = sqlx::query_as(
        "select situacao, plano_id, teste_ate, aviso, por_cobranca, valor, valor_de_antes, a_mais, a_mais_valor from contratos where clinica_id = $1 for update",
    )
    .bind(clinica)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let g: Guardada = sqlx::query_as(
        "select fora, situacao, plano_id, valor, como, final, pago_ate, cobra_em, cancela_em, atrasada_desde, leitura_em, \
           leitura_aviso, (leitura_em <= now()) is true as vencida, visto_em \
         from assinaturas where clinica_id = $1 and cliente = $2 for update",
    )
    .bind(clinica)
    .bind(&foto.cliente)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Erro::Interno("a assinatura veio com outro cliente".into()))?;
    let outra = g.a.fora.as_deref().is_some_and(|x| x != foto.fora);
    // Alguém já perguntou depois, ou a clínica já assinou de novo enquanto esta resposta vinha.
    if g.visto_em.is_some_and(|v| v > perguntada_em) || (outra && tentativa.is_none()) {
        return Ok(());
    }
    let do_pedido: Option<(String, i64)> = sqlx::query_as(
        "update assinatura_tentativas set situacao = 'paga' where id = $1 and clinica_id = $2 returning plano_id, valor",
    )
    .bind(tentativa)
    .bind(clinica)
    .fetch_optional(&mut *tx)
    .await?;
    let mut a = como_fica(&g.a, foto, do_pedido.as_ref(), k.c.teste_ate, hoje());
    let trocou = a.fora != g.a.fora;
    let chegou = a.fora.is_some() && (trocou || a.situacao != g.a.situacao);
    let comecou = chegou
        && (trocou || g.a.situacao == Situacao::Espera.nome())
        && matches!(foto.situacao, Situacao::Marcada | Situacao::Ativa | Situacao::Atrasada);
    let visto = Visto {
        situacao: if a.fora.is_some() { foto.situacao } else { Situacao::Espera },
        chegou,
        // Só ao começar: depois disso, plano que uma pessoa mudou no painel fica.
        plano: a.plano_id.as_deref().filter(|_| comecou),
        leitura: g.a.leitura_aviso.as_deref().filter(|_| g.vencida),
    };
    let mut n = decide(&k.c, &visto);
    let troca = muda(&mut tx, clinica, foto).await?;
    let vale = troca.as_ref().filter(|(_, p)| *p == Passo::Vale).map(|(m, _)| m);
    if let Some((m, Passo::Vale | Passo::Marca)) = &troca {
        // O aumento avisado era do que ela tinha. Gente a mais no mesmo plano muda a conta; outro plano tem o preço dele.
        let mudou = (m.plano_id == k.c.plano_id).then_some(m.a_mais_valor - k.a_mais_valor);
        match mudou {
            Some(mudou) if vale.is_some() => aumento::soma(&mut tx, clinica, mudou).await?,
            Some(_) => {}
            None => _ = aumento::larga(&mut tx, clinica).await?,
        }
    }
    if let Some(m) = vale {
        n.plano_id.clone_from(&m.plano_id);
        a.plano_id = Some(m.plano_id.clone());
    }
    if g.vencida {
        // Valeu, ou não cabia mais: a marca já foi lida.
        (a.leitura_em, a.leitura_aviso) = (None, None);
    }
    let voltou = faturas(&mut tx, clinica, foto).await?;
    conta_a_quem_paga(&mut tx, clinica, &g.a, &a, foto, &voltou).await?;
    grava(&mut tx, clinica, &a, a != g.a, perguntada_em).await?;
    let dado = if comecou { prometido(&mut tx, clinica).await? } else { None };
    // Desconto que alguém da Silvea deu já está no contrato. O do cupom entra agora, com o código como motivo.
    let cupom = dado.as_ref().and_then(|(p, codigo)| codigo.as_ref().map(|c| (p, c)));
    let outro_plano = n.plano_id != k.c.plano_id;
    // Quem troca por aqui leva o desconto junto, no mesmo valor e até o mesmo dia. Quem assina de novo começa do zero.
    let zera = outro_plano && vale.is_none();
    let (a_mais, a_mais_valor) = match vale {
        Some(m) => (m.a_mais, m.a_mais_valor),
        None if zera => (0, 0),
        None => (k.a_mais, k.a_mais_valor),
    };
    // Começou ou trocou no plano que assinou: vale o que a clínica leu e aceitou, mesmo que o plano tenha piorado de lá para cá.
    let aceito = if (comecou || vale.is_some()) && a.plano_id.as_deref() == Some(n.plano_id.as_str()) {
        aceitou(&mut tx, clinica, &n.plano_id, vale.map(|m| m.id), a_mais_valor).await?
    } else {
        None
    };
    let combinado = !outro_plano && k.valor.is_some() && !k.valor_de_antes;
    let (valor, valor_de_antes) = match &aceito {
        Some(x) if !combinado => (x.valor.filter(|v| *v != x.preco), x.valor.is_some_and(|v| v != x.preco)),
        _ if outro_plano => (None, false),
        _ => (k.valor, k.valor_de_antes),
    };
    // Parou de assinar, e o plano custa o mesmo ou menos do que ela assinou: o preço de antes não a protege mais, só a prende.
    let parou = a.situacao == Situacao::Cancelada.nome();
    let (valor, valor_de_antes) = if parou && valor_de_antes {
        let preco: i64 = sqlx::query_scalar("select preco from planos where id = $1")
            .bind(&n.plano_id)
            .fetch_one(&mut *tx)
            .await?;
        (valor.filter(|v| *v < preco), valor.is_some_and(|v| v < preco))
    } else {
        (valor, valor_de_antes)
    };
    let (limites, leva) = aceito.map_or_else(|| (J(json!({})), vec![]), |x| (x.limites, x.leva));
    let do_contrato = n != k.c
        || cupom.is_some()
        || vale.is_some()
        || (valor, valor_de_antes) != (k.valor, k.valor_de_antes);
    if do_contrato {
        sqlx::query("select set_config('app.o_de_antes', 'sim', true)").execute(&mut *tx).await?;
        // O valor combinado e o desconto eram do plano de antes: no novo vale o que a clínica viu e aceitou pagar.
        let versao: i32 = sqlx::query_scalar(
            "update contratos set situacao = $2, plano_id = $3, teste_ate = $4, aviso = $5, por_cobranca = $6, \
               valor = $14, valor_de_antes = $15, \
               limites_de_antes = case when $7 then $16 else limites_de_antes end, \
               leva_de_antes = case when $7 then $17 else leva_de_antes end, \
               desconto = case when $8::bigint is not null then $8 when $11 then null else desconto end, \
               desconto_ate = case when $8::bigint is not null then $9 when $11 then null else desconto_ate end, \
               desconto_motivo = case when $8::bigint is not null then $10 when $11 then null else desconto_motivo end, \
               a_mais = $12, a_mais_valor = $13, \
               versao = versao + 1 where clinica_id = $1 returning versao",
        )
        .bind(clinica)
        .bind(&n.situacao)
        .bind(&n.plano_id)
        .bind(n.teste_ate)
        .bind(&n.aviso)
        .bind(n.por_cobranca)
        .bind(outro_plano)
        .bind(cupom.map(|(p, _)| p.cheio - p.valor))
        .bind(cupom.map(|(p, _)| p.ate))
        .bind(cupom.map(|(_, c)| format!("Cupom {c}")))
        .bind(zera)
        .bind(a_mais)
        .bind(a_mais_valor)
        .bind(valor)
        .bind(valor_de_antes)
        .bind(limites)
        .bind(leva)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("select set_config('app.o_de_antes', '', true)").execute(&mut *tx).await?;
        publica(&mut tx, clinica, "cache", clinica, versao).await?;
        if outro_plano {
            publica(&mut tx, clinica, "modulos", clinica, versao).await?;
            avisa_plano(&mut tx, clinica, &k.c.plano_id, &n.plano_id).await?;
        }
    }
    if do_contrato || chegou || trocou {
        let diz = |c: &Contrato, valor: Option<i64>, a: &Assinatura| -> Value {
            json!({ "situacao": c.situacao, "plano": c.plano_id, "valor": valor, "aviso": c.aviso,
                "assinatura": a.situacao, "cobra": a.valor })
        };
        let mut d = json!({ "de": diz(&k.c, k.valor, &g.a), "para": diz(&n, valor, &a) });
        if let Some((_, c)) = cupom {
            d["cupom"] = json!(c);
        }
        historia_de(&mut tx, None, "assinatura_mudou", clinica, d, None, None).await?;
    }
    tx.commit().await?;
    if do_contrato {
        casa.app.esquece(clinica).await;
    }
    Ok(())
}

/// O que a clínica aceitou no plano em que está entrando, ao lado do que ele é hoje.
#[derive(FromRow)]
struct Aceito {
    /// Só o plano, por mês, sem o desconto.
    valor: Option<i64>,
    preco: i64,
    limites: J<Value>,
    leva: Vec<String>,
}
async fn aceitou(
    tx: &mut Tx,
    clinica: Uuid,
    plano: &str,
    troca: Option<Uuid>,
    a_mais_valor: i64,
) -> Resposta<Option<Aceito>> {
    let a = sqlx::query_as(
        "select nullif(greatest(coalesce(a.volta_para, a.valor) - $4, 0), 0) as valor, p.preco, f.limites, f.leva \
         from assinaturas a join planos p on p.id = $2, \
           lateral (select case when $3::uuid is not null then (select m.do_plano from assinatura_mudancas m where m.id = $3) \
             else (select t.do_plano from assinatura_tentativas t where t.clinica_id = $1 and t.situacao = 'paga' and t.plano_id = $2 \
               order by t.criada_em desc limit 1) end as v) x, \
           lateral ficou_do_aceito(x.v, p) f where a.clinica_id = $1",
    )
    .bind(clinica)
    .bind(plano)
    .bind(troca)
    .bind(a_mais_valor)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(a)
}

/// Leva adiante a troca de plano da clínica, se houver uma. Devolve a que mudou de passo.
async fn muda(tx: &mut Tx, clinica: Uuid, foto: &Foto) -> Resposta<Option<(Mudanca, Passo)>> {
    let m: Option<Mudanca> = sqlx::query_as(
        "select id, situacao, plano_id, a_mais, a_mais_valor, cheio, coalesce(de_volta_para, de_valor) as de_cheio, vale_em, \
           criada_em < now() - interval '10 minutes' as velha \
         from assinatura_mudancas where clinica_id = $1 and situacao in ('aberta', 'marcada') for update",
    )
    .bind(clinica)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(m) = m else { return Ok(None) };
    let p = passo(&m, foto);
    let fica = match p {
        Passo::Espera => return Ok(None),
        Passo::Marca => "marcada",
        Passo::Vale => "feita",
        Passo::Desistiu => "desistiu",
        Passo::Caiu => "caiu",
    };
    sqlx::query("update assinatura_mudancas set situacao = $2, mudou_em = now() where id = $1")
        .bind(m.id)
        .bind(fica)
        .execute(&mut **tx)
        .await?;
    // Com desconto valendo, o que volta no fim dele é o cheio do plano que a assinatura passou a ter lá fora.
    let volta = match p {
        Passo::Marca => Some(m.cheio),
        Passo::Vale if m.situacao == "aberta" => Some(m.cheio),
        Passo::Desistiu => Some(m.de_cheio),
        _ => None,
    };
    if volta.is_some() {
        sqlx::query("update assinaturas set volta_para = $2 where clinica_id = $1 and volta_em is not null")
            .bind(clinica)
            .bind(volta)
            .execute(&mut **tx)
            .await?;
    }
    if p == Passo::Vale {
        let d: Value = sqlx::query_scalar(
            "select jsonb_build_object('em', m.vale_em, \
               'de', jsonb_build_object('plano', a.nome, 'a_mais', m.de_a_mais, 'valor', coalesce(m.de_volta_para, m.de_valor)), \
               'para', jsonb_build_object('plano', b.nome, 'a_mais', m.a_mais, 'valor', m.cheio)) \
             from assinatura_mudancas m join planos a on a.id = m.de_plano join planos b on b.id = m.plano_id where m.id = $1",
        )
        .bind(m.id)
        .fetch_one(&mut **tx)
        .await?;
        historia_de(tx, None, "trocou_plano", clinica, d, None, None).await?;
    }
    Ok(Some((m, p)))
}

async fn grava(
    tx: &mut Tx,
    clinica: Uuid,
    a: &Assinatura,
    mudou: bool,
    visto_em: OffsetDateTime,
) -> Resposta<()> {
    sqlx::query(
        "update assinaturas set fora = $2, situacao = $3, plano_id = $4, valor = $5, como = $6, final = $7, pago_ate = $8, \
           cobra_em = $9, cancela_em = $10, atrasada_desde = $11, leitura_em = $12, leitura_aviso = $13, visto_em = $14, \
           versao = versao + $15 where clinica_id = $1",
    )
    .bind(clinica)
    .bind(&a.fora)
    .bind(&a.situacao)
    .bind(&a.plano_id)
    .bind(a.valor)
    .bind(&a.como)
    .bind(&a.final_do_cartao)
    .bind(a.pago_ate)
    .bind(a.cobra_em)
    .bind(a.cancela_em)
    .bind(a.atrasada_desde)
    .bind(a.leitura_em)
    .bind(&a.leitura_aviso)
    .bind(visto_em)
    .bind(i32::from(mudou))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn cabe(t: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&t.chars().count())
}

/// O mês das contas do painel em que a fatura entra: aquele em que a mensalidade começa. O acerto de uma troca é do mês da
/// mensalidade que ele acerta.
fn mes_dela(f: &Fatura, todas: &[&Fatura]) -> Date {
    let acertada = |x: &&&Fatura| !x.acerto && x.de <= f.de && f.de < x.ate;
    let de = if f.acerto { todas.iter().filter(acertada).map(|x| x.de).max() } else { None }.unwrap_or(f.de);
    de.replace_day(1).unwrap_or(de)
}

/// O dinheiro que voltou desde a última vez: quanto, e de que faturas, com o total de cada uma.
#[derive(Default)]
struct Voltou {
    valor: i64,
    de: String,
}

/// O que mudou e quem paga precisa saber mesmo sem abrir o sistema.
async fn conta_a_quem_paga(
    tx: &mut Tx,
    clinica: Uuid,
    antes: &Assinatura,
    agora: &Assinatura,
    foto: &Foto,
    voltou: &Voltou,
) -> Resposta<()> {
    let virou = |s: Situacao| agora.situacao == s.nome() && antes.situacao != s.nome();
    if antes.leitura_em.is_some() && agora.leitura_em.is_none() {
        avisa::nao_vai_mais(tx, clinica).await?;
    }
    // Quem contestou no banco sabe o que fez, e a carta de cartão recusado diria outra coisa.
    if virou(Situacao::Atrasada) && !foto.faturas.iter().any(|f| f.situacao == SituacaoDaFatura::Contestada) {
        avisa::recusada(tx, clinica, agora.atrasada_desde, agora.valor).await?;
    }
    let acabou = virou(Situacao::Cancelada) && antes.situacao != Situacao::Espera.nome();
    // Recebeu tudo de volta, e a cobrança já para na próxima linha: a carta da devolução conta as duas coisas.
    let tudo = devolve::recebeu_tudo(foto);
    if voltou.valor > 0 {
        let parou = tudo || agora.situacao == Situacao::Cancelada.nome();
        return avisa::devolvido(tx, clinica, &voltou.de, voltou.valor, parou).await;
    }
    if !acabou || tudo {
        return Ok(());
    }
    // Parou para devolver: uma carta só, a da devolução. Encerrada, quem encerra fala com a clínica.
    let outra_carta: bool = sqlx::query_scalar(
        "select exists (select from assinatura_devolucoes d where d.clinica_id = $1 and d.situacao <> 'feita' \
             and coalesce(d.mudou_em, d.pedida_em) > now() - interval '1 hour') \
           or exists (select from contratos k where k.clinica_id = $1 and k.situacao = 'encerrada')",
    )
    .bind(clinica)
    .fetch_one(&mut **tx)
    .await?;
    if outra_carta { Ok(()) } else { avisa::acabou(tx, clinica, &foto.fora).await }
}

#[derive(FromRow)]
struct DeAntes {
    fora: String,
    situacao: String,
    de: Date,
    valor: i64,
    devolvido: Option<i64>,
}
impl DeAntes {
    /// Quanto já se sabia que tinha voltado.
    fn voltou(&self) -> i64 {
        if self.situacao == SituacaoDaFatura::Devolvida.nome() {
            self.valor
        } else {
            self.devolvido.unwrap_or(0)
        }
    }
}

/// Guarda cada fatura e leva o que entrou para as contas do painel. O dinheiro que voltou para a clínica sai de lá, inteiro ou
/// em parte.
async fn faturas(tx: &mut Tx, clinica: Uuid, foto: &Foto) -> Resposta<Voltou> {
    // A de valor zero é só o fornecedor abrindo o teste.
    let mut l: Vec<&Fatura> = foto.faturas.iter().filter(|f| f.valor > 0 && cabe(&f.fora, 3, 200)).collect();
    // Primeiro a mensalidade, depois o que a acerta.
    l.sort_by_key(|f| (f.acerto, f.de));
    // As da assinatura de antes também: quem cancela e assina de novo no mesmo mês paga duas vezes nele.
    let guardadas: Vec<DeAntes> = sqlx::query_as(
        "select fora, situacao, de, valor, devolvido from assinatura_faturas where clinica_id = $1",
    )
    .bind(clinica)
    .fetch_all(&mut **tx)
    .await?;
    let paga = SituacaoDaFatura::Paga;
    // Em que meses já entrou, e de quais já voltou, dinheiro por aqui: o resto é alguém anotando à mão.
    let (mut entrou, mut voltou) = (HashSet::new(), HashSet::new());
    for DeAntes { fora, situacao, de, .. } in &guardadas {
        let mes =
            l.iter().find(|f| f.fora == *fora).map_or(*de, |f| mes_dela(f, &l)).replace_day(1).unwrap_or(*de);
        if *situacao == paga.nome() {
            entrou.insert(mes);
        } else if *situacao == SituacaoDaFatura::Devolvida.nome() {
            voltou.insert(mes);
        }
    }
    let antes: HashMap<&str, &DeAntes> = guardadas.iter().map(|g| (g.fora.as_str(), g)).collect();
    let mut contou = Voltou::default();
    for f in &l {
        let dela = antes.get(f.fora.as_str()).copied();
        let ja = dela.is_some_and(|g| g.situacao == paga.nome());
        let sabia = dela.map_or(0, DeAntes::voltou);
        let mais = (f.devolvido - sabia).max(0);
        // A parte que voltou antes de isto se guardar é notícia velha para quem recebeu.
        if mais > 0
            && (f.situacao == SituacaoDaFatura::Devolvida || dela.is_none_or(|g| g.devolvido.is_some()))
        {
            contou.valor += mais;
            contou.de += &format!("{} {} ", f.fora, f.devolvido);
        }
        let mes = mes_dela(f, &l);
        let paga_em = f.paga_em.or_else(|| (f.situacao == paga).then(|| f.de.min(hoje())));
        guarda(tx, clinica, f, paga_em).await?;
        if f.situacao != paga {
            if ja {
                saiu(tx, clinica, mes, f.valor - sabia, f.situacao).await?;
            }
            continue;
        }
        // Duas no mesmo mês somam: o acerto de uma troca, ou quem cancelou e assinou de novo.
        let soma = !ja && (f.acerto || entrou.contains(&mes));
        entrou.insert(mes);
        if ja && mais > 0 {
            saiu(tx, clinica, mes, mais, f.situacao).await?;
        }
        if ja && f.acerto {
            continue;
        }
        // O que uma pessoa perdoou ou já deu como pago fica como ela deixou.
        sqlx::query(
            "insert into plataforma_faturas as f (clinica_id, mes, situacao, valor, em, como, pela_cobranca) \
             values ($1, $2, 'paga', $3, $4, $5, $3) \
             on conflict (clinica_id, mes) do update set situacao = 'paga', em = excluded.em, \
               valor = excluded.valor + case when $6 and f.situacao = 'paga' then f.valor else 0 end, \
               pela_cobranca = excluded.valor + case when $6 and f.situacao = 'paga' then f.pela_cobranca else 0 end, \
               como = case when $6 and f.situacao = 'paga' and f.pela_cobranca = 0 then f.como else excluded.como end, \
               versao = f.versao + 1 where f.situacao = 'aberta' or ($6 and f.situacao = 'paga') \
                 or ($7 and f.situacao = 'perdoada')",
        )
        .bind(clinica)
        .bind(mes)
        .bind(f.valor - f.devolvido)
        .bind(paga_em)
        .bind(foto.como.map(|c| match c {
            Como::Cartao => "Cartão",
            Como::Boleto => "Boleto",
        }))
        .bind(soma)
        .bind(!ja && voltou.contains(&mes))
        .execute(&mut **tx)
        .await?;
    }
    Ok(contou)
}

async fn guarda(tx: &mut Tx, clinica: Uuid, f: &Fatura, paga_em: Option<Date>) -> Resposta<()> {
    sqlx::query(
        "insert into assinatura_faturas as f (clinica_id, fora, valor, situacao, de, ate, paga_em, ver, devolvido, acerto) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) on conflict (clinica_id, fora) do update set valor = excluded.valor, \
           situacao = excluded.situacao, de = excluded.de, ate = excluded.ate, paga_em = excluded.paga_em, \
           ver = excluded.ver, devolvido = excluded.devolvido, acerto = excluded.acerto, mudou_em = now() \
         where (f.valor, f.situacao, f.de, f.ate, f.paga_em, f.ver, f.devolvido, f.acerto) is distinct from \
           (excluded.valor, excluded.situacao, excluded.de, excluded.ate, excluded.paga_em, excluded.ver, excluded.devolvido, excluded.acerto)",
    )
    .bind(clinica)
    .bind(&f.fora)
    .bind(f.valor)
    .bind(f.situacao.nome())
    .bind(f.de)
    .bind(f.ate.max(f.de))
    .bind(paga_em)
    .bind(f.ver.as_ref().filter(|v| cabe(v, 8, 2000)))
    .bind(f.devolvido)
    .bind(f.acerto)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Entrou e saiu de novo. Devolver foi escolha da Silvea, e a clínica não fica devendo; contestar no banco deixa o mês em
/// aberto até alguém ganhar. O que uma pessoa anotou à mão, como o Pix de antes de assinar, não veio por aqui e fica.
async fn saiu(tx: &mut Tx, clinica: Uuid, mes: Date, valor: i64, ficou: SituacaoDaFatura) -> Resposta<()> {
    sqlx::query(
        "update plataforma_faturas set valor = case when valor > $3 then valor - $3 else valor end, \
           situacao = case when valor > $3 then 'paga' else $4 end, em = case when valor > $3 then em end, \
           como = case when valor > $3 then como end, pela_cobranca = pela_cobranca - $3, versao = versao + 1 \
         where clinica_id = $1 and mes = $2 and situacao = 'paga' and pela_cobranca >= $3",
    )
    .bind(clinica)
    .bind(mes)
    .bind(valor)
    .bind(if ficou == SituacaoDaFatura::Devolvida { "perdoada" } else { "aberta" })
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use time::macros::date;

    use super::*;

    const HOJE: Date = date!(2027 - 01 - 20);

    fn contrato(situacao: &str, por_cobranca: bool) -> Contrato {
        Contrato {
            situacao: situacao.into(),
            plano_id: "essencial".into(),
            teste_ate: (situacao == "implantacao").then_some(date!(2027 - 01 - 13)),
            aviso: matches!(situacao, "atencao" | "suspensa").then(|| "Recado de antes".into()),
            por_cobranca,
        }
    }

    fn vai(c: &Contrato, situacao: Situacao, chegou: bool, leitura: Option<&str>) -> (String, bool) {
        let n = decide(c, &Visto { situacao, chegou, plano: None, leitura });
        assert!(n.situacao != "suspensa" || n.aviso.is_some(), "o banco não aceita parada sem recado");
        (n.situacao, n.por_cobranca)
    }

    /// Uma troca no dia 5 acerta a mensalidade que começou em dezembro, e é em dezembro que ela entra nas contas do painel.
    #[test]
    fn o_acerto_entra_no_mes_da_mensalidade_que_ele_acerta() {
        let f = |acerto: bool, de: Date, ate: Date| Fatura {
            fora: "in_1".into(),
            valor: 1000,
            devolvido: 0,
            situacao: SituacaoDaFatura::Paga,
            de,
            ate,
            acerto,
            paga_em: Some(de),
            ver: None,
        };
        let (dez, jan, fev) = (date!(2026 - 12 - 20), date!(2027 - 01 - 20), date!(2027 - 02 - 20));
        let (de_dezembro, de_janeiro) = (f(false, dez, jan), f(false, jan, fev));
        let cedo = f(true, date!(2027 - 01 - 05), jan);
        // No dia em que o mês da assinatura vira, o acerto já é da mensalidade nova.
        let na_virada = f(true, jan, fev);
        let todas = [&de_dezembro, &de_janeiro, &cedo, &na_virada];
        for (qual, mes) in [
            (&de_dezembro, date!(2026 - 12 - 01)),
            (&cedo, date!(2026 - 12 - 01)),
            (&de_janeiro, date!(2027 - 01 - 01)),
            (&na_virada, date!(2027 - 01 - 01)),
        ] {
            assert_eq!(mes_dela(qual, &todas), mes, "{qual:?}");
        }
        // Sem a mensalidade à vista, vale o dia do próprio acerto.
        assert_eq!(mes_dela(&cedo, &[&cedo]), date!(2027 - 01 - 01));
    }

    #[test]
    fn o_contrato_segue_a_assinatura() {
        use Situacao::{Ativa, Atrasada, Cancelada, Espera, Marcada};
        // situação, era da cobrança, o que se soube, acabou de chegar, vira, passa a ser da cobrança
        let tabela = [
            ("implantacao", false, Marcada, true, "implantacao", false),
            ("implantacao", false, Ativa, true, "ativa", false),
            ("implantacao", false, Espera, true, "implantacao", false),
            ("implantacao", false, Atrasada, true, "implantacao", false),
            ("implantacao", false, Cancelada, true, "implantacao", false),
            ("ativa", false, Ativa, false, "ativa", false),
            ("ativa", false, Atrasada, true, "atencao", true),
            ("ativa", false, Cancelada, true, "atencao", true),
            // Uma pessoa a pôs de volta: a próxima pergunta não desfaz.
            ("ativa", false, Atrasada, false, "ativa", false),
            ("atencao", true, Ativa, true, "ativa", false),
            ("atencao", true, Atrasada, false, "atencao", true),
            ("atencao", true, Cancelada, true, "atencao", true),
            // Atenção posta por uma pessoa por outro motivo fica com ela.
            ("atencao", false, Ativa, true, "atencao", false),
            ("atencao", false, Atrasada, true, "atencao", false),
            ("suspensa", true, Ativa, true, "ativa", false),
            // Pagou depois de só leitura vinda da cobrança, mesmo que a situação lá não tenha mudado aqui.
            ("suspensa", true, Ativa, false, "ativa", false),
            ("suspensa", true, Atrasada, false, "suspensa", true),
            ("suspensa", true, Espera, false, "suspensa", true),
            // Parada por outro motivo não volta pagando.
            ("suspensa", false, Ativa, true, "suspensa", false),
            ("suspensa", false, Cancelada, true, "suspensa", false),
            ("encerrada", false, Ativa, true, "encerrada", false),
            ("encerrada", true, Ativa, true, "encerrada", true),
        ];
        for (de, era, como, chegou, para, fica) in tabela {
            let r = vai(&contrato(de, era), como, chegou, None);
            assert_eq!(r, (para.to_owned(), fica), "{de} {era} {como:?} {chegou}");
        }
    }

    #[test]
    fn so_leitura_e_quando_uma_pessoa_marcou() {
        let recado = Some("A mensalidade está aberta há dez dias.");
        for (de, para) in [
            ("ativa", "suspensa"),
            ("atencao", "suspensa"),
            ("implantacao", "suspensa"),
            ("encerrada", "encerrada"),
        ] {
            assert_eq!(vai(&contrato(de, false), Situacao::Atrasada, false, recado).0, para, "{de}");
        }
        // Pagou antes da hora: a marca não vale mais.
        assert_eq!(vai(&contrato("atencao", true), Situacao::Ativa, true, recado), ("ativa".into(), false));
        assert_eq!(vai(&contrato("ativa", false), Situacao::Marcada, true, recado), ("ativa".into(), false));
        let n = decide(
            &contrato("atencao", true),
            &Visto { situacao: Situacao::Atrasada, chegou: false, plano: None, leitura: recado },
        );
        assert_eq!(n.aviso.as_deref(), recado);
    }

    #[test]
    fn pagar_acaba_o_teste_e_leva_o_plano() {
        let v = Visto { situacao: Situacao::Ativa, chegou: true, plano: Some("clinica"), leitura: None };
        let n = decide(&contrato("implantacao", false), &v);
        assert_eq!((n.plano_id.as_str(), n.teste_ate, n.aviso), ("clinica", None, None));
        let n = decide(&contrato("implantacao", false), &Visto { situacao: Situacao::Marcada, ..v });
        assert_eq!((n.plano_id.as_str(), n.teste_ate), ("clinica", Some(date!(2027 - 01 - 13))));
    }

    fn guardada(situacao: &str) -> Assinatura {
        let vale = situacao != "espera";
        Assinatura {
            fora: vale.then(|| "sub_1".into()),
            situacao: situacao.into(),
            plano_id: vale.then(|| "essencial".into()),
            valor: vale.then_some(500),
            como: None,
            final_do_cartao: None,
            pago_ate: None,
            cobra_em: None,
            cancela_em: None,
            atrasada_desde: None,
            leitura_em: None,
            leitura_aviso: None,
        }
    }
    fn foto(situacao: Situacao) -> Foto {
        Foto {
            fora: "sub_1".into(),
            cliente: "cus_1".into(),
            situacao,
            valor: 500,
            como: Some(Como::Cartao),
            final_do_cartao: Some("4242".into()),
            pago_ate: Some(date!(2027 - 01 - 14)),
            cobra_em: None,
            cancela_em: None,
            vira_em: Some(date!(2027 - 02 - 14)),
            mudanca: None,
            faturas: vec![],
        }
    }

    #[test]
    fn os_dias_de_atraso_se_contam_do_que_foi_pago() {
        let ver = |a: &Assinatura, f: &Foto, teste| como_fica(a, f, None, teste, HOJE).atrasada_desde;
        assert_eq!(ver(&guardada("ativa"), &foto(Situacao::Atrasada), None), Some(date!(2027 - 01 - 14)));
        // Já contava: a mesma foto amanhã não recomeça.
        let mut antes = guardada("atrasada");
        antes.atrasada_desde = Some(date!(2027 - 01 - 02));
        assert_eq!(ver(&antes, &foto(Situacao::Atrasada), None), antes.atrasada_desde);
        assert_eq!(ver(&antes, &foto(Situacao::Ativa), None), None);
        // Terminou depois de atrasar: vale o dia em que o dinheiro faltou.
        assert_eq!(ver(&antes, &foto(Situacao::Cancelada), None), antes.atrasada_desde);
        let mut fim = foto(Situacao::Cancelada);
        fim.cancela_em = Some(date!(2027 - 01 - 18));
        assert_eq!(ver(&guardada("ativa"), &fim, None), fim.cancela_em);
        assert_eq!(ver(&guardada("marcada"), &fim, Some(date!(2027 - 01 - 25))), None, "o teste ainda vale");
        assert_eq!(ver(&guardada("marcada"), &fim, Some(date!(2027 - 01 - 19))), Some(HOJE));
    }

    #[test]
    fn boleto_que_ninguem_pagou_nao_e_assinatura_que_terminou() {
        let mut a = guardada("espera");
        (a.fora, a.plano_id, a.valor) = (Some("sub_1".into()), Some("clinica".into()), Some(500));
        let n = como_fica(&a, &foto(Situacao::Cancelada), None, None, HOJE);
        assert_eq!((n.situacao.as_str(), n.fora, n.plano_id), ("espera", None, None));
        // Esta pagou e foi cancelada antes de alguém perguntar.
        let mut f = foto(Situacao::Cancelada);
        f.faturas.push(Fatura {
            fora: "in_1".into(),
            valor: 500,
            devolvido: 0,
            situacao: SituacaoDaFatura::Paga,
            de: HOJE,
            ate: HOJE,
            acerto: false,
            paga_em: Some(HOJE),
            ver: None,
        });
        assert_eq!(como_fica(&a, &f, None, None, HOJE).situacao, "cancelada");
    }

    #[test]
    fn a_troca_anda_pelo_que_esta_escrito_la_fora() {
        let id = nucleo::novo_id();
        let m = |situacao: &str, vale_em, velha| Mudanca {
            id,
            situacao: situacao.into(),
            plano_id: "clinica".into(),
            a_mais: 0,
            a_mais_valor: 0,
            cheio: 500,
            de_cheio: 1000,
            vale_em,
            velha,
        };
        let f = |la: bool| Foto { mudanca: la.then_some(id), ..foto(Situacao::Ativa) };
        let vira = Some(date!(2027 - 02 - 14));
        assert_eq!(passo(&m("aberta", None, false), &f(true)), Passo::Vale);
        assert_eq!(passo(&m("aberta", None, false), &f(false)), Passo::Espera, "a resposta ainda pode vir");
        assert_eq!(passo(&m("aberta", None, true), &f(false)), Passo::Caiu);
        assert_eq!(passo(&m("aberta", vira, false), &f(true)), Passo::Marca);
        assert_eq!(passo(&m("marcada", vira, true), &f(true)), Passo::Espera, "o mês ainda não virou");
        assert_eq!(passo(&m("marcada", Some(date!(2027 - 01 - 14)), true), &f(true)), Passo::Vale);
        assert_eq!(passo(&m("marcada", vira, true), &f(false)), Passo::Desistiu);
        assert_eq!(passo(&m("marcada", vira, true), &foto(Situacao::Cancelada)), Passo::Caiu);
    }

    #[test]
    fn a_mesma_foto_nao_muda_nada() {
        for s in [Situacao::Marcada, Situacao::Ativa, Situacao::Atrasada, Situacao::Cancelada] {
            let uma = como_fica(&guardada("ativa"), &foto(s), None, None, HOJE);
            let amanha = HOJE.next_day().unwrap();
            assert_eq!(como_fica(&uma, &foto(s), None, None, amanha), uma, "{s:?}");
        }
    }
}
