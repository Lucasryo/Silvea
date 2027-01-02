use axum::http::StatusCode as S;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{E, F, G, P, R, banca, erro};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_hora_de_cada_lugar(dono: PgPool) {
    for (uf, ibge, z) in [
        ("SP", Some("3550308"), "America/Sao_Paulo"),
        ("PA", None, "America/Sao_Paulo"),
        ("mt", None, "America/Cuiaba"),
        ("MS", None, "America/Campo_Grande"),
        ("RO", None, "America/Porto_Velho"),
        ("RR", None, "America/Boa_Vista"),
        ("AC", None, "America/Rio_Branco"),
        // Manaus e Tabatinga: o mesmo estado, duas horas.
        ("AM", Some("1302603"), "America/Manaus"),
        ("AM", Some("1304062"), "America/Eirunepe"),
        ("PE", Some("2611606"), "America/Sao_Paulo"),
        ("PE", Some("2605459"), "America/Noronha"),
    ] {
        let r: String = sqlx::query_scalar("select fuso_do_lugar($1, $2)")
            .bind(uf)
            .bind(ibge)
            .fetch_one(&dono)
            .await
            .unwrap();
        assert_eq!(r, z, "{uf} {ibge:?}");
    }
    // Páscoas conferidas no calendário: 28/03/2027 e 16/04/2028.
    let sextas: Vec<String> = sqlx::query_scalar(
        "select f.dia::text from generate_series(2027, 2028) a, feriados_nacionais(a) f where f.nome like 'Sexta%' order by 1",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert_eq!(sextas, ["2027-03-26", "2028-04-14"]);
}

/// Mudar a hora não muda o combinado: o que é às 9h continua às 9h. O que passou aconteceu no instante em que aconteceu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_a_hora_guarda_o_combinado(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ('{0}', '{0}', 'Consulta', 30); \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) values \
           ('{0}', gen_random_uuid(), '{1}', '{2}', '{0}', '2020-03-02T12:00Z', '2020-03-02T12:30Z', 'finalizado', '{3}'), \
           ('{0}', gen_random_uuid(), '{1}', '{2}', '{0}', '2099-03-02T12:00Z', '2099-03-02T12:30Z', 'marcado', '{3}'), \
           ('{0}', gen_random_uuid(), '{1}', '{2}', '{0}', '2099-03-02T13:00Z', '2099-03-02T13:30Z', 'marcado', '{3}'); \
         insert into bloqueios (clinica_id, id, inicio, fim, motivo, criado_por) \
           values ('{0}', gen_random_uuid(), '2099-03-02T14:00Z', '2099-03-02T15:00Z', 'Reunião', '{3}')",
        c.id, c.paciente, c.profissional, c.pessoas[&P].id
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    // A vaga que abriu às 9h continua sendo a das 9h: senão quem a recebe por mensagem aceita uma hora que não existe.
    sqlx::query(
        "insert into vagas_abertas (clinica_id, id, profissional_id, inicio, fim, compromisso_id, situacao) \
         select clinica_id, gen_random_uuid(), profissional_id, inicio, fim, id, case when inicio = '2099-03-02T13:00Z' then 'fechada' else 'aberta' end \
         from compromissos where clinica_id = $1",
    )
    .bind(c.id)
    .execute(&b.dono)
    .await
    .unwrap();
    let vagas = async || -> Vec<String> {
        sqlx::query_scalar(
            "select to_char(inicio at time zone 'UTC', 'YYYY-MM-DD HH24:MI') || ' ' || situacao from vagas_abertas \
             where fim - inicio = interval '30 minutes' order by situacao, inicio",
        )
        .fetch_all(&b.dono)
        .await
        .unwrap()
    };
    let cartas: i64 = sqlx::query_scalar("select count(*) from mensagens").fetch_one(&b.dono).await.unwrap();

    let (st, v) = b.pede(0, G, "GET", "/clinica/fuso", None).await;
    assert_eq!((st, &v["fuso"], &v["marcados"]), (S::OK, &json!("America/Sao_Paulo"), &json!(2)), "{v}");
    assert_eq!(v["escolhas"].as_array().unwrap().len(), 4);

    let (st, v) = b.pede(0, G, "PUT", "/clinica/fuso", Some(json!({ "fuso": "America/Manaus" }))).await;
    assert_eq!((st, v), (S::OK, json!({ "fuso": "America/Manaus", "andaram": 2 })));
    let quando: Vec<String> = sqlx::query_scalar(
        "select to_char(x.i at time zone 'UTC', 'YYYY-MM-DD HH24:MI') from (select inicio as i from compromissos union all select inicio from bloqueios) x order by x.i",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(quando, ["2020-03-02 12:00", "2099-03-02 13:00", "2099-03-02 14:00", "2099-03-02 15:00"]);
    // A que passou fica onde estava. A fechada anda junto, senão toma o lugar da vizinha.
    assert_eq!(
        vagas().await,
        ["2020-03-02 12:00 aberta", "2099-03-02 13:00 aberta", "2099-03-02 14:00 fechada"]
    );
    let depois: i64 = sqlx::query_scalar("select count(*) from mensagens").fetch_one(&b.dono).await.unwrap();
    assert_eq!(cartas, depois, "para o paciente nada mudou");

    let d: Value = sqlx::query_scalar("select detalhe from auditoria where acao = 'mudou_fuso'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(d["quantos"], 2, "{d}");
    // Escolher a hora de antes devolve tudo ao lugar.
    b.pede(0, G, "PUT", "/clinica/fuso", Some(json!({ "fuso": "America/Sao_Paulo" }))).await;
    let n: i64 = sqlx::query_scalar("select count(*) from compromissos where inicio = '2099-03-02T12:00Z'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(vagas().await[1], "2099-03-02 12:00 aberta");

    assert_eq!(
        erro(&b, G, "PUT", "/clinica/fuso", Some(json!({ "fuso": "Europe/Lisbon" }))).await,
        (S::UNPROCESSABLE_ENTITY, "fuso_desconhecido".into())
    );
    for cargo in [R, P, E, F] {
        let r = b.pede(0, cargo, "PUT", "/clinica/fuso", Some(json!({ "fuso": "America/Manaus" }))).await;
        assert_eq!(r.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, cargo, "GET", "/clinica/fuso", None).await.0, S::FORBIDDEN);
    }
    let vizinha: String = sqlx::query_scalar("select fuso from clinicas where id = $1")
        .bind(b.casas[1].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(vizinha, "America/Sao_Paulo");
}

/// Sem nada marcado, o endereço acerta a hora sozinho. Com a agenda andando, só avisa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_endereco_acerta_a_hora_so_enquanto_a_agenda_esta_vazia(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let atual = async || b.pede(0, G, "GET", "/clinica/dados", None).await.1["versao"].clone();
    let manda = async |uf: &str, ibge: &str, cidade: &str| {
        let corpo = json!({ "versao": atual().await, "uf": uf, "ibge": ibge, "cidade": cidade });
        b.pede(0, G, "PATCH", "/clinica/dados", Some(corpo)).await
    };
    let (st, v) = manda("MT", "5103403", "Cuiabá").await;
    assert_eq!((st, &v["fuso_acertado"]), (S::OK, &json!(true)), "{v}");
    let z: String = sqlx::query_scalar("select fuso from clinicas where id = $1")
        .bind(c.id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(z, "America/Cuiaba");
    sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id, texto) values ($1, gen_random_uuid(), $2, $3, 'Retorno.')")
        .bind(c.id).bind(c.paciente).bind(c.profissional).execute(&b.dono).await.unwrap();
    let (st, v) = manda("SP", "3550308", "São Paulo").await;
    assert_eq!((st, &v["outro_fuso"]), (S::OK, &json!("America/Sao_Paulo")), "{v}");
    assert!(v.get("fuso_acertado").is_none_or(Value::is_null), "{v}");
    let z: String = sqlx::query_scalar("select fuso from clinicas where id = $1")
        .bind(c.id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(z, "America/Cuiaba", "com a agenda andando, quem troca é gente");
}

/// A clínica nova abre a agenda com os feriados nacionais fechados e na hora de onde atende.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_clinica_nasce_com_feriados_e_na_hora_certa(dono: PgPool) {
    let (c, u) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    sqlx::query("insert into clinicas (id, slug, nome) values ($1, 'cedro', 'Clínica Cedro')")
        .bind(c)
        .execute(&dono)
        .await
        .unwrap();
    let mut tx = dono.begin().await.unwrap();
    let preparou: bool =
        sqlx::query_scalar("select prepara_clinica($1, $2, 'Ana Exemplo', 'ana@cedro.exemplo', 'x')")
            .bind(c)
            .bind(u)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    let abriu: bool = sqlx::query_scalar(
        "select abre_clinica($1, $2, 'x', '{\"nome\":\"Ana Exemplo\",\"curto\":\"Dra. Ana\",\"conselho\":\"CRM\",\"numero\":\"1234\",\"uf\":\"AM\"}', '2026-12-30', sha256('t'), sha256('p'))",
    )
    .bind(c)
    .bind(u)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(preparou && abriu);
    let fuso: String =
        sqlx::query_scalar("select fuso from clinicas where id = $1").bind(c).fetch_one(&dono).await.unwrap();
    assert_eq!(fuso, "America/Manaus");
    // Todos os que ainda vêm neste ano e no próximo, cada um com o dia inteiro fechado na hora da clínica.
    // A lista nasce antes de se saber o estado, no dia de São Paulo: o feriado que acaba em uma hora em Manaus não entra.
    let (faltam, tortos, natal): (i64, i64, i64) = sqlx::query_as(
        "with h as (select (now() at time zone 'America/Sao_Paulo')::date as hoje) \
         select (select count(*) from h, generate_series(extract(year from hoje)::int, extract(year from hoje)::int + 1) a, \
                    feriados_nacionais(a) f where f.dia >= hoje) - (select count(*) from feriados where clinica_id = $1), \
                (select count(*) from bloqueios b where b.clinica_id = $1 \
                    and ((b.inicio at time zone 'America/Manaus')::time <> '00:00' or b.fim - b.inicio <> interval '1 day')), \
                (select count(*) from bloqueios where clinica_id = $1 and motivo = 'Natal')",
    )
    .bind(c)
    .fetch_one(&dono)
    .await
    .unwrap();
    assert_eq!((faltam, tortos), (0, 0));
    assert!((1..=2).contains(&natal), "{natal}");
    // Ponto facultativo não é feriado: quem fecha no Carnaval e em Corpus Christi é a clínica.
    let por_ano: Vec<(i32, i64, bool)> = sqlx::query_as(
        "select a, count(*), bool_or(f.nome ~* 'carnaval|corpus|cinzas') from generate_series(2026, 2040) a, feriados_nacionais(a) f group by a",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert!(
        por_ano.len() == 15 && por_ano.iter().all(|(_, n, facultativo)| *n == 10 && !facultativo),
        "{por_ano:?}"
    );
}
