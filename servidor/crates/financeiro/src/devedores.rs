//! Quem deve, com jeito. A fila diz com quem falar hoje e com quem não falar: quem prometeu tem até o dia, quem ouviu
//! ontem descansa, e quem já ouviu três vezes pede uma decisão da clínica, não mais uma mensagem.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::Date;
use uuid::Uuid;

use crate::{
    dinheiro::{divide, id_da_parcela, soma_meses},
    extrato, producao,
    tipos::{Dia, com_historico, escrita, texto, traduz},
};

/// Dias de descanso entre uma conversa e outra.
const DESCANSO: i64 = 3;
/// Depois de tantas conversas sem combinado, insistir já não é cobrar.
const CONVERSAS: usize = 3;

#[derive(FromRow, Serialize, Clone)]
struct Conta {
    id: Uuid,
    versao: i32,
    descricao: String,
    valor: i64,
    vence_em: Dia,
    parcela: Option<i16>,
    parcelas: Option<i16>,
    /// É o que faltou daquela conta, paga a menos.
    resto_de: Option<Uuid>,
    #[serde(skip)]
    paciente_id: Uuid,
    #[serde(skip)]
    nome: String,
    #[serde(skip)]
    telefone: Option<String>,
}

#[derive(FromRow, Serialize, Clone)]
struct Dito {
    id: Uuid,
    #[serde(skip)]
    paciente_id: Uuid,
    como: String,
    texto: Option<String>,
    promete: Option<Dia>,
    dia: Dia,
    por: String,
}

#[derive(Debug, PartialEq, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Passo {
    /// Prometeu, o dia passou e a conta segue aberta.
    Voltar,
    Falar,
    /// Já se falou o bastante: parcelar ou parar.
    Decidir,
    /// Alguém falou há pouco.
    Esperar,
    /// Prometeu para um dia que ainda não passou.
    Prometeu,
    Parado,
}

/// O próximo passo, pelo que já foi dito. As conversas vêm da mais nova para a mais velha.
fn passo(ditos: &[Dito], hoje: Date) -> Passo {
    let Some(d) = ditos.first() else { return Passo::Falar };
    if d.como == "parou" {
        return Passo::Parado;
    }
    if let Some(p) = d.promete {
        return if p.0 >= hoje { Passo::Prometeu } else { Passo::Voltar };
    }
    if (hoje - d.dia.0).whole_days() < DESCANSO {
        return Passo::Esperar;
    }
    // Só conta o que veio depois do último combinado: promessa ou recomeço abrem outra conversa.
    let seguidas = ditos.iter().take_while(|d| matches!(&*d.como, "falou" | "sem_resposta")).count();
    if seguidas >= CONVERSAS { Passo::Decidir } else { Passo::Falar }
}

#[derive(Serialize)]
struct Deve {
    paciente_id: Uuid,
    nome: String,
    telefone: Option<String>,
    soma: i64,
    /// Dias da conta mais velha.
    dias: i64,
    passo: Passo,
    /// Já se falou com ela hoje: uma vez por dia basta.
    hoje: bool,
    contas: Vec<Conta>,
    ditos: Vec<Dito>,
}

#[derive(Deserialize)]
pub struct DeQuem {
    paciente: Option<Uuid>,
}

/// Ainda não venceu: ninguém cobra, mas também não está pago.
#[derive(FromRow, Serialize)]
struct AVencer {
    contas: i64,
    pessoas: i64,
    soma: i64,
}

