//! Dinheiro que volta e entra de novo, em ordens sorteadas. Uma conta só vale em todas: o que quem atende tem a receber,
//! em todos os meses juntos, é o combinado sobre o que está recebido de fato, e o que a pessoa deve nunca some.

use std::collections::BTreeMap;

use nucleo::{
    Cargo::{Financeiro, Gerencia},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Date;
use uuid::Uuid;

use crate::comum::{Palco, codigo, palco};

/// Sorteio que se repete: o mesmo número dá a mesma ordem.
struct Sorte(u64);

impl Sorte {
    fn ate(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % u64::try_from(n.max(1)).unwrap()).unwrap()
    }
}

struct Feito {
    paciente: Uuid,
    linha: Uuid,
    convenio: bool,
}

const PRECO: i64 = 40_000;
/// O que se recusa sem mudar nada: a ordem sorteada pediu o que não cabe agora.
const RECUSAS: &[&str] = &[
    "nada_a_fechar",
    "mes_seguinte_fechado",
    "mes_aberto",
    "mes_fechado",
    "tem_recuperado",
    "lista_mudou",
    "ja_devolvido",
];

fn meses(hoje: Date) -> Vec<Date> {
    let um = hoje.replace_day(1).unwrap();
    let antes = um.previous_day().unwrap().replace_day(1).unwrap();
    let antes_de_antes = antes.previous_day().unwrap().replace_day(1).unwrap();
    vec![antes_de_antes, antes, um]
}

async fn atende(p: &Palco, s: &mut Sorte, n: usize) -> Feito {
    let casa = p.b.casas[0].id;
    let (paciente, linha, convenio) = (novo_id(), novo_id(), n % 3 == 1);
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, $3)")
        .bind(casa)
        .bind(paciente)
        .bind(format!("Pessoa {n}"))
        .execute(&p.b.dono)
        .await
        .unwrap();
    let dia = meses(p.hoje)[s.ate(2)];
    let quem = if n % 3 == 2 { p.davi } else { p.marina() };
    p.certo(
        Gerencia,
        "POST",
        "/producao",
        json!({ "id": linha, "profissional_id": quem, "paciente_id": paciente, "procedimento_id": p.consulta,
            "convenio_id": convenio.then_some(p.cedro), "dia": dia.to_string() }),
    )
    .await;
    Feito { paciente, linha, convenio }
}

/// Faz o pedido. Dá certo, ou se recusa com um motivo conhecido: nunca quebra.
async fn tenta(p: &Palco, metodo: &str, rota: &str, corpo: Value) -> String {
    let r = p.pede(Financeiro, metodo, rota, corpo.clone()).await;
    if r.0.is_success() {
        return "feito".into();
    }
    assert!(RECUSAS.contains(&codigo(&r)), "{metodo} {rota} {corpo}: {} {}", r.0, r.1);
    codigo(&r).to_owned()
}

async fn recebe(p: &Palco, s: &mut Sorte, f: &Feito) -> String {
    let dias = meses(p.hoje);
    let dia = if s.ate(3) == 0 { dias[1] } else { p.hoje };
    if f.convenio {
        let pago = if s.ate(3) == 0 { PRECO - 10_000 } else { PRECO };
        let recusa: Option<(Uuid, i32, i64)> = sqlx::query_as(
            "select id, versao, valor from glosas where producao_id = $1 and situacao in ('aberta', 'recorrida')",
        )
        .bind(f.linha)
        .fetch_optional(&p.b.dono)
        .await
        .unwrap();
        if let Some((id, versao, valor)) = recusa {
            let corpo =
                json!({ "versao": versao, "acao": "recuperar", "valor": valor, "dia": dia.to_string() });
            return tenta(p, "PATCH", &format!("/glosas/{id}"), corpo).await;
        }
        let corpo = json!({ "linhas": [{ "id": f.linha, "pago": pago }], "dia": dia.to_string() });
        return tenta(p, "POST", &format!("/convenios/{}/receber", p.cedro), corpo).await;
    }
    let rota = format!("/balcao/paciente/{}", f.paciente);
    let v = p.certo(Financeiro, "GET", &rota, Value::Null).await;
    let um = |k: &str| v[k].as_array().unwrap().first().cloned();
    let base = json!({ "id": novo_id(), "forma": "credito", "taxa": 200 * i64::try_from(s.ate(3)).unwrap(), "dia": dia.to_string() });
    let (mais, valor) = if let Some(a) = um("abertas") {
        (json!({ "contas": [{ "id": a["id"], "versao": a["versao"] }] }), a["valor"].as_i64().unwrap())
    } else if let Some(l) = um("feitos").or_else(|| um("devolvidos")) {
        (json!({ "feitos": [l["id"]] }), l["valor"].as_i64().unwrap())
    } else {
        return "nada a receber".into();
    };
    let valor = if valor >= 20_000 && s.ate(3) == 0 { valor / 4 * 2 } else { valor };
    tenta(p, "POST", &rota, crate::comum::com(crate::comum::com(base, mais), json!({ "valor": valor }))).await
}

