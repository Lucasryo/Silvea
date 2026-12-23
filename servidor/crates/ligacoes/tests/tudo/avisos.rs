use std::{sync::Arc, time::Duration};

use apoio::PIN;
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::OffsetDateTime;

use crate::{Chegou, Diz, Falso, Mesa, diz};

async fn cria(m: &Mesa, f: &Falso, eventos: &[&str], leva: bool) -> (String, String) {
    let corpo = json!({ "nome": "Planilha", "endereco": format!("{}/recebe?k=senha-do-endereco", f.url), "eventos": eventos, "leva_contato": leva, "pin": PIN });
    let v = m.gerencia("POST", "/ligacoes/avisos", corpo).await;
    (v["id"].as_str().unwrap().to_owned(), v["segredo"].as_str().unwrap().to_owned())
}

/// O que quem recebe faz: refaz a conta com o corpo como veio e compara com qualquer das assinaturas.
fn confere(c: &Chegou, segredo: &str) -> bool {
    let hora: i64 = c.h("webhook-timestamp").parse().unwrap();
    assert!((OffsetDateTime::now_utc().unix_timestamp() - hora).abs() < 60);
    let certa = ligacoes::assina(segredo, c.h("webhook-id"), hora, &c.corpo).unwrap();
    c.h("webhook-signature").split(' ').any(|s| s == certa)
}