/// `GET /devedores`. Com `paciente`, só a conta dessa pessoa: a fila inteira para no teto, e a resposta não pode.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<DeQuem>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    // Convênio tem prazo e caminho próprios: aqui só o que a pessoa paga.
    let contas: Vec<Conta> = sqlx::query_as(
        "select l.id, l.versao, l.descricao, l.valor, l.vence_em, l.parcela, l.parcelas, l.resto_de, l.paciente_id, \
                coalesce(p.nome_social, p.nome) as nome, p.telefone \
         from lancamentos l join pacientes p on p.id = l.paciente_id \
         where l.situacao = 'previsto' and l.tipo = 'entrada' and l.convenio_id is null and l.vence_em < $1 \
           and ($2::uuid is null or l.paciente_id = $2) \
         order by l.vence_em, l.id limit 5000",
    )
    .bind(Dia(hoje))
    .bind(q.paciente)
    .fetch_all(&mut *tx)
    .await?;
    let a_vencer: AVencer = sqlx::query_as(
        "select count(*) as contas, count(distinct paciente_id) as pessoas, coalesce(sum(valor), 0)::bigint as soma from lancamentos \
         where situacao = 'previsto' and tipo = 'entrada' and convenio_id is null and paciente_id is not null and vence_em >= $1 \
           and ($2::uuid is null or paciente_id = $2)",
    )
    .bind(Dia(hoje))
    .bind(q.paciente)
    .fetch_one(&mut *tx)
    .await?;
    let ids: Vec<Uuid> = contas.iter().map(|c| c.paciente_id).collect();
    let ditos: Vec<Dito> = sqlx::query_as(
        "select c.id, c.paciente_id, c.como, c.texto, c.promete, c.dia, u.nome as por from cobrancas c join usuarios u on u.id = c.por \
         where c.vale and c.paciente_id = any($1) and c.em > now() - interval '400 days' order by c.em desc, c.id desc",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut m: BTreeMap<Uuid, Deve> = BTreeMap::new();
    for c in contas {
        let d = m.entry(c.paciente_id).or_insert_with(|| Deve {
            paciente_id: c.paciente_id,
            nome: c.nome.clone(),
            telefone: c.telefone.clone(),
            soma: 0,
            dias: (hoje - c.vence_em.0).whole_days(),
            passo: Passo::Falar,
            hoje: false,
            contas: vec![],
            ditos: vec![],
        });
        d.soma += c.valor;
        d.contas.push(c);
    }
    for x in ditos {
        if let Some(d) = m.get_mut(&x.paciente_id) {
            d.ditos.push(x);
        }
    }
    let mut itens: Vec<Deve> = m
        .into_values()
        .map(|mut d| {
            // Combinado de uma conta já paga não fala pela conta nova.
            let desde = d.contas.first().map(|c| c.vence_em);
            d.ditos.retain(|x| desde.is_none_or(|v| x.dia >= v));
            d.passo = passo(&d.ditos, hoje);
            d.hoje = d
                .ditos
                .iter()
                .any(|x| x.dia.0 == hoje && matches!(&*x.como, "falou" | "sem_resposta" | "prometeu"));
            d
        })
        .collect();
    itens.sort_by(|a, b| b.dias.cmp(&a.dias).then(b.soma.cmp(&a.soma)).then_with(|| a.nome.cmp(&b.nome)));
    let soma: i64 = itens.iter().map(|d| d.soma).sum();
    let prometido: i64 = itens.iter().filter(|d| d.passo == Passo::Prometeu).map(|d| d.soma).sum();
    Ok(Json(
        json!({ "hoje": Dia(hoje), "soma": soma, "prometido": prometido, "a_vencer": a_vencer, "itens": itens }),
    ))
}

#[derive(Deserialize)]
pub struct Anotar {
    id: Option<Uuid>,
    como: String,
    texto: Option<String>,
    promete: Option<Dia>,
}

