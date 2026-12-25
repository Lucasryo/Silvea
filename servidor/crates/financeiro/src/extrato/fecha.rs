//! O que a pessoa diz e o que ela fecha. Responder não mexe no caixa; fechar põe tudo o que já se explica de uma vez, num
//! passo só, que volta inteiro.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria, banco::Tx, erro::Corpo, eventos, novo_id, sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration};
use uuid::Uuid;

use super::{ENTRA, SAI, anota, entende::Mov, hoje, poe_a_mesa, quadro::Destino, uma_por_vez};
use crate::{
    caixa::{self, Confirmar},
    dinheiro::{TETO, soma_meses},
    tipos::{Dia, Mes, com_historico, escrita, texto_certo, traduz},
};

/// Quantos meses à frente a conta que se repete aparece no caixa.
const ADIANTE: i32 = 2;

fn confere_categoria(c: &str, entrou: bool) -> Resposta<()> {
    if (if entrou { ENTRA.as_slice() } else { SAI.as_slice() }).contains(&c) {
        Ok(())
    } else {
        Err(Erro::invalido("categoria_invalida", "Escolha uma das categorias."))
    }
}

#[derive(Deserialize)]
pub struct Explica {
    /// O grupo inteiro, agora e daqui para a frente.
    grupo: Option<String>,
    /// Ou só estas linhas.
    #[serde(default)]
    ids: Vec<Uuid>,
    categoria: Option<String>,
    /// Esta linha paga esta conta do caixa.
    lancamento_id: Option<Uuid>,
}

/// `POST /extrato/responder`
pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(r): Corpo<Explica>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if r.ids.len() > 500 {
        return Err(Erro::invalido("pedido_invalido", "São linhas demais de uma vez."));
    }
    let mut tx = app.tx(&s).await?;
    let quantas = match (r.grupo, r.categoria, r.lancamento_id) {
        (Some(g), Some(c), None) if r.ids.is_empty() => {
            let entrou = g.starts_with('+');
            confere_categoria(&c, entrou)?;
            if !(2..=80).contains(&g.chars().count()) || !(entrou || g.starts_with('-')) {
                return Err(Erro::invalido("pedido_invalido", "Não achei estas linhas."));
            }
            anota(&mut tx, &s, "ensinou", novo_id(), json!({ "categoria": c })).await?;
            sqlx::query(
                "insert into extrato_aprendidos (clinica_id, grupo, categoria, por) values ($1, $2, $3, $4) \
                 on conflict (clinica_id, grupo) do update set categoria = excluded.categoria, por = excluded.por, em = now()",
            )
            .bind(s.clinica.id)
            .bind(&g)
            .bind(&c)
            .bind(s.usuario)
            .execute(&mut *tx)
            .await?;
            // O que se disse de uma linha sozinha cede ao que se diz de todas.
            sqlx::query(
                "update extrato_movimentos m set categoria = null, lancamento_id = null, versao = versao + 1 \
                 where grupo = $1 and vale and (categoria is not null or lancamento_id is not null) \
                   and not exists (select 1 from extrato_fechadas f where f.movimento_id = m.id and f.vale)",
            )
            .bind(&g)
            .execute(&mut *tx)
            .await?;
            1
        }
        (None, Some(c), None) if !r.ids.is_empty() => {
            confere_categoria(&c, ENTRA.contains(&&*c))?;
            anota(&mut tx, &s, "ensinou", r.ids[0], json!({ "categoria": c, "linhas": r.ids.len() })).await?;
            // Receita não vira gasto: a categoria tem de servir ao lado da linha.
            sqlx::query(
                "update extrato_movimentos m set categoria = $2, lancamento_id = null, versao = versao + 1 \
                 where id = any($1) and vale and $2 = any(case when valor > 0 then $3::text[] else $4 end) \
                   and not exists (select 1 from extrato_fechadas f where f.movimento_id = m.id and f.vale)",
            )
            .bind(&r.ids)
            .bind(&c)
            .bind(ENTRA.as_slice())
            .bind(SAI.as_slice())
            .execute(&mut *tx)
            .await?
            .rows_affected()
        }
        (None, None, Some(l)) if r.ids.len() == 1 => {
            anota(&mut tx, &s, "ensinou", r.ids[0], json!({ "lancamento_id": l })).await?;
            sqlx::query(
                "update extrato_movimentos m set lancamento_id = l.id, versao = m.versao + 1 from lancamentos l \
                 where m.id = $1 and m.vale and l.id = $2 and l.situacao = 'previsto' \
                   and m.valor = case l.tipo when 'entrada' then l.valor else -l.valor end \
                   and not exists (select 1 from extrato_movimentos o where o.lancamento_id = l.id and o.vale and o.id <> m.id) \
                   and not exists (select 1 from extrato_fechadas f where f.vale and (f.movimento_id = m.id or f.lancamento_id = l.id))",
            )
            .bind(r.ids[0])
            .bind(l)
            .execute(&mut *tx)
            .await?
            .rows_affected()
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Diga o que são estas linhas.")),
    };
    if quantas == 0 {
        return Err(Erro::NaoEncontrado);
    }
    tx.commit().await?;
    Ok(Json(json!({ "linhas": quantas })))
}