/// Os pagamentos desta pessoa que ainda valem: id, versão e o que resta.
async fn pagos(p: &Palco, f: &Feito) -> Vec<(Uuid, i32, i64)> {
    sqlx::query_as(
        "select l.id, l.versao, l.valor - coalesce((select sum(d.valor) from lancamentos d where d.estorno_de = l.id and d.situacao = 'confirmado'), 0)::bigint \
         from lancamentos l where l.paciente_id = $1 and l.tipo = 'entrada' and l.situacao = 'confirmado' order by l.id",
    )
    .bind(f.paciente)
    .fetch_all(&p.b.dono)
    .await
    .unwrap()
}

/// Desfaz, e às vezes refaz, um dos últimos passos. O que mudou depois não se desfaz por baixo: a recusa vale, quebrar não.
async fn volta(p: &Palco, s: &mut Sorte) -> String {
    let passos: Vec<Uuid> = sqlx::query_scalar(
        "select id from passos where clinica_id = $1 and alvo <> 'producao' and acao <> 'criou_regra' and desfaz is null and refaz is null order by id desc limit 4",
    )
    .bind(p.b.casas[0].id)
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    if passos.is_empty() {
        return "nada a desfazer".into();
    }
    let passo = passos[s.ate(passos.len())];
    let mut diz = String::new();
    for ida in ["desfazer", "refazer"].iter().take(1 + s.ate(2)) {
        let (st, r) = p.b.volta(0, Financeiro, passo, ida).await;
        assert!(!st.is_server_error(), "{ida} {passo}: {st} {r}");
        diz += &format!("{ida} {st} {} ", r["codigo"]);
    }
    diz
}

async fn passo(p: &Palco, s: &mut Sorte, feitos: &[Feito]) -> String {
    let n = s.ate(feitos.len());
    let f = &feitos[n];
    let qual = s.ate(12);
    let mes = meses(p.hoje)[s.ate(3)].to_string()[..7].to_owned();
    let (nome, deu) = match qual {
        0..=3 => ("recebe", recebe(p, s, f).await),
        4 | 5 => {
            let v = pagos(p, f).await;
            let Some(&(id, versao, resta)) = v.get(s.ate(v.len())) else {
                return format!("{n} sem pagamento");
            };
            if resta == 0 {
                return format!("{n} já devolvido");
            }
            let corpo = json!({ "versao": versao, "motivo": "Cartão contestado", "pin": apoio::PIN });
            ("cancela", tenta(p, "POST", &format!("/caixa/{id}/cancelar"), corpo).await)
        }
        6 | 7 => {
            let v = pagos(p, f).await;
            let Some(&(id, versao, resta)) = v.get(s.ate(v.len())) else {
                return format!("{n} sem pagamento");
            };
            if resta == 0 {
                return format!("{n} já devolvido");
            }
            let valor = if qual == 6 { resta } else { resta / 4 * 2 };
            let corpo = json!({ "versao": versao, "valor": valor, "forma": "pix", "motivo": "Desistiu", "pin": apoio::PIN });
            (
                if qual == 6 { "devolve" } else { "devolve parte" },
                tenta(p, "POST", &format!("/caixa/{id}/devolver"), corpo).await,
            )
        }
        8 => {
            let total = p.repasses(&mes).await["total"].clone();
            (
                "fecha",
                tenta(
                    p,
                    "POST",
                    "/repasses/fechar",
                    json!({ "mes": mes, "pin": apoio::PIN, "conferido": total }),
                )
                .await,
            )
        }
        10 | 11 => ("volta", volta(p, s).await),
        _ => {
            let corpo = json!({ "mes": mes, "pin": apoio::PIN, "motivo": "Faltou um atendimento" });
            ("reabre", tenta(p, "POST", "/repasses/reabrir", corpo).await)
        }
    };
    format!("{nome} {n} {mes}: {deu}")
}