/// `POST /devedores/{paciente_id}/conversas`: o que se disse, e o que ficou combinado.
pub async fn anota(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(a): Corpo<Anotar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if !matches!(&*a.como, "falou" | "sem_resposta" | "prometeu" | "parou" | "voltou") {
        return Err(Erro::invalido("conversa_invalida", "Diga como foi a conversa."));
    }
    let escrito = texto(a.texto, 500, "Texto")?;
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    if (a.como == "prometeu") != a.promete.is_some()
        || a.promete.is_some_and(|p| !(0..=180).contains(&(p.0 - hoje).whole_days()))
    {
        return Err(Erro::invalido("dia_invalido", "Promessa tem dia: de hoje até seis meses à frente."));
    }
    let id = a.id.unwrap_or_else(novo_id);
    escrita(
        concat!(
            "with n as (insert into cobrancas (clinica_id, id, paciente_id, como, texto, promete, dia, por) \
                          values ($1, $4, $3, $5, $6, $7, $8, $2) on conflict (clinica_id, id) do nothing returning *), \
                  m as (select paciente_id as id, versao, jsonb_build_object('como', como, 'para', promete) as detalhe from n)",
            com_historico!("anotou", "cobranca")
        ),
        &s,
    )
    .bind(paciente)
    .bind(id)
    .bind(&a.como)
    .bind(escrito)
    .bind(a.promete)
    .bind(Dia(hoje))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct Qual {
    id: Uuid,
    versao: i32,
}

#[derive(Deserialize)]
pub struct Parcelar {
    id: Option<Uuid>,
    contas: Vec<Qual>,
    parcelas: u8,
    vence_em: Dia,
}

#[derive(FromRow)]
struct Velha {
    versao: i32,
    valor: i64,
    desconto: i64,
    orcamento_id: Option<Uuid>,
    pacote_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    categoria: String,
}

/// `POST /devedores/{paciente_id}/parcelar`: as contas vencidas viram outras, a partir do dia combinado. A soma é a mesma:
/// sem multa nem juro, que quem decide é o contrato.
pub async fn parcela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Corpo(p): Corpo<Parcelar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    if p.contas.is_empty() || p.contas.len() > 60 || !(1..=24).contains(&p.parcelas) {
        return Err(Erro::invalido("parcelas_demais", "Escolha as contas e de 1 a 24 parcelas."));
    }
    let id = p.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let hoje = extrato::hoje(&mut tx, &s).await?;
    let ja: bool = sqlx::query_scalar("select exists (select 1 from lancamentos where id = $1)")
        .bind(id_da_parcela(id, 1))
        .fetch_one(&mut *tx)
        .await?;
    if ja {
        return Ok(Json(json!({ "id": id })));
    }
    if !(0..=366).contains(&(p.vence_em.0 - hoje).whole_days()) {
        return Err(Erro::invalido("dia_invalido", "A primeira parcela vence de hoje até um ano à frente."));
    }
    let ids: Vec<Uuid> = p.contas.iter().map(|c| c.id).collect();
    let velhas: Vec<(Uuid, Velha)> = {
        let v: Vec<VelhaComId> = sqlx::query_as(
            "select id, versao, valor, desconto, orcamento_id, pacote_id, compromisso_id, categoria from lancamentos \
             where id = any($1) and paciente_id = $2 and situacao = 'previsto' and tipo = 'entrada' and convenio_id is null for update",
        )
        .bind(&ids)
        .bind(paciente)
        .fetch_all(&mut *tx)
        .await?;
        v.into_iter().map(|x| (x.id, x.v)).collect()
    };
    if velhas.is_empty() {
        // De outra clínica, ou de ninguém: não há o que parcelar.
        let existe: bool = sqlx::query_scalar("select exists (select 1 from pacientes where id = $1)")
            .bind(paciente)
            .fetch_one(&mut *tx)
            .await?;
        if !existe {
            return Err(Erro::NaoEncontrado);
        }
    }
    let certas = velhas.len() == ids.len()
        && p.contas.iter().all(|c| velhas.iter().any(|(id, v)| *id == c.id && v.versao == c.versao));
    if !certas {
        return Err(Erro::VersaoAntiga);
    }
    let soma: i64 = velhas.iter().map(|(_, v)| v.valor).sum();
    if soma < i64::from(p.parcelas) {
        return Err(Erro::invalido("parcelas_demais", "Cada parcela precisa de um centavo ou mais."));
    }
    // Todas do mesmo orçamento, ou do mesmo pacote: a conta nova continua sendo dele, numerada depois das que ele já teve.
    let igual = |qual: fn(&Velha) -> Option<Uuid>| {
        let um = velhas.first().and_then(|(_, v)| qual(v));
        um.filter(|_| velhas.iter().all(|(_, v)| qual(v) == um))
    };
    // O dinheiro continua sendo do que era: pacote é pacote nos relatórios, também depois do combinado.
    let categoria = velhas
        .first()
        .map(|(_, v)| v.categoria.as_str())
        .filter(|c| velhas.iter().all(|(_, v)| v.categoria == *c))
        .unwrap_or("atendimentos");
    // O desconto já dado anda junto: sem ele, o pacote e quem atendeu achariam que ficou dinheiro por receber.
    let desconto = divide(velhas.iter().map(|(_, v)| v.desconto).sum(), i16::from(p.parcelas));
    let valores = divide(soma, i16::from(p.parcelas));
    let novas: Vec<(Uuid, i64)> = valores
        .iter()
        .zip(&desconto)
        .zip(1usize..)
        .map(|((v, d), i)| (id_da_parcela(id, i), v + d))
        .collect();
    let linhas: Vec<Value> = valores
        .into_iter()
        .zip(desconto)
        .zip(1usize..)
        .map(|((valor, desconto), i)| {
            json!({ "id": id_da_parcela(id, i), "valor": valor, "desconto": desconto, "parcela": i, "vence": Dia(soma_meses(p.vence_em.0, i32::try_from(i - 1).unwrap_or(0))) })
        })
        .collect();
    escrita(
        concat!(
            "with c as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
                          cancelado_motivo = 'Combinado de novo com a pessoa', versao = versao + 1 where id = any($4) returning id), \
                  q as (select count(*) as eram, (select coalesce(max(parcela), 0) from lancamentos \
                          where orcamento_id = $6 or pacote_id = $7) as ja from c), \
                  n as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, desconto, vence_em, dia, paciente_id, orcamento_id, pacote_id, compromisso_id, parcela, parcelas, criado_por) \
                          select $1, x.id, 'entrada', 'Combinado em ' || $5::smallint || case when $5 = 1 then ' vez' else ' vezes' end, $11, \
                                 x.valor, x.desconto, x.vence, x.vence, $3, $6, $7, $10, q.ja + x.parcela, q.ja + $5, $2 \
                          from q, jsonb_to_recordset($8) x(id uuid, valor bigint, desconto bigint, parcela smallint, vence date) where q.eram > 0 returning id, versao, parcela), \
                  m as (select n.id, n.versao, jsonb_build_object('valor', $9::bigint, 'parcelas', $5::smallint, 'eram', q.eram) as detalhe \
                          from n, q order by n.parcela limit 1)",
            com_historico!("parcelou", "caixa")
        ),
        &s,
    )
    .bind(paciente)
    .bind(&ids)
    .bind(i16::from(p.parcelas))
    .bind(igual(|v| v.orcamento_id))
    .bind(igual(|v| v.pacote_id))
    .bind(Value::from(linhas))
    .bind(soma)
    .bind(igual(|v| v.compromisso_id))
    .bind(categoria)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    // O atendimento que esperava a conta velha passa a esperar as novas: sem isto, elas entram e quem atendeu não recebe.
    producao::muda_de_conta(&mut tx, s.clinica.id, &ids, &novas).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(FromRow)]
