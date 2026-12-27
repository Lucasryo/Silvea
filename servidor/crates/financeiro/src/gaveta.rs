//! A gaveta no fim do dia: quanto entrou em cada forma, e se o dinheiro contado bate. A gaveta é da clínica: o que
//! outra pessoa recebeu, devolveu ou pagou em dinheiro também passou por ela. Quem recebe no balcão sem ver o caixa
//! sabe a soma, sem o nome nem o motivo de cada saída, e nas outras formas só o que recebeu. A diferença não corrige nada sozinha: vira anotação na folha do dia.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, erro::Corpo, novo_id, sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;

use crate::{
    balcao,
    dinheiro::{TETO, reais},
    tipos::Hora,
};

#[derive(Serialize, FromRow)]
struct Forma {
    forma: String,
    quantos: i64,
    soma: i64,
    #[serde(skip)]
    seu: i64,
    #[serde(skip)]
    devolvido: i64,
    #[serde(skip)]
    pago: i64,
}

/// De onde vem o dinheiro que devia estar na gaveta: `seu + de_outros - devolvido - pago`.
#[derive(Serialize, Default)]
struct Passou {
    seu: i64,
    de_outros: i64,
    devolvido: i64,
    pago: i64,
}

#[derive(Serialize, FromRow)]
struct Conferida {
    quando: Hora,
    contado: i64,
    esperado: i64,
}

#[derive(Serialize)]
pub struct Gaveta {
    /// Fora o dinheiro, só o que esta pessoa recebeu. Quem vê o caixa confere o dia inteiro.
    so_minha: bool,
    formas: Vec<Forma>,
    /// O que devia estar na gaveta, sem o fundo de troco: entrou em dinheiro menos o que saiu dela.
    dinheiro: i64,
    passou: Passou,
    conferida: Option<Conferida>,
}

async fn monta(tx: &mut Tx, s: &Sessao) -> Resposta<Gaveta> {
    let so_minha = !s.permissoes.tem(Permissao::VerFinanceiro);
    let formas: Vec<Forma> = sqlx::query_as(
        "select coalesce(forma, 'outra') as forma, count(*) filter (where tipo = 'entrada') as quantos, \
             sum(case when tipo = 'entrada' then valor else -valor end)::bigint as soma, \
             coalesce(sum(valor) filter (where tipo = 'entrada' and confirmado_por = $3), 0)::bigint as seu, \
             coalesce(sum(valor) filter (where tipo = 'saida' and estorno_de is not null), 0)::bigint as devolvido, \
             coalesce(sum(valor) filter (where tipo = 'saida' and estorno_de is null), 0)::bigint as pago \
         from lancamentos \
         where situacao = 'confirmado' and dia = (now() at time zone $1)::date \
             and (tipo = 'entrada' or estorno_de is not null or forma = 'dinheiro') \
             and (not $2 or forma = 'dinheiro' or confirmado_por = $3) \
         group by 1 order by 3 desc, 1",
    )
    .bind(&s.clinica.fuso)
    .bind(so_minha)
    .bind(s.usuario)
    .fetch_all(&mut **tx)
    .await?;
    let conferida = sqlx::query_as(
        "select criado_em as quando, contado, esperado from rdo_anotacoes \
         where dia = (now() at time zone $1)::date and de = $2 and contado is not null and tirada_em is null \
         order by criado_em desc limit 1",
    )
    .bind(&s.clinica.fuso)
    .bind(s.usuario)
    .fetch_optional(&mut **tx)
    .await?;
    let notas = formas.iter().find(|f| f.forma == "dinheiro");
    let dinheiro = notas.map_or(0, |f| f.soma);
    let passou = notas.map_or_else(Passou::default, |f| Passou {
        seu: f.seu,
        de_outros: f.soma + f.devolvido + f.pago - f.seu,
        devolvido: f.devolvido,
        pago: f.pago,
    });
    Ok(Gaveta { so_minha, formas, dinheiro, passou, conferida })
}

pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Gaveta>> {
    balcao::exige(&s)?;
    let mut tx = app.tx(&s).await?;
    let g = monta(&mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(g))
}

#[derive(Deserialize)]
pub struct Contagem {
    contado: i64,
}

/// Contar de novo troca a conta anterior da mesma pessoa. O que foi escrito antes continua no histórico.
pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Contagem>,
) -> Resposta<(StatusCode, Json<Gaveta>)> {
    balcao::exige(&s)?;
    if !(0..=TETO).contains(&e.contado) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor contado."));
    }
    let mut tx = app.tx(&s).await?;
    let g = monta(&mut tx, &s).await?;
    let (contado, esperado) = (reais(e.contado), reais(g.dinheiro));
    let texto = match e.contado - g.dinheiro {
        0 => format!("Gaveta conferida: {contado}. Bateu."),
        d if d > 0 => {
            format!("Gaveta conferida: {contado}, para {esperado} no sistema. Sobraram {}.", reais(d))
        }
        d => format!("Gaveta conferida: {contado}, para {esperado} no sistema. Faltaram {}.", reais(-d)),
    };
    let id = novo_id();
    // Tem de vir antes da mudança: o motor de desfazer dá o nome do passo na primeira escrita.
    auditoria::registra(
        &mut tx,
        &s,
        "conferiu_gaveta",
        "caixa",
        Some(id),
        Some(json!({ "contado": e.contado, "esperado": g.dinheiro })),
    )
    .await?;
    sqlx::query(
        "update rdo_anotacoes set tirada_em = now() where dia = (now() at time zone $1)::date and de = $2 \
             and contado is not null and tirada_em is null",
    )
    .bind(&s.clinica.fuso)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into rdo_anotacoes (clinica_id, id, dia, texto, de, contado, esperado) \
         values ($1, $2, (now() at time zone $3)::date, $4, $5, $6, $7)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&s.clinica.fuso)
    .bind(texto)
    .bind(s.usuario)
    .bind(e.contado)
    .bind(g.dinheiro)
    .execute(&mut *tx)
    .await?;
    let g = monta(&mut tx, &s).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(g)))
}
