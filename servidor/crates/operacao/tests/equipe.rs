#![allow(clippy::unwrap_used)]
use apoio::{Banca, PIN};
use axum::http::StatusCode as S;
use nucleo::{Cargo, Permissao, eventos::Aviso, novo_id, permissao::Permissoes};
use serde_json::{Value, json};
use sqlx::PgPool;

fn codigo(r: &(S, Value)) -> (S, &str) {
    (r.0, r.1["erro"]["codigo"].as_str().unwrap_or(""))
}
fn id(b: &Banca, c: Cargo) -> uuid::Uuid {
    b.casas[0].pessoas[&c].id
}
async fn canal(b: &Banca, pessoas: &[Cargo]) -> String {
    let p: Vec<_> = pessoas.iter().map(|c| id(b, *c)).collect();
    let c = json!({ "nome": "Recepção", "pessoas": p });
    let (st, c) = b.pede(0, Cargo::Gerencia, "POST", "/recados/canais", Some(c)).await;
    assert_eq!(st, S::CREATED, "{c}");
    c["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_esta_no_canal_le(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let ouvinte = tokio::spawn(nucleo::eventos::ouve(b.app.clone()));
    let mut avisos = b.app.eventos.escuta(b.casas[0].id);
    avisos.recv().await.unwrap();
    let c = canal(&b, &[Recepcao, Enfermagem, Profissional]).await;
    let rota = format!("/recados/{c}");
    let recado = json!({ "id": novo_id(), "texto": " Avise quando o exame chegar. ", "paciente_id": b.casas[0].paciente });
    let (st, r) = b.pede(0, Profissional, "POST", &rota, Some(recado.clone())).await;
    assert_eq!((st, &r["texto"]), (S::CREATED, &json!("Avise quando o exame chegar.")), "{r}");
    assert_eq!(b.pede(0, Profissional, "POST", &rota, Some(recado)).await.1, r, "repetir devolve o mesmo");

    // O aviso leva só o canal. Nada do que foi escrito.
    let mut vistos = vec![];
    while vistos.len() < 2 {
        if let Aviso::Mudou(e) = avisos.recv().await.unwrap() {
            vistos.push(serde_json::to_string(&*e).unwrap());
        }
    }
    assert!(
        vistos.iter().all(|v| v.contains(&c) && !v.contains("exame") && !v.contains("Nair")),
        "{vistos:?}"
    );
    ouvinte.abort();

    let l = b.pede(0, Recepcao, "GET", &rota, None).await.1;
    assert_eq!(
        (l["itens"].as_array().unwrap().len(), &l["itens"][0]["paciente"]["nome"]),
        (1, &json!("Nair Coelho"))
    );
    let lista = b.pede(0, Recepcao, "GET", "/recados", None).await.1;
    assert_eq!(
        (&lista["itens"][0]["novos"], &lista["itens"][0]["ultimo"]["texto"]),
        (&json!(1), &r["texto"])
    );

    let resposta = format!("/recados/{}/resposta", r["id"].as_str().unwrap());
    let lido = format!("{rota}/lido");
    // Fora do canal, a gerência também não lê, não escreve, não responde e não fica sabendo.
    for (casa, cargo) in [(0, Gerencia), (0, Financeiro), (1, Recepcao)] {
        assert_eq!(b.pede(casa, cargo, "GET", &rota, None).await.0, S::NOT_FOUND);
        assert_eq!(b.pede(casa, cargo, "POST", &rota, Some(json!({ "texto": "oi" }))).await.0, S::NOT_FOUND);
        assert_eq!(b.pede(casa, cargo, "POST", &lido, Some(json!({}))).await.0, S::NOT_FOUND);
        assert_eq!(
            b.pede(casa, cargo, "PUT", &resposta, Some(json!({ "resposta": "feito" }))).await.0,
            S::NOT_FOUND
        );
        assert_eq!(b.pede(casa, cargo, "GET", "/recados", None).await.1["itens"], json!([]));
    }
    assert_eq!(
        b.pede(0, Recepcao, "PUT", &resposta, Some(json!({ "resposta": "ja_vou" }))).await.0,
        S::NO_CONTENT
    );
    assert_eq!(
        b.pede(0, Recepcao, "PUT", &resposta, Some(json!({ "resposta": "tchau" }))).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        b.pede(0, Enfermagem, "GET", &rota, None).await.1["itens"][0]["respostas"][0]["resposta"],
        "ja_vou"
    );
    assert_eq!(
        b.pede(0, Recepcao, "PUT", &resposta, Some(json!({ "resposta": null }))).await.0,
        S::NO_CONTENT
    );
    assert_eq!(b.pede(0, Enfermagem, "GET", &rota, None).await.1["itens"][0]["respostas"], json!([]));
    assert_eq!(b.pede(0, Recepcao, "POST", &lido, Some(json!({ "ate": r["id"] }))).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, Recepcao, "GET", "/recados", None).await.1["itens"][0]["novos"], 0);

    // Saiu do canal, parou de ler.
    let p = json!({ "versao": 1, "pessoas": [id(&b, Enfermagem), id(&b, Profissional)] });
    let canais = format!("/recados/canais/{c}");
    assert_eq!(b.pede(0, Recepcao, "PATCH", &canais, Some(p.clone())).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, Gerencia, "PATCH", &canais, Some(p.clone())).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Gerencia, "PATCH", &canais, Some(p)).await.0, S::OK);
    assert_eq!(b.pede(0, Recepcao, "GET", &rota, None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nome_de_paciente_so_para_quem_ve_ficha(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let ficha = Permissoes::de(&[Permissao::VerFichaPaciente]).0;
    sqlx::query("update usuarios set permissoes_menos = $1 where cargo = 'Financeiro'")
        .bind(ficha)
        .execute(&b.dono)
        .await
        .unwrap();
    let c = canal(&b, &[Cargo::Recepcao, Cargo::Financeiro]).await;
    let rota = format!("/recados/{c}");
    let com = json!({ "texto": "Falta o recibo.", "paciente_id": b.casas[0].paciente });
    assert_eq!(b.pede(0, Cargo::Financeiro, "POST", &rota, Some(com.clone())).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", &rota, Some(com)).await.0, S::CREATED);
    let alheio = json!({ "texto": "Oi", "paciente_id": b.casas[1].paciente });
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", &rota, Some(alheio)).await.0, S::NOT_FOUND);
    let l = b.pede(0, Cargo::Financeiro, "GET", &rota, None).await.1;
    assert_eq!(l["itens"][0]["paciente"], json!({ "oculto": true }));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conversa_direta_e_uma_so(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let com = |c: Cargo| Some(json!({ "usuario_id": id(&b, c) }));
    let (st, a) = b.pede(0, Cargo::Recepcao, "POST", "/recados/direta", com(Cargo::Enfermagem)).await;
    let c = b.pede(0, Cargo::Enfermagem, "POST", "/recados/direta", com(Cargo::Recepcao)).await.1;
    assert_eq!((st, &a["id"], &a["direta"]), (S::CREATED, &c["id"], &json!(true)));
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "POST", "/recados/direta", com(Cargo::Recepcao)).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        b.pede(1, Cargo::Recepcao, "POST", "/recados/direta", com(Cargo::Enfermagem)).await.0,
        S::NOT_FOUND
    );
    // Quem cuida dos canais não entra numa conversa de dois, nem descobre que ela existe.
    let rota = format!("/recados/canais/{}", a["id"].as_str().unwrap());
    let p = json!({ "versao": 1, "pessoas": [id(&b, Cargo::Gerencia)] });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(p)).await.0, S::NOT_FOUND);
}

