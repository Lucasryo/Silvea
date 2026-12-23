//! As máquinas: o que está de pé, se a cópia saiu, quando o disco enche e quantas clínicas ainda cabem. O que não dá
//! para saber aparece em `falta`, com o porquê, em vez de sumir.

use std::env;

use axum::{Json, extract::State};
use nucleo::{Resposta, banco::Tx};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{Casa, pecas::Tela, quem::Quem};

/// Pedidos por segundo da prova de `docs/CARGA.md`, numa máquina de quatro núcleos que ainda fazia outras coisas.
/// Serve de referência até a prova rodar na máquina de verdade e `plataforma_maquina` ter o número dela.
const REFERENCIA: i64 = 865;
/// Do que a máquina aguenta, quanto se usa sem susto.
const SEM_SUSTO: f64 = 0.6;
/// Com menos dias que isto, a tendência é chute.
const DIAS_DE_TENDENCIA: i64 = 7;

#[derive(FromRow)]
struct Servidor {
    servidor: String,
    calado_min: i64,
    desde: OffsetDateTime,
    versao: String,
}
#[derive(FromRow)]
struct Marca {
    nome: String,
    quando: OffsetDateTime,
    certo: bool,
    detalhe: Option<String>,
}
#[derive(FromRow, Clone, Copy)]
struct Replica {
    ligada: bool,
    atraso_s: Option<i32>,
    atraso_bytes: Option<i64>,
    desde: Option<OffsetDateTime>,
}
#[derive(FromRow)]
struct Contas {
    banco_mb: i64,
    subiu: OffsetDateTime,
    disco_usado: Option<i64>,
    disco_total: Option<i64>,
    carga: Option<i64>,
    /// Quanto o banco cresce por dia, em MB, e em quantos dias isso foi visto.
    cresce: Option<f64>,
    dias: i64,
    pico_min: i64,
    clinicas: i64,
}

fn quando(t: OffsetDateTime) -> Option<String> {
    t.format(&Rfc3339).ok()
}
fn uma_casa(n: f64) -> String {
    format!("{n:.1}").replace('.', ",").trim_end_matches(",0").to_owned()
}

/// Dias até encher, pelo que cresceu até aqui. Nulo quando não cresce, ou quando ainda é cedo para dizer.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn cheio_em(c: &Contas) -> Option<i64> {
    let livre = c.disco_total? - c.disco_usado?;
    let cresce = c.cresce.filter(|g| *g > 0.05 && c.dias >= DIAS_DE_TENDENCIA)?;
    Some((livre.max(0) as f64 / cresce).floor().min(36_500.0) as i64)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn folga(c: &Contas) -> Value {
    let aguenta = c.carga.unwrap_or(REFERENCIA);
    let pico = c.pico_min as f64 / 60.0;
    let de_onde = if c.carga.is_some() {
        format!("Na prova de carga, esta máquina aguentou {aguenta} pedidos por segundo.")
    } else {
        format!(
            "Esta máquina ainda não foi provada. A de referência, com quatro núcleos, aguentou {aguenta} pedidos por segundo."
        )
    };
    // Duas clínicas de exemplo não dizem como são as próximas cem.
    let (cabem, conta) = if c.clinicas < 3 || c.pico_min < 60 {
        (None, format!("{de_onde} Ainda há pouco movimento para dizer quantas clínicas cabem."))
    } else {
        let por_clinica = pico / c.clinicas as f64;
        let cabem = ((aguenta as f64 * SEM_SUSTO - pico) / por_clinica).floor().max(0.0) as i64;
        (
            Some(cabem),
            format!(
                "{de_onde} No minuto mais cheio da semana foram {} por segundo, com {} clínicas usando: {} de cada uma. Usando até {} por segundo, para sobrar folga, cabem mais {cabem}.",
                uma_casa(pico),
                c.clinicas,
                format!("{por_clinica:.2}").replace('.', ","),
                (aguenta as f64 * SEM_SUSTO).round() as i64,
            ),
        )
    };
    json!({ "pedidos_s": aguenta, "medida": c.carga.is_some(), "pico": (pico * 10.0).round() / 10.0, "cabem_clinicas": cabem, "conta": conta })
}