fn tipos(l: &[Chegou]) -> Vec<String> {
    let mut t: Vec<_> = l.iter().map(|c| c.json()["type"].as_str().unwrap().to_owned()).collect();
    t.sort_unstable();
    t
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_lista_da_tela_e_a_do_banco(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let banco: Vec<String> =
        sqlx::query_scalar("select unnest(eventos_que_existem())").fetch_all(&m.b.dono).await.unwrap();
    let v = m.gerencia("GET", "/ligacoes/avisos", Value::Null).await;
    let tela: Vec<_> =
        v["eventos"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(tela, banco);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_aviso_sai_assinado_e_so_diz_o_que_pode(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    let (id, segredo) = cria(&m, &f, &["horario.marcado", "horario.mudou"], false).await;
    let lista = m.gerencia("GET", "/ligacoes/avisos", Value::Null).await.to_string();
    assert!(!lista.contains(&segredo) && !lista.contains("senha-do-endereco"), "{lista}");
    let guardado: String = sqlx::query_scalar("select to_jsonb(a)::text from ligacoes_avisos a")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert!(!guardado.contains("senha-do-endereco") && !guardado.contains(&segredo[6..]));

    let c = m.marca(3, 9).await;
    assert_eq!(ligacoes::uma_volta(&m.b.app).await.unwrap(), 0, "espera 10 segundos: dá tempo de desfazer");
    assert_eq!(m.passa().await, 1);
    let l = f.tira();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].rota, "POST /recebe?k=senha-do-endereco");
    assert!(confere(&l[0], &segredo) && !confere(&l[0], "whsec_C2FVsBQIhrscChlQIMV+b5sSYspob7oD"));
    let v = l[0].json();
    assert_eq!(
        (&v["type"], &v["data"]["horario_id"], &v["data"]["situacao"]),
        (&json!("horario.marcado"), &c["id"], &json!("marcado"))
    );
    assert!(v["data"].get("contato").is_none());
    assert!(!l[0].corpo.contains("Nair") && !l[0].corpo.contains("segredo"));

    // Mudou para levar nome e telefone: pede o PIN, e vale dali em diante.
    let rota = format!("/ligacoes/avisos/{id}");
    let versao = m.gerencia("GET", "/ligacoes/avisos", Value::Null).await["itens"][0]["versao"].clone();
    let sem =
        m.b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(json!({ "versao": versao, "leva_contato": true })))
            .await;
    assert_eq!((sem.0, &sem.1["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("falta_pin")));
    m.gerencia("PATCH", &rota, json!({ "versao": versao, "leva_contato": true, "pin": PIN })).await;
    m.gerencia(
        "PATCH",
        &format!("/agenda/compromissos/{}", c["id"].as_str().unwrap()),
        json!({ "versao": c["versao"], "inicio": m.as_(3, 11) }),
    )
    .await;
    m.passa().await;
    let l = f.tira();
    assert_eq!(tipos(&l), ["horario.mudou"]);
    let v = l[0].json();
    assert_eq!(v["data"]["contato"], json!({ "nome": "Nair Coelho", "telefone": "(11) 90000-0001" }));
    assert_ne!(v["data"]["antes"]["comeca_em"], v["data"]["comeca_em"]);

    // Segredo trocado: por um dia os dois assinam.
    let novo = m.gerencia("POST", &format!("{rota}/segredo"), json!({ "pin": PIN })).await["segredo"]
        .as_str()
        .unwrap()
        .to_owned();
    let teste = m.gerencia("POST", &format!("{rota}/testar"), Value::Null).await;
    assert_eq!((&teste["certo"], teste["passos"].as_array().unwrap().len()), (&json!(true), 3));
    let l = f.tira();
    assert_eq!(l[0].json()["type"], "aviso.teste");
    assert!(confere(&l[0], &segredo) && confere(&l[0], &novo));
    m.faz("update ligacoes_avisos set antigo_ate = now() - interval '1 second'").await;
    m.gerencia("POST", &format!("{rota}/testar"), Value::Null).await;
    let l = f.tira();
    assert!(!confere(&l[0], &segredo) && confere(&l[0], &novo));

    let e = m.gerencia("GET", &format!("{rota}/entregas"), Value::Null).await;
    assert_eq!(
        (e["itens"].as_array().unwrap().len(), &e["itens"][0]["situacao"], &e["itens"][0]["o_que"]),
        (2, &json!("certa"), &json!("Horário mudou"))
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_nao_deixa_noticia_falsa(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    let (_, _) = cria(&m, &f, &["horario.marcado", "horario.desmarcado", "horario.confirmado"], false).await;
    // Desfez antes de sair: ninguém soube.
    m.marca(3, 9).await;
    m.desfaz().await;
    assert_eq!(m.passa().await, 0);
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'retirada'").await, 1);
    let retirada = sqlx::query_scalar::<_, uuid::Uuid>("select id from ligacoes_entregas")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    let r =
        m.b.pede(0, Cargo::Gerencia, "POST", &format!("/ligacoes/entregas/{retirada}/reenviar"), None).await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (S::CONFLICT, &json!("foi_desfeito")));

    // Já tinha saído: vai o contrário, dito que foi desfeito.
    let c = m.marca(3, 10).await;
    m.passa().await;
    let foi = f.tira();
    m.desfaz().await;
    m.passa().await;
    let l = f.tira();
    assert_eq!(tipos(&l), ["horario.desmarcado"]);
    assert_eq!(
        (&l[0].json()["data"]["desfeito"], &l[0].json()["data"]["horario_id"]),
        (&json!(true), &c["id"])
    );
    assert_ne!(l[0].h("webhook-id"), foi[0].h("webhook-id"));

    // Confirmar não tem contrário na lista: quem ouviu recebe o número do aviso que deixou de valer.
    let c = m.marca(3, 11).await;
    m.anda(&c, "confirmado").await;
    m.passa().await;
    let foi = f.tira();
    let confirmado = foi.iter().find(|c| c.json()["type"] == "horario.confirmado").unwrap();
    m.desfaz().await;
    m.passa().await;
    let l = f.tira();
    assert_eq!(tipos(&l), ["aviso.desfeito"]);
    assert_eq!(
        l[0].json()["data"],
        json!({ "aviso": confirmado.h("webhook-id"), "tipo": "horario.confirmado", "id": c["id"] })
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn falhou_tenta_de_novo_e_quem_nao_quer_mais_desliga(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    let (id, _) = cria(&m, &f, &["horario.marcado"], false).await;
    m.marca(3, 9).await;
    f.responde([diz(500), Diz { cabeca: vec![("retry-after", "7200")], ..diz(503) }, diz(302), diz(200)]);
    let falta = "select extract(epoch from proxima_em - now())::bigint from ligacoes_entregas";
    m.passa().await;
    let s = m.num(falta).await;
    assert!((3..=6).contains(&s), "{s}");
    m.passa().await;
    let s = m.num(falta).await;
    assert!((7190..=7200).contains(&s), "pediu duas horas: {s}");
    m.passa().await;
    let s = m.num(falta).await;
    assert!((1600..=1990).contains(&s), "{s}");
    let v = m.gerencia("GET", "/ligacoes/registro?ligacao=avisos&situacao=espera", Value::Null).await;
    assert_eq!((&v["itens"][0]["status"], &v["itens"][0]["tentativa"]), (&json!(302), &json!(3)));
    m.passa().await;
    let l = f.tira();
    assert_eq!(l.len(), 4);
    assert!(l.iter().all(|c| c.h("webhook-id") == l[0].h("webhook-id")), "o mesmo número em toda tentativa");
    assert_eq!(
        m.num("select count(*) from ligacoes_entregas where situacao = 'certa' and tentativa = 4").await,
        1
    );

    // Oito tentativas, e acabou. Reenviar começa de novo, com o mesmo número.
    m.marca(3, 10).await;
    f.responde((0..8).map(|_| diz(500)));
    for _ in 0..9 {
        m.passa().await;
    }
    let l = f.tira();
    assert_eq!(l.len(), 8);
    let entrega = l[0].h("webhook-id").to_owned();
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'errada'").await, 1);
    let rota = format!("/ligacoes/entregas/{entrega}/reenviar");
    assert_eq!(m.b.pede(1, Cargo::Gerencia, "POST", &rota, None).await.0, S::NOT_FOUND);
    m.gerencia("POST", &rota, Value::Null).await;
    m.passa().await;
    assert_eq!(f.tira()[0].h("webhook-id"), entrega);

    // 410 desliga na hora, avisa a gerência e tira o que esperava.
    m.marca(3, 11).await;
    f.responde([diz(410)]);
    m.passa().await;
    let v = m.gerencia("GET", "/ligacoes/avisos", Value::Null).await["itens"][0].clone();
    assert_eq!(
        (&v["ativo"], v["desligado_porque"].as_str().unwrap().contains("não quer mais")),
        (&json!(false), true)
    );
    assert_eq!(m.num("select count(*) from tarefas where para_cargo = 'Gerencia' and texto like 'O aviso Planilha foi desligado.%'").await, 1);
    let central = m.gerencia("GET", "/ligacoes", Value::Null).await;
    let avisos = central["itens"].as_array().unwrap().iter().find(|l| l["id"] == "avisos").unwrap();
    assert_eq!(avisos["estado"], "com_problema");
    m.marca(3, 12).await;
    assert_eq!(m.passa().await, 0, "desligado não recebe");

    // Cinco dias só falhando.
    m.gerencia("PATCH", &format!("/ligacoes/avisos/{id}"), json!({ "versao": v["versao"], "ativo": true }))
        .await;
    m.marca(3, 13).await;
    m.faz("update ligacoes_avisos set falhando_desde = now() - interval '5 days 1 minute'").await;
    f.responde([diz(500)]);
    m.passa().await;
    assert_eq!(
        m.num("select count(*) from ligacoes_avisos where not ativo and desligado_porque like 'Cinco dias%'")
            .await,
        1
    );
}

/// Dois servidores ligados na mesma fila: cada aviso sai uma vez.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_servidores_nao_mandam_duas_vezes(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    cria(&m, &f, &["contato.criado"], false).await;
    m.faz("insert into contatos (clinica_id, id, nome, criado_por) select c.id, gen_random_uuid(), 'Contato ' || n, u.id from clinicas c join usuarios u on u.clinica_id = c.id and u.cargo = 'Gerencia', generate_series(1, 40) n where c.slug = 'lumiar'").await;
    m.faz("update ligacoes_entregas set proxima_em = now()").await;
    for _ in 0..20 {
        let (a, b) = tokio::join!(ligacoes::uma_volta(&m.b.app), ligacoes::uma_volta(&m.b.app));
        if a.unwrap() + b.unwrap() == 0 {
            break;
        }
    }
    let l = f.tira();
    let ids: std::collections::BTreeSet<_> = l.iter().map(|c| c.h("webhook-id").to_owned()).collect();
    assert_eq!((l.len(), ids.len()), (40, 40));
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'certa'").await, 40);
}

/// Quem demora mais de 10 segundos perde a vez, e nenhuma conexão com o banco fica presa enquanto isso.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_demora_nao_segura_o_banco(dono: PgPool) {
    let m = Arc::new(Mesa::nova(dono).await);
    let f = Falso::novo().await;
    cria(&m, &f, &["horario.marcado"], false).await;
    m.marca(3, 9).await;
    f.responde([Diz { demora: Duration::from_secs(12), ..diz(200) }]);
    let (eu, t) = (m.clone(), std::time::Instant::now());
    let volta = tokio::spawn(async move { eu.passa().await });
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(f.tira().len(), 1, "o pedido já saiu");
    let presas = m.num("select count(*) from pg_stat_activity where datname = current_database() and state like 'idle in transaction%'").await;
    assert_eq!(presas, 0);
    volta.await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(15));
    let erro: String = sqlx::query_scalar("select erro from ligacoes_entregas where situacao = 'espera'")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert_eq!(erro, "Não respondeu em 10 segundos.");
}

/// Mandaram parar: o que saiu termina de anotar, e o que não saiu fica na fila para o próximo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn para_limpo(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    cria(&m, &f, &["horario.marcado"], false).await;
    m.marca(3, 9).await;
    m.faz("update ligacoes_entregas set proxima_em = now()").await;
    f.responde([Diz { demora: Duration::from_millis(1500), ..diz(200) }]);
    let (para, parou) = tokio::sync::watch::channel(false);
    let trabalha = tokio::spawn(ligacoes::trabalha(m.b.app.clone(), parou));
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if m.num("select count(*) from ligacoes_entregas where situacao = 'mandando'").await == 1 {
            break;
        }
    }
    para.send(true).unwrap();
    m.marca(3, 10).await;
    m.faz("update ligacoes_entregas set proxima_em = now() where situacao = 'espera'").await;
    tokio::time::timeout(Duration::from_secs(8), trabalha).await.unwrap().unwrap();
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'certa'").await, 1);
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'espera'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_e_da_clinica_e_de_quem_cuida(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let f = Falso::novo().await;
    let (id, _) = cria(&m, &f, &["horario.marcado"], false).await;
    let rota = format!("/ligacoes/avisos/{id}");
    for (metodo, rota, corpo) in [
        ("PATCH", rota.clone(), Some(json!({ "versao": 1, "nome": "Invasor" }))),
        ("DELETE", rota.clone(), None),
        ("POST", format!("{rota}/testar"), None),
        ("POST", format!("{rota}/segredo"), Some(json!({ "pin": PIN }))),
        ("GET", format!("{rota}/entregas"), None),
    ] {
        assert_eq!(
            m.b.pede(1, Cargo::Gerencia, metodo, &rota, corpo.clone()).await.0,
            S::NOT_FOUND,
            "{metodo} {rota}"
        );
        assert_eq!(
            m.b.pede(0, Cargo::Recepcao, metodo, &rota, corpo.clone()).await.0,
            S::FORBIDDEN,
            "{metodo} {rota}"
        );
    }
    assert!(f.tira().is_empty());
    for ruim in ["ftp://x.exemplo/a", "https://eu:senha@x.exemplo/", "nada"] {
        let r =
            m.b.pede(
                0,
                Cargo::Gerencia,
                "POST",
                "/ligacoes/avisos",
                Some(json!({ "nome": "Ruim", "endereco": ruim, "eventos": ["horario.marcado"], "pin": PIN })),
            )
            .await;
        assert_eq!(
            (r.0, &r.1["erro"]["codigo"]),
            (S::UNPROCESSABLE_ENTITY, &json!("endereco_invalido")),
            "{ruim}"
        );
    }
    // Módulo desligado com aviso na fila: não sai, e fica dito por quê.
    m.marca(3, 9).await;
    m.modulo("api", "desligado").await;
    assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", "/ligacoes/avisos", None).await.0, S::FORBIDDEN);
    m.passa().await;
    assert!(f.tira().is_empty());
    assert_eq!(m.num("select count(*) from ligacoes_entregas where situacao = 'retirada'").await, 1);
    m.modulo("api", "ligado").await;
    // Parada em todas: a fila espera e nada se perde.
    m.marca(3, 10).await;
    m.faz("insert into ligacoes_paradas (ligacao, motivo) values ('avisos', 'Conferindo um defeito')").await;
    assert_eq!(m.passa().await, 0);
    m.faz("delete from ligacoes_paradas").await;
    assert_eq!(m.passa().await, 1);
    // A história da vizinha não tem nada disto.
    let v = m.b.pede(1, Cargo::Gerencia, "GET", "/ligacoes/registro", None).await.1;
    assert_eq!(v["itens"], json!([]));
    m.gerencia("DELETE", &rota, Value::Null).await;
    assert_eq!(m.num("select count(*) from ligacoes_entregas").await, 0);
}
