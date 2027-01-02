use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::comum::{Palco, com, palco, rota};

const F: Cargo = Cargo::Financeiro;

impl Palco {
    async fn vai(&self, metodo: &str, rota: &str, corpo: Value) -> Value {
        self.b.vai_e_volta(Cargo::Gerencia, metodo, rota, corpo).await.1
    }
    async fn previsto(&self, mais: Value) -> Value {
        let corpo = json!({ "id": novo_id(), "tipo": "entrada", "descricao": "Consulta", "valor": 40_000,
            "vence_em": self.hoje.to_string(), "paciente_id": self.paciente() });
        self.certo(F, "POST", "/caixa", com(corpo, mais)).await["itens"][0].clone()
    }
    async fn produzido(&self, p: &Value) -> Value {
        sqlx::query_scalar("select to_jsonb(p) from producao p where id = $1::uuid")
            .bind(p["id"].as_str().unwrap())
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }
    async fn previa(&self, passo: Uuid) -> Value {
        self.certo(Cargo::Gerencia, "GET", &format!("/passos/{passo}/desfazer"), Value::Null).await
    }
}

fn nao_pode(v: &Value, trecho: &str, acao: &str) {
    assert_eq!(v["pode"], false, "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains(trecho), "{v}");
    assert_eq!(v["no_lugar"]["acao"], acao, "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn caixa_e_producao_vao_voltam_e_vao_de_novo(dono: PgPool) {
    let p = palco(dono).await;
    let pin = apoio::PIN;
    let feito = p.atende(json!({ "desconto": 1000 })).await;
    let lancar = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "producao": [feito["id"]] });
    let v = p.vai("POST", "/caixa", lancar.clone()).await;
    assert_eq!(v["volta"][0], "Consulta, R$ 400,00, fica cancelado no caixa.", "{v}");
    let l = p.certo(F, "POST", "/caixa", lancar).await["itens"][0].clone();

    let r = rota("/caixa/{}/desconto", &l);
    p.vai("POST", &r, json!({ "versao": 1, "valor": 5000, "motivo": "Cliente antigo", "pin": pin })).await;
    let v = l_versao(&p, &l).await;
    let r = rota("/caixa/{}/confirmar", &l);
    let v = p.vai("POST", &r, json!({ "versao": v, "forma": "credito", "taxa": 1200 })).await;
    assert_eq!(v["pede"], json!({ "motivo": true, "pin": true }), "{v}");
    assert_eq!(
        v["volta"][1],
        "O atendimento de Nair Coelho com Dra. Marina volta de recebido para esperando pagamento.",
        "{v}"
    );
    let l = p.confirma(&com(l.clone(), json!({ "versao": l_versao(&p, &l).await })), 1200).await;

    let versao = async || l_versao(&p, &l).await;
    let corpo = json!({ "versao": versao().await, "forma": "pix", "motivo": "Era Pix" });
    let v = p.vai("POST", &rota("/caixa/{}/forma", &l), corpo).await;
    assert_eq!(v["volta"][0], "Consulta volta a ser R$ 400,00 em crédito.");
    let partes =
        json!([{ "forma": "pix", "valor": 25_000 }, { "forma": "credito", "valor": 15_000, "taxa": 450 }]);
    let corpo = json!({ "versao": versao().await, "partes": partes, "motivo": "Metade no Pix" });
    p.vai("POST", &rota("/caixa/{}/dividir", &l), corpo).await;
    for valor in [Some(10_000), None] {
        let corpo = json!({ "versao": versao().await, "valor": valor, "forma": "pix", "motivo": "Cobrou a mais", "pin": pin });
        let v = p.vai("POST", &rota("/caixa/{}/devolver", &l), corpo).await;
        assert!(v["fica"][0].as_str().unwrap().starts_with("O sistema não busca o dinheiro"), "{v}");
    }
    let corpo = json!({ "versao": versao().await, "motivo": "Lançado errado", "pin": pin });
    p.vai("POST", &rota("/caixa/{}/cancelar", &l), corpo).await;

    let outro = json!({ "id": novo_id(), "profissional_id": p.marina(), "paciente_id": p.paciente(), "procedimento_id": p.consulta });
    p.vai("POST", "/producao", outro).await;
    let v = p.atende(json!({})).await;
    for corpo in [
        json!({ "valor": 35_000 }),
        json!({ "situacao": "glosa", "explicacao": "Convênio negou" }),
        json!({ "profissional_id": p.davi }),
    ] {
        let agora = p.produzido(&v).await["versao"].clone();
        p.vai("PATCH", &rota("/producao/{}", &v), com(corpo, json!({ "versao": agora }))).await;
    }
}

