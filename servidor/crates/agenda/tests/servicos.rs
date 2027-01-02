//! Serviço com especialidade, preço de quem atende e quem paga o horário.
#![allow(clippy::unwrap_used)]
mod comum;

use axum::http::StatusCode;
use comum::{DEZ, Palco, codigo, com, palco};
use nucleo::{
    Cargo::{self, Enfermagem, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn convenio(p: &Palco, casa: usize, nome: &str) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into convenios (clinica_id, id, nome) values ($1, $2, $3)")
        .bind(p.b.casas[casa].id)
        .bind(id)
        .bind(nome)
        .execute(&p.b.dono)
        .await
        .unwrap();
    id
}

async fn guarda(p: &Palco, casa: usize, quem: Cargo, id: Uuid, ficha: Value) -> (StatusCode, Value) {
    p.b.pede(casa, quem, "PUT", &format!("/agenda/tipos/{id}"), Some(ficha)).await
}

/// Consulta de gastro: 450 reais, 520 com o Davi. Também entra na tabela.
async fn gastro(p: &Palco) -> (Uuid, Value) {
    let id = novo_id();
    let ficha = json!({ "versao": 0, "nome": "Consulta de gastro", "duracao_min": 40, "preco": 45_000, "ordem": 2,
        "especialidade": " Gastroenterologia ", "na_tabela": true,
        "profissionais": [{ "id": p.b.casas[0].profissional }, { "id": p.davi, "preco": 52_000 }] });
    let (st, v) = guarda(p, 0, Gerencia, id, ficha).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    (id, v)
}

fn do_tipo(v: &Value, id: Uuid) -> Value {
    v["itens"].as_array().unwrap().iter().find(|t| t["tipo_id"] == json!(id)).cloned().unwrap_or(Value::Null)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_servico_nasce_com_especialidade_e_entra_na_tabela(dono: PgPool) {
    let p = palco(dono).await;
    let (id, v) = gastro(&p).await;
    assert_eq!(v["especialidade"], "Gastroenterologia");
    // Na tabela com o mesmo nome e preço: é dela que saem repasse, orçamento e convênio.
    let tabela: (Uuid, String, i64) =
        sqlx::query_as("select id, nome, preco from procedimentos").fetch_one(&p.b.dono).await.unwrap();
    assert_eq!(
        (json!(tabela.0), tabela.1.as_str(), tabela.2),
        (v["procedimento_id"].clone(), "Consulta de gastro", 45_000)
    );
    // A grade diz a especialidade, e nunca o preço: a resposta é a mesma para todo cargo.
    let dia = p.b.pede(0, Enfermagem, "GET", "/agenda?de=2026-12-21&ate=2026-12-21", None).await.1;
    let t = dia["tipos"].as_array().unwrap().iter().find(|t| t["id"] == json!(id)).unwrap().clone();
    assert_eq!((&t["especialidade"], t.get("preco")), (&json!("Gastroenterologia"), None));

    // Tela antiga não manda o campo e nada se perde. Vazio tira, e desfazer devolve.
    let ficha = |v: &Value, mais: Value| {
        com(
            json!({ "versao": v["versao"], "nome": "Consulta de gastro", "duracao_min": 40, "preco": 45_000 }),
            mais,
        )
    };
    let (_, v) = guarda(&p, 0, Gerencia, id, ficha(&v, json!({}))).await;
    assert_eq!(v["especialidade"], "Gastroenterologia");
    let rota = format!("/agenda/tipos/{id}");
    let (sem, previa) =
        p.b.vai_e_volta(Gerencia, "PUT", &rota, ficha(&v, json!({ "especialidade": "  " }))).await;
    assert_eq!(sem["especialidade"], Value::Null);
    assert!(previa["volta"][0].as_str().unwrap().contains("especialidade"), "{previa}");

    // Já existe na tabela: não nasce outro.
    let nova = json!({ "versao": 0, "nome": "consulta de gastro ", "duracao_min": 20, "preco": 1, "na_tabela": true });
    assert_eq!(guarda(&p, 0, Gerencia, novo_id(), nova).await.0, StatusCode::OK);
    let n: i64 = sqlx::query_scalar("select count(*) from procedimentos").fetch_one(&p.b.dono).await.unwrap();
    assert_eq!(n, 1);
    // Quem marca não cria serviço, e a vizinha não mexe neste.
    let nova = json!({ "versao": 0, "nome": "Outro", "duracao_min": 20 });
    assert_eq!(guarda(&p, 0, Recepcao, novo_id(), nova).await.0, StatusCode::FORBIDDEN);
    assert_ne!(
        guarda(&p, 1, Gerencia, id, ficha(&v, json!({ "especialidade": "Outra" }))).await.0,
        StatusCode::OK
    );
}

/// A clínica nova recebe os tipos prontos, sem preço. O preço que o dono põe depois também vai para a tabela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_preco_posto_depois_tambem_entra_na_tabela(dono: PgPool) {
    let p = palco(dono).await;
    let id = novo_id();
    let ficha = |v: i64, preco: Value, nome: &str| json!({ "versao": v, "nome": nome, "duracao_min": 30, "preco": preco, "na_tabela": true });
    let (st, v) = guarda(&p, 0, Gerencia, id, ficha(0, Value::Null, "Procedimento")).await;
    assert_eq!(
        (st, &v["procedimento_id"]),
        (StatusCode::OK, &Value::Null),
        "sem preço não há o que pôr: {v}"
    );
    let versao = v["versao"].as_i64().unwrap();
    let rota = format!("/agenda/tipos/{id}");
    p.b.vai_e_volta(Gerencia, "PUT", &rota, ficha(versao, json!(60_000), "Procedimento")).await;
    let v = p.b.pede(0, Gerencia, "GET", "/agenda/catalogo", None).await.1;
    let versao = v["tipos"].as_array().unwrap().iter().find(|t| t["id"] == json!(id)).unwrap()["versao"]
        .as_i64()
        .unwrap();
    let (st, v) = guarda(&p, 0, Gerencia, id, ficha(versao, json!(60_000), "Procedimento")).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let tabela: (Uuid, i64, bool) =
        sqlx::query_as("select id, preco, ativo from procedimentos where nome = 'Procedimento'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    assert_eq!((json!(tabela.0), tabela.1, tabela.2), (v["procedimento_id"].clone(), 60_000, true));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_preco_e_de_quem_atende_e_de_quem_paga(dono: PgPool) {
    let p = palco(dono).await;
    let (id, tipo) = gastro(&p).await;
    let (cedro, longe) = (convenio(&p, 0, "Cedro").await, convenio(&p, 1, "Lavanda").await);
    sqlx::query(
        "insert into convenio_precos (clinica_id, id, convenio_id, procedimento_id, preco, de, criado_por) \
                 values ($1, $2, $3, $4, 21000, '2026-01-01', $6), ($1, $5, $3, $4, 23000, '2027-01-01', $6)",
    )
    .bind(p.b.casas[0].id)
    .bind(novo_id())
    .bind(cedro)
    .bind(tipo["procedimento_id"].as_str().unwrap().parse::<Uuid>().unwrap())
    .bind(novo_id())
    .bind(p.b.casas[0].pessoas[&Gerencia].id)
    .execute(&p.b.dono)
    .await
    .unwrap();
    let ve = async |casa, quem, fim: String| {
        p.b.pede(casa, quem, "GET", &format!("/agenda/precos{fim}"), None).await
    };

    let (st, v) = ve(0, Recepcao, String::new()).await;
    assert_eq!((st, &v["convenio"]), (StatusCode::OK, &Value::Null), "{v}");
    let davi = p.davi.to_string();
    assert_eq!(
        do_tipo(&v, id),
        json!({ "tipo_id": id, "procedimento_id": tipo["procedimento_id"], "preco": 45_000, "nao_paga": false, "combinado": false, "pessoas": { davi: 52_000 } })
    );
    assert_eq!(do_tipo(&v, p.tipos[0])["preco"], Value::Null, "sem preço é sem preço, e não de graça");

    // Com convênio, o combinado no dia, igual com qualquer pessoa.
    let de = |c: Uuid, dia: &str| format!("?convenio_id={c}&dia={dia}");
    let v = ve(0, Gerencia, de(cedro, "2026-12-21")).await.1;
    assert_eq!(
        (&v["convenio"], do_tipo(&v, id)),
        (
            &json!("Cedro"),
            json!({ "tipo_id": id, "procedimento_id": tipo["procedimento_id"], "preco": 21_000, "nao_paga": false, "combinado": true, "pessoas": {} })
        )
    );
    assert_eq!(do_tipo(&ve(0, Gerencia, de(cedro, "2027-02-01")).await.1, id)["preco"], 23_000);
    // Zero é "falta o valor": o preço do particular não entra no lugar. Vazio é a clínica dizendo que ele paga o da tabela.
    for (grava, espera) in [(Some(0_i64), Value::Null), (None, json!(45_000))] {
        sqlx::query("update convenio_precos set preco = $2 where convenio_id = $1 and de = '2027-01-01'")
            .bind(cedro)
            .bind(grava)
            .execute(&p.b.dono)
            .await
            .unwrap();
        let v = do_tipo(&ve(0, Gerencia, de(cedro, "2027-02-01")).await.1, id);
        assert_eq!((&v["preco"], &v["combinado"]), (&espera, &json!(false)), "{grava:?}");
    }
    // Convênio que nunca teve valor nenhum é a mesma falta.
    sqlx::query("delete from convenio_precos where convenio_id = $1")
        .bind(cedro)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let v = do_tipo(&ve(0, Gerencia, de(cedro, "2027-02-01")).await.1, id);
    assert_eq!((&v["preco"], &v["combinado"]), (&Value::Null, &json!(false)));
    sqlx::query("update tipos_atendimento set fora_do_convenio = true where id = $1")
        .bind(id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    let v = do_tipo(&ve(0, Gerencia, de(cedro, "2026-12-21")).await.1, id);
    assert_eq!((&v["preco"], &v["nao_paga"]), (&Value::Null, &json!(true)));

    // Preço só para quem vê dinheiro. O convênio e os serviços da vizinha não existem aqui.
    for quem in [Enfermagem, Profissional] {
        assert_eq!(ve(0, quem, String::new()).await.0, StatusCode::FORBIDDEN);
    }
    assert_eq!(ve(0, Gerencia, de(longe, "2026-12-21")).await.0, StatusCode::NOT_FOUND);
    assert_eq!(do_tipo(&ve(1, Gerencia, String::new()).await.1, id), Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn particular_desta_vez_nao_e_o_da_ficha(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let (cedro, longe) = (convenio(&p, 0, "Cedro").await, convenio(&p, 1, "Lavanda").await);
    let quem = format!("/agenda/quem/{}", casa.paciente);
    let paga = async |c| p.b.pede(0, c, "GET", &quem, None).await.1["convenio"].clone();
    assert_eq!(paga(Recepcao).await, Value::Null, "ficha sem convênio");
    for (texto, espera) in [("Convênio Cedro", json!(cedro)), ("Plano Desconhecido", Value::Null)] {
        sqlx::query("update pacientes set convenio = $2 where id = $1")
            .bind(casa.paciente)
            .bind(texto)
            .execute(&p.b.dono)
            .await
            .unwrap();
        assert_eq!(paga(Recepcao).await["id"], espera, "{texto}");
    }
    assert_eq!(paga(Enfermagem).await, Value::Null, "só para quem marca");

    let c = p.marcado(DEZ).await;
    assert_eq!((c.get("convenio_id"), c.get("particular")), (None, None), "vale o da ficha");
    let rota = format!("/agenda/compromissos/{}", c["id"].as_str().unwrap());
    let (a, previa) =
        p.b.vai_e_volta(Recepcao, "PATCH", &rota, json!({ "versao": 1, "particular": true })).await;
    assert_eq!(a["particular"], true);
    assert!(previa["volta"][0].as_str().unwrap().contains("particular"), "{previa}");
    let versao = async || p.b.pede(0, Recepcao, "GET", &rota, None).await.1["versao"].clone();
    // Escolher um convênio, ou voltar ao da ficha, desliga o particular. O contrário tira o convênio.
    let mut c = c;
    for (pede, convenio_id, particular) in [
        (json!({ "particular": true }), None, Some(json!(true))),
        (json!({ "nota": "Trouxe exames" }), None, Some(json!(true))),
        (json!({ "convenio_id": cedro }), Some(json!(cedro)), None),
        (json!({ "particular": true }), None, Some(json!(true))),
        (json!({ "convenio_id": null }), None, None),
    ] {
        let (st, v) = p.move_(&c, com(pede.clone(), json!({ "versao": versao().await }))).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(
            (v.get("convenio_id").cloned(), v.get("particular").cloned()),
            (convenio_id, particular),
            "{pede}"
        );
        c = v;
    }
    let dois = json!({ "convenio_id": cedro, "particular": true });
    assert_eq!(
        codigo(&p.move_(&c, com(dois.clone(), json!({ "versao": versao().await }))).await),
        "quem_paga_invalido"
    );
    assert_eq!(codigo(&p.marca(com(p.pedido("2026-12-21T15:00:00Z"), dois)).await), "quem_paga_invalido");
    let fora = p.marca(com(p.pedido("2026-12-21T15:00:00Z"), json!({ "convenio_id": longe }))).await;
    assert_eq!(fora.0, StatusCode::NOT_FOUND, "convênio da vizinha");
    // A série inteira guarda a escolha.
    let serie = json!({ "paciente_id": casa.paciente, "profissional_id": casa.profissional, "tipo_id": p.tipos[0], "particular": true,
        "inicios": ["2027-01-11T13:00:00Z", "2027-01-18T13:00:00Z"] });
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series", Some(serie)).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert!(v["itens"].as_array().unwrap().iter().all(|c| c["particular"] == true), "{v}");
}

/// Repetir a primeira conversa: só a primeira é ela, e as outras são a sessão, no tempo da sessão.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_serie_so_a_primeira_e_a_primeira(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    p.expediente(480, 1080).await;
    let sessao = novo_id();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Sessão', 50)",
    )
    .bind(casa.id)
    .bind(sessao)
    .execute(&p.b.dono)
    .await
    .unwrap();
    // Alguém às 13h40 do segundo dia: a primeira, de 30 minutos, caberia; a sessão, de 50, não.
    p.marcado("2027-01-18T13:40:00Z").await;
    let base = json!({ "profissional_id": casa.profissional, "tipo_id": p.tipos[0], "depois_tipo_id": sessao, "duracao_min": 30 });
    let ver = com(base.clone(), json!({ "inicios": ["2027-01-11T13:00:00Z", "2027-01-18T13:00:00Z"] }));
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(ver)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!((&v["itens"][0]["livre"], &v["itens"][1]["livre"]), (&json!(true), &json!(false)), "{v}");
    let ver = com(base.clone(), json!({ "inicio": "2027-01-11T13:00:00Z", "cada_dias": 7, "vezes": 3 }));
    let (st, v) = p.b.pede(0, Recepcao, "POST", "/agenda/series/ver", Some(ver)).await;
    assert_eq!((st, v["itens"].as_array().unwrap().len()), (StatusCode::OK, 3), "{v}");
    assert_eq!(v["itens"][1]["livre"], false, "{v}");

    let nova = com(
        base,
        json!({ "paciente_id": casa.paciente, "inicios": ["2027-01-25T13:00:00Z", "2027-01-11T13:00:00Z", "2027-02-01T13:00:00Z"] }),
    );
    let (st, r) = p.b.pede(0, Recepcao, "POST", "/agenda/series", Some(nova.clone())).await;
    assert_eq!(st, StatusCode::CREATED, "{r}");
    let como: Vec<(&str, &str)> = r["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["tipo_id"].as_str().unwrap(), c["fim"].as_str().unwrap()))
        .collect();
    let (primeira, segue) = (p.tipos[0].to_string(), sessao.to_string());
    assert_eq!(
        como,
        [
            (primeira.as_str(), "2027-01-11T13:30:00Z"),
            (segue.as_str(), "2027-01-25T13:50:00Z"),
            (segue.as_str(), "2027-02-01T13:50:00Z")
        ]
    );

    // O serviço da vizinha não entra nem na conferência nem na série, e nada fica gravado pela metade.
    let quantos = || async {
        sqlx::query_scalar::<_, i64>("select count(*) from compromissos").fetch_one(&p.b.dono).await.unwrap()
    };
    let antes = quantos().await;
    let vizinha =
        json!({ "depois_tipo_id": p.tipos[1], "inicios": ["2027-03-01T13:00:00Z", "2027-03-08T13:00:00Z"] });
    for rota in ["/agenda/series/ver", "/agenda/series"] {
        let r = p.b.pede(0, Recepcao, "POST", rota, Some(com(nova.clone(), vizinha.clone()))).await;
        assert_eq!(r.0, StatusCode::NOT_FOUND, "{rota}: {}", r.1);
    }
    assert_eq!(quantos().await, antes);
}

/// Trocar o serviço de quem já pagou uma parte refaz a conta: o que passou do preço novo vira crédito, o que falta é a
/// diferença, e desfazer devolve tudo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_o_servico_refaz_o_que_falta_pagar(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let novo_tipo = async |nome: &str, preco: i64| {
        let id = novo_id();
        sqlx::query("insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, $3, 30, $4)")
            .bind(casa.id).bind(id).bind(nome).bind(preco).execute(&p.b.dono).await.unwrap();
        id
    };
    let (caro, barato, meio) = (
        novo_tipo("Procedimento", 90_000).await,
        novo_tipo("Retorno", 15_000).await,
        novo_tipo("Exame", 50_000).await,
    );
    let (st, c) = p.marca(com(p.pedido(DEZ), json!({ "tipo_id": caro }))).await;
    assert_eq!(st, StatusCode::CREATED, "{c}");
    // Pagou 300 de 900: 600 em aberto, ligados ao que entrou.
    let quem: Uuid =
        sqlx::query_scalar("select id from usuarios limit 1").fetch_one(&p.b.dono).await.unwrap();
    let paga = novo_id();
    for (id, valor, situacao, resto) in
        [(paga, 30_000_i64, "confirmado", None), (novo_id(), 60_000, "previsto", Some(paga))]
    {
        sqlx::query(
            "insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
               paciente_id, compromisso_id, resto_de, criado_por) \
             values ($1, $2, 'entrada', $3, 'Procedimento', $4, case $3 when 'confirmado' then 'pix' end, '2026-12-21', '2026-12-21', \
               case $3 when 'confirmado' then now() end, case $3 when 'confirmado' then $5::uuid end, $6, $7, $8, $5)",
        )
        .bind(casa.id).bind(id).bind(situacao).bind(valor).bind(quem).bind(casa.paciente)
        .bind(c["id"].as_str().unwrap().parse::<Uuid>().unwrap()).bind(resto)
        .execute(&p.b.dono).await.unwrap();
    }
    let como = async || -> (i64, i64, i64) {
        sqlx::query_as(
            "select coalesce(sum(valor) filter (where situacao = 'confirmado' and credito_de is null), 0)::bigint, \
               coalesce(sum(valor) filter (where situacao = 'previsto'), 0)::bigint, \
               coalesce(sum(valor) filter (where situacao = 'confirmado' and credito_de is not null), 0)::bigint from lancamentos",
        )
        .fetch_one(&p.b.dono).await.unwrap()
    };
    let rota = format!("/agenda/compromissos/{}", c["id"].as_str().unwrap());
    let para = |v: i64, t: Uuid| json!({ "versao": v, "tipo_id": t });
    p.b.vai_e_volta(Recepcao, "PATCH", &rota, para(1, barato)).await;
    assert_eq!(como().await, (30_000, 60_000, 0), "desfeito");

    let v = async || -> i64 {
        sqlx::query_scalar::<_, i32>("select versao from compromissos")
            .fetch_one(&p.b.dono)
            .await
            .unwrap()
            .into()
    };
    assert_eq!(p.move_(&c, para(v().await, meio)).await.0, StatusCode::OK);
    assert_eq!(como().await, (30_000, 20_000, 0), "500 menos os 300 que entraram");
    assert_eq!(p.move_(&c, para(v().await, barato)).await.0, StatusCode::OK);
    assert_eq!(como().await, (15_000, 0, 15_000), "sobraram 150 de crédito");
    // De novo para um mais caro: o crédito continua da pessoa, e o que falta aparece.
    assert_eq!(p.move_(&c, para(v().await, meio)).await.0, StatusCode::OK);
    assert_eq!(como().await, (15_000, 35_000, 15_000));
}
