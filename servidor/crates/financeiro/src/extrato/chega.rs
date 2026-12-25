//! A porta das linhas. Hoje elas chegam por arquivo, e é só `recebe` que sabe disso: `guarda` recebe a conta e as linhas
//! já lidas, e serve igual a qualquer outra fonte que um dia entregue o mesmo.

use std::collections::HashMap;

use axum::{Json, body::Body, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, Sessao, banco::Tx, erro::Busca, novo_id, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::Date;
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::{
    anota,
    entende::{forma, quem},
    hoje, uma_por_vez,
};
use crate::{
    dinheiro::id_da_parcela,
    leitor::{self, Arquivo, DaConta, Lida, Venda, minusculo},
    tipos::Dia,
};

const ARQUIVO_MAX: usize = 10 << 20;
/// Dois arquivos abertos por vez em cada servidor. O terceiro espera sem gastar memória: só é lido depois.
static ABRINDO: Semaphore = Semaphore::const_new(2);
/// Linhas iguais às que já existem para dizer, sem perguntar, que o arquivo é da mesma conta.
const BASTAM: i64 = 3;

#[derive(Deserialize)]
pub struct Envio {
    id: Option<Uuid>,
    nome: String,
    /// De que conta é, quando o arquivo não diz: o id dela ou `nova`.
    conta: Option<String>,
}

#[derive(Debug, Serialize)]
struct Chegou {
    conta_id: Option<Uuid>,
    conta: Option<String>,
    nova: bool,
    linhas: usize,
    /// O resto já estava aqui.
    novas: usize,
    de: Dia,
    ate: Dia,
}

/// `POST /extrato/arquivos`: o arquivo inteiro no corpo. Repetir com o mesmo `id` não faz nada de novo.
pub async fn recebe(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(e): Busca<Envio>,
    corpo: Body,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let nome: String = e.nome.trim().chars().filter(|c| !c.is_control()).take(160).collect();
    let nome = if nome.is_empty() { "Extrato".to_owned() } else { nome };
    let mut tx = app.tx(&s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    tx.commit().await?;

    let vaga = ABRINDO.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;
    let bytes = axum::body::to_bytes(corpo, ARQUIVO_MAX).await.map_err(|_| {
        Erro::invalido("arquivo_grande", "Não recebi o arquivo inteiro. O limite é de 10 MB.")
    })?;
    let lido = tokio::task::spawn_blocking(move || leitor::le(&bytes, hoje))
        .await
        .map_err(|e| Erro::Interno(e.to_string()))??;
    drop(vaga);

    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    uma_por_vez(&mut tx, &s).await?;
    let repetido: bool = sqlx::query_scalar("select exists (select 1 from extrato_cargas where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if repetido {
        tx.commit().await?;
        return Ok(Json(json!({ "tipo": "repetido", "chegou": [] })));
    }
    let (tipo, chegou) = match lido {
        Arquivo::Extrato(contas) => {
            let mut v = vec![];
            for (i, c) in contas.iter().enumerate() {
                let onde = acha_conta(&mut tx, &s, c, e.conta.as_deref()).await?;
                v.push(guarda(&mut tx, &s, id_da_parcela_ou(id, i), "arquivo", &nome, onde, c).await?);
            }
            ("extrato", v)
        }
        Arquivo::Vendas(v) => ("maquininha", vec![guarda_vendas(&mut tx, &s, id, &nome, &v).await?]),
    };
    let novas: usize = chegou.iter().map(|c| c.novas).sum();
    anota(&mut tx, &s, "trouxe", id, json!({ "tipo": tipo, "novas": novas })).await?;
    tx.commit().await?;
    Ok(Json(json!({ "tipo": tipo, "chegou": chegou })))
}

fn id_da_parcela_ou(id: Uuid, i: usize) -> Uuid {
    if i == 0 { id } else { id_da_parcela(id, i) }
}

struct Onde {
    id: Uuid,
    nome: String,
    nova: bool,
}

/// De que conta é este extrato: o número que está nele, o que a pessoa disse ou as linhas que ele repete. Sem nenhum
/// dos três e com outra conta já aqui, pergunta.
async fn acha_conta(tx: &mut Tx, s: &Sessao, c: &DaConta, dita: Option<&str>) -> Resposta<Onde> {
    let tem: Vec<(Uuid, String, Option<String>, bool)> =
        sqlx::query_as("select id, nome, fim, cartao from extrato_contas order by criada_em, id")
            .fetch_all(&mut **tx)
            .await?;
    if let Some(t) = tem.iter().find(|t| c.fim.is_some() && t.2 == c.fim && t.3 == c.cartao) {
        return Ok(Onde { id: t.0, nome: t.1.clone(), nova: false });
    }
    // Conta que ainda não tem número pode ser esta.
    let podem: Vec<_> =
        tem.iter().filter(|t| t.3 == c.cartao && (c.fim.is_none() || t.2.is_none())).collect();
    let dita_certa = match dita {
        None | Some("nova") => None,
        Some(d) => {
            let d: Uuid =
                d.parse().map_err(|_| Erro::invalido("conta_invalida", "Escolha uma das contas."))?;
            if !tem.iter().any(|t| t.0 == d) {
                return Err(Erro::NaoEncontrado);
            }
            podem.iter().find(|t| t.0 == d)
        }
    };
    let achada = match dita_certa {
        Some(t) => Some(*t),
        None if dita == Some("nova") => None,
        None => {
            let iguais: Vec<(Uuid, i64)> = sqlx::query_as(
                "select m.conta_id, count(*) from extrato_movimentos m \
                 join (select distinct * from unnest($1::date[], $2::bigint[]) x(dia, valor)) x using (dia, valor) \
                 where m.vale and m.conta_id = any($3) group by 1 order by 2 desc, 1 limit 1",
            )
            .bind(c.linhas.iter().map(|l| l.dia).collect::<Vec<_>>())
            .bind(c.linhas.iter().map(|l| l.valor).collect::<Vec<_>>())
            .bind(podem.iter().map(|t| t.0).collect::<Vec<_>>())
            .fetch_all(&mut **tx)
            .await?;
            let metade = i64::try_from(c.linhas.len()).unwrap_or(i64::MAX) / 2;
            iguais
                .first()
                .filter(|(_, n)| *n >= BASTAM && (*n >= metade || *n >= 10))
                .and_then(|(id, _)| podem.iter().find(|t| t.0 == *id).copied())
        }
    };
    if let Some(t) = achada {
        if c.fim.is_some() {
            sqlx::query("update extrato_contas set fim = $2, nome = $3, versao = versao + 1 where id = $1 and fim is null")
                .bind(t.0)
                .bind(&c.fim)
                .bind(nome_da_conta(c, 0))
                .execute(&mut **tx)
                .await?;
        }
        return Ok(Onde { id: t.0, nome: t.1.clone(), nova: false });
    }
    if c.fim.is_none() && !podem.is_empty() && dita != Some("nova") {
        return Err(Erro::conflito("qual_conta", "Este arquivo não diz de que conta é. É de uma destas?"));
    }
    let nome = nome_da_conta(c, tem.iter().filter(|t| t.3 == c.cartao).count() + 1);
    let id = novo_id();
    sqlx::query("insert into extrato_contas (clinica_id, id, nome, fim, cartao) values ($1, $2, $3, $4, $5)")
        .bind(s.clinica.id)
        .bind(id)
        .bind(&nome)
        .bind(&c.fim)
        .bind(c.cartao)
        .execute(&mut **tx)
        .await?;
    Ok(Onde { id, nome, nova: true })
}

fn nome_da_conta(c: &DaConta, n: usize) -> String {
    let que = if c.cartao { "Cartão" } else { "Conta" };
    match &c.fim {
        Some(f) => format!("{que} final {}", &f[f.len().saturating_sub(4)..]),
        None => format!("{que} {n}"),
    }
}

/// Guarda o que ainda não estava aqui, venha de onde vier.
async fn guarda(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    fonte: &str,
    nome: &str,
    onde: Onde,
    c: &DaConta,
) -> Resposta<Chegou> {
    let (Some(de), Some(ate)) = (c.de, c.ate) else {
        return Err(Erro::Interno("extrato sem período".into()));
    };
    let ja: Vec<(Dia, i64, i16, String)> = sqlx::query_as(
        "select dia, valor, n, texto from extrato_movimentos where vale and conta_id = $1 and dia between $2 and $3",
    )
    .bind(onde.id)
    .bind(c.linhas.iter().map(|l| l.dia).min())
    .bind(c.linhas.iter().map(|l| l.dia).max())
    .fetch_all(&mut **tx)
    .await?;
    let novas = so_as_novas(&c.linhas, &ja);
    carga(tx, s, id, Some(onde.id), fonte, nome, (de, ate), (c.linhas.len(), novas.len()), c.saldo).await?;
    let lado: Vec<(String, String)> = novas.iter().map(|(l, _)| quem(&l.texto, l.valor)).collect();
    sqlx::query(
        "insert into extrato_movimentos (clinica_id, id, conta_id, carga_id, dia, valor, n, texto, grupo, quem, forma) \
         select $1, id_em_ordem(), $2, $3, x.* from unnest($4::date[], $5::bigint[], $6::smallint[], $7::text[], $8::text[], \
           $9::text[], $10::text[]) x",
    )
    .bind(s.clinica.id)
    .bind(onde.id)
    .bind(id)
    .bind(novas.iter().map(|(l, _)| l.dia).collect::<Vec<_>>())
    .bind(novas.iter().map(|(l, _)| l.valor).collect::<Vec<_>>())
    .bind(novas.iter().map(|(_, n)| *n).collect::<Vec<_>>())
    .bind(novas.iter().map(|(l, _)| l.texto.as_str()).collect::<Vec<_>>())
    .bind(lado.iter().map(|l| l.0.as_str()).collect::<Vec<_>>())
    .bind(lado.iter().map(|l| l.1.as_str()).collect::<Vec<_>>())
    .bind(novas.iter().map(|(l, _)| forma(&minusculo(&l.texto))).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await?;
    Ok(Chegou {
        conta_id: Some(onde.id),
        conta: Some(onde.nome),
        nova: onde.nova,
        linhas: c.linhas.len(),
        novas: novas.len(),
        de: Dia(de),
        ate: Dia(ate),
    })
}

/// O número que o banco dá a cada linha repete dentro do arquivo e muda de um arquivo para outro. O que não muda é
/// quantas vezes o mesmo valor aparece no mesmo dia: o que passar disso é novo. Entre iguais, entra primeiro a que tem
/// texto que ainda não se viu.
fn so_as_novas<'a>(linhas: &'a [Lida], ja: &[(Dia, i64, i16, String)]) -> Vec<(&'a Lida, i16)> {
    let mut la: HashMap<(Date, i64), Vec<(i16, &str)>> = HashMap::new();
    for (d, v, n, t) in ja {
        la.entry((d.0, *v)).or_default().push((*n, t));
    }
    let mut ca: HashMap<(Date, i64), Vec<(usize, &Lida)>> = HashMap::new();
    for (i, l) in linhas.iter().enumerate() {
        ca.entry((l.dia, l.valor)).or_default().push((i, l));
    }
    let mut r: Vec<(usize, &Lida, i16)> = vec![];
    for (k, mut v) in ca {
        let mut tem = la.remove(&k).unwrap_or_default();
        let quantas = v.len().saturating_sub(tem.len());
        let maior = tem.iter().map(|t| t.0).max().unwrap_or(0);
        if quantas == 0 {
            continue;
        }
        v.sort_by_key(|(i, l)| {
            let visto = tem.iter().position(|t| t.1 == l.texto);
            if let Some(p) = visto {
                tem.swap_remove(p);
            }
            (visto.is_some(), *i)
        });
        let mut entram: Vec<_> = v.into_iter().take(quantas).collect();
        entram.sort_by_key(|x| x.0);
        for ((i, l), n) in entram.into_iter().zip(maior + 1..) {
            r.push((i, l, n));
        }
    }
    r.sort_by_key(|x| x.0);
    r.into_iter().map(|(_, l, n)| (l, n)).collect()
}

#[allow(clippy::too_many_arguments)]
async fn carga(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    conta: Option<Uuid>,
    fonte: &str,
    nome: &str,
    (de, ate): (Date, Date),
    (linhas, novas): (usize, usize),
    saldo: Option<(i64, Date)>,
) -> Resposta<()> {
    let n = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    sqlx::query(
        "insert into extrato_cargas (clinica_id, id, conta_id, fonte, nome, de, ate, linhas, novas, saldo, saldo_em, por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(conta)
    .bind(fonte)
    .bind(nome)
    .bind(de)
    .bind(ate)
    .bind(n(linhas))
    .bind(n(novas))
    .bind(saldo.map(|x| x.0))
    .bind(saldo.map(|x| x.1))
    .bind(s.usuario)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn guarda_vendas(tx: &mut Tx, s: &Sessao, id: Uuid, nome: &str, v: &[Venda]) -> Resposta<Chegou> {
    let (Some(de), Some(ate)) = (v.iter().map(|x| x.vendida_em).min(), v.iter().map(|x| x.vendida_em).max())
    else {
        return Err(Erro::Interno("relatório sem venda".into()));
    };
    type Chave<'a> = (Date, i64, &'a str, i16, i16);
    let ja: Vec<(Date, i64, String, i16, i16, i64)> = sqlx::query_as(
        "select vendida_em, bruto, forma, parcela, parcelas, count(*) from maquininha_vendas \
         where vale and vendida_em between $1 and $2 group by 1, 2, 3, 4, 5",
    )
    .bind(de)
    .bind(ate)
    .fetch_all(&mut **tx)
    .await?;
    let tem: HashMap<Chave, i64> =
        ja.iter().map(|(d, b, f, p, q, n)| ((*d, *b, f.as_str(), *p, *q), *n)).collect();
    let mut vez: HashMap<Chave, i64> = HashMap::new();
    let novas: Vec<(&Venda, i16)> = v
        .iter()
        .filter_map(|x| {
            let k = (x.vendida_em, x.bruto, x.forma, x.parcela, x.parcelas);
            let n = vez.entry(k).and_modify(|n| *n += 1).or_insert(1);
            (*n > tem.get(&k).copied().unwrap_or(0)).then(|| Some((x, i16::try_from(*n).ok()?))).flatten()
        })
        .collect();
    carga(tx, s, id, None, "arquivo", nome, (de, ate), (v.len(), novas.len()), None).await?;
    sqlx::query(
        "insert into maquininha_vendas (clinica_id, id, carga_id, vendida_em, recebe_em, bruto, taxa, forma, parcela, parcelas, n) \
         select $1, id_em_ordem(), $2, x.* from unnest($3::date[], $4::date[], $5::bigint[], $6::bigint[], $7::text[], \
           $8::smallint[], $9::smallint[], $10::smallint[]) x",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(novas.iter().map(|x| x.0.vendida_em).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.recebe_em).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.bruto).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.taxa).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.forma).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.parcela).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.0.parcelas).collect::<Vec<_>>())
    .bind(novas.iter().map(|x| x.1).collect::<Vec<_>>())
    .execute(&mut **tx)
    .await?;
    Ok(Chegou {
        conta_id: None,
        conta: None,
        nova: false,
        linhas: v.len(),
        novas: novas.len(),
        de: Dia(de),
        ate: Dia(ate),
    })
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn meses_sobrepostos_nao_duplicam() {
        let (a, b) = (date!(2026 - 12 - 01), date!(2026 - 12 - 02));
        let l = |dia, valor, texto: &str| Lida { dia, valor, texto: texto.into() };
        let linhas = [l(a, 100, "ANA"), l(a, 100, "BIA"), l(a, 100, "BIA"), l(b, 100, "ANA")];
        let ve = |ja: &[(Dia, i64, i16, String)]| {
            so_as_novas(&linhas, ja).iter().map(|(l, n)| (l.dia, l.texto.clone(), *n)).collect::<Vec<_>>()
        };
        assert_eq!(ve(&[]).len(), 4, "dois pagamentos iguais no mesmo dia são dois");
        let ja: Vec<_> = [(a, 1, "ANA"), (a, 2, "BIA"), (a, 3, "BIA"), (b, 1, "OUTRO TEXTO")]
            .iter()
            .map(|(d, n, t)| (Dia(*d), 100, *n, (*t).to_owned()))
            .collect();
        assert_eq!(ve(&ja), [], "o mesmo arquivo de novo");
        assert_eq!(ve(&ja[1..]), [(a, "ANA".into(), 4)], "falta uma, e é a que ainda não se viu");
    }
}