/// O banco não guarda a letra nula. É erro de quem mandou, e não um tropeço nosso.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn letra_que_nao_se_guarda_tem_recado(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let c = canal(&b, &[Cargo::Recepcao]).await;
    let nulo = json!({ "texto": "Oi\0Nair" });
    let r = b.pede(0, Cargo::Recepcao, "POST", &format!("/recados/{c}"), Some(nulo)).await;
    assert_eq!(codigo(&r), (S::UNPROCESSABLE_ENTITY, "pedido_invalido"));
}

/// Quem cria canais escolhe o id deles. Se o da conversa de dois fosse calculável, bastava chegar antes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ninguem_chega_antes_na_conversa_de_dois(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let (rec, enf) = (id(&b, Cargo::Recepcao), id(&b, Cargo::Enfermagem));
    let adivinha: uuid::Uuid =
        sqlx::query_scalar("select md5('direta/' || least($1::uuid, $2) || '/' || greatest($1, $2))::uuid")
            .bind(rec)
            .bind(enf)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let isca = json!({ "id": adivinha, "nome": "Mural", "pessoas": [id(&b, Cargo::Gerencia)] });
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/recados/canais", Some(isca)).await.0, S::CREATED);
    let com = Some(json!({ "usuario_id": enf }));
    let (st, a) = b.pede(0, Cargo::Recepcao, "POST", "/recados/direta", com).await;
    assert_eq!((st, &a["direta"]), (S::CREATED, &json!(true)), "{a}");
    assert_eq!(a["pessoas"].as_array().unwrap().len(), 2, "{a}");
    let rota = format!("/recados/{}", a["id"].as_str().unwrap());
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", &rota, None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recados_continuam_na_pagina_seguinte(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let c = canal(&b, &[Cargo::Recepcao]).await;
    sqlx::query(
        "insert into recados (clinica_id, id, canal_id, de, texto, enviado_em) \
         select $1, gen_random_uuid(), $2, $3, 'n' || n, now() - make_interval(mins => n / 3) from generate_series(1, 120) n",
    )
    .bind(b.casas[0].id)
    .bind(uuid::Uuid::parse_str(&c).unwrap())
    .bind(id(&b, Cargo::Recepcao))
    .execute(&b.dono)
    .await
    .unwrap();
    let (mut vistos, mut cursor) = (std::collections::HashSet::new(), String::new());
    loop {
        let l = b.pede(0, Cargo::Recepcao, "GET", &format!("/recados/{c}{cursor}"), None).await.1;
        vistos.extend(l["itens"].as_array().unwrap().iter().map(|r| r["texto"].as_str().unwrap().to_owned()));
        let Some(x) = l["cursor"].as_str() else { break };
        cursor = format!("?cursor={x}");
    }
    assert_eq!(vistos.len(), 120);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tarefa_de_quem_e_de_quem(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let nova = json!({ "id": novo_id(), "texto": "Repor as luvas do Consultório 2", "para_cargo": "Enfermagem", "prazo": "2036-12-21T21:00:00Z" });
    let (st, t) = b.pede(0, Profissional, "POST", "/tarefas", Some(nova.clone())).await;
    assert_eq!(
        (st, &t["minha"], &t["de"]["nome"]),
        (S::CREATED, &json!(false), &json!("Profissional")),
        "{t}"
    );
    assert_eq!(b.pede(0, Profissional, "POST", "/tarefas", Some(nova)).await.1, t);
    let rota = format!("/tarefas/{}/feita", t["id"].as_str().unwrap());
    let ve =
        async |casa, c| b.pede(casa, c, "GET", "/tarefas", None).await.1["itens"].as_array().unwrap().len();
    assert_eq!((ve(0, Enfermagem).await, ve(0, Profissional).await, ve(0, Gerencia).await), (1, 1, 1));
    assert_eq!((ve(0, Recepcao).await, ve(0, Financeiro).await, ve(1, Gerencia).await), (0, 0, 0));
    let faz = Some(json!({ "versao": 1 }));
    assert_eq!(b.pede(0, Recepcao, "POST", &rota, faz.clone()).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, Enfermagem, "POST", &rota, faz.clone()).await.0, S::NOT_FOUND);
    let (st, f) = b.pede(0, Enfermagem, "POST", &rota, faz.clone()).await;
    assert_eq!((st, &f["feita_por"], &f["versao"]), (S::OK, &json!("Enfermagem"), &json!(2)));
    assert_eq!(codigo(&b.pede(0, Enfermagem, "POST", &rota, faz).await), (S::CONFLICT, "versao_antiga"));
    assert_eq!(ve(0, Enfermagem).await, 0);
    assert_eq!(b.pede(0, Enfermagem, "GET", "/tarefas?feitas=true", None).await.1["itens"][0]["id"], t["id"]);
    let volta = b.pede(0, Enfermagem, "POST", &rota, Some(json!({ "versao": 2, "feita": false }))).await.1;
    assert_eq!((&volta["feita_em"], &volta["versao"]), (&Value::Null, &json!(3)));
    // Não dá para pendurar tarefa em recado de canal alheio, nem em gente de fora.
    // Na ficha da pessoa aparecem só as dela, e só para quem já podia ver.
    let paciente = b.casas[0].paciente;
    let dela = json!({ "texto": "Ligar com o resultado", "para_cargo": "Recepcao", "paciente_id": paciente });
    assert_eq!(b.pede(0, Enfermagem, "POST", "/tarefas", Some(dela)).await.0, S::CREATED);
    let ficha = format!("/tarefas?paciente_id={paciente}");
    let (_, l) = b.pede(0, Enfermagem, "GET", &ficha, None).await;
    assert_eq!(
        (l["itens"].as_array().unwrap().len(), &l["itens"][0]["texto"]),
        (1, &json!("Ligar com o resultado"))
    );
    assert_eq!(b.pede(0, Profissional, "GET", &ficha, None).await.1["itens"], json!([]));
    assert_eq!(
        b.pede(0, Enfermagem, "GET", &format!("{ficha}&feitas=true"), None).await.1["itens"],
        json!([])
    );
    assert_eq!(b.pede(1, Gerencia, "GET", &ficha, None).await.1["itens"], json!([]));
    let alheia = json!({ "texto": "x y", "para": b.casas[1].pessoas[&Recepcao].id });
    assert_eq!(b.pede(0, Recepcao, "POST", "/tarefas", Some(alheia)).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn passagem_leva_as_tarefas_com_pin(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao};
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let t =
        b.pede(0, Enfermagem, "POST", "/tarefas", Some(json!({ "texto": "Conferir a geladeira" }))).await.1;
    let g = json!({ "para": id(&b, Recepcao), "texto": "Ficou a geladeira.", "tarefas": [t["id"]] });
    assert_eq!(
        codigo(&b.pede(0, Profissional, "POST", "/passagem", Some(g.clone())).await),
        (S::UNPROCESSABLE_ENTITY, "tarefa_de_outro")
    );
    let (st, p) = b.pede(0, Enfermagem, "POST", "/passagem", Some(g)).await;
    assert_eq!(
        (st, &p["para"]["nome"], &p["lida_em"]),
        (S::CREATED, &json!("Recepcao"), &Value::Null),
        "{p}"
    );
    let rota = format!("/passagem/{}/lida", p["id"].as_str().unwrap());
    let com = |pin: &str| Some(json!({ "pin": pin }));
    assert_eq!(
        codigo(&b.pede(0, Recepcao, "POST", &rota, com("0000")).await),
        (S::UNPROCESSABLE_ENTITY, "pin_errado")
    );
    assert_eq!(b.pede(0, Financeiro, "POST", &rota, com(PIN)).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, Recepcao, "POST", &rota, com(PIN)).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Gerencia, "POST", &rota, com(PIN)).await.0, S::FORBIDDEN);
    let (st, r) = b.pede(0, Recepcao, "POST", &rota, com(PIN)).await;
    assert!(st == S::OK && r["lida_em"].is_string(), "{r}");
    let minhas = b.pede(0, Recepcao, "GET", "/tarefas", None).await.1;
    assert_eq!((&minhas["itens"][0]["id"], &minhas["itens"][0]["minha"]), (&t["id"], &json!(true)));
    let ve = async |c| b.pede(0, c, "GET", "/passagem", None).await.1["itens"].as_array().unwrap().len();
    assert_eq!((ve(Enfermagem).await, ve(Gerencia).await, ve(Financeiro).await), (1, 1, 0));
    // Recebida, não muda mais.
    assert!(sqlx::query("update passagens set texto = 'outra coisa'").execute(&b.dono).await.is_err());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mural_conta_quem_leu(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let a = json!({ "titulo": "Dias 24 e 31 fechamos ao meio-dia" });
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", "/mural", Some(a.clone())).await.0, S::FORBIDDEN);
    let (st, a) = b.pede(0, Cargo::Gerencia, "POST", "/mural", Some(a)).await;
    assert_eq!((st, &a["leram"], a["faltam"].as_array().unwrap().len()), (S::CREATED, &json!(1), 4));
    let rota = format!("/mural/{}", a["id"].as_str().unwrap());
    let lido = format!("{rota}/lido");
    assert_eq!(b.pede(1, Cargo::Recepcao, "POST", &lido, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, Cargo::Gerencia, "DELETE", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", &lido, None).await.0, S::NO_CONTENT);
    let l = b.pede(0, Cargo::Recepcao, "GET", "/mural", None).await.1["itens"][0].clone();
    assert!(l["lido_em"].is_string() && l["faltam"].is_null() && l["leram"] == 2, "{l}");
    assert_eq!(b.pede(0, Cargo::Recepcao, "DELETE", &rota, None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(0, Cargo::Gerencia, "DELETE", &rota, None).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", "/mural", None).await.1["itens"], json!([]));
}