fn do_ambiente(nome: &str) -> Option<String> {
    env::var(nome).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}
/// Só a máquina, sem usuário, caminho nem chave.
fn maquina(endereco: &str) -> Option<String> {
    let u: reqwest::Url = endereco.parse().ok()?;
    Some(u.host_str()?.to_owned())
}

async fn replica(tx: &mut Tx) -> Resposta<Option<Replica>> {
    let tem: bool = sqlx::query_scalar("select to_regprocedure('estado_da_replica()') is not null")
        .fetch_one(&mut **tx)
        .await?;
    if !tem {
        return Ok(None);
    }
    Ok(sqlx::query_as("select ligada, atraso_s, atraso_bytes, desde from estado_da_replica()")
        .fetch_optional(&mut **tx)
        .await?)
}

struct Tudo {
    agora: OffsetDateTime,
    servidores: Vec<Servidor>,
    marcas: Vec<Marca>,
    replica: Option<Replica>,
    contas: Contas,
    email: bool,
    ia: Option<String>,
    ouvido: Option<String>,
}

impl Tudo {
    fn marca(&self, nome: &str) -> Option<&Marca> {
        self.marcas.iter().find(|m| m.nome == nome)
    }

    fn pecas(&self) -> Vec<Value> {
        let peca = |id: &str,
                    nome: &str,
                    papel: &str,
                    no_ar: bool,
                    desde: Option<OffsetDateTime>,
                    texto: String| {
            json!({ "id": id, "nome": nome, "papel": papel, "no_ar": no_ar, "desde": desde.and_then(quando), "texto": texto })
        };
        let mut v: Vec<Value> = self
            .servidores
            .iter()
            .map(|s| {
                let no_ar = s.calado_min < 3;
                let texto = if no_ar {
                    format!("Versão {}.", s.versao)
                } else {
                    format!("Sem notícia há {} minutos.", s.calado_min)
                };
                peca(
                    &format!("servidor/{}", s.servidor),
                    &s.servidor,
                    "Atende as clínicas",
                    no_ar,
                    Some(s.desde),
                    texto,
                )
            })
            .collect();
        v.push(peca(
            "banco",
            "Banco principal",
            "Guarda tudo",
            true,
            Some(self.contas.subiu),
            format!("{} MB.", self.contas.banco_mb),
        ));
        if let Some(r) = self.replica {
            let texto = match (r.ligada, r.atraso_s) {
                (true, Some(0)) => "Em dia com o principal.".into(),
                (true, Some(s)) => format!("{s} segundos atrás do principal."),
                (true, None) => "Repetindo o principal.".into(),
                (false, Some(s)) => {
                    format!("Parou de repetir. A última vez em dia foi há {} minutos.", s / 60)
                }
                (false, None) => "Parou de repetir.".into(),
            };
            v.push(peca(
                "reserva",
                "Banco de reserva",
                "Repete o principal ao vivo",
                r.ligada,
                r.desde,
                texto,
            ));
        }
        if let Some(m) = self.marca("vigia") {
            // Ela passa a cada cinco minutos.
            let no_ar = self.agora - m.quando < time::Duration::minutes(20);
            let texto = match (no_ar, m.certo, &m.detalhe) {
                (false, ..) => "Parou de olhar.".into(),
                (_, true, _) => "Olhou agora há pouco e está tudo certo.".into(),
                (_, _, d) => format!("Achou: {}", d.as_deref().unwrap_or("um problema sem nome")),
            };
            v.push(peca(
                "vigia",
                "Vigia",
                "Confere a máquina a cada cinco minutos",
                no_ar,
                Some(m.quando),
                texto,
            ));
        }
        v
    }