async fn l_versao(p: &Palco, l: &Value) -> i32 {
    sqlx::query_scalar("select versao from lancamentos where id = $1::uuid")
        .bind(l["id"].as_str().unwrap())
        .fetch_one(&p.b.dono)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn orcamento_autorizacao_precos_e_regras_voltam(dono: PgPool) {
    let p = palco(dono).await;
    let montar = json!({ "paciente_id": p.paciente(), "titulo": "Três sessões", "parcelas": 3,
        "itens": [{ "procedimento_id": p.consulta, "quantidade": 3 }] });
    p.vai("POST", "/orcamentos", montar.clone()).await;
    let o = p.certo(F, "POST", "/orcamentos", montar.clone()).await;
    let r = rota("/orcamentos/{}", &o);
    let menor = com(
        montar,
        json!({ "versao": 1, "titulo": "Uma sessão",
        "itens": [{ "descricao": "Avaliação", "preco": 10_000, "quantidade": 1 }, { "procedimento_id": p.consulta, "quantidade": 1 }] }),
    );
    p.vai("PUT", &r, menor).await;
    let versao = async || p.certo(F, "GET", &r, Value::Null).await["versao"].clone();
    let v = p.vai("POST", &format!("{r}/enviar"), json!({ "versao": versao().await })).await;
    assert_eq!(v["volta"][0], "O orçamento de Nair Coelho volta de enviado para rascunho.", "{v}");
    p.certo(F, "POST", &format!("{r}/enviar"), json!({ "versao": versao().await })).await;
    for corpo in [
        json!({ "resposta": "recusou", "texto": "Achou caro" }),
        json!({ "resposta": "pensando" }),
        json!({ "resposta": "fechou" }),
    ] {
        p.vai("POST", &format!("{r}/resposta"), com(corpo, json!({ "versao": versao().await }))).await;
    }
    // Fechou, desfez e fechou de novo: as parcelas nascem outra vez, sem esbarrar nas canceladas.
    p.certo(F, "POST", &format!("{r}/resposta"), json!({ "resposta": "fechou", "versao": versao().await }))
        .await;
    assert_eq!(p.conta("select count(*) from lancamentos where situacao = 'previsto'").await, 3);
    // Uma parcela já paga vem junto, e a pessoa vê isso antes de dizer sim.
    let fechou = p.b.passo(0).await;
    let parcela: Value = sqlx::query_scalar(
        "select to_jsonb(l) from lancamentos l where situacao = 'previsto' and parcela = 1",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    p.confirma(&parcela, 0).await;
    let v = p.previa(fechou).await;
    assert_eq!(
        (v["junto"].as_array().unwrap().len(), &v["junto"][0]["obrigatorio"], &v["pede"]["pin"]),
        (1, &json!(true), &json!(true)),
        "{v}"
    );

    let pede = json!({ "paciente_id": p.paciente(), "convenio_id": p.cedro, "descricao": "Fisioterapia", "sessoes": 2 });
    p.vai("POST", "/autorizacoes", pede.clone()).await;
    let a = p.certo(Cargo::Gerencia, "POST", "/autorizacoes", pede).await;
    p.vai("PATCH", &rota("/autorizacoes/{}", &a), json!({ "versao": 1, "situacao": "autorizada" })).await;
    let id = novo_id();
    for (que, corpo) in [
        ("procedimentos", json!({ "nome": "Laser", "preco": 9000 })),
        ("convenios", json!({ "nome": "Vale Verde" })),
    ] {
        let r = format!("/{que}/{id}");
        p.vai("PUT", &r, com(corpo.clone(), json!({ "versao": 0 }))).await;
        p.certo(Cargo::Gerencia, "PUT", &r, com(corpo.clone(), json!({ "versao": 0 }))).await;
        p.vai("PUT", &r, com(corpo, json!({ "versao": 1, "nome": "Outro nome" }))).await;
    }
    p.vai("PUT", &format!("/metas/{}", p.mes()), json!({ "versao": 0, "valor": 1_000_000 })).await;
    let regra =
        json!({ "profissional_id": p.marina(), "tipo": "percentual", "valor": 5000, "de": "2020-01-01" });
    p.vai("POST", "/repasses/regras", regra).await;
    let g = p.regra(json!({})).await;
    p.vai("POST", &rota("/repasses/regras/{}/encerrar", &g), json!({ "ate": p.hoje.to_string() })).await;
    let ajuste =
        json!({ "profissional_id": p.marina(), "mes": p.mes(), "valor": -5000, "motivo": "Material" });
    let v = p.vai("POST", "/repasses/ajustes", ajuste).await;
    assert_eq!(v["volta"][0], "O ajuste de -R$ 50,00 sai do repasse de Dra. Marina.", "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolver_em_partes_fecha_a_conta(dono: PgPool) {
    let p = palco(dono).await;
    let (a, b) = (p.atende(json!({})).await, p.atende(json!({ "valor": 20_000 })).await);
    let l = p.paga(&[&a, &b], 60_000, 1800).await;
    let r = rota("/caixa/{}/devolver", &l);
    let pede = |versao: i32, id: Uuid, valor: Option<i64>| json!({ "versao": versao, "id": id, "valor": valor, "forma": "pix", "motivo": "Combinado", "pin": apoio::PIN });
    let id = novo_id();
    let feito = p.certo(F, "POST", &r, pede(2, id, Some(15_000))).await;
    assert_eq!(
        (&feito["pagamento"]["devolvido"], &feito["devolucao"]["estorno_de"]),
        (&json!(15_000), &l["id"])
    );
    // Dois cliques: uma devolução.
    p.certo(F, "POST", &r, pede(2, id, Some(15_000))).await;
    assert_eq!(p.conta("select count(*) from lancamentos where estorno_de is not null").await, 1);
    let (x, y) = (p.produzido(&a).await, p.produzido(&b).await);
    assert_eq!(
        (&x["desconto"], &y["desconto"]),
        (&json!(10_000), &json!(5_000)),
        "cada linha com a parte dela"
    );
    assert_eq!(p.erro(F, "POST", &r, pede(3, novo_id(), Some(45_001))).await, (422, "estorno_maior".into()));
    assert_eq!(p.erro(F, "POST", &r, pede(2, novo_id(), Some(1))).await, (409, "versao_antiga".into()));
    let cancelar = json!({ "versao": 3, "motivo": "Lançado errado", "pin": apoio::PIN });
    assert_eq!(
        p.erro(F, "POST", &rota("/caixa/{}/cancelar", &l), cancelar).await,
        (409, "ja_devolvido".into())
    );
    // O resto: as linhas voltam a esperar, sem o abatimento.
    p.certo(F, "POST", &r, pede(3, novo_id(), None)).await;
    let x = p.produzido(&a).await;
    assert_eq!(
        (&x["situacao"], &x["desconto"], &x["taxa"], &x["desconto_nome"]),
        (&json!("aguarda"), &json!(0), &json!(0), &Value::Null)
    );
    // Desfazer a primeira devolução chama a segunda junto.
    let passos: Vec<Uuid> = sqlx::query_scalar("select id from passos where acao = 'devolveu' order by id")
        .fetch_all(&p.b.dono)
        .await
        .unwrap();
    let v = p.previa(passos[0]).await;
    assert_eq!(v["junto"][0]["id"], json!(passos[1]), "{v}");
    let (st, v) = p.b.volta(0, F, passos[0], "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let x = p.produzido(&a).await;
    assert_eq!((&x["situacao"], &x["desconto"], &x["taxa"]), (&json!("recebido"), &json!(0), &json!(1200)));
    p.barrados(&[Cargo::Recepcao, Cargo::Enfermagem, Cargo::Profissional], "POST", &r, pede(3, id, None))
        .await;
    p.vizinho("POST", &r, pede(3, id, None)).await;
    p.vizinho("GET", &format!("/passos/{}/desfazer", passos[0]), Value::Null).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mes_fechado_mostra_o_caminho(dono: PgPool) {
    let p = palco(dono).await;
    let mes = p.mes();
    p.regra(json!({})).await;
    let a = p.atende(json!({})).await;
    let lancou = p.b.passo(0).await;
    let l = p.paga(&[&a], 40_000, 0).await;
    let confirmou = p.b.passo(0).await;
    let total = p.repasses(&mes).await["total"].clone();
    assert_eq!(total, 20_000);

    let fechar = json!({ "mes": mes, "pin": apoio::PIN, "conferido": total });
    let v = p.vai("POST", "/repasses/fechar", fechar.clone()).await;
    assert_eq!(v["volta"][0], "O repasse de Dra. Marina, R$ 200,00, volta a ficar aberto.", "{v}");
    p.certo(F, "POST", "/repasses/fechar", fechar.clone()).await;
    // Dinheiro que já entrou no repasse não volta de carona.
    nao_pode(&p.previa(confirmou).await, "repasse fechado", "devolver");
    nao_pode(&p.previa(lancou).await, "repasse fechado", "devolver");
    let (st, _) = p.b.volta(0, F, confirmou, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "a prévia responde, e nada muda");

    // Devolver em parte com o mês fechado vira ajuste no próximo, e desfazer tira o ajuste.
    let corpo = json!({ "versao": l["versao"], "valor": 10_000, "forma": "pix", "motivo": "Desconto combinado", "pin": apoio::PIN });
    p.vai("POST", &rota("/caixa/{}/devolver", &l), corpo).await;
    let corpo = json!({ "versao": l_versao(&p, &l).await, "valor": 10_000, "forma": "pix", "motivo": "Desconto combinado", "pin": apoio::PIN });
    p.certo(F, "POST", &rota("/caixa/{}/devolver", &l), corpo).await;
    let corpo =
        json!({ "versao": l_versao(&p, &l).await, "forma": "pix", "motivo": "O resto", "pin": apoio::PIN });
    assert_eq!(p.repasses(&p.outro_mes()).await["total"], -5_000);
    p.certo(F, "POST", &rota("/caixa/{}/devolver", &l), corpo).await;
    assert_eq!(
        p.repasses(&p.outro_mes()).await["total"],
        -20_000,
        "no fim, desconta o repasse inteiro e só ele"
    );

    // Reabrir: guarda o fechamento, solta as linhas e tira a saída prevista do caixa.
    let reabrir = json!({ "mes": mes, "pin": apoio::PIN, "motivo": "Faltou um atendimento" });
    let v = p.vai("POST", "/repasses/reabrir", reabrir.clone()).await;
    assert_eq!(
        v["volta"][0], "O repasse de Dra. Marina, R$ 200,00, volta a ficar fechado como estava.",
        "{v}"
    );
    let aberto = p.certo(F, "POST", "/repasses/reabrir", reabrir.clone()).await;
    let reabriu = p.b.passo(0).await;
    assert_eq!(
        (&aberto["fechado"], &aberto["reabertos"].as_array().unwrap().last().unwrap()["motivo"]),
        (&Value::Null, &json!("Faltou um atendimento"))
    );
    assert_eq!(
        p.conta("select count(*) from lancamentos where repasse_de is not null and situacao = 'previsto'")
            .await,
        0
    );
    assert_eq!(p.erro(F, "POST", "/repasses/reabrir", reabrir.clone()).await, (409, "mes_aberto".into()));
    // Entrou coisa nova: fechar de novo com os números velhos perderia o atendimento.
    let nova = p.atende(json!({})).await;
    p.paga(&[&nova], 40_000, 0).await;
    nao_pode(&p.previa(reabriu).await, "mudou depois que foi reaberto", "fechar_mes");
    let total = p.repasses(&mes).await["total"].clone();
    p.certo(F, "POST", "/repasses/fechar", json!({ "mes": mes, "pin": apoio::PIN, "conferido": total }))
        .await;
    let fechou = p.b.passo(0).await;
    // Pago, não se reabre por baixo.
    let saida: Value = sqlx::query_scalar(
        "select to_jsonb(l) from lancamentos l where repasse_de is not null and situacao = 'previsto'",
    )
    .fetch_one(&p.b.dono)
    .await
    .unwrap();
    p.confirma(&saida, 0).await;
    assert_eq!(p.erro(F, "POST", "/repasses/reabrir", reabrir.clone()).await, (409, "repasse_pago".into()));
    nao_pode(&p.previa(fechou).await, "já foi pago", "ajustar_repasse");
    p.barrados(
        &[Cargo::Recepcao, Cargo::Enfermagem, Cargo::Profissional],
        "POST",
        "/repasses/reabrir",
        reabrir,
    )
    .await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_pedidos_ao_mesmo_tempo_devolvem_uma_vez(dono: PgPool) {
    let p = palco(dono).await;
    let l = p.previsto(json!({})).await;
    let l = p.confirma(&l, 0).await;
    let r = rota("/caixa/{}/devolver", &l);
    let pede = || {
        p.pede(
            F,
            "POST",
            &r,
            json!({ "versao": l["versao"], "forma": "pix", "motivo": "Duas pessoas", "pin": apoio::PIN }),
        )
    };
    let (a, b) = tokio::join!(pede(), pede());
    assert_eq!([a.0, b.0].iter().filter(|s| s.is_success()).count(), 1, "{a:?} {b:?}");
    assert_eq!(
        p.conta("select sum(valor)::bigint from lancamentos where estorno_de is not null").await,
        40_000
    );
    let passo = p.b.passo(0).await;
    let (a, b) =
        tokio::join!(p.b.volta(0, F, passo, "desfazer"), p.b.volta(0, Cargo::Gerencia, passo, "desfazer"));
    assert_eq!(
        [&a, &b].iter().filter(|r| r.0.is_success() && r.1["passo"].is_string()).count(),
        1,
        "{a:?} {b:?}"
    );
    assert_eq!(
        p.conta("select count(*) from lancamentos where estorno_de is not null and situacao = 'confirmado'")
            .await,
        0
    );
}

/// Pago em parte: a prévia diz quanto volta para a conta de quem, sem frase cortada nem palavra de dentro da casa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pago_em_parte_diz_que_a_conta_volta_inteira(dono: PgPool) {
    let p = palco(dono).await;
    let feito = p.atende(json!({})).await;
    let lancar = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 40_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente(), "producao": [feito["id"]] });
    let l = p.certo(F, "POST", "/caixa", lancar).await["itens"][0].clone();
    let corpo = json!({ "versao": l["versao"], "forma": "pix", "valor": 25_000 });
    let v = p.vai("POST", &rota("/caixa/{}/confirmar", &l), corpo).await;
    let volta: Vec<&str> = v["volta"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert!(
        volta.contains(&"A conta de Nair Coelho volta a ficar em aberto, com R$ 400,00 a receber."),
        "{volta:?}"
    );
    for frase in &volta {
        assert!(!frase.contains("em nada") && !frase.contains("produção"), "{volta:?}");
    }
}

/// Pagamento trazido de outro sistema, já recebido e sem forma: dividir e desfazer não reabre a conta de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trazido_sem_forma_dividido_volta_recebido(dono: PgPool) {
    let p = palco(dono).await;
    let (clinica, de, id) = (p.b.casas[0].id, novo_id(), novo_id());
    sqlx::query(
        "with u as (select id from usuarios where clinica_id = $1 limit 1), \
              i as (insert into importacoes (clinica_id, id, tipo, arquivo, situacao, colunas, total, criada_por) \
                    select $1, $2, 'financeiro', 'caixa.csv', 'pronta', '[]', 1, u.id from u returning id) \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, vence_em, dia, \
             confirmado_em, confirmado_por, paciente_id, criado_por, trazido_de, trazida_linha) \
         select $1, $3, 'entrada', 'confirmado', 'Consulta', 'consultas', 40000, $4, $4, now(), u.id, $5, u.id, i.id, 1 from u, i",
    )
    .bind(clinica)
    .bind(de)
    .bind(id)
    .bind(p.hoje)
    .bind(p.paciente())
    .execute(&p.b.dono)
    .await
    .unwrap();
    let partes = json!([{ "forma": "pix", "valor": 25_000 }, { "forma": "dinheiro", "valor": 15_000 }]);
    let corpo = json!({ "versao": 1, "partes": partes, "motivo": "Foi metade no Pix" });
    let v = p.vai("POST", &format!("/caixa/{id}/dividir"), corpo).await;
    let volta: Vec<&str> = v["volta"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    assert!(volta.contains(&"Consulta volta a ser R$ 400,00, sem forma de pagamento."), "{volta:?}");
    for frase in &volta {
        assert!(!frase.contains("em aberto") && !frase.contains("em nada"), "{volta:?}");
    }
    assert_eq!(
        p.conta("select count(*) from lancamentos where trazido_de is not null and situacao = 'confirmado' and valor = 40000 and forma is null").await,
        1
    );
}

/// O desconto de uma conta já recebida não volta: o caixa passaria a esperar um dinheiro que não entrou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desconto_ja_recebido_diz_o_caminho(dono: PgPool) {
    let p = palco(dono).await;
    let corpo = json!({ "tipo": "entrada", "descricao": "Consulta", "valor": 42_000, "vence_em": p.hoje.to_string(),
        "paciente_id": p.paciente() });
    let l = p.certo(F, "POST", "/caixa", corpo).await["itens"][0].clone();
    let corpo = json!({ "versao": 1, "valor": 2_000, "pin": apoio::PIN, "motivo": "Combinado" });
    let l = p.certo(F, "POST", &rota("/caixa/{}/desconto", &l), corpo).await;
    let desconto = p.b.passo(0).await;
    p.confirma(&l, 0).await;
    let (_, v) = p.b.volta(0, F, desconto, "desfazer").await;
    assert_eq!(v["pode"], false, "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().starts_with("Este desconto já foi recebido"), "{v}");
    assert_eq!((&v["no_lugar"]["acao"], &v["no_lugar"]["id"]), (&json!("abrir_lancamento"), &l["id"]), "{v}");
    let agora = p.conta("select valor from lancamentos where situacao = 'confirmado'").await;
    assert_eq!(agora, 40_000);
}