/// O combinado sobre o que está recebido, pelo caixa, e o que cada um tem a receber, pelos repasses.
async fn confere(p: &Palco, feitos: &[Feito], diz: &[String]) {
    let mut certo: BTreeMap<String, i64> = BTreeMap::new();
    let contas: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "select l.paciente_id, sum(case when l.valor > d.v then l.valor - d.v - l.taxa else 0 end)::bigint, \
                sum(case when l.valor > d.v then l.valor else 0 end)::bigint \
         from lancamentos l cross join lateral (select coalesce(sum(x.valor), 0) as v from lancamentos x where x.estorno_de = l.id and x.situacao = 'confirmado') d \
         where l.tipo = 'entrada' and l.situacao = 'confirmado' and l.paciente_id is not null group by 1",
    )
    .fetch_all(&p.b.dono)
    .await
    .unwrap();
    let liquido: BTreeMap<Uuid, (i64, i64)> = contas.into_iter().map(|c| (c.0, (c.1, c.2))).collect();
    for (i, f) in feitos.iter().enumerate() {
        let (entrou, pago) = liquido.get(&f.paciente).copied().unwrap_or_default();
        let fixo = i % 3 == 2;
        *certo.entry(if fixo { p.davi } else { p.marina() }.to_string()).or_default() +=
            if fixo { 4500 } else { entrou / 2 };
        // O que não foi pago continua a receber, na ficha da pessoa ou na lista do convênio.
        let deve = if f.convenio {
            sqlx::query_scalar::<_, i64>(
                "select coalesce((select valor from producao where id = $1 and situacao in ('aguarda', 'glosa') and lancamento_id is null), \
                   (select sum(valor - recuperado)::bigint from glosas where producao_id = $1 and situacao <> 'cancelada'), 0)",
            )
            .bind(f.linha)
            .fetch_one(&p.b.dono)
            .await
            .unwrap()
        } else {
            let v =
                p.certo(Financeiro, "GET", &format!("/balcao/paciente/{}", f.paciente), Value::Null).await;
            ["abertas", "feitos", "devolvidos"]
                .iter()
                .flat_map(|k| v[k].as_array().unwrap().clone())
                .map(|x| x["valor"].as_i64().unwrap())
                .sum()
        };
        assert_eq!(pago + deve, PRECO, "a dívida da pessoa {i}: {diz:#?}");
    }
    let mut tem: BTreeMap<String, i64> = BTreeMap::new();
    let mut todos: Vec<String> = meses(p.hoje).iter().map(|m| m.to_string()[..7].to_owned()).collect();
    todos.push(p.outro_mes());
    for mes in &todos {
        let r = p.repasses(mes).await;
        for i in r["itens"].as_array().unwrap() {
            let v = i["a_receber"].as_i64().unwrap();
            // Saldo negativo de mês fechado já está no mês seguinte.
            *tem.entry(i["profissional"]["id"].as_str().unwrap().to_owned()).or_default() +=
                if r["fechado"].is_null() { v } else { v.max(0) };
        }
    }
    certo.retain(|_, v| *v != 0);
    tem.retain(|_, v| *v != 0);
    assert_eq!(tem, certo, "{diz:#?}");
}

async fn sorteia(dono: PgPool, cnpj: bool, semente: u64) {
    let p = palco(dono).await;
    sqlx::query("insert into clinica_ficha (clinica_id, recebe) values ($1, $2) on conflict (clinica_id) do update set recebe = excluded.recebe")
        .bind(p.b.casas[0].id)
        .bind(json!([{ "desde": null, "cnpj": cnpj.then_some("11222333000181") }]))
        .execute(&p.b.dono)
        .await
        .unwrap();
    p.regra(Value::Null).await;
    p.regra(json!({ "profissional_id": p.davi, "tipo": "fixo", "valor": 4500 })).await;
    let mut s = Sorte(semente);
    let mut feitos = vec![];
    for ordem in 0..30 {
        let mut diz = vec![format!("ordem {ordem}")];
        for _ in 0..3 {
            let n = feitos.len();
            feitos.push(atende(&p, &mut s, n).await);
        }
        for _ in 0..8 {
            // Quase sempre entre os novos: é neles que uma volta encontra a outra.
            let desde = if s.ate(4) == 0 { 0 } else { feitos.len() - 3 };
            diz.push(format!("desde {desde}: {}", passo(&p, &mut s, &feitos[desde..]).await));
        }
        confere(&p, &feitos, &diz).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn em_qualquer_ordem_a_soma_bate_com_cnpj(dono: PgPool) {
    sorteia(dono, true, 0x5eed_0001).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn em_qualquer_ordem_a_soma_bate_sem_cnpj(dono: PgPool) {
    sorteia(dono, false, 0x5eed_0002).await;
}
