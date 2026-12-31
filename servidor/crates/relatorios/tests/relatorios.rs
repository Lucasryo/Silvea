#![allow(clippy::unwrap_used)]
use std::collections::HashMap;

use apoio::{Banca, CARGOS};
use axum::http::{StatusCode as S, header};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Tudo num dia de 2026 que já passou: segunda, 7 de dezembro.
const DIA: &str = "de=2026-12-07&ate=2026-12-07";

async fn roda(b: &Banca, sql: &'static str, ids: &[Uuid]) {
    let mut q = sqlx::query(sql);
    for i in ids {
        q = q.bind(*i);
    }
    q.execute(&b.dono).await.unwrap();
}

/// Expediente das 8 às 12, almoço bloqueado duas vezes por cima, seis horários e o dinheiro do dia.
async fn dia_cheio(b: &Banca, n: usize) {
    let c = &b.casas[n];
    let (tipo, u) = (novo_id(), c.pessoas[&Cargo::Financeiro].id);
    let i = [c.id, c.profissional, c.paciente, tipo, u];
    for sql in [
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select $1, $4, 'Consulta', 30 where $2::uuid <> $3::uuid and $5::uuid is not null",
        "insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
         select $1, gen_random_uuid(), $2, 1, 480, 720 where $3::uuid is not null and $4::uuid is not null and $5::uuid is not null",
        "insert into bloqueios (clinica_id, id, profissional_id, inicio, fim, motivo, criado_por, sobre_marcados) \
         select $1, gen_random_uuid(), p, a::timestamptz, f::timestamptz, 'Reunião', $5, true from (values \
           ($2::uuid, '2026-12-07 11:00-03', '2026-12-07 11:40-03'), (null, '2026-12-07 11:20-03', '2026-12-07 12:30-03')) x(p, a, f) \
         where $3::uuid is not null and $4::uuid is not null",
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, motivo, \
           criado_por, chegou_em, comecou_em, terminou_em) \
         select $1, gen_random_uuid(), $3, $2, $4, h::timestamptz, h::timestamptz + interval '30 minutes', s, true, m, $5, \
           case when s = 'finalizado' then h::timestamptz - interval '10 minutes' end, \
           case when s = 'finalizado' then h::timestamptz + interval '20 minutes' end, \
           case when s = 'finalizado' then h::timestamptz + interval '45 minutes' end \
         from (values ('2026-12-07 08:00-03', 'finalizado', null), ('2026-12-07 08:30-03', 'finalizado', null), \
           ('2026-12-07 09:00-03', 'faltou', null), ('2026-12-07 09:30-03', 'cancelado', 'Viajou'), \
           ('2026-12-07 23:30-03', 'marcado', null), ('2026-12-08 00:00-03', 'marcado', null)) x(h, s, m)",
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, taxa, forma, vence_em, dia, confirmado_em, \
           confirmado_por, paciente_id, criado_por) \
         select $1, gen_random_uuid(), t, s, 'Consulta', v, x, f, '2026-12-07', '2026-12-07', \
           case when s = 'confirmado' then '2026-12-07 10:00-03'::timestamptz end, case when s = 'confirmado' then $5 end, $3, $5 \
         from (values ('entrada', 'confirmado', 30000, 0, 'pix'), ('entrada', 'confirmado', 20000, 600, 'credito'), \
           ('saida', 'confirmado', 5000, 0, 'pix'), ('entrada', 'previsto', 7000, 0, null)) y(t, s, v, x, f) \
         where $2::uuid is not null and $4::uuid is not null",
    ] {
        roda(b, sql, &i).await;
    }
}