#[derive(Deserialize)]
pub struct Fecha {
    /// Sem mês, tudo o que já se explica.
    mes: Option<Mes>,
    /// O que a pessoa viu na tela. Se mudou no caminho, ela confere de novo.
    quantas: usize,
    entrou: i64,
    saiu: i64,
}

/// `POST /extrato/fechar`: o que já se explica vai para o caixa.
pub async fn fecha(State(app): State<App>, Quem(s): Quem, Corpo(f): Corpo<Fecha>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    uma_por_vez(&mut tx, &s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let mesa = Box::pin(poe_a_mesa(&mut tx, &s, hoje)).await?;
    let cena = mesa.cena();
    let vao: Vec<_> = mesa
        .movs
        .iter()
        .filter(|m| f.mes.is_none_or(|mes| Mes::de(m.dia.0) == mes))
        .filter_map(|m| Some((m, cena.destino(m)?)))
        .collect();
    let soma = |entrou: bool| -> i64 {
        vao.iter()
            .filter(|(m, d)| (m.valor > 0) == entrou && *d != Destino::SoAnda)
            .map(|(m, _)| m.valor.abs())
            .sum()
    };
    let (entrou, saiu) = (soma(true), soma(false));
    if (vao.len(), entrou, saiu) != (f.quantas, f.entrou, f.saiu) {
        return Err(Erro::conflito(
            "mudou",
            "As linhas mudaram enquanto você olhava. Confira de novo antes de fechar.",
        ));
    }
    if vao.is_empty() {
        return Err(Erro::invalido("nada_pronto", "Não há linha pronta para fechar."));
    }
    let id = novo_id();
    let detalhe = json!({ "linhas": vao.len(), "entrou": entrou, "saiu": saiu });
    auditoria::registra(&mut tx, &s, "conciliou", "caixa", Some(id), Some(detalhe)).await?;
    let (nascem, casam): (Vec<_>, Vec<_>) = vao.iter().partition(|(_, d)| *d == Destino::Nasce);
    let n = |v: usize| i32::try_from(v).unwrap_or(i32::MAX);
    sqlx::query(
        "insert into extrato_fechamentos (clinica_id, id, linhas, novas, entrou, saiu, por) values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(n(vao.len()))
    .bind(n(nascem.len()))
    .bind(entrou)
    .bind(saiu)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;

    let mut destinos: Vec<Option<Uuid>> = Vec::with_capacity(casam.len());
    for (m, d) in &casam {
        destinos.push(match d {
            Destino::SoAnda | Destino::Nasce => None,
            Destino::Ja(id) => Some(*id),
            Destino::Paga { id, versao, valor } => {
                Box::pin(paga(&mut tx, &s, m, *id, *versao, *valor)).await?;
                Some(*id)
            }
        });
    }
    // A explicação se guarda aqui: fechada, a linha não muda mais.
    let categoria = |m: &Mov| m.categoria.clone().unwrap_or_else(|| "outros".into());
    sqlx::query(
        "insert into extrato_fechadas (clinica_id, fechamento_id, movimento_id, lancamento_id, nasceu, categoria, porque) \
         select $1, $2, x.mov, x.lancamento, false, x.categoria, x.porque \
         from unnest($3::uuid[], $4::uuid[], $5::text[], $6::text[]) x(mov, lancamento, categoria, porque)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(casam.iter().map(|(m, _)| m.id).collect::<Vec<_>>())
    .bind(&destinos)
    .bind(casam.iter().map(|(m, _)| categoria(m)).collect::<Vec<_>>())
    .bind(casam.iter().map(|(m, _)| m.porque.as_deref()).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    sqlx::query("select extrato_nascem($1, $2, $3, $4, $5, $6, $7)")
        .bind(id)
        .bind(s.usuario)
        .bind(nascem.iter().map(|(m, _)| m.id).collect::<Vec<_>>())
        .bind(nascem.iter().map(|_| novo_id()).collect::<Vec<_>>())
        .bind(nascem.iter().map(|(m, _)| m.quem.as_str()).collect::<Vec<_>>())
        .bind(nascem.iter().map(|(m, _)| categoria(m)).collect::<Vec<_>>())
        .bind(nascem.iter().map(|(m, _)| m.porque.as_deref()).collect::<Vec<_>>())
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    estica_as_fixas(&mut tx, &s, hoje).await?;
    eventos::publica(&mut tx, s.clinica.id, "caixa", id, 1).await?;
    tx.commit().await?;
    Ok(Json(json!({ "linhas": vao.len(), "entrou": entrou, "saiu": saiu })))
}

/// Confirma a conta prevista com o que o banco mostrou.
async fn paga(tx: &mut Tx, s: &Sessao, m: &Mov, id: Uuid, versao: i32, valor: i64) -> Resposta<()> {
    let mut versao = versao;
    if valor != m.valor {
        // A luz deste mês veio com outro valor: o que vale é o que saiu do banco.
        versao = sqlx::query_scalar(
            "update lancamentos set valor = $3, versao = versao + 1 where id = $1 and versao = $2 \
               and situacao = 'previsto' and fixa_id is not null returning versao",
        )
        .bind(id)
        .bind(versao)
        .bind(m.valor.abs())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::VersaoAntiga)?;
    }
    let l = caixa::confirma_em(tx, s, id, &Confirmar::nova(versao, m.forma.clone(), 0), Some(m.dia)).await?;
    if l.do_extrato() != m.valor {
        return Err(Erro::conflito("mudou", "O valor de uma conta mudou. Confira de novo antes de fechar."));
    }
    Ok(())
}

/// O dia do vencimento neste mês. Dia 31 em fevereiro é o último.
fn vence(mes: Date, dia: u8) -> Date {
    mes.replace_day(dia.min(mes.month().length(mes.year()))).unwrap_or(mes)
}

struct Fixa {
    id: Uuid,
    nome: String,
    categoria: String,
    valor: i64,
    dia: u8,
}

/// Os vencimentos de `desde` até dois meses à frente.
async fn preve(tx: &mut Tx, s: &Sessao, f: &Fixa, desde: Date, hoje: Date) -> Resposta<usize> {
    let ate = soma_meses(hoje.replace_day(1).unwrap_or(hoje), ADIANTE + 1);
    let mut dias = vec![];
    let mut mes = desde.replace_day(1).unwrap_or(desde);
    while mes < ate {
        let v = vence(mes, f.dia);
        if v >= desde {
            dias.push(v);
        }
        mes = soma_meses(mes, 1);
    }
    for d in &dias {
        escrita(
            concat!(
                "with m as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, fixa_id, criado_por) \
                            values ($1, id_em_ordem(), 'saida', $3, $4, $5, $6, $6, $7, $2) \
                            returning id, versao, jsonb_build_object('tipo', tipo, 'valor', valor, 'vence_em', vence_em) as detalhe)",
                com_historico!("lancou", "caixa")
            ),
            s,
        )
        .bind(&f.nome)
        .bind(&f.categoria)
        .bind(f.valor)
        .bind(Dia(*d))
        .bind(f.id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    Ok(dias.len())
}

/// Mantém sempre os próximos meses à vista. O vencimento que a pessoa cancelou não volta.
async fn estica_as_fixas(tx: &mut Tx, s: &Sessao, hoje: Date) -> Resposta<()> {
    let fixas: Vec<(Uuid, String, String, i64, i16, Date)> = sqlx::query_as(
        "select f.id, f.nome, f.categoria, f.valor, f.dia, max(coalesce(l.adiado_de, l.vence_em)) from extrato_fixas f \
         join lancamentos l on l.fixa_id = f.id where f.repete group by f.clinica_id, f.id, f.nome, f.categoria, f.valor, f.dia",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (id, nome, categoria, valor, dia, ultimo) in fixas {
        let f = Fixa { id, nome, categoria, valor, dia: u8::try_from(dia).unwrap_or(1) };
        let depois = soma_meses(ultimo.replace_day(1).unwrap_or(ultimo), 1).max(hoje);
        preve(tx, s, &f, depois, hoje).await?;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Repete {
    grupo: String,
    nome: String,
    categoria: String,
    valor: i64,
    dia: u8,
    repete: bool,
}

/// `POST /extrato/repete`: a conta que volta todo mês passa a aparecer no caixa antes de vencer, ou ninguém pergunta
/// mais dela.
pub async fn repete(State(app): State<App>, Quem(s): Quem, Corpo(r): Corpo<Repete>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    let nome = texto_certo(r.nome, 2, 80, "Nome")?;
    confere_categoria(&r.categoria, false)?;
    if !r.grupo.starts_with('-') || !(2..=80).contains(&r.grupo.chars().count()) {
        return Err(Erro::invalido("pedido_invalido", "Só conta que sai se repete aqui."));
    }
    if !(1..=TETO).contains(&r.valor) || !(1..=31).contains(&r.dia) {
        return Err(Erro::invalido("valor_invalido", "Confira o valor e o dia."));
    }
    let mut tx = app.tx(&s).await?;
    uma_por_vez(&mut tx, &s).await?;
    let hoje = hoje(&mut tx, &s).await?;
    let antes: Option<(Uuid, Option<bool>)> =
        sqlx::query_as("select id, repete from extrato_fixas where grupo = $1")
            .bind(&r.grupo)
            .fetch_optional(&mut *tx)
            .await?;
    let id = antes.map_or_else(novo_id, |a| a.0);
    if antes.is_some_and(|a| a.1 == Some(r.repete)) {
        tx.commit().await?;
        return Ok(Json(json!({ "vencimentos": 0 })));
    }
    anota(
        &mut tx,
        &s,
        if r.repete { "repete" } else { "nao_repete" },
        id,
        json!({ "valor": r.valor, "dia": r.dia }),
    )
    .await?;
    sqlx::query(
        "insert into extrato_fixas (clinica_id, id, grupo, nome, categoria, valor, dia, repete) \
         values ($1, $2, $3, $4, $5, $6, $7, $8) \
         on conflict (clinica_id, grupo) do update set nome = excluded.nome, categoria = excluded.categoria, \
           valor = excluded.valor, dia = excluded.dia, repete = excluded.repete, versao = extrato_fixas.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&r.grupo)
    .bind(&nome)
    .bind(&r.categoria)
    .bind(r.valor)
    .bind(i16::from(r.dia))
    .bind(r.repete)
    .execute(&mut *tx)
    .await?;
    let vencimentos = if r.repete {
        // O deste mês só entra se ainda não venceu e se o banco ainda não mostrou que foi pago.
        let pago: bool = sqlx::query_scalar(
            "select exists (select 1 from extrato_movimentos where grupo = $1 and vale and dia >= $2)",
        )
        .bind(&r.grupo)
        .bind(Mes::de(hoje))
        .fetch_one(&mut *tx)
        .await?;
        let desde = if pago { Mes::de(hoje).ultimo().0 + Duration::DAY } else { hoje };
        preve(
            &mut tx,
            &s,
            &Fixa { id, nome, categoria: r.categoria, valor: r.valor, dia: r.dia },
            desde,
            hoje,
        )
        .await?
    } else {
        escrita(
            concat!(
                "with m as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                              cancelado_motivo = 'Deixou de se repetir', versao = versao + 1 \
                            where fixa_id = $3 and situacao = 'previsto' and vence_em >= $4 \
                            returning id, versao, jsonb_build_object('valor', valor) as detalhe)",
                com_historico!("cancelou", "caixa")
            ),
            &s,
        )
        .bind(id)
        .bind(hoje)
        .fetch_all(&mut *tx)
        .await?
        .len()
    };
    tx.commit().await?;
    Ok(Json(json!({ "vencimentos": vencimentos })))
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn dia_que_o_mes_nao_tem() {
        assert_eq!(vence(date!(2027 - 02 - 01), 31), date!(2027 - 02 - 28));
        assert_eq!(vence(date!(2027 - 01 - 01), 5), date!(2027 - 01 - 05));
    }
}
