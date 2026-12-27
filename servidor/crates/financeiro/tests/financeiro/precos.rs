use nucleo::{
    Cargo::{Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
    novo_id,
};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::comum::{com, e, palco};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn preco_nasce_muda_e_nao_repete(dono: PgPool) {
    let p = palco(dono).await;
    let rota = format!("/procedimentos/{}", novo_id());
    let novo = json!({ "versao": 0, "nome": " Ultrassom ", "preco": 40_000 });
    let a = p.certo(Gerencia, "PUT", &rota, novo.clone()).await;
    assert_eq!((&a["nome"], &a["versao"], &a["ativo"]), (&json!("Ultrassom"), &json!(1), &json!(true)));
    assert_eq!(p.certo(Gerencia, "PUT", &rota, novo).await, a, "o mesmo pedido dá o mesmo resultado");
    let caro = json!({ "versao": 1, "nome": "Ultrassom", "preco": 45_000 });
    let b = p.certo(Gerencia, "PUT", &rota, caro.clone()).await;
    assert_eq!((&b["preco"], &b["versao"]), (&json!(45_000), &json!(2)));
    assert_eq!(p.certo(Gerencia, "PUT", &rota, caro).await, b);
    let atrasado = json!({ "versao": 1, "nome": "Ultrassom", "preco": 1 });
    assert_eq!(p.erro(Gerencia, "PUT", &rota, atrasado).await, e(409, "versao_antiga"));
    let igual = json!({ "versao": 2, "nome": "Consulta", "preco": 1 });
    assert_eq!(p.erro(Gerencia, "PUT", &rota, igual).await, e(409, "nome_repetido"));
    let negativo = json!({ "versao": 2, "nome": "Ultrassom", "preco": -1 });
    assert_eq!(p.erro(Gerencia, "PUT", &rota, negativo).await, e(422, "valor_invalido"));
    // A mudança de preço fica no histórico, com o valor de antes.
    assert_eq!(p.conta("select count(*) from auditoria where alvo = 'procedimento'").await, 2);
    assert_eq!(p.conta("select (detalhe->>'de')::bigint from auditoria where acao = 'mudou'").await, 40_000);

    let lista = p.certo(Recepcao, "GET", "/procedimentos", Value::Null).await;
    let nomes: Vec<_> =
        lista["itens"].as_array().unwrap().iter().map(|i| i["nome"].as_str().unwrap()).collect();
    assert_eq!(nomes, ["Consulta", "Infiltração", "Ultrassom"]);
    assert_eq!(lista["cursor"], Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn preco_e_convenio_tem_dono(dono: PgPool) {
    let p = palco(dono).await;
    for (rota, id) in [("procedimentos", p.consulta), ("convenios", p.cedro)] {
        let gravar = json!({ "versao": 1, "nome": "Consulta longa", "preco": 1 });
        p.barrados(
            &[Recepcao, Profissional, Enfermagem, Financeiro],
            "PUT",
            &format!("/{rota}/{id}"),
            gravar.clone(),
        )
        .await;
        p.barrados(&[Profissional, Enfermagem], "GET", &format!("/{rota}"), Value::Null).await;
        p.vizinho("PUT", &format!("/{rota}/{id}"), gravar).await;
        let (_, dele) = p.b.pede(1, Gerencia, "GET", &format!("/{rota}"), None).await;
        assert_eq!(dele["itens"], json!([]), "a lista do vizinho é só dele");
    }
    for quem in [Recepcao, Financeiro, Gerencia] {
        assert_eq!(p.certo(quem, "GET", "/convenios", Value::Null).await["itens"][0]["nome"], "Cedro Saúde");
    }
    let rota = format!("/convenios/{}", novo_id());
    let novo = json!({ "versao": 0, "nome": "Lavanda Vida" });
    let a = p.certo(Gerencia, "PUT", &rota, novo.clone()).await;
    assert_eq!(p.certo(Gerencia, "PUT", &rota, novo).await, a);
    let desliga = json!({ "versao": 1, "nome": "Lavanda Vida", "ativo": false });
    assert_eq!(p.certo(Gerencia, "PUT", &rota, desliga).await["ativo"], false);
    let repete = json!({ "versao": 2, "nome": "Cedro Saúde" });
    assert_eq!(p.erro(Gerencia, "PUT", &rota, repete).await, e(409, "nome_repetido"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn autorizacao_conta_sessoes_e_vence(dono: PgPool) {
    let p = palco(dono).await;
    let corpo = json!({ "id": novo_id(), "paciente_id": p.paciente(), "convenio_id": p.cedro,
        "descricao": "Fisioterapia, 10 sessões", "sessoes": 10 });
    let a = p.certo(Recepcao, "POST", "/autorizacoes", corpo.clone()).await;
    assert_eq!(
        (&a["situacao"], &a["dias"], &a["convenio"]["nome"]),
        (&json!("pedida"), &json!(0), &json!("Cedro Saúde"))
    );
    assert_eq!(p.certo(Recepcao, "POST", "/autorizacoes", corpo.clone()).await, a, "dois cliques, um pedido");
    let rota = format!("/autorizacoes/{}", a["id"].as_str().unwrap());

    let ok = json!({ "versao": 1, "situacao": "autorizada", "vence_em": p.hoje.to_string(), "usadas": 9 });
    let b = p.certo(Recepcao, "PATCH", &rota, ok).await;
    assert_eq!((&b["situacao"], &b["usadas"]), (&json!("autorizada"), &json!(9)), "vence hoje, ainda vale");
    let velha = json!({ "versao": 1, "usadas": 10 });
    assert_eq!(p.erro(Recepcao, "PATCH", &rota, velha).await, e(409, "versao_antiga"));
    let demais = json!({ "versao": 2, "usadas": 11 });
    assert_eq!(p.erro(Recepcao, "PATCH", &rota, demais).await, e(422, "sessoes_demais"));
    let c = p.certo(Recepcao, "PATCH", &rota, json!({ "versao": 2, "usadas": 10 })).await;
    assert_eq!(c["situacao"], "usada");
    let c = p.certo(Recepcao, "PATCH", &rota, json!({ "versao": 3, "usadas": 5 })).await;
    assert_eq!(c["situacao"], "autorizada", "corrigiu a conta, volta a valer");
    p.certo(Recepcao, "PATCH", &rota, json!({ "versao": 4, "vence_em": "2020-01-01" })).await;
    let lista = p.certo(Gerencia, "GET", "/autorizacoes", Value::Null).await;
    assert_eq!(lista["itens"][0]["situacao"], "vencida", "vence sozinha");
    let nega = json!({ "versao": 5, "situacao": "negada" });
    assert_eq!(p.erro(Recepcao, "PATCH", &rota, nega).await, e(422, "falta_motivo"));
    let nega =
        json!({ "versao": 5, "situacao": "negada", "motivo": "Falta o laudo do exame", "vence_em": null });
    let n = p.certo(Recepcao, "PATCH", &rota, nega).await;
    assert_eq!((&n["motivo"], &n["vence_em"]), (&json!("Falta o laudo do exame"), &Value::Null));
    for (filtro, quantas) in [("?situacao=negada", 1), ("?situacao=pedida", 0), ("?situacao=abertas", 1)] {
        let l = p.certo(Recepcao, "GET", &format!("/autorizacoes{filtro}"), Value::Null).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), quantas, "{filtro}");
    }

    p.vizinho("PATCH", &rota, json!({ "versao": 6, "usadas": 1 })).await;
    p.vizinho("POST", "/autorizacoes", crate::comum::com(corpo.clone(), json!({ "id": novo_id() }))).await;
    p.barrados(&[Profissional, Enfermagem, Financeiro], "GET", "/autorizacoes", Value::Null).await;
    p.barrados(&[Profissional, Enfermagem, Financeiro], "POST", "/autorizacoes", corpo).await;
    p.barrados(&[Profissional, Financeiro], "PATCH", &rota, json!({ "versao": 6 })).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn reajuste_grava_o_que_foi_visto_e_volta_inteiro(dono: PgPool) {
    let p = palco(dono).await;
    let casa = p.b.casas[0].id;
    let tipo = novo_id();
    for sql in [
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Consulta', 45, 30000)",
        "insert into profissional_tipos (clinica_id, profissional_id, tipo_id) select $1, id, $2 from profissionais where clinica_id = $1",
    ] {
        sqlx::query(sql).bind(casa).bind(tipo).execute(&p.b.dono).await.unwrap();
    }
    // O preço do atendimento, o de quem atende (zero é o da casa) e a versão.
    let do_tipo = async || -> (i64, i64, i32) {
        sqlx::query_as(
            "select t.preco, coalesce(p.preco, 0), t.versao from tipos_atendimento t join profissional_tipos p \
             on p.clinica_id = t.clinica_id and p.tipo_id = t.id where t.id = $1 and p.profissional_id = $2",
        )
        .bind(tipo)
        .bind(p.marina())
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
    };
    let antes = do_tipo().await;
    let lista = p.certo(Gerencia, "GET", "/procedimentos", Value::Null).await["itens"].clone();
    let linha = |x: &Value, preco: i64| json!({ "id": x["id"], "versao": x["versao"], "preco": preco });
    let novo = json!({ "id": tipo, "versao": antes.2, "preco": 33_000,
        "pessoas": [{ "id": p.marina(), "preco": 35_000 }] });
    let corpo = json!({ "atendimentos": [novo], "procedimentos": [linha(&lista[0], 44_000), linha(&lista[1], 66_000)] });

    let rota = "/precos/reajuste";
    p.barrados(&[Recepcao, Profissional, Enfermagem, Financeiro], "POST", rota, corpo.clone()).await;
    let (st, v) = p.b.pede(1, Gerencia, "POST", rota, Some(corpo.clone())).await;
    assert_eq!(
        (st.as_u16(), &v["erro"]["codigo"]),
        (409, &json!("versao_antiga")),
        "o preço do vizinho não muda"
    );
    assert_eq!(p.erro(Gerencia, "POST", rota, json!({})).await, e(422, "nada_escolhido"));
    let dobrado = json!({ "procedimentos": [linha(&lista[0], 1), linha(&lista[0], 2)] });
    assert_eq!(p.erro(Gerencia, "POST", rota, dobrado).await, e(422, "valor_invalido"));

    // Dois pedidos iguais ao mesmo tempo: os preços sobem uma vez só.
    let (a, b) = tokio::join!(
        p.pede(Gerencia, "POST", rota, corpo.clone()),
        p.pede(Gerencia, "POST", rota, corpo.clone())
    );
    let mut st = [a.0.as_u16(), b.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [200, 409], "{a:?} {b:?}");
    let agora = p.certo(Gerencia, "GET", "/procedimentos", Value::Null).await["itens"].clone();
    assert_eq!((&agora[0]["preco"], &agora[1]["preco"]), (&json!(44_000), &json!(66_000)));
    let t = do_tipo().await;
    assert_eq!((t.0, t.1), (33_000, 35_000));

    let passo = p.b.passo(0).await;

    // Uma linha velha segura todas: ou entra a prévia inteira, ou nada.
    let meio = json!({ "procedimentos": [linha(&agora[0], 1), linha(&lista[1], 2)] });
    assert_eq!(p.erro(Gerencia, "POST", rota, meio).await, e(409, "versao_antiga"));
    let igual = p.certo(Gerencia, "GET", "/procedimentos", Value::Null).await["itens"].clone();
    assert_eq!(igual, agora);

    // Um passo só desfaz os três preços e o da pessoa.
    assert!(p.b.volta(0, Gerencia, passo, "desfazer").await.0.is_success());
    let volta = p.certo(Gerencia, "GET", "/procedimentos", Value::Null).await["itens"].clone();
    assert_eq!((&volta[0]["preco"], &volta[1]["preco"]), (&lista[0]["preco"], &lista[1]["preco"]));
    let t = do_tipo().await;
    assert_eq!((t.0, t.1), (antes.0, antes.1));
}

/// Maiúscula e acento não fazem outro nome.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nome_igual_com_outra_letra_nao_entra(dono: PgPool) {
    let p = palco(dono).await;
    for (rota, extra) in [("/convenios", json!({})), ("/procedimentos", json!({ "preco": 100 }))] {
        let novo = |nome: &str| com(json!({ "versao": 0, "nome": nome }), extra.clone());
        let id = format!("{rota}/{}", novo_id());
        p.certo(Gerencia, "PUT", &id, novo("São Lucas")).await;
        let outro = format!("{rota}/{}", novo_id());
        assert_eq!(p.erro(Gerencia, "PUT", &outro, novo("SAO LUCAS")).await, e(409, "nome_repetido"));
        p.certo(Gerencia, "PUT", &id, com(novo("São LUCAS"), json!({ "versao": 1 }))).await;
    }
}
