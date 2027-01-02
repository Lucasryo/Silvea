#![allow(clippy::unwrap_used)]
mod comum;
use apoio::Banca;
use axum::http::StatusCode;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Banca com os módulos ligados nas duas clínicas, para o vizinho falhar pelo motivo certo.
async fn ligada(dono: PgPool) -> Banca {
    let b = banca(dono).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select c.id, m, 'ligado' from clinicas c, unnest('{arcada_3d,infusao}'::text[]) m")
        .execute(&b.dono).await.unwrap();
    // A arcada é da odonto e a infusão é da médica: a clínica de teste tem as duas.
    b.atende(&["medica", "odonto"]).await;
    b
}

fn bolsa(n: u128, nome: &str) -> Value {
    json!({ "id": Uuid::from_u128(n), "medicamento": nome, "dose": "1 g", "diluente": "Soro 0,9%", "volume_ml": 100, "minutos": 30, "via": "ev" })
}

async fn folha(b: &Banca, itens: Value) -> Value {
    let (st, f) = medica(
        b,
        "POST",
        "/infusoes",
        json!({ "paciente_id": b.casas[0].paciente, "inicio": "2026-12-21T13:00:00Z", "itens": itens }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{f}");
    f
}

fn rota(f: &Value, fim: &str) -> String {
    format!("/infusoes/{}{fim}", f["id"].as_str().unwrap())
}

async fn assinada(b: &Banca, itens: Value) -> Value {
    let f = folha(b, itens).await;
    let cientes: Vec<Value> = f["avisos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| json!({ "id": a["id"], "justificativa": "Sem outra opção hoje" }))
        .collect();
    let (st, f) =
        medica(b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468", "cientes": cientes }))
            .await;
    assert_eq!(st, StatusCode::OK, "{f}");
    f
}

async fn checa(b: &Banca, f: &Value, corpo: Value) -> (StatusCode, Value) {
    b.pede(0, Enfermagem, "POST", &rota(f, "/checagens"), Some(corpo)).await
}

async fn alergia(b: &Banca, substancia: &str) {
    let r = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    assert_eq!(medica(b, "POST", &r, json!({ "substancia": substancia })).await.0, StatusCode::CREATED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn infusao_do_rascunho_ao_encerramento(dono: PgPool) {
    let b = ligada(dono).await;
    let sos = json!({ "id": Uuid::from_u128(3), "medicamento": "Ondansetrona", "dose": "4 mg", "via": "im", "se_necessario": true });
    let f = assinada(&b, json!([bolsa(1, "Cetoprofeno"), bolsa(2, "Dexametasona"), sos])).await;
    assert_eq!(
        (&f["itens"][0]["gotas_min"], &f["itens"][1]["previsto_em"]),
        (&json!(67.0), &json!("2026-12-21T13:35:00Z")),
        "{f}"
    );
    assert_eq!(f["itens"][2]["previsto_em"], json!(null));
    assert_eq!(f["resumo_hash"].as_str().unwrap().len(), 64);

    // Quem prescreveu não checa, nem pela rota nem direto no banco.
    let (i1, i2) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let dela = medica(&b, "POST", &rota(&f, "/checagens"), json!({ "item_id": i1, "tipo": "feito" })).await;
    assert_eq!(codigo(&dela).0, 403, "só quem checa infusão: {}", dela.1);
    for (metodo, qual, corpo) in [
        ("PUT", "/poltrona", json!({ "versao": 2, "poltrona": 1 })),
        ("POST", "/encerrar", json!({ "versao": 2, "pin": "2468" })),
    ] {
        let r = medica(&b, metodo, &rota(&f, qual), corpo).await;
        assert_eq!(codigo(&r).0, 403, "{qual} também: {}", r.1);
    }
    // A clínica pode dar a permissão a quem prescreve. Mesmo assim, a própria folha ela não checa.
    let da = async |bits: i64| {
        sqlx::query(
            "update usuarios set permissoes_mais = $2 where clinica_id = $1 and cargo = 'Profissional'",
        )
        .bind(b.casas[0].id)
        .bind(bits)
        .execute(&b.dono)
        .await
        .unwrap();
        b.app.esquece(b.casas[0].id).await;
    };
    da(1 << nucleo::Permissao::ChecarInfusao as i64).await;
    let dela = medica(&b, "POST", &rota(&f, "/checagens"), json!({ "item_id": i1, "tipo": "feito" })).await;
    assert_eq!(codigo(&dela), (409, "duas_pessoas"));
    da(0).await;
    let id = novo_id();
    let feito = json!({ "id": id, "item_id": i1, "tipo": "feito" });
    let (st, v) = checa(&b, &f, feito.clone()).await;
    assert_eq!(
        (st, &v["situacao"], &v["faltam"]),
        (StatusCode::CREATED, &json!("em_curso"), &json!(1)),
        "{v}"
    );
    assert_eq!(
        checa(&b, &f, feito).await.1["checagens"].as_array().unwrap().len(),
        1,
        "o mesmo pedido de novo"
    );
    assert_eq!(codigo(&checa(&b, &f, json!({ "item_id": i1, "tipo": "feito" })).await), (409, "ja_checado"));
    assert_eq!(
        codigo(&checa(&b, &f, json!({ "item_id": i2, "tipo": "nao_feito" })).await),
        (422, "falta_motivo")
    );
    assert_eq!(
        codigo(
            &checa(&b, &f, json!({ "item_id": i2, "tipo": "feito", "hora": "2099-01-01T00:00:00Z" })).await
        ),
        (422, "hora_futura")
    );
    assert_eq!(
        codigo(&checa(&b, &f, json!({ "item_id": novo_id(), "tipo": "feito" })).await),
        (422, "item_invalido")
    );

    // Antes da assinatura só com o porquê, que fica escrito.
    let hora: String =
        sqlx::query_scalar("select to_char(now() - interval '30 minutes', 'YYYY-MM-DD\"T\"HH24:MI:SSOF:00')")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let cedo = json!({ "item_id": i2, "tipo": "feito", "hora": hora });
    assert_eq!(codigo(&checa(&b, &f, cedo).await), (422, "antes_da_prescricao"));

    // Errou: a linha nova diz o que era, e a antiga fica.
    let sem = json!({ "item_id": i1, "tipo": "nao_feito", "motivo": "Paciente recusou", "corrige": id });
    assert_eq!(codigo(&checa(&b, &f, sem).await), (422, "falta_motivo"));
    let com = json!({ "item_id": i1, "tipo": "nao_feito", "motivo": "Paciente recusou", "corrige": id, "correcao": "Toquei no item errado" });
    let (st, v) = checa(&b, &f, com.clone()).await;
    assert_eq!(
        (st, &v["checagens"][0]["corrigida"], &v["checagens"][1]["corrigida"]),
        (StatusCode::CREATED, &json!(true), &json!(false)),
        "{v}"
    );
    assert_eq!(codigo(&checa(&b, &f, com).await), (409, "ja_corrigido"));

    let fim = |v: &Value| Some(json!({ "versao": v["versao"], "pin": "2468" }));
    let r = b.pede(0, Enfermagem, "POST", &rota(&f, "/encerrar"), fim(&v)).await;
    assert_eq!(codigo(&r), (409, "falta_checar"));
    let (_, v) = checa(&b, &f, json!({ "item_id": i2, "tipo": "feito" })).await;
    let (st, v) = b.pede(0, Enfermagem, "POST", &rota(&f, "/encerrar"), fim(&v)).await;
    assert_eq!(
        (st, &v["situacao"]),
        (StatusCode::OK, &json!("encerrada")),
        "o que é só se precisar não trava: {v}"
    );

    // A via da sala leva o que foi registrado; a prescrição fica como saiu.
    let (st, papel) = b.papel(0, Enfermagem, &rota(&f, "/papel?via=sala")).await;
    assert_eq!(st, StatusCode::OK, "{papel}");
    assert!(papel.contains("1. Cetoprofeno: Paciente recusou"), "{papel}");
    let (_, limpa) = b.papel(0, Enfermagem, &rota(&f, "/papel")).await;
    assert!(limpa.contains("Cetoprofeno") && !limpa.contains("recusou"), "{limpa}");
    // A gerência não abre prontuário: quem bate na porta aqui é o profissional da casa ao lado.
    let (st, v) = b.papel(1, Profissional, &rota(&f, "/papel?via=sala")).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
    assert_eq!(
        codigo(&checa(&b, &f, json!({ "item_id": i2, "tipo": "feito" })).await),
        (409, "folha_fechada")
    );

    for sql in [
        "update infusoes set itens = '[]'",
        "update infusoes set situacao = 'em_curso', encerrada_em = null, encerrada_por = null",
    ] {
        assert!(pelo_sql(&b, sql).await.contains("não pode ser alterad"), "{sql}");
    }
    for sql in ["update checagens set tipo = 'feito'", "delete from checagens", "delete from infusoes"] {
        assert!(pelo_sql(&b, sql).await.contains("permission denied"), "{sql}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_toques_juntos_viram_uma_dose(dono: PgPool) {
    let b = ligada(dono).await;
    let f = assinada(&b, json!([bolsa(1, "Cetoprofeno")])).await;
    let c = json!({ "item_id": Uuid::from_u128(1), "tipo": "feito" });
    let (x, y) = tokio::join!(checa(&b, &f, c.clone()), checa(&b, &f, c));
    let mut st = [x.0.as_u16(), y.0.as_u16()];
    st.sort_unstable();
    assert_eq!(st, [201, 409], "{} {}", x.1, y.1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_trava_a_folha_igual_a_receita(dono: PgPool) {
    let b = ligada(dono).await;
    let f = folha(&b, json!([bolsa(1, "Ampicilina")])).await;
    assert_eq!(f["avisos"], json!([]));
    alergia(&b, "Penicilina").await;
    let assina = async |cientes: Value| {
        medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468", "cientes": cientes }))
            .await
    };
    assert_eq!(codigo(&assina(json!([])).await), (409, "aviso_sem_ciencia"), "a alergia nova vale");
    let (_, f2) = medica(&b, "GET", &rota(&f, ""), json!({})).await;
    let id = &f2["avisos"][0]["id"];
    assert_eq!(codigo(&assina(json!([{ "id": id }])).await), (409, "falta_justificativa"));
    assert_eq!(
        assina(json!([{ "id": id, "justificativa": "Dessensibilizada em 2024" }])).await.0,
        StatusCode::OK
    );
    for (itens, erro) in [
        (json!([]), "folha_vazia"),
        (
            json!([{ "id": novo_id(), "medicamento": "Soro", "via": "ev", "dose": "500 mL" }]),
            "falta_completar",
        ),
    ] {
        let f = folha(&b, itens).await;
        let r = medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468" })).await;
        assert_eq!(codigo(&r), (422, erro));
    }
}

/// Igual à receita e ao documento: quem abriu a clínica sem o registro prepara a folha, e não assina.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn folha_sem_registro_no_conselho_nao_se_assina(dono: PgPool) {
    let b = ligada(dono).await;
    let registro = async |c: Option<&str>| {
        sqlx::query("update profissionais set conselho = $1").bind(c).execute(&b.dono).await.unwrap();
    };
    let f =
        folha(&b, json!([{ "id": novo_id(), "medicamento": "Soro", "via": "vo", "dose": "500 mL" }])).await;
    let pin = json!({ "versao": 1, "pin": "2468" });
    registro(None).await;
    let r = medica(&b, "POST", &rota(&f, "/assinar"), pin.clone()).await;
    assert_eq!(codigo(&r), (409, "sem_conselho"), "{}", r.1);
    assert_eq!(medica(&b, "GET", &rota(&f, ""), json!({})).await.1["situacao"], "rascunho");
    registro(Some("CRM 1 SP")).await;
    let r = medica(&b, "POST", &rota(&f, "/assinar"), pin).await;
    assert_eq!((r.0, &r.1["situacao"]), (StatusCode::OK, &json!("assinada")), "{}", r.1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_que_o_paciente_informou_avisa_sem_travar(dono: PgPool) {
    let b = ligada(dono).await;
    sqlx::query("insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, dados) values ($1, $2, $3, 'alergia', $2, '{\"substancia\": \"Penicilina\"}')")
        .bind(b.casas[0].id).bind(novo_id()).bind(b.casas[0].paciente).execute(&b.dono).await.unwrap();
    let corpo = json!({ "paciente_id": b.casas[0].paciente, "itens": [{ "medicamento_id": med(1) }] });
    let (_, r) = medica(&b, "POST", "/receitas", corpo).await;
    assert_eq!(
        (&r["avisos"][0]["trava"], &r["avisos"][0]["certeza"]),
        (&json!(false), &json!("media")),
        "{r}"
    );
    assert_eq!(folha(&b, json!([bolsa(1, "Ampicilina")])).await["avisos"][0]["trava"], false);
    // Sem parentesco com o que vai na veia, ainda assim quem assina precisa saber.
    let f = folha(&b, json!([bolsa(2, "Dexametasona")])).await;
    let alergia = |f: &Value| {
        let l = f["avisos"].as_array().unwrap().clone();
        l.into_iter().find(|a| a["tipo"] == "alergia").unwrap_or_default()
    };
    let a = alergia(&f);
    assert_eq!((&a["geral"], &a["trava"]), (&json!(true), &json!(false)), "{f}");
    let sem = medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468" })).await;
    assert_eq!(codigo(&sem), (409, "aviso_sem_ciencia"));
    // Fora da lista de máximos, a folha também diz que não tem limite com o que comparar.
    let assinada = assinada(&b, json!([bolsa(3, "Dexametasona")])).await;
    let ids: Vec<&str> =
        assinada["avisos"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 2, "{assinada}");
    assert!(ids.iter().any(|x| x.ends_with(":sem_limite")) && ids.contains(&"contada:penicilina"), "{ids:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sala_poltrona_e_suspensao(dono: PgPool) {
    let b = ligada(dono).await;
    alergia(&b, "Iodo").await;
    let (f, g) = (
        assinada(&b, json!([bolsa(1, "Cetoprofeno")])).await,
        assinada(&b, json!([bolsa(1, "Dexametasona")])).await,
    );
    let senta = async |f: &Value, p: i32| {
        b.pede(
            0,
            Enfermagem,
            "PUT",
            &rota(f, "/poltrona"),
            Some(json!({ "versao": f["versao"], "poltrona": p })),
        )
        .await
    };
    let (st, f) = senta(&f, 3).await;
    assert_eq!((st, &f["poltrona"]), (StatusCode::OK, &json!(3)), "{f}");
    assert_eq!(codigo(&senta(&g, 3).await), (409, "poltrona_ocupada"));
    let (st, sala) = b.pede(0, Enfermagem, "GET", "/infusoes/sala", None).await;
    assert_eq!((st, sala["itens"].as_array().unwrap().len()), (StatusCode::OK, 2), "{sala}");
    assert_eq!(
        (&sala["itens"][0]["alergias"][0]["substancia"], &sala["itens"][0]["faltam"]),
        (&json!("Iodo"), &json!(1))
    );
    assert_eq!(b.pede(0, Recepcao, "GET", "/infusoes/sala", None).await.0, StatusCode::FORBIDDEN);

    let corpo = json!({ "versao": f["versao"], "pin": "2468", "motivo": "Reação na pele" });
    assert_eq!(
        b.pede(0, Enfermagem, "POST", &rota(&f, "/suspender"), Some(corpo.clone())).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, s) = medica(&b, "POST", &rota(&f, "/suspender"), corpo.clone()).await;
    assert_eq!(
        (st, &s["situacao"], &s["suspensa_motivo"]),
        (StatusCode::OK, &json!("suspensa"), &json!("Reação na pele")),
        "{s}"
    );
    assert_eq!(codigo(&medica(&b, "POST", &rota(&f, "/suspender"), corpo).await), (409, "folha_fechada"));
    assert_eq!(senta(&g, 3).await.0, StatusCode::OK, "a poltrona vagou");
    let (_, l) =
        medica(&b, "GET", &format!("/infusoes?paciente_id={}", b.casas[0].paciente), json!({})).await;
    assert_eq!(l["itens"][1]["medicamentos"], json!(["Cetoprofeno"]), "{l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_da_folha_so_de_quem_escreveu(dono: PgPool) {
    let b = ligada(dono).await;
    let f = folha(&b, json!([bolsa(1, "Cetoprofeno")])).await;
    let muda = json!({ "versao": 1, "indicacao": "Dor", "itens": [bolsa(1, "Cetoprofeno")] });
    let (st, v) = medica(&b, "PUT", &rota(&f, ""), muda.clone()).await;
    assert_eq!((st, &v["versao"], &v["indicacao"]), (StatusCode::OK, &json!(2), &json!("Dor")), "{v}");
    assert_eq!(medica(&b, "PUT", &rota(&f, ""), muda.clone()).await, (st, v), "o mesmo envio de novo");
    let outra = json!({ "versao": 1, "itens": [] });
    assert_eq!(codigo(&medica(&b, "PUT", &rota(&f, ""), outra).await), (409, "versao_antiga"));
    let (_, token) = colega(&b).await;
    let mut dele = muda;
    dele["versao"] = json!(2);
    let r = b.pede_com("lumiar", Some(&token), "PUT", &rota(&f, ""), Some(dele)).await;
    assert_eq!(r.0, StatusCode::FORBIDDEN);
    let repetido = json!({ "versao": 2, "itens": [bolsa(1, "Um"), bolsa(1, "Dois")] });
    assert_eq!(codigo(&medica(&b, "PUT", &rota(&f, ""), repetido).await), (422, "item_invalido"));
}

/// A versão seguinte grava a via `outra` e o aviso `via`. Se ela precisar voltar para esta, a folha tem de abrir.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn folha_da_versao_seguinte_abre_nesta(dono: PgPool) {
    let b = ligada(dono).await;
    let creme = json!({ "id": Uuid::from_u128(1), "medicamento": "Dexametasona creme", "dose": "1 g", "via": "outra", "observacao": "Na pele do braço" });

    // O rascunho abre, grava e pede por onde antes de assinar.
    let mut calada = creme.clone();
    calada["observacao"] = json!("");
    let f = folha(&b, json!([calada])).await;
    let (st, v) = medica(&b, "GET", &rota(&f, ""), json!({})).await;
    assert_eq!((st, &v["itens"][0]["via"]), (StatusCode::OK, &json!("outra")), "{v}");
    let r = medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468" })).await;
    assert_eq!(codigo(&r), (422, "falta_completar"));

    // A assinada, como a versão seguinte deixa no banco: a via no item e o aviso guardado.
    let aviso = json!([{ "id": "via:x", "item": 0, "tipo": "via", "texto": "Confira por onde.", "certeza": "alta", "trava": false, "justificativa": null }]);
    sqlx::query(
        "update infusoes i set itens = $2, avisos_vistos = $3, situacao = 'assinada', assinada_em = now(), \
         assinada_por = (select usuario_id from profissionais p where p.id = i.profissional_id), \
         resumo_hash = decode(repeat('00', 32), 'hex') where id = $1",
    )
    .bind(Uuid::parse_str(f["id"].as_str().unwrap()).unwrap())
    .bind(json!([creme]))
    .bind(aviso)
    .execute(&b.dono)
    .await
    .unwrap();
    let (st, v) = medica(&b, "GET", &rota(&f, ""), json!({})).await;
    assert_eq!((st, &v["avisos"][0]["tipo"]), (StatusCode::OK, &json!("via")), "{v}");
    let (st, sala) = b.pede(0, Enfermagem, "GET", "/infusoes/sala", None).await;
    assert_eq!((st, &sala["itens"][0]["itens"][0]["via"]), (StatusCode::OK, &json!("outra")), "{sala}");
    let (st, papel) = b.papel(0, Enfermagem, &rota(&f, "/papel")).await;
    assert_eq!(st, StatusCode::OK, "{papel}");
    assert!(papel.contains("Outra") && papel.contains("Na pele do braço"), "{papel}");
    assert!(
        papel.contains("nenhuma na ficha, pergunte"),
        "sem alergia na ficha, o papel manda perguntar: {papel}"
    );
    let (st, v) = checa(&b, &f, json!({ "item_id": Uuid::from_u128(1), "tipo": "feito" })).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arcada_guarda_cada_versao(dono: PgPool) {
    let b = ligada(dono).await;
    let r = format!("/pacientes/{}/arcada", b.casas[0].paciente);
    let (st, a) = medica(&b, "GET", &r, json!({})).await;
    assert_eq!((st, &a["versao"], &a["dentes"]), (StatusCode::OK, &json!(0), &json!({})), "{a}");
    let um = json!({ "versao": 0, "dentes": { "46": { "f": { "O": "carie" } } }, "plano": [{ "id": 1, "n": 46, "k": "rest" }] });
    let (st, a) = medica(&b, "PUT", &r, um.clone()).await;
    assert_eq!((st, &a["versao"], &a["dentes"]), (StatusCode::OK, &json!(1), &um["dentes"]), "{a}");
    assert_eq!(medica(&b, "PUT", &r, um).await, (st, a), "o mesmo envio de novo");
    let dois = json!({ "versao": 1, "dentes": {}, "plano": [] });
    assert_eq!(medica(&b, "PUT", &r, dois.clone()).await.1["versao"], 2);
    let velho = json!({ "versao": 1, "dentes": { "11": {} }, "plano": [] });
    assert_eq!(codigo(&medica(&b, "PUT", &r, velho).await), (409, "versao_antiga"));
    let ruim = json!({ "versao": 2, "dentes": { "99": {} }, "plano": [] });
    assert_eq!(codigo(&medica(&b, "PUT", &r, ruim).await), (422, "arcada_invalida"));
    let (_, l) = medica(&b, "GET", &format!("{r}/versoes"), json!({})).await;
    assert_eq!((l["itens"].as_array().unwrap().len(), &l["itens"][0]["versao"]), (2, &json!(2)), "{l}");
    let (_, v) = medica(&b, "GET", &format!("{r}/versoes/1"), json!({})).await;
    assert_eq!(v["dentes"]["46"]["f"]["O"], "carie", "{v}");
    assert_eq!(b.pede(0, Enfermagem, "PUT", &r, Some(dois)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(b.pede(0, Recepcao, "GET", &r, None).await.0, StatusCode::FORBIDDEN);
    assert!(pelo_sql(&b, "update arcada_versoes set dentes = '{}'").await.contains("permission denied"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn plano_vira_orcamento_em_rascunho_uma_vez(dono: PgPool) {
    let b = ligada(dono).await;
    sqlx::query("insert into procedimentos (clinica_id, id, nome, preco) values ($1, gen_random_uuid(), 'Restauração', 24000), ($1, gen_random_uuid(), 'Coroa', 165000)")
        .bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    let r = format!("/pacientes/{}/arcada", b.casas[0].paciente);
    let o = format!("{r}/orcamento");
    assert_eq!(
        medica(&b, "POST", &o, json!({ "versao": 0 })).await.0,
        StatusCode::NOT_FOUND,
        "nada marcado ainda"
    );
    let plano = json!([{ "id": 1, "n": 46, "k": "rest" }, { "id": 2, "n": 36, "k": "impl" }, { "id": 3, "n": 11, "k": "espera" }]);
    medica(
        &b,
        "PUT",
        &r,
        json!({ "versao": 0, "dentes": { "46": { "f": { "O": "carie" } } }, "plano": plano }),
    )
    .await;
    assert_eq!(b.pede(0, Recepcao, "POST", &o, Some(json!({ "versao": 1 }))).await.0, StatusCode::FORBIDDEN);
    let (x, y) = tokio::join!(
        medica(&b, "POST", &o, json!({ "versao": 1 })),
        medica(&b, "POST", &o, json!({ "versao": 1 }))
    );
    assert_eq!(
        (x.0, &x.1["total"], &x.1["itens"][0]["preco"], &x.1["sem_preco"]),
        (StatusCode::CREATED, &Value::Null, &Value::Null, &json!(1)),
        "{}",
        x.1
    );
    assert_eq!(x.1["orcamento"], y.1["orcamento"], "dois toques, um orçamento");
    // Este cargo não vê dinheiro: a conta está certa no balcão, e aqui ela não vem.
    assert_eq!(conta(&b, "select total from orcamentos").await, 24_000);
    // O que o balcão acrescentou fica quando o plano muda.
    sqlx::query("insert into orcamento_itens (clinica_id, orcamento_id, ordem, descricao, preco) select clinica_id, id, 90, 'Limpeza', 10000 from orcamentos")
        .execute(&b.dono).await.unwrap();
    medica(
        &b,
        "PUT",
        &r,
        json!({ "versao": 1, "dentes": {}, "plano": [{ "id": 1, "n": 46, "k": "coroa" }] }),
    )
    .await;
    // O balcão deu nome ao rascunho: mudou o tanto de itens, o nome volta a dizer o que há dentro.
    sqlx::query("update orcamentos set titulo = 'Duas restaurações'").execute(&b.dono).await.unwrap();
    let (_, v) = medica(&b, "POST", &o, json!({ "versao": 2 })).await;
    assert_eq!(conta(&b, "select count(*) from orcamentos where titulo = 'Plano da arcada'").await, 1);
    assert_eq!(
        (
            conta(&b, "select total from orcamentos").await,
            conta(&b, "select count(*) from orcamento_itens").await
        ),
        (175_000, 2),
        "{v}"
    );
    assert_eq!(
        conta(&b, "select count(*) from orcamentos where origem = 'arcada' and situacao = 'rascunho'").await,
        1
    );
    // Enviado não se mexe: nasce outro.
    sqlx::query("update orcamentos set situacao = 'enviado'").execute(&b.dono).await.unwrap();
    let (_, w) = medica(&b, "POST", &o, json!({ "versao": 2 })).await;
    assert_ne!(v["orcamento"]["id"], w["orcamento"]["id"]);
    assert_eq!(conta(&b, "select count(*) from orcamento_itens").await, 3);
    medica(&b, "PUT", &r, json!({ "versao": 2, "dentes": {}, "plano": [] })).await;
    assert_eq!(codigo(&medica(&b, "POST", &o, json!({ "versao": 3 })).await), (422, "plano_vazio"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_e_modulo_desligado(dono: PgPool) {
    let b = ligada(dono).await;
    let f = assinada(&b, json!([bolsa(1, "Cetoprofeno")])).await;
    let p = b.casas[0].paciente;
    medica(&b, "PUT", &format!("/pacientes/{p}/arcada"), json!({ "versao": 0, "dentes": {}, "plano": [] }))
        .await;
    let pin = json!({ "versao": 2, "pin": "2468", "motivo": "teste" });
    let rotas = [
        ("GET", format!("/pacientes/{p}/arcada"), json!({})),
        ("PUT", format!("/pacientes/{p}/arcada"), json!({ "versao": 0, "dentes": {}, "plano": [] })),
        ("GET", format!("/pacientes/{p}/arcada/versoes"), json!({})),
        ("GET", format!("/pacientes/{p}/arcada/versoes/1"), json!({})),
        ("POST", format!("/pacientes/{p}/arcada/orcamento"), json!({ "versao": 1 })),
        ("POST", "/infusoes".into(), json!({ "paciente_id": p, "itens": [] })),
        ("GET", format!("/infusoes?paciente_id={p}"), json!({})),
        ("GET", rota(&f, ""), json!({})),
        ("PUT", rota(&f, ""), json!({ "versao": 2, "itens": [] })),
        ("POST", rota(&f, "/assinar"), pin.clone()),
        ("POST", rota(&f, "/checagens"), json!({ "item_id": Uuid::from_u128(1), "tipo": "feito" })),
        ("PUT", rota(&f, "/poltrona"), json!({ "versao": 2, "poltrona": 1 })),
        ("POST", rota(&f, "/encerrar"), pin.clone()),
        ("POST", rota(&f, "/suspender"), pin),
    ];
    let pede = async |casa, (m, r, c): &(&str, String, Value)| {
        veste(&b, casa, r).await;
        let quem = if ["/checagens", "/poltrona", "/encerrar"].iter().any(|f| r.ends_with(f)) {
            Enfermagem
        } else {
            Profissional
        };
        b.pede(casa, quem, m, r, (*m != "GET").then(|| c.clone())).await
    };
    for r in &rotas {
        let v = pede(1, r).await;
        assert_eq!(v.0, StatusCode::NOT_FOUND, "{} {}: {}", r.0, r.1, v.1);
    }
    assert_eq!(b.pede(1, Profissional, "GET", "/infusoes/sala", None).await.1["itens"], json!([]));
    // Desligado: a mesma resposta em todas, e nada a mais.
    let c = banca_sem_modulo(&b).await;
    for r in rotas.iter().chain([&("GET", "/infusoes/sala".to_owned(), json!({}))]) {
        assert_eq!(codigo(&pede(c, r).await), (403, "modulo_desligado"), "{} {}", r.0, r.1);
    }
}

/// Desliga os módulos da casa 1 e faz o servidor esquecer o que lembrava deles.
async fn banca_sem_modulo(b: &Banca) -> usize {
    sqlx::query("delete from modulos_clinica where clinica_id = $1")
        .bind(b.casas[1].id)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_modulos(b.casas[1].id).await;
    1
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_so_se_apaga_em_rascunho(dono: PgPool) {
    let b = banca(dono).await;
    let corpo = json!({ "paciente_id": b.casas[0].paciente, "itens": [{ "medicamento_id": med(2), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 }] });
    let (_, r) = medica(&b, "POST", "/receitas", corpo.clone()).await;
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    assert_eq!(b.pede(1, Profissional, "DELETE", &rota, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.pede(0, Enfermagem, "DELETE", &rota, None).await.0, StatusCode::FORBIDDEN);
    let (_, token) = colega(&b).await;
    assert_eq!(b.pede_com("lumiar", Some(&token), "DELETE", &rota, None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(medica(&b, "DELETE", &rota, json!({})).await.0, StatusCode::NO_CONTENT);
    assert_eq!(medica(&b, "GET", &rota, json!({})).await.0, StatusCode::NOT_FOUND);
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'apagou_receita'").await, 1);
    let (_, r) = medica(&b, "POST", "/receitas", corpo).await;
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    assert_eq!(
        medica(&b, "POST", &format!("{rota}/assinar"), json!({ "versao": 1, "pin": "2468" })).await.0,
        StatusCode::OK
    );
    assert_eq!(codigo(&medica(&b, "DELETE", &rota, json!({})).await), (409, "assinada"));
    assert!(pelo_sql(&b, "delete from receitas").await.contains("não pode ser alterad"));
}

/// Na folha de infusão, outro remédio na observação ou na orientação é pergunta: junto na bolsa também se escreve assim.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn remedio_na_observacao_da_infusao_pede_confirmacao(dono: PgPool) {
    let b = ligada(dono).await;
    for (observacao, orientacao, quantos) in [
        ("Correr com dipirona 1 g na mesma bolsa", "", 1),
        ("", "Fazer amoxicilina 500 mg antes de sair", 1),
        ("Correr devagar. Lavar com soro fisiológico 10 ml", "Repouso e água", 0),
    ] {
        let mut i = bolsa(1, "Paracetamol");
        i["observacao"] = json!(observacao);
        let c = json!({ "paciente_id": b.casas[0].paciente, "orientacao": orientacao, "itens": [i] });
        let (st, f) = medica(&b, "POST", "/infusoes", c).await;
        assert_eq!(st, StatusCode::CREATED, "{f}");
        let avisos = f["avisos"].as_array().unwrap();
        let dentro = avisos.iter().filter(|a| a["id"].as_str().unwrap().starts_with("dentro:"));
        assert_eq!(dentro.count(), quantos, "{observacao} {orientacao}: {f}");
        let (st, r) = medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468" })).await;
        assert_eq!(st, if quantos == 0 { StatusCode::OK } else { StatusCode::CONFLICT }, "{r}");
    }
}

/// Folha de veia: só apresentação injetável, eletrólito conferido venha de que campo vier, e dose em ampolas que ninguém
/// consegue conferir. Sem limite conhecido, a folha diz isso em vez de ficar sem aviso nenhum.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn folha_de_veia_confere_o_eletrolito_de_qualquer_campo(dono: PgPool) {
    let b = ligada(dono).await;
    let poe = async |i: Value| {
        let c = json!({ "paciente_id": b.casas[0].paciente, "itens": [i] });
        medica(&b, "POST", "/infusoes", c).await
    };
    // Comprimido não entra na veia, por mais que o nome sirva.
    let mut i = bolsa(1, "Paracetamol");
    i["medicamento_id"] = json!(med(2));
    assert_eq!(codigo(&poe(i).await), (422, "nao_injetavel"));
    let ids = |f: &Value| {
        f["avisos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    for (nome, dose, diluente, quem) in [
        // A concentração está no nome e o volume na dose: juntos dão 256 mEq por litro.
        ("Cloreto de potássio 19,1%", "10 ml", "Soro 0,9%", "potassio:"),
        // O mesmo potássio, escrito só no diluente.
        ("Ondansetrona", "8 mg", "Soro 0,9% com cloreto de potássio 19,1% 10 ml", "potassio:"),
        // Ampola não é dose: sem a unidade ninguém confere.
        ("Dipirona", "10 ampolas", "Soro 0,9%", "maximo:"),
        // Fora da lista de máximos, a folha diz que não tem com o que comparar.
        ("Vitamina C", "1 g", "Soro 0,9%", "maximo:"),
    ] {
        let mut i = bolsa(1, nome);
        i["dose"] = json!(dose);
        i["diluente"] = json!(diluente);
        i["minutos"] = json!(240);
        let (st, f) = poe(i).await;
        assert_eq!(st, StatusCode::CREATED, "{f}");
        assert!(ids(&f).iter().any(|x| x.starts_with(quem)), "{nome} {dose} {diluente}: {:?}", ids(&f));
        // Com qualquer aviso, ninguém assina sem dizer que está ciente.
        let r = medica(&b, "POST", &rota(&f, "/assinar"), json!({ "versao": 1, "pin": "2468" })).await;
        assert_eq!(codigo(&r), (409, "aviso_sem_ciencia"), "{nome}");
    }
}

/// A folha suspensa não sai como se valesse: a prescrição pedida de novo traz a suspensão escrita.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn infusao_suspensa_nao_sai_limpa(dono: PgPool) {
    let b = ligada(dono).await;
    let f = assinada(&b, json!([bolsa(1, "Paracetamol")])).await;
    let papel = rota(&f, "/papel");
    let (_, antes) = b.papel(0, Profissional, &papel).await;
    assert!(!antes.contains("Reagiu mal"), "{antes}");
    let c = json!({ "versao": f["versao"], "pin": "2468", "motivo": "Reagiu mal" });
    let (st, v) = medica(&b, "POST", &rota(&f, "/suspender"), c).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(b.papel(0, Profissional, &papel).await.1.contains("Reagiu mal"));
}
