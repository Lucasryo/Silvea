#![allow(clippy::unwrap_used, clippy::needless_pass_by_value)]
use apoio::Banca;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const G: Cargo = Cargo::Gerencia;

async fn certo(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
    let (st, v) = b.pede(0, c, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
    assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
    v
}
async fn previa(b: &Banca, c: Cargo, passo: Uuid) -> Value {
    certo(b, c, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await
}
fn id(v: &Value) -> &str {
    v["id"].as_str().unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn estoque_volta_por_movimento_contrario(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let item =
        json!({ "id": novo_id(), "nome": "Agulha 25x7", "unidade": "unidade", "unidades": "unidades" });
    b.vai_e_volta(G, "POST", "/estoque/itens", item.clone()).await;
    let mut item = item;
    item["id"] = json!(novo_id());
    certo(&b, G, "POST", "/estoque/itens", item.clone()).await;
    b.vai_e_volta(
        G,
        "PATCH",
        &format!("/estoque/itens/{}", id(&item)),
        json!({ "versao": 1, "nome": "Agulha 30x8" }),
    )
    .await;
    let mov = |tipo: &str, q: i64| json!({ "id": novo_id(), "item_id": item["id"], "tipo": tipo, "quantidade": q, "motivo": "Caiu no chão" });
    b.vai_e_volta(G, "POST", "/estoque/movimentos", mov("entrada", 100)).await;
    certo(&b, G, "POST", "/estoque/movimentos", mov("entrada", 100)).await;
    let entrada = b.passo(0).await;
    let v = b.vai_e_volta(G, "POST", "/estoque/movimentos", mov("uso", 30)).await.1;
    assert_eq!(v["volta"][0], "30 de Agulha 25x7 volta para o estoque, no mesmo lote.");
    b.vai_e_volta(G, "POST", "/estoque/movimentos", mov("perda", 5)).await;
    b.vai_e_volta(G, "POST", "/estoque/movimentos", mov("contagem", 90)).await;
    // Já usaram: a entrada não volta por baixo.
    certo(&b, G, "POST", "/estoque/movimentos", mov("uso", 80)).await;
    let v = previa(&b, G, entrada).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("contar")), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_dia_da_clinica_volta(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let quem = |c: Cargo| b.casas[0].pessoas[&c].id;
    let canal = json!({ "id": novo_id(), "nome": "Recepção", "pessoas": [quem(G), quem(Cargo::Recepcao)] });
    b.vai_e_volta(G, "POST", "/recados/canais", canal.clone()).await;
    let mut canal = canal;
    canal["id"] = json!(novo_id());
    certo(&b, G, "POST", "/recados/canais", canal.clone()).await;
    b.vai_e_volta(
        G,
        "PATCH",
        &format!("/recados/canais/{}", id(&canal)),
        json!({ "versao": 1, "pessoas": [quem(G)] }),
    )
    .await;
    let rota = format!("/recados/{}", id(&canal));
    b.vai_e_volta(G, "POST", &rota, json!({ "id": novo_id(), "texto": "Sala 2 livre" })).await;
    let l = certo(&b, Cargo::Recepcao, "GET", &rota, Value::Null).await;
    assert_eq!((&l["itens"][0]["apagado"], &l["itens"][0]["texto"]), (&json!(true), &json!("")));
    certo(&b, G, "POST", "/recados/direta", json!({ "usuario_id": quem(Cargo::Recepcao) })).await;

    let tarefa = json!({ "id": novo_id(), "texto": "Ligar para o laboratório" });
    b.vai_e_volta(G, "POST", "/tarefas", tarefa.clone()).await;
    let mut tarefa = tarefa;
    tarefa["id"] = json!(novo_id());
    certo(&b, G, "POST", "/tarefas", tarefa.clone()).await;
    b.vai_e_volta(G, "POST", &format!("/tarefas/{}/feita", id(&tarefa)), json!({ "versao": 1 })).await;
    let passagem = json!({ "id": novo_id(), "para": quem(Cargo::Recepcao), "texto": "Faltou ligar", "tarefas": [tarefa["id"]] });
    b.vai_e_volta(G, "POST", "/passagem", passagem.clone()).await;
    let mut passagem = passagem;
    passagem["id"] = json!(novo_id());
    certo(&b, G, "POST", "/passagem", passagem.clone()).await;
    let v = b
        .vai_e_volta(
            Cargo::Recepcao,
            "POST",
            &format!("/passagem/{}/lida", id(&passagem)),
            json!({ "pin": apoio::PIN }),
        )
        .await
        .1;
    assert!(
        v["volta"]
            .as_array()
            .unwrap()
            .contains(&json!("A tarefa \"Ligar para o laboratório\" volta para quem estava com ela.")),
        "{v}"
    );

    let aviso = json!({ "id": novo_id(), "titulo": "Reunião na sexta" });
    b.vai_e_volta(G, "POST", "/mural", aviso.clone()).await;
    let mut aviso = aviso;
    aviso["id"] = json!(novo_id());
    certo(&b, G, "POST", "/mural", aviso.clone()).await;
    b.vai_e_volta(G, "DELETE", &format!("/mural/{}", id(&aviso)), Value::Null).await;

    b.vai_e_volta(G, "PUT", "/ajustes/desconto_livre", json!({ "versao": 0, "valor": 1000 })).await;
    let v = b
        .vai_e_volta(G, "PUT", "/horarios", json!({ "dias": [{ "dia": 1, "de_min": 480, "ate_min": 1080 }] }))
        .await
        .1;
    assert!(!v["volta"].as_array().unwrap().is_empty());
    // Com a pausa, o expediente de quem acompanha a clínica vai e volta junto.
    let com_pausa = json!({ "dias": [{ "dia": 2, "de_min": 480, "ate_min": 1080 }],
        "quem_atende": { "pausa": { "de_min": 720, "ate_min": 780 } } });
    b.vai_e_volta(G, "PUT", "/horarios", com_pausa).await;
    b.vai_e_volta(G, "PUT", "/feriados/2031-04-21", json!({ "nome": "Tiradentes" })).await;
    certo(&b, G, "PUT", "/feriados/2031-04-21", json!({ "nome": "Tiradentes" })).await;
    let v = b.vai_e_volta(G, "DELETE", "/feriados/2031-04-21", Value::Null).await.1;
    assert!(
        v["volta"]
            .as_array()
            .unwrap()
            .contains(&json!("O feriado Tiradentes volta, e o dia fica fechado na agenda.")),
        "{v}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_e_mensagem_voltam(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let regra = json!({ "id": novo_id(), "quando": "espera", "limite": 20, "acao": "ligar" });
    b.vai_e_volta(G, "POST", "/regras", regra.clone()).await;
    let mut outra = regra;
    outra["id"] = json!(novo_id());
    certo(&b, G, "POST", "/regras", outra.clone()).await;
    let terceira = json!({ "id": novo_id(), "quando": "espera", "limite": 40, "acao": "quem" });
    certo(&b, G, "POST", "/regras", terceira).await;
    b.vai_e_volta(G, "PATCH", &format!("/regras/{}", id(&outra)), json!({ "versao": 1, "ligada": false }))
        .await;
    let regras: Vec<Uuid> =
        sqlx::query_scalar("select id from regras order by ordem desc").fetch_all(&b.dono).await.unwrap();
    b.vai_e_volta(G, "PUT", "/regras/ordem", json!({ "ids": regras })).await;

    // Hora marcada, dentro do horário de mensagens: com "agora", cada aprovação teria a sua, e refazer não daria igual.
    let msg = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "texto": "Seu horário mudou", "assunto": "aviso",
        "sair_em": "2040-01-09T15:00:00Z" });
    b.vai_e_volta(G, "POST", "/mensagens", msg.clone()).await;
    let mut msg = msg;
    msg["id"] = json!(novo_id());
    certo(&b, G, "POST", "/mensagens", msg.clone()).await;
    let criou = b.passo(0).await;
    let r = format!("/mensagens/{}", id(&msg));
    let versao = async || -> i32 {
        sqlx::query_scalar("select versao from mensagens where id = $1::uuid")
            .bind(id(&msg))
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    b.vai_e_volta(G, "POST", &format!("{r}/cancelar"), json!({ "versao": versao().await })).await;
    b.vai_e_volta(G, "POST", &format!("{r}/aprovar"), json!({ "versao": versao().await })).await;
    certo(&b, G, "POST", &format!("{r}/aprovar"), json!({ "versao": versao().await })).await;
    b.vai_e_volta(G, "POST", &format!("{r}/enviada"), json!({ "versao": versao().await })).await;
    certo(&b, G, "POST", &format!("{r}/enviada"), json!({ "versao": versao().await })).await;
    let v = previa(&b, G, criou).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("mensagem")), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn recado_so_quem_escreveu_e_no_prazo(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let quem = |c: Cargo| b.casas[0].pessoas[&c].id;
    let canal = json!({ "id": novo_id(), "nome": "Recepção", "pessoas": [quem(G), quem(Cargo::Recepcao)] });
    certo(&b, G, "POST", "/recados/canais", canal.clone()).await;
    let criou = b.passo(0).await;
    certo(&b, Cargo::Recepcao, "POST", &format!("/recados/{}", id(&canal)), json!({ "texto": "Oi" })).await;
    let passo = b.passo(0).await;
    let v = previa(&b, G, passo).await;
    assert_eq!((&v["pode"], &v["por_que_nao"]), (&json!(false), &json!("Só quem escreveu apaga o recado.")));
    assert!(previa(&b, G, criou).await["por_que_nao"].as_str().unwrap().starts_with("Já há conversa"));
    sqlx::query("alter table recados disable trigger user").execute(&b.dono).await.unwrap();
    sqlx::query("update recados set enviado_em = now() - interval '61 minutes'")
        .execute(&b.dono)
        .await
        .unwrap();
    let v = previa(&b, Cargo::Recepcao, passo).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("recado")), "{v}");
    // A volta não diz o que estava escrito.
    assert!(!v.to_string().contains("Oi"), "{v}");
}

/// A lista diz o que mudou, de quanto para quanto, e o histórico diz o mesmo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_lista_diz_o_que_mudou(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let item = json!({ "id": novo_id(), "nome": "Agulha", "unidade": "unidade", "unidades": "unidades" });
    certo(&b, G, "POST", "/estoque/itens", item.clone()).await;
    let mov = |tipo: &str, q: i64, lote: &str| {
        json!({ "id": novo_id(), "item_id": item["id"], "tipo": tipo,
        "quantidade": q, "motivo": "Caiu no chão", "lote": (tipo == "entrada").then_some(lote) })
    };
    certo(&b, G, "POST", "/estoque/movimentos", mov("entrada", 50, "A")).await;
    certo(&b, G, "POST", "/estoque/movimentos", mov("entrada", 50, "B")).await;
    certo(&b, G, "POST", "/estoque/movimentos", mov("uso", 80, "")).await;
    certo(&b, G, "PUT", "/feriados/2031-04-21", json!({ "nome": "Tiradentes" })).await;
    certo(&b, G, "PUT", "/ajustes/desconto_livre", json!({ "versao": 0, "valor": 1500 })).await;
    let l = certo(&b, G, "GET", "/passos?todos=true", Value::Null).await;
    let ditos: Vec<(&str, Option<&str>)> = l["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["titulo"].as_str().unwrap(), i["detalhe"].as_str()))
        .collect();
    assert_eq!(
        ditos,
        [
            ("Ajuste da clínica", Some("Desconto que não pede aprovação: 10% para 15%")),
            ("Feriado criado", Some("Nome: Tiradentes. Dia: 21/04/2031")),
            ("Uso de material, Agulha", Some("Quantidade: 80. Motivo: Caiu no chão")),
            ("Entrada no estoque, Agulha", Some("Quantidade: 50. Motivo: Caiu no chão")),
            ("Entrada no estoque, Agulha", Some("Quantidade: 50. Motivo: Caiu no chão")),
            ("Item de estoque criado, Agulha", ditos.last().unwrap().1),
        ]
    );
    let n: i64 =
        sqlx::query_scalar("select count(*) from auditoria where alvo = 'estoque' and acao = 'entrada'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(n, 2, "a entrada também vai para o histórico");
}
