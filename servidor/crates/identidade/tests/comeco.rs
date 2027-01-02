#![allow(clippy::unwrap_used)]
//! Os primeiros dias vistos por dentro: as três respostas, o que aconteceu de verdade e o que cada um dispensou.
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{
    Cargo::{Gerencia, Profissional, Recepcao},
    sessao::novo_token,
};
use serde_json::{Value, json};
use sqlx::PgPool;

const AQUI: &str = "/primeiros-passos";

async fn banca(dono: PgPool) -> Banca {
    Banca::com_motor(dono, identidade::rotas(), identidade::area()).await
}
async fn roda(b: &Banca, sql: &str) {
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&b.dono).await.unwrap();
}
/// Com contrato, a clínica abriu há `dias`.
async fn abriu(b: &Banca, n: usize, dias: i32) {
    let c = b.casas[n].id;
    roda(
        b,
        &format!(
            "insert into contratos (clinica_id, plano_id, responsavel, desde) values ('{c}', 'clinica', 'Lia', \
               (now() at time zone 'America/Sao_Paulo')::date - {dias}) on conflict do nothing; \
             update primeiros_passos set aberta_em = now() - interval '{dias} days' where clinica_id = '{c}'"
        ),
    )
    .await;
}
fn respostas(com: &str, recebe: &str, vem: &str) -> Option<Value> {
    Some(json!({ "com": com, "recebe": recebe, "vem": vem }))
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn as_tres_respostas_ficam_na_clinica_e_so_a_gerencia_responde(dono: PgPool) {
    let b = banca(dono).await;
    assert_eq!(
        b.pede(0, Gerencia, "GET", AQUI, None).await,
        (S::OK, json!({ "recebe": null, "acabou": true, "comecou": false })),
        "sem contrato não há chegada"
    );
    abriu(&b, 0, 0).await;
    abriu(&b, 1, 0).await;
    let v = b.pede(0, Gerencia, "GET", AQUI, None).await.1;
    assert_eq!(
        (&v["respondido"], &v["dia"], &v["fatos"]["marcou"]),
        (&json!(false), &json!(0), &json!(false)),
        "{v}"
    );

    for quem in [Recepcao, Profissional] {
        let (st, _) = b.pede(0, quem, "PUT", AQUI, respostas("equipe", "os_dois", "agora")).await;
        assert_eq!(st, S::FORBIDDEN);
    }
    for torta in [("todos", "os_dois", "agora"), ("equipe", "fiado", "agora"), ("equipe", "os_dois", "lua")] {
        let (st, v) = b.pede(0, Gerencia, "PUT", AQUI, respostas(torta.0, torta.1, torta.2)).await;
        assert_eq!((st, &v["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("resposta_desconhecida")));
    }
    let (st, v) = b.pede(0, Gerencia, "PUT", AQUI, respostas("secretaria", "convenio", "sistema")).await;
    assert_eq!(st, S::NO_CONTENT, "{v}");
    let v = b.pede(0, Recepcao, "GET", AQUI, None).await.1;
    assert_eq!(
        (&v["com"], &v["recebe"], &v["vem"]),
        (&json!("secretaria"), &json!("convenio"), &json!("sistema"))
    );
    let v = b.pede(1, Gerencia, "GET", AQUI, None).await.1;
    assert_eq!((&v["com"], &v["respondido"]), (&Value::Null, &json!(false)), "a vizinha não muda: {v}");
    let (st, _) = b.pede_com("aroeira", Some(&b.casas[0].pessoas[&Gerencia].token), "GET", AQUI, None).await;
    assert_eq!(st, S::UNAUTHORIZED, "a sessão de uma não abre a outra");

    // Quem diz com quem trabalha é a pessoa: "só eu" num plano maior vale, e chamar alguém depois também.
    let c = b.casas[0].id;
    roda(&b, &format!("insert into clinica_areas (clinica_id, areas, jeito) values ('{c}', '{{medica}}', 'equipe') on conflict (clinica_id) do update set jeito = 'equipe'; \
        update usuarios set ativo = false where clinica_id = '{c}' and cargo <> 'Gerencia'")).await;
    let jeito = async || {
        sqlx::query_scalar::<_, String>("select jeito from clinica_areas where clinica_id = $1")
            .bind(c)
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    for (com, fica) in [("sozinho", "sozinho"), ("secretaria", "equipe"), ("sozinho", "sozinho")] {
        let (st, v) = b.pede(0, Gerencia, "PUT", AQUI, respostas(com, "particular", "agora")).await;
        assert_eq!((st, &*jeito().await), (S::NO_CONTENT, fica), "{com}: {v}");
    }
    // No plano de uma pessoa não cabe equipe.
    roda(&b, &format!("update contratos set plano_id = 'essencial' where clinica_id = '{c}'")).await;
    let (_, v) = b.pede(0, Gerencia, "PUT", AQUI, respostas("equipe", "particular", "agora")).await;
    assert_eq!(v["erro"]["codigo"], "so_uma_pessoa");
}

/// Quem ainda não pagou adianta as respostas, e nada além delas aparece.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn responde_antes_de_pagar(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.casas[0].id;
    roda(&b, &format!("insert into contratos (clinica_id, plano_id, responsavel, situacao, aviso, a_pagar, por_cobranca) \
        values ('{c}', 'clinica', 'Lia', 'suspensa', 'Falta o primeiro pagamento.', true, true)")).await;
    b.app.esquece(c).await;
    let (st, v) = b.pede(0, Gerencia, "PUT", AQUI, respostas("equipe", "os_dois", "agora")).await;
    assert_eq!(st, S::NO_CONTENT, "{v}");
    let v = b.pede(0, Gerencia, "GET", AQUI, None).await.1;
    assert_eq!((&v["respondido"], &v["dia"], &v["fatos"]), (&json!(true), &Value::Null, &Value::Null), "{v}");
    // O resto continua parado.
    assert_eq!(
        b.pede(0, Gerencia, "POST", "/primeiros-passos/visto", Some(json!({ "dica": "pin" }))).await.0,
        S::CONFLICT
    );

    roda(
        &b,
        &format!(
            "update contratos set a_pagar = false, situacao = 'ativa', aviso = null where clinica_id = '{c}'"
        ),
    )
    .await;
    b.app.esquece(c).await;
    let v = b.pede(0, Gerencia, "GET", AQUI, None).await.1;
    assert_eq!(
        (&v["dia"], &v["recebe"]),
        (&json!(0), &json!("os_dois")),
        "o pagamento abre a porta e as respostas ficam: {v}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_cartao_dispensado_nao_volta_e_e_de_cada_um(dono: PgPool) {
    let b = banca(dono).await;
    abriu(&b, 0, 2).await;
    abriu(&b, 1, 2).await;
    let vi = async |n, quem, dica: &str| {
        b.pede(n, quem, "POST", "/primeiros-passos/visto", Some(json!({ "dica": dica }))).await
    };
    for _ in 0..2 {
        assert_eq!(vi(0, Recepcao, "ensaio").await.0, S::NO_CONTENT, "duas vezes é o mesmo");
    }
    assert_eq!(vi(0, Recepcao, "qualquer").await.1["erro"]["codigo"], "dica_desconhecida");
    let vistos = async |n, quem| b.pede(n, quem, "GET", AQUI, None).await.1["vistos"].clone();
    assert_eq!(vistos(0, Recepcao).await, json!(["ensaio"]));
    assert_eq!(vistos(0, Gerencia).await, json!([]), "a de um não some com a do outro");
    assert_eq!(vistos(1, Recepcao).await, json!([]), "nem com a da vizinha");
}

/// Os números do dia 7 são só da gerência, só desta clínica, e o dinheiro só para quem já vê o dinheiro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_marcos_contam_so_a_propria_clinica_e_so_para_a_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    let (k, u) = (&b.casas[0], b.casas[0].pessoas[&Gerencia].id);
    for n in 0..2 {
        abriu(&b, n, 8).await;
    }
    roda(&b, &format!(
        "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por) \
         values ('{}', gen_random_uuid(), 'entrada', 'confirmado', 'Consulta', 35000, 'pix', current_date, current_date, now(), '{u}', '{u}')", k.id)).await;
    let v = b.pede(0, Gerencia, "GET", AQUI, None).await.1;
    assert_eq!(
        (&v["marco"]["dia"], &v["marco"]["recebido"], &v["marco"]["pacientes"]),
        (&json!(7), &json!(35000), &json!(1)),
        "{v}"
    );
    for quem in [Recepcao, Profissional] {
        assert_eq!(b.pede(0, quem, "GET", AQUI, None).await.1["marco"], Value::Null);
    }
    assert_eq!(b.pede(1, Gerencia, "GET", AQUI, None).await.1["marco"]["recebido"], 0, "nada da vizinha");
    // O dia conta do jeito certo, e a chegada tem fim.
    for (dias, marco) in [(6, Value::Null), (14, json!(14)), (30, json!(30)), (44, json!(30))] {
        abriu(&b, 0, dias).await;
        assert_eq!(b.pede(0, Gerencia, "GET", AQUI, None).await.1["marco"]["dia"], marco, "dia {dias}");
    }
    abriu(&b, 0, 45).await;
    assert_eq!(
        b.pede(0, Gerencia, "GET", AQUI, None).await.1,
        json!({ "recebe": null, "acabou": true, "comecou": false }),
        "depois do dia 45 não há mais nada"
    );
    // Só uma resposta continua valendo: quem disse particular segue sem convênio no menu.
    abriu(&b, 0, 1).await;
    assert_eq!(
        b.pede(0, Gerencia, "PUT", AQUI, respostas("equipe", "particular", "agora")).await.0,
        S::NO_CONTENT
    );
    abriu(&b, 0, 45).await;
    assert_eq!(
        b.pede(0, Gerencia, "GET", AQUI, None).await.1,
        json!({ "recebe": "particular", "acabou": true, "comecou": false })
    );
}

/// O link do pé da carta para as cartas daquela clínica, sem sessão, e de nenhuma outra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_link_da_carta_para_so_as_cartas_daquela_clinica(dono: PgPool) {
    let b = banca(dono).await;
    for n in 0..2 {
        abriu(&b, n, 1).await;
    }
    let (segredo, resumo) = novo_token().unwrap();
    sqlx::query("insert into cartas_links (clinica_id, resumo) values ($1, $2)")
        .bind(b.casas[0].id)
        .bind(resumo.as_slice())
        .execute(&b.dono)
        .await
        .unwrap();
    let para = async |slug: &str, token: &str| {
        b.pede_com(slug, None, "POST", "/cartas/parar", Some(json!({ "token": token }))).await
    };
    for (slug, token) in [("aroeira", segredo.as_str()), ("lumiar", "curto"), ("lumiar", &"0".repeat(64))] {
        assert_eq!(para(slug, token).await.1["erro"]["codigo"], "link_vencido", "{slug}");
    }
    assert_eq!(para("lumiar", &segredo).await.0, S::NO_CONTENT);
    assert_eq!(para("lumiar", &segredo).await.0, S::NO_CONTENT, "tocar de novo não dá erro");
    let querem: Vec<bool> = sqlx::query_scalar(
        "select p.cartas from primeiros_passos p join clinicas c on c.id = p.clinica_id order by c.slug",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(querem, [true, false], "a vizinha continua recebendo");
}

/// Quem atende com CPF tem documento, e o papel dela está completo com o endereço.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cpf_de_quem_atende_sozinho_completa_o_papel(dono: PgPool) {
    let b = banca(dono).await;
    abriu(&b, 0, 1).await;
    let c = b.casas[0].id;
    let completo = async || b.pede(0, Gerencia, "GET", AQUI, None).await.1["fatos"]["papel_completo"].clone();
    roda(&b, &format!("update clinicas set endereco = 'Rua das Acácias, 120', cnpj = null where id = '{c}'"))
        .await;
    assert_eq!(completo().await, json!(false), "sem documento nenhum, falta");
    roda(
        &b,
        &format!(
            "insert into clinica_ficha (clinica_id, cpf) values ('{c}', '52998224725') \
             on conflict (clinica_id) do update set cpf = excluded.cpf"
        ),
    )
    .await;
    assert_eq!(completo().await, json!(true));
    roda(&b, &format!("update clinicas set endereco = '  ' where id = '{c}'")).await;
    assert_eq!(completo().await, json!(false), "sem endereço, falta");
}

/// A primeira consulta por convênio deixa uma guia esperando, e isto se diz até a clínica tratar de uma.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_primeira_guia_aparece_ate_ser_digitada_e_so_na_propria_clinica(dono: PgPool) {
    let b = banca(dono).await;
    for n in 0..2 {
        abriu(&b, n, 2).await;
    }
    let guia_de = async |n, quem| b.pede(n, quem, "GET", AQUI, None).await.1["fatos"]["guia_de"].clone();
    assert_eq!(guia_de(0, Gerencia).await, Value::Null);
    let k = &b.casas[0];
    let (c, u) = (k.id, k.pessoas[&Gerencia].id);
    roda(&b, &format!(
        "insert into convenios (clinica_id, id, nome) values ('{c}', '0192a000-0000-7000-8000-0000000000c1', 'Saúde Serrana'); \
         insert into procedimentos (clinica_id, id, nome, preco) values ('{c}', '0192a000-0000-7000-8000-0000000000e1', 'Consulta', 12000); \
         insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, dia, valor) \
           select '{c}', '0192a000-0000-7000-8000-0000000000d1', (select id from profissionais where clinica_id = '{c}' limit 1), \
             (select id from pacientes where clinica_id = '{c}' limit 1), '0192a000-0000-7000-8000-0000000000e1', \
             '0192a000-0000-7000-8000-0000000000c1', current_date, 12000")).await;
    assert_eq!(guia_de(0, Gerencia).await, json!("0192a000-0000-7000-8000-0000000000c1"));
    let ha = async |n, quem| b.pede(n, quem, "GET", AQUI, None).await.1["fatos"]["guia_ha"].clone();
    roda(&b, "update producao set dia = (now() at time zone 'America/Sao_Paulo')::date - 9").await;
    assert_eq!(ha(0, Gerencia).await, json!(9), "há quantos dias a mais antiga espera");
    assert_eq!((ha(0, Profissional).await, ha(1, Gerencia).await), (Value::Null, Value::Null));
    assert_eq!(guia_de(0, Profissional).await, Value::Null, "quem não vê guia não ouve dela");
    assert_eq!(guia_de(1, Gerencia).await, Value::Null, "a da vizinha não conta");
    assert_eq!(
        b.pede(0, Gerencia, "POST", "/primeiros-passos/visto", Some(json!({ "dica": "guia" }))).await.0,
        S::NO_CONTENT
    );
    roda(
        &b,
        &format!(
            "insert into guias (clinica_id, id, producao_id, digitada_em, digitada_por) \
           values ('{c}', gen_random_uuid(), '0192a000-0000-7000-8000-0000000000d1', now(), '{u}')"
        ),
    )
    .await;
    assert_eq!(guia_de(0, Gerencia).await, Value::Null, "tratou de uma, já sabe");
}

/// O "Primeiro dia" acaba pelo que aconteceu na clínica, para todos os aparelhos ao mesmo tempo, e não volta com a data.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_primeiro_dia_acaba_pelo_que_a_clinica_fez(dono: PgPool) {
    let b = banca(dono).await;
    let comecou = async |n, quem| b.pede(n, quem, "GET", AQUI, None).await.1["comecou"].clone();
    // Clínica de antes da chegada, sem nada marcado: ainda é o começo dela.
    assert_eq!(comecou(0, Gerencia).await, json!(false));
    abriu(&b, 0, 30).await;
    assert_eq!(comecou(0, Gerencia).await, json!(false), "a data não conta");
    let c = &b.casas[0];
    sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id, situacao, texto, encerrado_em, encerrado_por, resumo_hash) values ($1, gen_random_uuid(), $2, $3, 'encerrado', 'x', now(), $4, '\\x00')")
        .bind(c.id)
        .bind(c.paciente)
        .bind(c.profissional)
        .bind(c.pessoas[&Profissional].id)
        .execute(&b.dono)
        .await
        .unwrap();
    for quem in [Gerencia, Recepcao, Profissional] {
        assert_eq!(comecou(0, quem).await, json!(true), "atendeu sem marcar também é ter começado");
    }
    assert_eq!(b.pede(0, Gerencia, "GET", AQUI, None).await.1["fatos"]["marcou"], true);
    abriu(&b, 0, 60).await;
    assert_eq!(comecou(0, Gerencia).await, json!(true), "e continua dito depois do dia 45");
    assert_eq!(comecou(1, Gerencia).await, json!(false), "nada da vizinha");
}