    fn falta(&self) -> Vec<Value> {
        let c = &self.contas;
        let mut v = vec![];
        let mut diz = |quando: bool, o_que: &str, porque: &str| {
            if quando {
                v.push(json!({ "o_que": o_que, "porque": porque }));
            }
        };
        diz(
            self.servidores.iter().filter(|s| s.calado_min < 3).count() < 2,
            "Segundo servidor",
            "Com um só, trocar de versão ou perder a máquina para tudo.",
        );
        diz(
            self.replica.is_none(),
            "Banco de reserva",
            "Se a máquina do banco quebrar, a volta é pela cópia, e leva mais tempo. Liga com entrega/reserva.sh.",
        );
        diz(
            self.marca("copia").is_none(),
            "Cópia fora da máquina",
            "Nenhuma saiu ainda. Ela começa com entrega/instala.sh e o depósito configurado.",
        );
        diz(
            self.marca("prova").is_none(),
            "Prova da cópia",
            "Ninguém conferiu ainda se a cópia volta inteira.",
        );
        diz(
            self.marca("vigia").is_none(),
            "Vigia",
            "Ninguém confere a máquina por fora. Ela vem com entrega/instala.sh.",
        );
        diz(
            c.disco_total.is_none(),
            "Tamanho do disco",
            "A vigia ainda não anota o tamanho, então não dá para dizer quando enche.",
        );
        diz(
            c.disco_total.is_some() && c.dias < DIAS_DE_TENDENCIA,
            "Quando o disco enche",
            "Faltam alguns dias de medida para ver quanto o banco cresce.",
        );
        diz(
            c.carga.is_none(),
            "Prova de carga nesta máquina",
            "A folga usa a medida de outra máquina até a prova rodar nesta.",
        );
        diz(
            self.ia.is_none(),
            "IA",
            "Falta a chave do serviço no servidor. Sem ela, as clínicas trabalham sem as ajudas da IA.",
        );
        diz(
            self.ouvido.is_none(),
            "Transcrição",
            "Falta o endereço do serviço que ouve. O ditado do navegador continua.",
        );
        diz(!self.email, "E-mail", "Falta a conta que manda. A senha se cadastra em provedores.");
        v
    }
}

pub async fn estrutura(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    casa.guarda(Tela::Estrutura, 10, conta(&casa)).await.map(Json)
}