async fn um(b: &Banca, c: Cargo, id: &str, mais: &str) -> Value {
    let (st, r) = b.pede(0, c, "GET", &format!("/relatorios/{id}?{DIA}{mais}"), None).await;
    assert_eq!(st, S::OK, "{id}: {r}");
    r
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn as_contas_do_dia(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    dia_cheio(&b, 1).await;

    let r = um(&b, Cargo::Gerencia, "atendimentos", "").await;
    // Quatro marcados, dos quais dois atendidos e uma falta. Aberto das 8 às 11: os bloqueios por cima contam uma vez.
    let l = json!(["Dra. Marina Falcão", 4, 2, 1, 2500, 1, 4, 1, 90, 180, 5000]);
    assert_eq!(r["linhas"], json!([l]));
    assert_eq!(r["total"], json!(["Total", 4, 2, 1, 2500, 1, 4, 1, 90, 180, 5000]));
    assert_eq!(r["cortada"], false);

    let r = um(&b, Cargo::Financeiro, "recebido", "").await;
    assert_eq!(
        r["linhas"],
        json!([["Pix", 1, 30000, 0, 30000], ["Cartão de crédito", 1, 20000, 600, 19400]])
    );
    assert_eq!(r["total"], json!(["Total", 2, 50000, 600, 49400]));
    let r = um(&b, Cargo::Gerencia, "cancelamentos", "").await;
    assert_eq!(r["linhas"], json!([["Viajou", 1, 1, 1]]));
    let r = um(&b, Cargo::Gerencia, "tipos", "").await;
    assert_eq!(r["linhas"], json!([["Consulta", 4, 2, 1, 30, 25]]));
    let r = um(&b, Cargo::Gerencia, "espera", "").await;
    assert_eq!(r["linhas"], json!([["08h", 2, 30, 30, 2, 10000]]));
    let r = um(&b, Cargo::Recepcao, "faltas", "").await;
    assert_eq!((&r["linhas"][0][0], &r["linhas"][0][7]), (&json!("07/12/2026 09:00"), &json!("Sim")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn todo_relatorio_roda_e_so_abre_para_quem_pode(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let todos = b.pede(0, Cargo::Gerencia, "GET", "/relatorios", None).await.1;
    let ids: Vec<&str> =
        todos["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 21, "a gerência vê todos");
    for id in &ids {
        for mais in ["", "&formato=csv", "&formato=xlsx"] {
            let r = um(&b, Cargo::Gerencia, id, mais).await;
            // Toda linha tem uma casa para cada coluna, na ordem da tela.
            for l in r["linhas"].as_array().into_iter().flatten() {
                assert_eq!(l.as_array().unwrap().len(), r["colunas"].as_array().unwrap().len(), "{id}");
            }
        }
    }
    for c in CARGOS {
        let meus = b.pede(0, c, "GET", "/relatorios", None).await.1;
        let meus: Vec<&str> =
            meus["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap()).collect();
        for id in &ids {
            let (st, _) = b.pede(0, c, "GET", &format!("/relatorios/{id}?{DIA}"), None).await;
            assert_eq!(st, if meus.contains(id) { S::OK } else { S::FORBIDDEN }, "{c:?} {id}");
        }
    }
    for q in ["de=2026-12-08&ate=2026-12-07", "de=2024-01-01&ate=2026-01-01"] {
        let (st, _) = b.pede(0, Cargo::Gerencia, "GET", &format!("/relatorios/tipos?{q}"), None).await;
        assert_eq!(st, S::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "GET", &format!("/relatorios/x?{DIA}"), None).await.0,
        S::NOT_FOUND
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_com_paciente_fica_no_historico(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let cookie = format!("{}={}", nucleo::sessao::COOKIE, b.casas[0].pessoas[&Cargo::Gerencia].token);
    let pega = async |id: &str, formato: &str| {
        let r = format!("/relatorios/{id}?{DIA}&formato={formato}");
        b.pede_cru("lumiar", Some(&cookie), "GET", &r, None).await
    };
    let (st, h, _) = pega("faltas", "xlsx").await;
    assert_eq!(st, S::OK);
    assert_eq!(
        h[header::CONTENT_DISPOSITION],
        "attachment; filename=\"faltas-2026-12-07-a-2026-12-07.xlsx\""
    );
    assert_eq!(pega("tipos", "csv").await.1[header::CONTENT_TYPE], "text/csv; charset=utf-8");
    let d: Vec<Value> = sqlx::query_scalar("select detalhe from auditoria where acao = 'baixou'")
        .fetch_all(&b.dono)
        .await
        .unwrap();
    assert_eq!(d, [json!({ "relatorio": "faltas", "de": "2026-12-07", "ate": "2026-12-07", "linhas": 1 })]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_clinica_de_animal_a_coluna_diz_animal(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let nome =
        |v: &Value| v["colunas"].as_array().unwrap().iter().map(|c| c["nome"].clone()).collect::<Vec<_>>();
    let antes = um(&b, Cargo::Gerencia, "faltas", "").await;
    assert!(nome(&antes).contains(&json!("Paciente")));
    roda(&b, "insert into clinica_areas (clinica_id, areas) values ($1, '{veterinaria}') on conflict (clinica_id) do update set areas = excluded.areas", &[b.casas[0].id]).await;
    let agora = um(&b, Cargo::Gerencia, "faltas", "").await;
    assert!(nome(&agora).contains(&json!("Animal")) && !nome(&agora).contains(&json!("Paciente")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_nao_aparece(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 1).await;
    let todos = b.pede(0, Cargo::Gerencia, "GET", "/relatorios", None).await.1;
    for i in todos["itens"].as_array().unwrap() {
        let r = um(&b, Cargo::Gerencia, i["id"].as_str().unwrap(), "").await;
        assert_eq!(r["linhas"], json!([]), "{}", i["id"]);
    }
    let r = format!("&profissional_id={}", b.casas[1].profissional);
    let (st, _) = b.pede(0, Cargo::Gerencia, "GET", &format!("/relatorios/tipos?{DIA}{r}"), None).await;
    assert_eq!(st, S::NOT_FOUND);
}

async fn rdo(b: &Banca, c: Cargo, dia: &str) -> Value {
    let (st, r) = b.pede(0, c, "GET", &format!("/rdo?dia={dia}"), None).await;
    assert_eq!(st, S::OK, "{r}");
    r
}
fn numero<'a>(r: &'a Value, chave: &str) -> &'a Value {
    r["numeros"].as_array().unwrap().iter().find(|n| n["chave"] == chave).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rdo_diz_o_que_mudou_depois_de_fechar(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    let ontem: String =
        sqlx::query_scalar("select ((now() at time zone 'America/Sao_Paulo')::date - 1)::text")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let c = &b.casas[0];
    let u = c.pessoas[&Cargo::Financeiro].id;
    let l = novo_id();
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, \
           confirmado_por, criado_por) values ($1, $2, 'entrada', 'confirmado', 'Consulta', 45000, 'pix', $3::date, $3::date, \
           now() - interval '1 day', $4, $4)",
    )
    .bind(c.id).bind(l).bind(&ontem).bind(u).execute(&b.dono).await.unwrap();

    // Entre meia-noite e 0h05 ninguém fecha: a prova espera a hora valer mexendo no fuso, não no relógio.
    sqlx::query("update clinicas set fuso = case when (now() at time zone fuso)::time < '00:05' then 'America/Noronha' else fuso end")
        .execute(&b.dono).await.unwrap();
    let mut feitas = HashMap::new();
    assert_eq!(relatorios::fecha_ontem(&b.app, &mut feitas).await.unwrap(), 2, "as duas clínicas");
    assert_eq!(
        relatorios::fecha_ontem(&b.app, &mut HashMap::new()).await.unwrap(),
        0,
        "outro servidor não repete"
    );
    let r = rdo(&b, Cargo::Gerencia, &ontem).await;
    assert!(r["fechado_em"].is_string());
    assert_eq!((&numero(&r, "recebido")["dia"], &r["mudou"]), (&json!(45000), &json!([])));
    assert_eq!(numero(&r, "ocupacao")["dia"], Value::Null, "sem agenda aberta não há ocupação");

    sqlx::query(
        "with l as (update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $2, \
             cancelado_motivo = 'Cobrou duas vezes', versao = versao + 1 where id = $1 returning *) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select clinica_id, gen_random_uuid(), $2, 'estornou', 'lancamento', id, '{\"motivo\": \"Cobrou duas vezes\"}' from l",
    )
    .bind(l).bind(u).execute(&b.dono).await.unwrap();
    let r = rdo(&b, Cargo::Gerencia, &ontem).await;
    assert_eq!(
        r["mudou"],
        json!([{ "chave": "recebido", "nome": "Recebido", "tipo": "dinheiro", "era": 45000, "agora": 0 }])
    );
    assert_eq!(
        (&r["por_quem"][0]["quem"], &r["por_quem"][0]["motivo"]),
        (&json!("Financeiro"), &json!("Cobrou duas vezes"))
    );
    let mexe = sqlx::query("update rdo_fechados set numeros = '{}'").execute(&b.dono).await;
    assert!(mexe.unwrap_err().to_string().contains("não pode ser alterado"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rdo_mostra_o_que_o_cargo_deixa(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let r = rdo(&b, Cargo::Gerencia, "2026-12-07").await;
    assert_eq!(r["fechado_em"], Value::Null);
    assert_eq!((&numero(&r, "marcados")["dia"], &numero(&r, "saiu")["acumulado"]), (&json!(4), &json!(5000)));
    assert_eq!(numero(&r, "a_receber")["dia"], 7000);
    assert_eq!(
        r["tabelas"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["atendimentos", "producao", "recebido"]
    );
    let r = rdo(&b, Cargo::Financeiro, "2026-12-07").await;
    let grupos: Vec<&Value> = r["numeros"].as_array().unwrap().iter().map(|n| &n["grupo"]).collect();
    assert!(!grupos.contains(&&json!("Agenda")) && grupos.contains(&&json!("Dinheiro")));
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem] {
        assert_eq!(b.pede(0, c, "GET", "/rdo", None).await.0, S::FORBIDDEN);
    }
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "GET", "/rdo?dia=2090-01-01", None).await.0,
        S::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rdo_diz_o_mesmo_que_os_relatorios(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    dia_cheio(&b, 1).await;
    // Cinco fichas no dia 7, uma no último segundo dele, uma no dia seguinte e uma no começo do mês.
    for (n, quando) in [
        (5, "2026-12-07 10:00-03"),
        (1, "2026-12-07 23:59:59-03"),
        (1, "2026-12-08 00:00-03"),
        (1, "2026-12-01 09:00-03"),
    ] {
        sqlx::query(
            "insert into pacientes (clinica_id, id, nome, criado_em) \
             select $1, gen_random_uuid(), 'Rosa Lima', $2::timestamptz from generate_series(1, $3)",
        )
        .bind(b.casas[0].id)
        .bind(quando)
        .bind(n)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    let relatorio = async |id: &str, de: &str, ate: &str| {
        let (st, r) =
            b.pede(0, Cargo::Gerencia, "GET", &format!("/relatorios/{id}?de={de}&ate={ate}"), None).await;
        assert_eq!(st, S::OK, "{r}");
        r
    };
    let r = rdo(&b, Cargo::Gerencia, "2026-12-07").await;
    for (chave, id, coluna) in [
        ("marcados", "atendimentos", Some(1)),
        ("recebido", "recebido", Some(2)),
        ("saiu", "saidas", Some(2)),
        ("a_receber", "a_receber", Some(5)),
        ("devolucoes", "devolucoes", None),
        ("novos", "novos", None),
    ] {
        for (campo, de) in [("dia", "2026-12-07"), ("acumulado", "2026-12-01")] {
            let x = relatorio(id, de, "2026-12-07").await;
            let certo = coluna.map_or_else(
                || json!(x["linhas"].as_array().unwrap().len()),
                |i: usize| x["total"][i].clone(),
            );
            assert_eq!(numero(&r, chave)[campo], certo, "{chave}, {campo}");
        }
    }
    assert_eq!((&numero(&r, "novos")["dia"], &numero(&r, "novos")["acumulado"]), (&json!(6), &json!(7)));

    // No dia primeiro, o mês até ali é o próprio dia.
    let r = rdo(&b, Cargo::Gerencia, "2026-12-01").await;
    assert_eq!(numero(&r, "novos")["dia"], 1);
    for n in r["numeros"].as_array().unwrap() {
        assert_eq!(n["dia"], n["acumulado"], "{}", n["chave"]);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn opiniao_tratada_e_nota_sem_nome_para_quem_atende(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let c = &b.casas[0];
    sqlx::query(
        "insert into opinioes (clinica_id, id, compromisso_id, paciente_id, profissional_id, nota, texto, quando) \
         select $1, gen_random_uuid(), id, $2, $3, case when row_number() over (order by inicio) = 1 then 3 else 10 end, 'Demorou', \
           '2026-12-07 15:00-03' from compromissos where situacao = 'finalizado'",
    )
    .bind(c.id).bind(c.paciente).bind(c.profissional).execute(&b.dono).await.unwrap();
    let rota = format!("/opinioes?{DIA}");
    let (st, r) = b.pede(0, Cargo::Gerencia, "GET", &format!("{rota}&abertas=true"), None).await;
    assert_eq!(st, S::OK, "{r}");
    assert_eq!((&r["respostas"], &r["nps"], r["itens"].as_array().unwrap().len()), (&json!(2), &json!(0), 1));
    assert_eq!(
        (&r["itens"][0]["paciente"], &r["itens"][0]["texto"]),
        (&json!("Nair Coelho"), &json!("Demorou"))
    );
    let dela = b.pede(0, Cargo::Profissional, "GET", &rota, None).await.1;
    assert_eq!(
        (&dela["respostas"], &dela["itens"], &dela["so_a_nota"]),
        (&json!(2), &json!([]), &json!(true))
    );
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.0, S::FORBIDDEN);
    let r2 = um(&b, Cargo::Gerencia, "opiniao", "").await;
    assert_eq!(r2["total"], json!(["Total", 2, 1, 0, 1, 0, 2, 10000]));

    let trata = format!("/opinioes/{}/tratar", r["itens"][0]["id"].as_str().unwrap());
    let e = json!({ "versao": 1, "tratamento": "Liguei e pedi desculpas" });
    assert_eq!(b.pede(1, Cargo::Gerencia, "POST", &trata, Some(e.clone())).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Profissional, "POST", &trata, Some(e.clone())).await.0, S::FORBIDDEN);
    b.vai_e_volta(Cargo::Gerencia, "POST", &trata, e.clone()).await;
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", &trata, Some(e)).await.0, S::CONFLICT);
    let nota = sqlx::query("update opinioes set nota = 10").execute(&b.dono).await;
    assert!(nota.unwrap_err().to_string().contains("não pode ser alterada"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn anotacao_do_dia_vai_e_volta(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    let id = novo_id();
    let e = json!({ "id": id, "dia": "2026-12-07", "texto": "Faltou luz das 14 às 15" });
    let anota = |c: Cargo, casa: usize, e: Value| {
        let b = &b;
        async move { b.pede(casa, c, "POST", "/rdo/anotacoes", Some(e)).await }
    };
    assert_eq!(anota(Cargo::Recepcao, 0, e.clone()).await.0, S::FORBIDDEN);
    assert_eq!(anota(Cargo::Financeiro, 0, e.clone()).await.0, S::CREATED);
    assert_eq!(anota(Cargo::Financeiro, 0, e).await.1.as_array().unwrap().len(), 1, "repetir não duplica");
    let futuro = json!({ "dia": "2090-01-01", "texto": "Ainda não" });
    assert_eq!(anota(Cargo::Gerencia, 0, futuro).await.0, S::UNPROCESSABLE_ENTITY);
    let r = rdo(&b, Cargo::Gerencia, "2026-12-07").await;
    assert_eq!(
        (&r["anotacoes"][0]["texto"], &r["anotacoes"][0]["minha"]),
        (&json!("Faltou luz das 14 às 15"), &json!(false))
    );
    let rota = format!("/rdo/anotacoes/{id}");
    let muda = |casa: usize, c: Cargo, tirada: bool| {
        let (b, rota) = (&b, &rota);
        async move { b.pede(casa, c, "PATCH", rota, Some(json!({ "tirada": tirada }))).await }
    };
    assert_eq!(muda(1, Cargo::Gerencia, true).await.0, S::NOT_FOUND, "vizinho");
    assert_eq!(muda(0, Cargo::Gerencia, true).await, (S::OK, json!([])));
    assert_eq!(muda(0, Cargo::Financeiro, false).await.1.as_array().unwrap().len(), 1, "e volta");
    // Escrever, tirar e devolver se desfazem, e quem fez é quem volta no mesmo dia.
    let outra = json!({ "dia": "2026-12-07", "texto": "A máquina do cartão caiu" });
    b.vai_e_volta(Cargo::Financeiro, "POST", "/rdo/anotacoes", outra).await;
    b.vai_e_volta(Cargo::Gerencia, "PATCH", &rota, json!({ "tirada": true })).await;
}

/// Quatro consultas feitas em dezembro: uma da espera, duas depois da mesma mensagem e uma depois de falta; e dois
/// orçamentos fechados, um deles sem ninguém ter ido atrás.
async fn quem_voltou(b: &Banca, n: usize) {
    let c = &b.casas[n];
    let i = [c.id, c.profissional, c.paciente, novo_id(), c.pessoas[&Cargo::Financeiro].id, novo_id()];
    for sql in [
        "insert into pacientes (clinica_id, id, nome) select $1, $6, 'Otto Prado' where num_nonnulls($2::uuid, $3::uuid, $4::uuid, $5::uuid) = 4",
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select $1, $4, 'Consulta', 30 where num_nonnulls($2::uuid, $3::uuid, $5::uuid, $6::uuid) = 4",
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por, criado_em) \
         select $1, gen_random_uuid(), case when p then $3 else $6 end, $2, $4, h::timestamptz, h::timestamptz + interval '30 minutes', s, true, $5, m::timestamptz \
         from (values (true, '2026-12-07 08:00-03', 'finalizado', '2026-12-01 10:00-03'), (true, '2026-12-08 08:00-03', 'finalizado', '2026-12-05 10:00-03'), \
           (true, '2026-12-09 08:00-03', 'finalizado', '2026-12-06 10:00-03'), (false, '2026-12-02 08:00-03', 'faltou', '2026-11-20 10:00-03'), \
           (false, '2026-12-10 08:00-03', 'finalizado', '2026-12-03 10:00-03')) x(p, h, s, m)",
        "insert into espera (clinica_id, id, paciente_id, tipo_id, situacao, compromisso_id, criado_em) \
         select $1, gen_random_uuid(), $3, $4, 'marcado', c.id, '2026-11-30 10:00-03' from compromissos c \
         where c.clinica_id = $1 and c.inicio = '2026-12-07 08:00-03' and num_nonnulls($2::uuid, $5::uuid, $6::uuid) = 3",
        "insert into mensagens (clinica_id, id, paciente_id, texto, situacao, aprovada_por, enviada_em, assunto) \
         select $1, gen_random_uuid(), $3, 'Quer marcar?', 'enviada', $5, '2026-12-04 10:00-03', 'campanha' where num_nonnulls($2::uuid, $4::uuid, $6::uuid) = 3",
        "insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, enviado_em, respondido_em, criado_por) \
         select $1, i, $3, 'Plano', 'fechado', 90000, '2026-12-01 10:00-03', '2026-12-11 10:00-03', $5 \
         from unnest(array[$4::uuid, $6::uuid]) i where $2::uuid is not null",
        "insert into orcamento_contatos (clinica_id, id, orcamento_id, quando, usuario_id, resposta) \
         select $1, gen_random_uuid(), $4, '2026-12-05 10:00-03', $5, 'pensando' where num_nonnulls($2::uuid, $3::uuid, $6::uuid) = 3",
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
           paciente_id, compromisso_id, orcamento_id, criado_por) \
         select $1, gen_random_uuid(), 'entrada', 'confirmado', 'Consulta', v, 'pix', '2026-12-07', '2026-12-07', now(), $5, $3, c, o, $5 \
         from (select 25000, id, null::uuid from compromissos where clinica_id = $1 and inicio = '2026-12-07 08:00-03' \
           union all values (90000, null::uuid, $4::uuid)) x(v, c, o) where num_nonnulls($2::uuid, $6::uuid) = 2",
    ] {
        roda(b, sql, &i).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn retorno_conta_cada_consulta_uma_vez_e_abre_nos_casos(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    quem_voltou(&b, 0).await;
    quem_voltou(&b, 1).await;
    let rota = "/retorno?de=2026-12-01&ate=2026-12-31";
    let (st, r) = b.pede(0, Cargo::Gerencia, "GET", rota, None).await;
    assert_eq!(st, S::OK, "{r}");
    let quantos: Vec<i64> =
        r["grupos"].as_array().unwrap().iter().map(|g| g["quantos"].as_i64().unwrap()).collect();
    // A segunda consulta depois da mesma mensagem não conta, nem o orçamento que ninguém acompanhou.
    assert_eq!(quantos, [1, 1, 1, 0, 1], "{r}");
    assert_eq!(r["total"]["quantos"], 4);
    assert_eq!(r["casos"].as_array().unwrap().len(), 4);
    let ve = b.casas[0].pessoas[&Cargo::Gerencia].id;
    assert!(!ve.is_nil());
    if r["total"]["recebido"].is_i64() {
        assert_eq!(r["total"]["recebido"], 115_000);
        assert_eq!(r["grupos"][0]["recebido"], 25_000);
        assert_eq!(r["grupos"][4]["recebido"], 90_000);
    }
    let (_, vazio) = b.pede(0, Cargo::Gerencia, "GET", "/retorno?de=2026-10-01&ate=2026-10-31", None).await;
    assert_eq!(vazio["total"]["quantos"], 0);
    for c in CARGOS.into_iter().filter(|c| *c != Cargo::Gerencia) {
        let (st, _) = b.pede(0, c, "GET", rota, None).await;
        assert_eq!(st, S::FORBIDDEN, "{c:?}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn relatorio_no_papel(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let todos = b.pede(0, Cargo::Gerencia, "GET", "/relatorios", None).await.1;
    for i in todos["itens"].as_array().unwrap() {
        let r = format!("/relatorios/{}/papel?{DIA}", i["id"].as_str().unwrap());
        let (st, t) = b.papel(0, Cargo::Gerencia, &r).await;
        assert!(st == S::OK && t.contains(i["nome"].as_str().unwrap()), "{r}: {t}");
    }
    let (_, t) = b.papel(0, Cargo::Financeiro, &format!("/relatorios/recebido/papel?{DIA}")).await;
    for tem in ["Cartão de crédito", "R$ 494,00", "O que cada número quer dizer"] {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    let faltas = format!("/relatorios/faltas/papel?{DIA}");
    let antes = b.impressos(0, "relatorio").await;
    assert!(b.papel(0, Cargo::Recepcao, &faltas).await.1.contains("Nair Coelho"));
    assert_eq!(b.impressos(0, "relatorio").await, antes + 1, "papel com gente fica no histórico");
    let recebido = format!("/relatorios/recebido/papel?{DIA}");
    assert_eq!(b.papel(0, Cargo::Recepcao, &recebido).await.0, S::FORBIDDEN);
    assert!(!b.papel(1, Cargo::Gerencia, &faltas).await.1.contains("Nair"), "vizinho não aparece");
    b.papel_do_vizinho(&format!("{faltas}&profissional_id={}", b.casas[0].profissional)).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rdo_no_papel_com_o_que_foi_desfeito(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let hoje: String = sqlx::query_scalar("select (now() at time zone 'America/Sao_Paulo')::date::text")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    for casa in &b.casas {
        sqlx::query(
            "insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, quando, detalhe) \
             values ($1, $2, $3, 'cancelou', 'caixa', $2, now(), jsonb_build_object('motivo', 'Cobrou duas vezes ' || $4::text))",
        )
        .bind(casa.id).bind(novo_id()).bind(casa.pessoas[&Cargo::Financeiro].id).bind(casa.slug)
        .execute(&b.dono).await.unwrap();
    }
    let e = json!({ "dia": hoje, "texto": "Faltou luz das 14 às 15" });
    assert_eq!(b.pede(0, Cargo::Financeiro, "POST", "/rdo/anotacoes", Some(e)).await.0, S::CREATED);
    let tela = rdo(&b, Cargo::Gerencia, &hoje).await;
    assert_eq!(tela["desfeito"].as_array().unwrap().len(), 1, "{tela}");
    let rota = format!("/rdo/{hoje}/papel");
    let (st, t) = b.papel(0, Cargo::Gerencia, &rota).await;
    assert_eq!(st, S::OK, "{t}");
    for tem in [
        "Relatório do dia",
        "Desfeito no dia",
        "Dinheiro cancelado",
        "Cobrou duas vezes lumiar",
        "Faltou luz das 14 às 15",
    ] {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    assert!(!t.contains("aroeira"), "{t}");
    let (_, t) = b.papel(0, Cargo::Gerencia, "/rdo/2026-12-07/papel").await;
    assert!(t.contains("R$ 500,00") && !t.contains("Dinheiro cancelado"), "{t}");
    assert_eq!(b.papel(0, Cargo::Recepcao, &rota).await.0, S::FORBIDDEN);
    assert_eq!(b.papel(0, Cargo::Gerencia, "/rdo/2090-01-01/papel").await.0, S::UNPROCESSABLE_ENTITY);
    let (_, t) = b.papel(1, Cargo::Gerencia, &rota).await;
    assert!(!t.contains("Faltou luz") && !t.contains("lumiar"), "{t}");
}

/// Uma nota ruim em oito dá 12,5 abaixo de zero: a linha, o total e a tela das opiniões arredondam para o mesmo lado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_nota_da_linha_e_a_do_total(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let c = &b.casas[0];
    sqlx::query(
        "with um as (select * from compromissos where situacao = 'finalizado' order by inicio limit 1), \
         novos as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
             select clinica_id, gen_random_uuid(), paciente_id, profissional_id, tipo_id, inicio - n * interval '1 day', \
               fim - n * interval '1 day', situacao, criado_por from um, generate_series(30, 37) n returning id, inicio) \
         insert into opinioes (clinica_id, id, compromisso_id, paciente_id, profissional_id, nota, quando) \
         select $1, gen_random_uuid(), id, $2, $3, case when row_number() over (order by inicio) = 1 then 3 else 8 end, \
           '2026-12-07 15:00-03' from novos",
    )
    .bind(c.id)
    .bind(c.paciente)
    .bind(c.profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    let r = um(&b, Cargo::Gerencia, "opiniao", "").await;
    let tela = b.pede(0, Cargo::Gerencia, "GET", &format!("/opinioes?{DIA}"), None).await.1;
    assert_eq!((&r["linhas"][0][5], &r["total"][5], &tela["nps"]), (&json!(-12), &json!(-12), &json!(-12)));
}

/// A ocupação do mês é uma conta só: a Direção e o relatório de atendimentos dão o mesmo número, no total e por pessoa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn direcao_e_relatorios_dizem_a_mesma_ocupacao(dono: PgPool) {
    let b = Banca::nova(dono, relatorios::rotas().merge(financeiro::rotas())).await;
    dia_cheio(&b, 0).await;
    let c = &b.casas[0];
    let u = c.pessoas[&Cargo::Financeiro].id;
    // Novembro inteiro: uma segunda com encaixe fora da hora e um domingo, quando ninguém abriu a agenda.
    // E, neste mês, um horário de hoje, que ainda não acabou.
    let marca = "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
        select $1, gen_random_uuid(), $2, $3, (select id from tipos_atendimento where clinica_id = $1), h, h + interval '50 minutes', \
          s, true, $4 from (values ('2026-11-09 08:00-03'::timestamptz, 'finalizado'), ('2026-11-09 19:00-03', 'finalizado'), \
            ('2026-11-15 09:00-03', 'finalizado'), ('2026-11-16 08:00-03', 'faltou'), \
            (now() + interval '1 minute', 'marcado')) x(h, s)";
    roda(&b, marca, &[c.id, c.paciente, c.profissional, u]).await;
    let (hoje, mes): (String, String) = sqlx::query_as(
        "select to_char(now() at time zone fuso, 'YYYY-MM-DD'), to_char(now() at time zone fuso, 'YYYY-MM') from clinicas where id = $1",
    )
    .bind(c.id)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    let de_hoje = (format!("{mes}-01"), hoje, mes.clone());
    for (de, ate, mes) in [("2026-11-01".into(), "2026-11-30".into(), "2026-11".into()), de_hoje] {
        let (_, d) = b.pede(0, Cargo::Gerencia, "GET", &format!("/direcao?mes={mes}"), None).await;
        let (_, r) = b
            .pede(0, Cargo::Gerencia, "GET", &format!("/relatorios/atendimentos?de={de}&ate={ate}"), None)
            .await;
        let (a, t) = (&d["agenda"], &r["total"]);
        // No dia 1 a Direção ainda não tem dia fechado, e o relatório só tem o de hoje.
        if de == ate {
            continue;
        }
        let zero = |v: &Value| v.as_i64().unwrap_or(0);
        assert_eq!(
            (zero(&a["ocupadas_min"]), zero(&a["abertas_min"]), zero(&a["ocupacao"])),
            (zero(&t[8]), zero(&t[9]), zero(&t[10])),
            "{mes}: {a} e {t}"
        );
        if mes == "2026-11" {
            // Cinco segundas de 4 horas; duas vezes 50 minutos na segunda, e o domingo e a falta de fora.
            assert_eq!((&t[8], &t[9], &t[10]), (&json!(100), &json!(1200), &json!(833)));
            assert_eq!(a["profissionais"][0]["ocupacao"], r["linhas"][0][10]);
        }
    }
}

/// A folha que se assina conta como devolução só o dinheiro que voltou para quem pagou. Despesa cancelada não é devolução.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolucao_e_o_que_voltou_para_quem_pagou(dono: PgPool) {
    let b = Banca::com_motor(dono, relatorios::rotas(), relatorios::area()).await;
    dia_cheio(&b, 0).await;
    let c = &b.casas[0];
    sqlx::query(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
           paciente_id, criado_por, cancelado_em, cancelado_por, cancelado_motivo, estorno_de) \
         select $1, gen_random_uuid(), 'saida', s, d, g, v, 'pix', '2026-12-07', '2026-12-07', '2026-12-07 11:00-03', $2, p, $2, \
           case when s = 'cancelado' then '2026-12-07 12:00-03'::timestamptz end, case when s = 'cancelado' then $2 end, \
           case when s = 'cancelado' then 'Conta errada' end, \
           case when p is not null then (select id from lancamentos where clinica_id = $1 and valor = 30000) end \
         from (values ('confirmado', 'Devolução: Consulta', 'devolucoes', 4000, $3::uuid), ('cancelado', 'Luz', 'outros', 9000, null)) x(s, d, g, v, p)",
    )
    .bind(c.id)
    .bind(c.pessoas[&Cargo::Financeiro].id)
    .bind(c.paciente)
    .execute(&b.dono)
    .await
    .unwrap();
    let r = rdo(&b, Cargo::Financeiro, "2026-12-07").await;
    assert_eq!(
        (&numero(&r, "devolucoes")["dia"], &numero(&r, "devolvido")["dia"]),
        (&json!(1), &json!(4000))
    );
}

/// O convênio pagou 100 de 140: o que ele recusou é glosa, e não dinheiro que entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_o_convenio_pagou_a_menos_e_glosa(dono: PgPool) {
    let b = Banca::nova(dono, relatorios::rotas()).await;
    let c = &b.casas[0];
    let i = [c.id, c.profissional, c.paciente, novo_id(), c.pessoas[&Cargo::Financeiro].id];
    for sql in [
        "insert into convenios (clinica_id, id, nome) select $1, $4, 'Cedro' where $2::uuid is not null and $3::uuid is not null and $5::uuid is not null",
        "insert into procedimentos (clinica_id, id, nome, preco) select $1, $4, 'Consulta', 14000 where $2::uuid is not null and $3::uuid is not null and $5::uuid is not null",
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, criado_por) \
         select $1, $4, 'entrada', 'confirmado', 'Consulta', 10000, 'pix', '2026-12-07', '2026-12-07', now(), $5, $3, $5 where $2::uuid is not null",
        "insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, lancamento_id, dia, valor, desconto, abatido, situacao, recebido_em) \
         select $1, $4, $2, $3, $4, $4, $4, '2026-12-07', 14000, 4000, 4000, 'recebido', '2026-12-07' where $5::uuid is not null",
        "insert into glosas (clinica_id, id, convenio_id, paciente_id, producao_id, motivo, valor, soube_em, criada_por) \
         select $1, $4, $4, $3, $4, 'pagou_menos', 4000, '2026-12-07', $5 where $2::uuid is not null",
    ] {
        roda(&b, sql, &i).await;
    }
    let r = um(&b, Cargo::Gerencia, "producao", "").await;
    assert_eq!(
        r["total"].as_array().unwrap()[3..],
        [json!(14000), json!(10000), json!(0), json!(4000)],
        "{r}"
    );
    let r = um(&b, Cargo::Gerencia, "convenios", "").await;
    assert_eq!(
        r["linhas"][0].as_array().unwrap()[..6],
        [json!("Cedro"), json!(1), json!(14000), json!(10000), json!(4000), json!(2857)],
        "{r}"
    );
}