struct VelhaComId {
    id: Uuid,
    #[sqlx(flatten)]
    v: Velha,
}

#[cfg(test)]
mod testes {
    use time::{Duration, macros::date};

    use super::*;

    const HOJE: Date = date!(2026 - 12 - 21);
    fn dito(como: &str, ha: i64, promete: Option<i64>) -> Dito {
        Dito {
            id: Uuid::nil(),
            paciente_id: Uuid::nil(),
            como: como.into(),
            texto: None,
            promete: promete.map(|n| Dia(HOJE + Duration::days(n))),
            dia: Dia(HOJE - Duration::days(ha)),
            por: String::new(),
        }
    }

    #[test]
    fn a_fila_sabe_quando_nao_falar() {
        let p = |v: &[Dito]| passo(v, HOJE);
        assert_eq!(p(&[]), Passo::Falar);
        assert_eq!(p(&[dito("falou", 1, None)]), Passo::Esperar);
        assert_eq!(p(&[dito("falou", 3, None)]), Passo::Falar);
        assert_eq!(p(&[dito("prometeu", 9, Some(0))]), Passo::Prometeu, "o dia da promessa ainda é dela");
        assert_eq!(p(&[dito("prometeu", 9, Some(-1))]), Passo::Voltar);
        let tres = [dito("sem_resposta", 4, None), dito("falou", 9, None), dito("falou", 20, None)];
        assert_eq!(p(&tres), Passo::Decidir);
        assert_eq!(
            p(&[dito("falou", 4, None), dito("prometeu", 9, Some(-5)), dito("falou", 20, None)]),
            Passo::Falar
        );
        assert_eq!(p(&[dito("parou", 200, None)]), Passo::Parado);
        assert_eq!(p(&[dito("voltou", 5, None), dito("parou", 9, None)]), Passo::Falar);
    }
}