async fn conta(casa: &Casa) -> Resposta<Value> {
    let mut tx = casa.tx().await?;
    let servidores: Vec<Servidor> = sqlx::query_as(
        "select servidor, (extract(epoch from now() - minuto) / 60)::bigint as calado_min, versao, \
           (select min(x.minuto) from plataforma_pulsos x where x.servidor = p.servidor and x.versao = p.versao) as desde \
         from (select distinct on (servidor) servidor, minuto, versao from plataforma_pulsos where minuto > now() - interval '24 hours' \
           order by servidor, minuto desc) p order by servidor",
    )
    .fetch_all(&mut *tx)
    .await?;
    let marcas: Vec<Marca> = sqlx::query_as("select nome, quando, certo, detalhe from plataforma_marcas")
        .fetch_all(&mut *tx)
        .await?;
    let contas: Contas = sqlx::query_as(
        "with m as (select nome, numero from plataforma_maquina), \
           d as (select dia, banco_mb from plataforma_dias where dia > current_date - 30), \
           p as (select minuto, sum(pedidos) as n from plataforma_pulsos where minuto > now() - interval '7 days' group by 1) \
         select pg_database_size(current_database()) / 1048576 as banco_mb, pg_postmaster_start_time() as subiu, \
           (select numero from m where nome = 'disco_usado_mb') as disco_usado, (select numero from m where nome = 'disco_total_mb') as disco_total, \
           (select numero from m where nome = 'carga_pedidos_s') as carga, \
           (select regr_slope(banco_mb, dia - current_date) from d) as cresce, (select count(*) from d) as dias, \
           coalesce((select max(n) from p), 0)::bigint as pico_min, \
           (select count(distinct clinica_id) from plataforma_uso_horas where hora > now() - interval '7 days') as clinicas",
    )
    .fetch_one(&mut *tx)
    .await?;
    let ia: (i64, i64, Option<i64>) =
        sqlx::query_as("select certas, erradas, ms from ia_das_clinicas()").fetch_one(&mut *tx).await?;
    let email: bool =
        sqlx::query_scalar("select exists (select from plataforma_provedores where id = 'email' and ligado)")
            .fetch_one(&mut *tx)
            .await?;
    let agora: OffsetDateTime = sqlx::query_scalar("select now()").fetch_one(&mut *tx).await?;
    let replica = replica(&mut tx).await?;
    tx.commit().await?;
    let t = Tudo {
        agora,
        servidores,
        marcas,
        replica,
        contas,
        email,
        ia: do_ambiente("SILVEA_IA_CHAVE").map(|_| "Serviço de fora, pela chave da Silvea".into()),
        ouvido: do_ambiente("SILVEA_OUVIDO").map(|u| maquina(&u).unwrap_or_else(|| "No servidor".into())),
    };
    let marca = |n: &str| t.marca(n).map(|m| (quando(m.quando), m.certo));
    let (copia, prova) = (marca("copia"), marca("prova"));
    let c = &t.contas;
    Ok(json!({
        "pecas": t.pecas(),
        "replica": t.replica.map(|r| json!({ "ligada": r.ligada, "atraso_s": r.atraso_s, "atraso_bytes": r.atraso_bytes })),
        "copia": {
            "ultima": copia.as_ref().map(|m| &m.0), "ultima_certa": copia.as_ref().map(|m| m.1),
            "prova": prova.as_ref().map(|m| &m.0), "prova_certa": prova.as_ref().map(|m| m.1),
        },
        "espaco": {
            "usado": c.disco_usado.unwrap_or(c.banco_mb), "total": c.disco_total, "banco": c.banco_mb,
            "cresce_por_dia": c.cresce.filter(|_| c.dias >= DIAS_DE_TENDENCIA).map(|g| (g * 10.0).round() / 10.0), "cheio_em_dias": cheio_em(c),
        },
        "folga": folga(c),
        "ia": { "ligada": t.ia.is_some(), "onde": t.ia, "certas": ia.0, "erradas": ia.1, "ms": ia.2 },
        "ouvido": { "ligado": t.ouvido.is_some(), "onde": t.ouvido },
        "falta": t.falta(),
    }))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn contas() -> Contas {
        Contas {
            banco_mb: 2_000,
            subiu: OffsetDateTime::UNIX_EPOCH,
            disco_usado: Some(40_000),
            disco_total: Some(100_000),
            carga: Some(800),
            cresce: Some(200.0),
            dias: 20,
            pico_min: 1_200,
            clinicas: 40,
        }
    }

    #[test]
    fn disco_enche_pela_tendencia() {
        assert_eq!(cheio_em(&contas()), Some(300));
        assert_eq!(cheio_em(&Contas { dias: 3, ..contas() }), None, "três dias não são tendência");
        assert_eq!(cheio_em(&Contas { cresce: Some(-4.0), ..contas() }), None);
        assert_eq!(cheio_em(&Contas { disco_total: None, ..contas() }), None);
        assert_eq!(cheio_em(&Contas { disco_usado: Some(100_001), ..contas() }), Some(0));
    }

    #[test]
    fn folga_mostra_a_conta() {
        // 20 por segundo com 40 clínicas é meio de cada uma; 480 com folga menos 20, dividido por meio.
        let f = folga(&contas());
        assert_eq!((f["cabem_clinicas"].as_i64(), f["pico"].as_f64()), (Some(920), Some(20.0)));
        let t = f["conta"].as_str().unwrap();
        for x in ["aguentou 800", "20 por segundo", "40 clínicas", "0,50 de cada", "até 480", "mais 920"] {
            assert!(t.contains(x), "{x}: {t}");
        }
        let f = folga(&Contas { carga: None, clinicas: 2, ..contas() });
        assert!(f["cabem_clinicas"].is_null() && f["medida"] == false);
        assert!(f["conta"].as_str().unwrap().contains("ainda não foi provada"));
        assert_eq!(maquina("http://alguem:segredo@10.0.0.4:9000/ouve?k=1").unwrap(), "10.0.0.4");
    }
}
