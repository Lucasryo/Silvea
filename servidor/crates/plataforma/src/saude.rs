//! Como vai cada clínica que paga, de 0 a 100. Seis partes com o peso escrito, e cada uma diz por que deu o que deu:
//! quem liga para a clínica precisa saber do que falar. Tudo aqui é contagem, e nenhuma diz quem.

use std::collections::HashMap;

use axum::{Json, extract::State};
use nucleo::{Resposta, banco::Tx};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

use crate::{
    Casa,
    financeiro::ABERTAS,
    pecas::Tela,
    quem::Quem,
    recursos::{hoje, usados},
};

#[derive(FromRow, Clone, Debug)]
struct Fatos {
    id: Uuid,
    nome: String,
    /// Há quantos dias é cliente, para não cobrar duas semanas de quem chegou ontem.
    casa: i32,
    dias: i64,
    pico: i64,
    pessoas: i64,
    pedidos: i64,
    falhas: i64,
    chamados: i64,
    atrasados: i64,
    devendo: i32,
    antes: Option<i16>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Parte {
    nome: &'static str,
    pontos: i64,
    de: i64,
    porque: String,
}
/// A parte cheia vezes `tem` sobre `basta`, sem passar dela.
fn reparte(de: i64, tem: i64, basta: i64) -> i64 {
    if basta <= 0 { de } else { (de * tem.clamp(0, basta) + basta / 2) / basta }
}
pub(crate) fn plural<'a>(n: i64, um: &'a str, muitos: &'a str) -> &'a str {
    if n == 1 { um } else { muitos }
}

/// `usa` e `pode` são os recursos ligados e os que a clínica alcança.
fn partes(f: &Fatos, (usa, pode): (i64, i64)) -> Vec<Parte> {
    // Dez dias em duas semanas é a clínica que abre de segunda a sexta.
    let bastam = (i64::from(f.casa) * 10 / 14).clamp(1, 10);
    let uso = Parte {
        nome: "Uso",
        pontos: reparte(25, f.dias, bastam),
        de: 25,
        porque: match f.dias {
            0 => "Ninguém usou nas últimas duas semanas.".into(),
            n => format!(
                "Usou em {n} {} das últimas duas semanas. Com {bastam} já vale tudo.",
                plural(n, "dia", "dias")
            ),
        },
    };
    let gente = Parte {
        nome: "Gente ativa",
        // Três de cada quatro, porque sempre há alguém de folga.
        pontos: if f.pessoas == 0 { 0 } else { reparte(20, f.pico * 4, f.pessoas * 3) },
        de: 20,
        porque: format!(
            "No dia mais cheio da semana entraram {} de {} {} com acesso. Com três de cada quatro já vale tudo.",
            f.pico,
            f.pessoas,
            plural(f.pessoas, "pessoa", "pessoas")
        ),
    };
    let recursos = Parte {
        nome: "Recursos usados",
        pontos: reparte(15, usa * 2, pode),
        de: 15,
        porque: format!("Tem {usa} ligados de {pode} que alcança. Com metade já vale tudo."),
    };
    let chamados = Parte {
        nome: "Chamados",
        pontos: (10 - 2 * f.chamados - 3 * f.atrasados).max(0),
        de: 10,
        porque: match (f.chamados, f.atrasados) {
            (0, _) => "Nenhum pedido de ajuda esperando por nós.".into(),
            (n, 0) => format!("{n} esperando por nós, dentro do prazo. Cada um tira 2."),
            (n, a) => {
                format!("{n} esperando por nós, e {a} fora do prazo. Cada um tira 2, e mais 3 fora do prazo.")
            }
        },
    };
    // Um em mil é o que qualquer sistema tem. Vinte em mil já é gente parada.
    let por_mil = if f.pedidos == 0 { 0 } else { f.falhas * 1000 / f.pedidos };
    let erros = Parte {
        nome: "Erros",
        pontos: reparte(10, 20 - por_mil, 19),
        de: 10,
        porque: if f.falhas == 0 {
            "Nenhuma falha nesta semana.".into()
        } else {
            format!(
                "{} {} em {} pedidos nesta semana. Até uma em mil vale tudo, e vinte em mil não vale nada.",
                f.falhas,
                plural(f.falhas, "falha", "falhas"),
                f.pedidos
            )
        },
    };
    let pagamento = Parte {
        nome: "Pagamento",
        pontos: match f.devendo {
            ..=0 => 20,
            1..=7 => 14,
            8..=30 => 8,
            31..=60 => 3,
            _ => 0,
        },
        de: 20,
        porque: match f.devendo {
            ..=0 => "Nenhuma mensalidade vencida em aberto.".into(),
            n => format!(
                "A mensalidade mais antiga em aberto venceu há {n} {}.",
                plural(n.into(), "dia", "dias")
            ),
        },
    };
    vec![uso, gente, recursos, chamados, erros, pagamento]
}

async fn fatos(tx: &mut Tx) -> Resposta<Vec<Fatos>> {
    // Texto nosso, sem nada de fora.
    let sql = format!(
        "{ABERTAS}, pc as (select * from contas_das_clinicas()), \
           d as (select clinica_id, dia, count(*) as n from plataforma_uso_dias where dia > $1 - 14 and dia <= $1 group by 1, 2), \
           u as (select clinica_id, count(*) as dias, max(n) filter (where dia > $1 - 7) as pico from d group by 1), \
           h as (select clinica_id, sum(pedidos)::bigint as pedidos, sum(falhas)::bigint as falhas from plataforma_uso_horas where hora > now() - interval '7 days' group by 1), \
           q as (select clinica_id, count(*) as n, count(*) filter (where prazo_em < now()) as tarde from ajuda_chamados where situacao in ('novo', 'andando') group by 1), \
           m as (select clinica_id, max(dias) as dias from ab where dias > 0 group by 1) \
         select c.id, c.nome, $1 - k.desde as casa, coalesce(u.dias, 0) as dias, coalesce(u.pico, 0) as pico, coalesce(pc.pessoas, 0) as pessoas, \
           coalesce(h.pedidos, 0) as pedidos, coalesce(h.falhas, 0) as falhas, coalesce(q.n, 0) as chamados, coalesce(q.tarde, 0) as atrasados, \
           coalesce(m.dias, 0) as devendo, \
           (select s.pontos from plataforma_saude_dias s where s.clinica_id = c.id and s.dia between $1 - 45 and $1 - 30 order by s.dia desc limit 1) as antes \
         from contratos k join clinicas c on c.id = k.clinica_id left join pc on pc.clinica_id = c.id left join u on u.clinica_id = c.id \
           left join h on h.clinica_id = c.id left join q on q.clinica_id = c.id left join m on m.clinica_id = c.id \
         where k.situacao in ('ativa', 'atencao') order by c.nome, c.id"
    );
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(hoje()).fetch_all(&mut **tx).await?)
}

async fn todas(casa: &Casa) -> Resposta<Vec<(Fatos, Vec<Parte>, i64)>> {
    let mut tx = casa.tx().await?;
    let l = fatos(&mut tx).await?;
    let r: HashMap<Uuid, (i64, i64)> = usados(&mut tx).await?;
    tx.commit().await?;
    Ok(l.into_iter()
        .map(|f| {
            let p = partes(&f, r.get(&f.id).copied().unwrap_or_default());
            let n = p.iter().map(|p| p.pontos).sum();
            (f, p, n)
        })
        .collect())
}

/// Quem precisa de conversa vem primeiro.
pub async fn saude(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let faz = async {
        let mut l = todas(&casa).await?;
        l.sort_by_key(|x| x.2);
        Ok(json!({ "itens": l.iter().map(|(f, p, n)| json!({
            "clinica": { "id": f.id, "nome": f.nome }, "pontos": n, "antes": f.antes, "partes": p,
        })).collect::<Vec<_>>() }))
    };
    casa.guarda(Tela::Saude, 60, faz).await.map(Json)
}

/// A nota de hoje fica guardada, para daqui a um mês dizer se melhorou.
pub async fn anota(casa: &Casa) -> Resposta<()> {
    let l = todas(casa).await?;
    sqlx::query(
        "insert into plataforma_saude_dias (clinica_id, dia, pontos) select c, $1, p from unnest($2::uuid[], $3::int[]) x(c, p) \
         on conflict (clinica_id, dia) do update set pontos = excluded.pontos",
    )
    .bind(hoje())
    .bind(l.iter().map(|x| x.0.id).collect::<Vec<_>>())
    .bind(l.iter().map(|x| i32::try_from(x.2).unwrap_or(0)).collect::<Vec<_>>())
    .execute(&casa.banco)
    .await?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn boa() -> Fatos {
        Fatos {
            id: Uuid::nil(),
            nome: "Ipê".into(),
            casa: 300,
            dias: 11,
            pico: 6,
            pessoas: 8,
            pedidos: 10_000,
            falhas: 3,
            chamados: 0,
            atrasados: 0,
            devendo: 0,
            antes: None,
        }
    }
    fn soma(f: &Fatos, r: (i64, i64)) -> i64 {
        partes(f, r).iter().map(|p| p.pontos).sum()
    }

    #[test]
    fn os_pesos_somam_cem_e_cada_um_diz_por_que() {
        let p = partes(&boa(), (12, 20));
        assert_eq!(p.iter().map(|p| p.de).sum::<i64>(), 100);
        assert_eq!(soma(&boa(), (12, 20)), 100, "{p:?}");
        assert!(p.iter().all(|p| p.porque.ends_with('.') && p.pontos <= p.de));
        let ruim = Fatos { dias: 0, pico: 0, falhas: 900, chamados: 9, atrasados: 9, devendo: 90, ..boa() };
        assert_eq!(soma(&ruim, (0, 20)), 0);
    }

    #[test]
    fn cada_parte_desce_pelo_que_e_dela() {
        let v = |f: Fatos| partes(&f, (5, 20)).into_iter().map(|p| p.pontos).collect::<Vec<_>>();
        assert_eq!(v(boa()), [25, 20, 8, 10, 10, 20]);
        assert_eq!(v(Fatos { dias: 5, ..boa() })[0], 13);
        assert_eq!(v(Fatos { dias: 2, casa: 3, ..boa() })[0], 25, "chegou há três dias e usou dois");
        assert_eq!(v(Fatos { pico: 3, ..boa() })[1], 10);
        assert_eq!(v(Fatos { chamados: 2, atrasados: 1, ..boa() })[3], 3);
        assert_eq!(v(Fatos { falhas: 100, ..boa() })[4], 5);
        assert_eq!([1, 8, 31, 61].map(|devendo| v(Fatos { devendo, ..boa() })[5]), [14, 8, 3, 0]);
        assert_eq!(v(Fatos { pedidos: 0, falhas: 0, pessoas: 0, ..boa() })[1], 0);
    }
}
