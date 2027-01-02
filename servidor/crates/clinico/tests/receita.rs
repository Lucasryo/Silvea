#![allow(clippy::unwrap_used)]
mod comum;

use apoio::{Banca, PIN};
use axum::http::StatusCode;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

fn item(m: u128) -> Value {
    json!({ "medicamento_id": med(m), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 })
}
fn mao(nome: &str) -> Value {
    json!({ "nome": nome, "unidade": "comprimido", "dose": 0.5, "se_precisar": true, "continuo": true, "quantidade": 10 })
}
async fn cria(b: &Banca, itens: Value) -> Value {
    let (st, r) =
        medica(b, "POST", "/receitas", json!({ "paciente_id": b.casas[0].paciente, "itens": itens })).await;
    assert_eq!(st, 201, "{r}");
    r
}
async fn alergica(b: &Banca, substancia: &str) {
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    assert_eq!(medica(b, "POST", &rota, json!({ "substancia": substancia })).await.0, 201);
}
async fn assina(b: &Banca, r: &Value, cientes: Value) -> (StatusCode, Value) {
    let rota = format!("/receitas/{}/assinar", r["id"].as_str().unwrap());
    medica(b, "POST", &rota, json!({ "versao": r["versao"], "pin": PIN, "cientes": cientes })).await
}

/// O que a pessoa contou pelo celular, do jeito que a pré-consulta grava.
async fn contou(b: &Banca, casa: usize, substancia: &str) {
    sqlx::query("insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, chave, dados) values ($1, $2, $3, 'alergia', $2, lower($4), jsonb_build_object('substancia', $4, 'reacao', 'Coceira'))")
        .bind(b.casas[casa].id).bind(novo_id()).bind(b.casas[casa].paciente).bind(substancia).execute(&b.dono).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_contada_aparece_e_a_assinatura_confere_fora_da_consulta(dono: PgPool) {
    let b = banca(dono).await;
    // Sem atendimento: é a receita aberta pelo menu Receitas ou pela ficha.
    let r = cria(&b, json!([mao("Dipirona")])).await;
    assert_eq!((&r["avisos"], &r["atendimento_id"]), (&json!([]), &Value::Null), "{r}");
    contou(&b, 0, "Dipirona").await;
    // A vizinha tem a dela, e uma não vê a da outra.
    contou(&b, 1, "Iodo").await;

    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let (st, a) = medica(&b, "GET", &rota, json!({})).await;
    assert_eq!(
        (st, &a["itens"], a["contadas"].as_array().unwrap().len()),
        (StatusCode::OK, &json!([]), 1),
        "{a}"
    );
    assert_eq!(
        (&a["contadas"][0]["substancia"], &a["contadas"][0]["reacao"]),
        (&json!("Dipirona"), &json!("Coceira"))
    );
    let (st, v) = b.pede(1, nucleo::Cargo::Profissional, "GET", &rota, None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "a vizinha não lê: {v}");
    let dela = format!("/pacientes/{}/alergias", b.casas[1].paciente);
    let v = b.pede(1, nucleo::Cargo::Profissional, "GET", &dela, None).await.1;
    assert_eq!(
        (v["contadas"].as_array().unwrap().len(), &v["contadas"][0]["substancia"]),
        (1, &json!("Iodo")),
        "{v}"
    );
    let (st, t) = medica(&b, "GET", &format!("/atendimentos/{}", aberto(&b).await), json!({})).await;
    assert_eq!(
        (st, &t["alergias_contadas"]),
        (StatusCode::OK, &a["contadas"]),
        "dentro da consulta é a mesma"
    );

    // A tela não disse nada: quem segura é o servidor.
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    let (_, r) = medica(&b, "GET", &format!("/receitas/{}", r["id"].as_str().unwrap()), json!({})).await;
    assert_eq!((&r["situacao"], r["avisos"].as_array().unwrap().len()), (&json!("rascunho"), 1), "{r}");
    let (st, r) = assina(&b, &r, json!([{ "id": r["avisos"][0]["id"] }])).await;
    assert_eq!((st, &r["situacao"]), (StatusCode::OK, &json!("assinada")), "{r}");

    // Conferida ou retirada pela pessoa, para de aparecer.
    sqlx::query("update avisos_paciente set dados = dados || '{\"retirada\": true}' where clinica_id = $1")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(medica(&b, "GET", &rota, json!({})).await.1["contadas"], json!([]));
}

/// O que não combina com nenhum remédio também se diz: pode ser parente que a lista não conhece, e quem assina precisa saber.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_contada_sem_parentesco_pede_ciencia_e_nao_trava(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([mao("Losartana"), mao("Dipirona")])).await;
    contou(&b, 1, "Iodo").await;
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let le = || medica(&b, "GET", &rota, json!({}));
    assert_eq!(le().await.1["avisos"], json!([]), "a da vizinha não entra aqui");

    contou(&b, 0, "Látex").await;
    contou(&b, 0, "latex").await;
    contou(&b, 0, "Dipirona").await;
    let (_, r) = le().await;
    let avisos = r["avisos"].as_array().unwrap().clone();
    assert_eq!(avisos.len(), 2, "a do remédio e a solta, cada uma uma vez: {r}");
    assert_eq!((&avisos[0]["item"], avisos[0].get("geral")), (&json!(1), None), "{r}");
    let solta = &avisos[1];
    assert_eq!(
        (&solta["geral"], &solta["tipo"], &solta["trava"], &solta["id"]),
        (&json!(true), &json!("alergia"), &json!(false), &json!("contada:latex")),
        "{r}"
    );
    assert!(solta["texto"].as_str().unwrap().contains("Látex"), "{r}");

    assert_eq!(codigo(&assina(&b, &r, json!([{ "id": avisos[0]["id"] }])).await), (409, "aviso_sem_ciencia"));
    let (st, a) = assina(&b, &r, json!([{ "id": avisos[0]["id"] }, { "id": solta["id"] }])).await;
    assert_eq!((st, &a["situacao"]), (StatusCode::OK, &json!("assinada")), "{a}");
    assert_eq!(a["avisos"], r["avisos"], "o que foi visto fica guardado com a receita");
}

/// "Já registrei" sem registro nenhum calava a receita. Quem cala é o registro, ou quem disse que não se aplica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_dada_como_registrada_sem_registro_continua_avisando(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([mao("Dipirona")])).await;
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let ficha = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let ve = async || {
        let r = medica(&b, "GET", &rota, json!({})).await.1;
        let a = medica(&b, "GET", &ficha, json!({})).await.1;
        (r["avisos"].as_array().unwrap().len(), a["contadas"].as_array().unwrap().len())
    };
    // Aviso conferido não muda mais: cada caso começa de um novo.
    let conta_e_confere = async |resultado: &str| {
        sqlx::query("delete from avisos_paciente where clinica_id = $1")
            .bind(b.casas[0].id)
            .execute(&b.dono)
            .await
            .unwrap();
        contou(&b, 0, "Dipirona").await;
        sqlx::query("update avisos_paciente set resultado = $2, conferido_em = now(), conferido_por = (select id from usuarios where clinica_id = $1 limit 1) where clinica_id = $1")
            .bind(b.casas[0].id).bind(resultado).execute(&b.dono).await.unwrap();
    };
    contou(&b, 0, "Dipirona").await;
    assert_eq!(ve().await, (1, 1));
    for r in ["registrado", "visto"] {
        conta_e_confere(r).await;
        assert_eq!(ve().await, (1, 1), "{r} sem registro na ficha não cala");
    }
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    conta_e_confere("descartado").await;
    assert_eq!(ve().await, (0, 0), "não se aplica: cala");

    // Registrada de verdade, avisa a da ficha, que trava. Escrita com mais palavras, é a mesma.
    conta_e_confere("registrado").await;
    alergica(&b, "DIPIRONA sódica").await;
    assert_eq!(ve().await, (1, 0));
    let t = medica(&b, "GET", &rota, json!({})).await.1;
    assert_eq!(t["avisos"][0]["trava"], true, "{t}");
    // Saiu da ficha depois de contada: alguém olhou e decidiu.
    let dela = medica(&b, "GET", &ficha, json!({})).await.1["itens"][0]["id"].as_str().unwrap().to_owned();
    let (st, v) =
        medica(&b, "POST", &format!("{ficha}/{dela}/retirar"), json!({ "motivo": "Era enjoo" })).await;
    assert_eq!(st, StatusCode::NO_CONTENT, "{v}");
    assert_eq!(ve().await, (0, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_rascunho_ao_cancelamento(dono: PgPool) {
    let b = banca(dono).await;
    let atendimento = aberto(&b).await;
    let corpo = json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "atendimento_id": atendimento,
        "itens": [item(1), item(3), mao("Chá de camomila")] });
    let (st, r) = medica(&b, "POST", "/receitas", corpo.clone()).await;
    assert_eq!((st.as_u16(), &r["avisos"], &r["situacao"]), (201, &json!([]), &json!("rascunho")), "{r}");
    let folhas: Vec<_> =
        r["itens"].as_array().unwrap().iter().map(|i| i["folha"].as_str().unwrap()).collect();
    assert_eq!(folhas, ["antibiotico", "controlado", "simples"]);
    assert_eq!(r["itens"][0]["nome"], "Amoxicilina 500 mg", "nome vem do catálogo");
    assert_eq!(medica(&b, "POST", "/receitas", corpo).await.1["id"], r["id"], "repetir não duplica");
    let id = r["id"].as_str().unwrap();
    let rota = format!("/receitas/{id}");

    let grava = |v: i32, i: Value| medica(&b, "PUT", &rota, json!({ "versao": v, "itens": i }));
    let g = grava(1, json!([item(2), { "nome": "Dipirona gotas" }])).await;
    assert_eq!(
        (g.0.as_u16(), &g.1["versao"], &g.1["itens"][1]["dose"]),
        (200, &json!(2), &Value::Null),
        "{}",
        g.1
    );
    assert_eq!(
        grava(1, json!([item(2), { "nome": "Dipirona gotas" }])).await.1["versao"],
        2,
        "envio repetido"
    );
    assert_eq!(codigo(&grava(1, json!([item(3)])).await), (409, "versao_antiga"));
    assert_eq!(codigo(&assina(&b, &g.1, json!([])).await), (422, "falta_como_tomar"));
    let g = grava(2, json!([])).await.1;
    assert_eq!(codigo(&assina(&b, &g, json!([])).await), (422, "receita_vazia"));
    let g = grava(3, json!([item(2)])).await.1;

    let (st, a) = assina(&b, &g, json!([])).await;
    assert_eq!((st.as_u16(), &a["situacao"], &a["versao"]), (200, &json!("assinada"), &json!(5)), "{a}");
    assert_eq!(a["resumo_hash"].as_str().unwrap().len(), 64);
    assert_eq!(
        b.pede(0, Enfermagem, "GET", &rota, None).await.1,
        a,
        "ler devolve o mesmo que assinar devolveu"
    );
    assert_eq!(codigo(&assina(&b, &a, json!([])).await), (409, "assinada"));
    assert_eq!(codigo(&grava(5, json!([item(3)])).await), (409, "assinada"));
    let (_, at) = medica(&b, "GET", &format!("/atendimentos/{atendimento}"), Value::Null).await;
    assert_eq!((&at["receitas"][0]["id"], &at["receitas"][0]["situacao"]), (&json!(id), &json!("assinada")));

    let rc = format!("{rota}/cancelar");
    let tenta = |v: i32, m: &'static str, pin: &'static str| {
        medica(&b, "POST", &rc, json!({ "versao": v, "motivo": m, "pin": pin }))
    };
    assert_eq!(codigo(&tenta(5, " ", PIN).await), (422, "falta_motivo"));
    assert_eq!(codigo(&tenta(5, "Dose errada", "1111").await), (422, "pin_errado"));
    assert_eq!(codigo(&tenta(4, "Dose errada", PIN).await), (409, "versao_antiga"));
    let (st, c) = tenta(5, "Dose errada", PIN).await;
    assert_eq!(
        (st.as_u16(), &c["situacao"], &c["cancelada_motivo"]),
        (200, &json!("cancelada"), &json!("Dose errada"))
    );
    assert_eq!((&c["resumo_hash"], &c["itens"]), (&a["resumo_hash"], &a["itens"]));
    assert_eq!(
        codigo(&medica(&b, "GET", &format!("{rota}/papel?folha=0"), Value::Null).await),
        (409, "cancelada")
    );
    assert_eq!(codigo(&tenta(6, "Dose errada", PIN).await), (409, "cancelada"));
    let d: Option<String> =
        sqlx::query_scalar("select string_agg(detalhe::text, ' ') from auditoria where alvo = 'receita'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!d.unwrap().contains("Dose"), "motivo não vai para o histórico geral");
}

/// Uma frase só, de um lugar só: a da pessoa vai letra por letra, e a dos campos é a que o servidor monta. Os dois juntos
/// e em desacordo perguntam.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_papel_leva_uma_frase_so(dono: PgPool) {
    let b = banca(dono).await;
    let com = |jeito: &str, instrucao: &str| json!({ "medicamento_id": med(2), "jeito": jeito, "dose": 1, "vezes": 3, "dias": 7, "instrucao": instrucao });
    let frase = "1 comprimido de 8 em 8 horas por 7 dias, depois 1 por dia, uso contínuo";
    let r = cria(&b, json!([com("texto", frase)])).await;
    let i = &r["itens"][0];
    // A leitura não entendeu o trecho inteiro: os campos ficam vazios, e os que vieram não entram no lugar.
    assert_eq!(
        (&i["instrucao"], &i["dose"], &i["quantidade"]),
        (&json!(frase), &Value::Null, &Value::Null),
        "{i}"
    );
    assert!(i.get("no_papel").is_none(), "{i}");
    assert_eq!(assina(&b, &r, json!([])).await.0, 200);

    let r = cria(&b, json!([com("campos", "com um copo de água")])).await;
    let i = &r["itens"][0];
    assert_eq!(
        (&i["no_papel"], &i["instrucao"], &i["quantidade"]),
        (&json!("1 comprimido de 8 em 8 horas, por 7 dias."), &json!("com um copo de água"), &json!(21)),
        "{i}"
    );
    for (obs, oque) in [("uso contínuo", "uso contínuo"), ("de 12 em 12 horas", "2 por dia")] {
        let r = cria(&b, json!([com("campos", obs)])).await;
        let a = r["avisos"].as_array().unwrap();
        assert!(
            a.iter().any(|a| a["id"].as_str().unwrap().starts_with("nao_bate:")
                && a["texto"].as_str().unwrap().contains(oque)),
            "{r}"
        );
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    }
}

/// A tela pergunta como sai antes de gravar, e a resposta diz a frase e o que falta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn como_sai_diz_a_frase_e_o_que_falta_sem_gravar(dono: PgPool) {
    let b = banca(dono).await;
    let itens = json!({ "itens": [
        { "medicamento_id": med(1), "jeito": "texto", "instrucao": "1 cápsula de 8/8h até melhorar" },
        { "nome": "Xilaroba 10 mg", "jeito": "texto", "instrucao": "1 comprimido à noite" },
        { "nome": "Lacrifilm", "jeito": "texto", "instrucao": "1 gota em cada olho 4x ao dia" },
        { "medicamento_id": med(2), "jeito": "campos", "vezes": 3 },
    ] });
    let (st, v) = medica(&b, "POST", "/receitas/como-sai", itens.clone()).await;
    assert_eq!(st, 200, "{v}");
    let falta: Vec<_> = v["faltas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["item"].as_i64().unwrap(), f["oque"].as_str().unwrap()))
        .collect();
    assert_eq!(
        (falta, &v["desconhecidos"]),
        (vec![(0, "total"), (1, "tipo"), (3, "dose")], &json!([1])),
        "{v}"
    );
    assert_eq!(conta(&b, "select count(*) from receitas").await, 0);
    assert_eq!(b.pede(0, Enfermagem, "POST", "/receitas/como-sai", Some(itens)).await.0, 403);
}

/// O texto mudou depois que o remédio foi para a receita: nem ela se assina, nem a consulta se encerra, até escolher.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_receita_se_solta_do_texto_que_mudou(dono: PgPool) {
    let b = banca(dono).await;
    let frase = "Prescrevo paracetamol 500 mg 1 comprimido de 8/8h por 3 dias";
    let (id, r) = consulta(&b, &format!("Dor de cabeça. {frase}. Retorno se piorar.")).await;
    let preso = json!({ "medicamento_id": med(2), "jeito": "texto", "instrucao": "1 comprimido de 8/8h por 3 dias", "trecho": frase });
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let (st, r) = medica(&b, "PUT", &rota, json!({ "versao": r["versao"], "itens": [preso] })).await;
    assert_eq!((st.as_u16(), r.get("soltos"), &r["avisos"]), (200, None, &json!([])), "{r}");

    let escreve = async |texto: &str| {
        let (_, a) = medica(&b, "GET", &format!("/atendimentos/{id}"), json!({})).await;
        let e = json!({ "versao": a["versao"], "texto": texto });
        let (st, a) = medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), e).await;
        assert_eq!(st, 200, "{a}");
        a["versao"].clone()
    };
    let outro = "Dor de cabeça. Prescrevo paracetamol 500 mg 1 comprimido de 6/6h por 3 dias.";
    let v = escreve(outro).await;
    let (_, lida) = medica(&b, "GET", &rota, json!({})).await;
    assert_eq!(lida["soltos"], json!([0]), "{lida}");
    let (_, relido) = medica(&b, "GET", &format!("/atendimentos/{id}/relido"), json!({})).await;
    assert_eq!(
        (&relido["soltos"][0]["era"], &relido["soltos"][0]["situacao"]),
        (&json!("1 comprimido de 8/8h por 3 dias"), &json!("rascunho")),
        "{relido}"
    );
    assert_eq!(codigo(&assina(&b, &lida, json!([])).await), (409, "receita_mudou"));
    let fecha = async |v: &Value, vistas: bool| {
        let e = json!({ "versao": v, "pin": PIN, "receitas_vistas": vistas });
        medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), e).await
    };
    assert_eq!(codigo(&fecha(&v, false).await), (409, "receita_mudou"));
    assert_eq!(codigo(&fecha(&v, true).await), (409, "receita_mudou"), "rascunho se acerta, não se dispensa");

    // Volta a frase, assina, e muda de novo: a assinada não muda, e encerrar pede que se diga que ela vale.
    escreve(&format!("Dor de cabeça. {frase}.")).await;
    assert_eq!(assina(&b, &lida, json!([])).await.0, 200);
    let v = escreve(outro).await;
    assert_eq!(codigo(&fecha(&v, false).await), (409, "receita_mudou"));
    assert_eq!(fecha(&v, true).await.0, 200);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_trava_ate_ter_justificativa(dono: PgPool) {
    let b = banca(dono).await;
    alergica(&b, "Penicilina").await;
    let r = cria(&b, json!([item(1), mao("Cefalexina 500 mg")])).await;
    let av = r["avisos"].as_array().unwrap();
    assert_eq!(av.len(), 2);
    assert_eq!(
        (&av[0]["item"], &av[0]["tipo"], &av[0]["certeza"], &av[0]["trava"]),
        (&json!(0), &json!("alergia"), &json!("alta"), &json!(true))
    );
    assert_eq!(
        (&av[1]["item"], &av[1]["certeza"], &av[1]["trava"]),
        (&json!(1), &json!("media"), &json!(false))
    );
    let (alta, media) = (&av[0]["id"], &av[1]["id"]);

    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    assert_eq!(
        codigo(&assina(&b, &r, json!([{ "id": alta }, { "id": media }])).await),
        (409, "falta_justificativa")
    );
    assert_eq!(
        codigo(&assina(&b, &r, json!([{ "id": alta, "justificativa": "curta" }, { "id": media }])).await),
        (409, "falta_justificativa")
    );
    let porque = "Teste de provocação negativo";
    assert_eq!(
        codigo(&assina(&b, &r, json!([{ "id": alta, "justificativa": porque }])).await),
        (409, "aviso_sem_ciencia")
    );
    let (st, a) = assina(&b, &r, json!([{ "id": alta, "justificativa": porque }, { "id": media }])).await;
    assert_eq!((st.as_u16(), &a["avisos"][0]["justificativa"]), (200, &json!(porque)), "{a}");

    // A justificativa entra no resumo: trocar uma letra dela muda a conta.
    let (itens, mut vistos, quando, id): (Value, Value, time::OffsetDateTime, uuid::Uuid) =
        sqlx::query_as("select itens, avisos_vistos, assinada_em, id from receitas")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let c = &b.casas[0];
    let d = clinico::resumo::Dono {
        clinica: c.id,
        id,
        paciente: c.paciente,
        profissional: c.profissional,
        quando,
    };
    let conta = |v: &Value| clinico::resumo::hexa(&clinico::resumo::de_receita(&d, &itens, v));
    assert_eq!(a["resumo_hash"], conta(&vistos));
    vistos[0]["justificativa"] = json!("Teste de provocação negativa");
    assert_ne!(a["resumo_hash"], conta(&vistos));
    // Retirar a alergia depois não apaga o que foi visto ao assinar.
    sqlx::query("update alergias set retirada_em = now(), retirada_motivo = 'x'")
        .execute(&b.dono)
        .await
        .unwrap();
    let (_, l) = medica(&b, "GET", &format!("/receitas/{id}"), Value::Null).await;
    assert_eq!(l["avisos"], a["avisos"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_registrada_depois_do_rascunho_tambem_trava(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([item(1)])).await;
    assert_eq!(r["avisos"], json!([]));
    alergica(&b, "Amoxicilina").await;
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    let (_, l) = medica(&b, "GET", &format!("/receitas/{}", r["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!(l["avisos"][0]["trava"], true);
}

/// A enfermeira está gravando a alergia no mesmo instante: a assinatura espera por ela e enxerga.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn assinatura_espera_alergia_em_andamento(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([item(1)])).await;
    let c = &b.casas[0];
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, registrada_por) values ($1, $2, $3, 'Penicilina', $1)")
        .bind(c.id).bind(novo_id()).bind(c.paciente).execute(&mut *tx).await.unwrap();
    let solta = async {
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
        tx.commit().await.unwrap();
    };
    let (a, ()) = tokio::join!(assina(&b, &r, json!([])), solta);
    assert_eq!(codigo(&a), (409, "aviso_sem_ciencia"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modulo_desliga_repeticao_e_nunca_alergia(dono: PgPool) {
    let b = banca(dono).await;
    alergica(&b, "Penicilina").await;
    let antes = cria(&b, json!([item(2)])).await;
    assert_eq!(assina(&b, &antes, json!([])).await.0, 200);
    let itens = json!([item(1), item(2), mao("Paracetamol 750 mg")]);
    let r = cria(&b, itens.clone()).await;
    let tipos = |r: &Value| {
        r["avisos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["tipo"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // Alergia, repetido dentro da receita, e os dois paracetamóis já em uso pela receita de antes.
    assert_eq!(tipos(&r), ["alergia", "repetido", "repetido", "repetido"], "{r}");
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'alergia_interacao', 'desligado')")
        .bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    // Outro servidor, com a memória limpa.
    let b2 = nucleo::App::novo(b.app.config.clone(), b.app.banco.clone());
    let r2 = pede_em(&b, b2, &format!("/receitas/{}", r["id"].as_str().unwrap())).await;
    assert_eq!(tipos(&r2), ["alergia"]);
}

async fn pede_em(b: &Banca, app: nucleo::App, rota: &str) -> Value {
    use tower::ServiceExt;
    let p = axum::http::Request::builder()
        .uri(rota)
        .header("host", "lumiar.localhost:8081")
        .header("cookie", format!("{}={}", nucleo::sessao::COOKIE, b.casas[0].pessoas[&Profissional].token))
        .body(axum::body::Body::empty())
        .unwrap();
    let r = clinico::rotas().with_state(app).oneshot(p).await.unwrap();
    serde_json::from_slice(&axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap()).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_prescreveu_mexe_e_vizinho_nao_ve(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([item(2)])).await;
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let pedidos = [
        ("PUT", rota.clone(), json!({ "versao": 1, "itens": [] })),
        ("POST", format!("{rota}/assinar"), json!({ "versao": 1, "pin": PIN })),
        ("POST", format!("{rota}/cancelar"), json!({ "versao": 1, "pin": PIN, "motivo": "nada" })),
    ];
    let (_, davi) = colega(&b).await;
    for (m, rota, c) in &pedidos {
        let x = b.pede_com("lumiar", Some(&davi), m, rota, Some(c.clone())).await;
        assert_eq!(codigo(&x), (403, "sem_acesso"), "colega {rota}");
        let x = b.pede(1, Profissional, m, rota, Some(c.clone())).await;
        assert_eq!(codigo(&x), (404, "nao_encontrado"), "vizinho {rota}");
        assert_eq!(codigo(&b.pede(0, Gerencia, m, rota, Some(c.clone())).await), (403, "sem_acesso"));
    }
    assert_eq!(codigo(&b.pede(1, Profissional, "GET", &rota, None).await), (404, "nao_encontrado"));
    assert_eq!(codigo(&b.pede(0, Recepcao, "GET", &rota, None).await), (403, "sem_acesso"));
    // Paciente da vizinha, e atendimento de outro paciente.
    let c = json!({ "paciente_id": b.casas[1].paciente, "itens": [] });
    assert_eq!(medica(&b, "POST", "/receitas", c).await.0, 404);
    let c = json!({ "paciente_id": b.casas[0].paciente, "atendimento_id": novo_id(), "itens": [] });
    assert_eq!(medica(&b, "POST", "/receitas", c).await.0, 404);
    let c = json!({ "paciente_id": b.casas[0].paciente, "itens": [{ "nome": "Xis", "dose": 5000 }] });
    assert_eq!(codigo(&medica(&b, "POST", "/receitas", c).await), (422, "item_invalido"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn assinada_nao_muda_nem_pelo_sql(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([item(2)])).await;
    let (x, y) = tokio::join!(assina(&b, &r, json!([])), assina(&b, &r, json!([])));
    let mut s = [codigo(&x), codigo(&y)];
    s.sort_unstable();
    assert_eq!(s, [(200, ""), (409, "assinada")], "dois cliques assinam uma vez");
    for sql in [
        "update receitas set itens = '[]'",
        "update receitas set situacao = 'rascunho'",
        "update receitas set atendimento_id = null, versao = 9",
        "update receitas set situacao = 'cancelada', cancelada_em = now(), cancelada_por = id, cancelada_motivo = 'x', itens = '[]'",
    ] {
        assert!(pelo_sql(&b, sql).await.contains("não pode ser alterada"), "{sql}");
        assert!(sqlx::query(sql).execute(&b.dono).await.is_err(), "{sql}");
    }
    assert!(pelo_sql(&b, "delete from receitas").await.contains("não pode ser alterad"));
    assert!(sqlx::query("delete from receitas").execute(&b.dono).await.is_err());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn busca_medicamento(dono: PgPool) {
    let b = banca(dono).await;
    let (st, r) = medica(&b, "GET", "/medicamentos?busca=AMOX", Value::Null).await;
    assert_eq!(st, 200);
    assert_eq!(
        r,
        json!({ "itens": [{ "id": med(1), "nome": "Amoxicilina 500 mg", "unidade": "cápsula", "tipo": "antibiotico" }], "marca": null })
    );
    // A marca que não está no catálogo leva ao que ela leva.
    let (_, r) = medica(&b, "GET", "/medicamentos?busca=zoloft", Value::Null).await;
    assert_eq!(
        (&r["marca"], &r["itens"][0]["nome"]),
        (&json!({ "nome": "Zoloft", "substancias": ["sertralina"] }), &json!("Sertralina 50 mg")),
        "{r}"
    );
    assert_eq!(b.pede(0, Enfermagem, "GET", "/medicamentos?busca=a", None).await.0, 403);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_lista_as_suas(dono: PgPool) {
    let b = banca(dono).await;
    let r =
        cria(&b, json!([{ "nome": "Dipirona 500 mg", "unidade": "comprimido", "tipo": "simples" }])).await;
    let (st, l) = medica(&b, "GET", "/receitas", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{l}");
    assert_eq!((&l["itens"][0]["id"], &l["itens"][0]["remedios"]), (&r["id"], &json!(["Dipirona 500 mg"])));
    assert_eq!(medica(&b, "GET", "/receitas?situacao=assinada", Value::Null).await.1["itens"], json!([]));
    assert_eq!(
        medica(&b, "GET", "/receitas?situacao=rasgada", Value::Null).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(b.pede(0, nucleo::Cargo::Recepcao, "GET", "/receitas", None).await.0, StatusCode::FORBIDDEN);
    let (_, vizinha) = b.pede(1, nucleo::Cargo::Profissional, "GET", "/receitas", None).await;
    assert!(vizinha["itens"].as_array().is_none_or(Vec::is_empty), "vizinha vê: {vizinha}");
    // O que ela mais assina do mesmo jeito. Rascunho e receita única não contam como costume.
    let (st, v) = medica(&b, "GET", "/receitas/costumo", Value::Null).await;
    assert_eq!((st, &v["itens"]), (StatusCode::OK, &json!([])), "{v}");
    sqlx::query(
        "insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, assinada_em, assinada_por, resumo_hash) \
         select r.clinica_id, gen_random_uuid(), r.paciente_id, r.profissional_id, 'assinada', \
             jsonb_build_array(jsonb_build_object('nome', 'Dipirona 500 mg', 'instrucao', case when n = 3 then 'outra' else 'se tiver dor' end)), \
             now(), u.id, '\\x00' from receitas r, lateral (select id from usuarios where clinica_id = r.clinica_id limit 1) u, \
             generate_series(1, 3) n",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let v = medica(&b, "GET", "/receitas/costumo", Value::Null).await.1;
    assert_eq!((v["itens"].as_array().unwrap().len(), &v["itens"][0]["vezes"]), (1, &json!(2)), "{v}");
    assert_eq!(v["itens"][0]["item"]["instrucao"], json!("se tiver dor"));
    let v = b.pede(1, nucleo::Cargo::Profissional, "GET", "/receitas/costumo", None).await.1;
    assert!(v["itens"].as_array().is_none_or(Vec::is_empty), "vizinha vê: {v}");
}

/// Só receita quem é de profissão que receita. A receita que já existia continua lida.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_receita_quem_e_de_profissao_que_receita(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(&b, json!([item(2)])).await;
    let corpo = || json!({ "id": novo_id(), "paciente_id": b.casas[0].paciente, "itens": [item(2)] });
    let nao = ["nutricao", "fisioterapia", "fono", "terapia_ocupacional", "estetica", "podologia"];
    for area in nao {
        b.atende(&[area]).await;
        assert_eq!(codigo(&medica(&b, "POST", "/receitas", corpo()).await), (409, "nao_receita"), "{area}");
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "nao_receita"), "{area}");
    }
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    assert_eq!(medica(&b, "GET", &rota, Value::Null).await.0, 200, "a que ficou continua lida");
    for area in ["medica", "odonto", "veterinaria"] {
        b.atende(&[area]).await;
        assert_eq!(medica(&b, "POST", "/receitas", corpo()).await.0, 201, "{area}");
    }
}

/// Em animal, o remédio que faz mal à espécie avisa com a fonte, pede só a ciência e nunca trava.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_de_animal_avisa_o_que_faz_mal_a_especie(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["veterinaria"]).await;
    let c = &b.casas[0];
    let r = cria(&b, json!([item(2)])).await;
    assert_eq!(r["avisos"], json!([]), "sem espécie não há o que comparar");
    let especie = async |qual: &str| {
        sqlx::query(
            "with t as (insert into tutores (clinica_id, id, nome) values ($1, gen_random_uuid(), 'Rita Lemos') returning id) \
             insert into animais (clinica_id, paciente_id, tutor_id, especie) select $1, $2, id, $3 from t \
             on conflict (clinica_id, paciente_id) do update set especie = $3",
        )
        .bind(c.id)
        .bind(c.paciente)
        .bind(qual)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let duvida = format!("/medicamentos/duvida?busca=tylenol&paciente_id={}", c.paciente);
    especie("cao").await;
    assert_eq!(medica(&b, "GET", &rota, Value::Null).await.1["avisos"], json!([]));
    assert_eq!(medica(&b, "GET", &duvida, Value::Null).await.1["paciente"]["avisos"], json!([]));
    especie("gato").await;
    let a = medica(&b, "GET", &rota, Value::Null).await.1["avisos"].clone();
    assert_eq!(
        (&a[0]["tipo"], &a[0]["trava"], a.as_array().unwrap().len()),
        (&json!("especie"), &json!(false), 1)
    );
    assert!(a[0]["texto"].as_str().unwrap().contains("Fonte: Manual Veterinário MSD"), "{a}");
    let d = medica(&b, "GET", &duvida, Value::Null).await.1;
    assert_eq!(d["paciente"]["avisos"][0]["tipo"], json!("especie"), "{d}");
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    let (st, v) = assina(&b, &r, json!([{ "id": a[0]["id"] }])).await;
    assert_eq!((st.as_u16(), &v["situacao"]), (200, &json!("assinada")), "{v}");
}

/// A psicologia prescreve cuidado: assina, tem papel e cancela, e o remédio não entra em nenhum caminho.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_psicologia_prescreve_cuidado_e_nunca_remedio(dono: PgPool) {
    let b = banca(dono).await;
    let de_remedio = cria(&b, json!([item(2)])).await;
    b.atende(&["psicologia"]).await;
    let p = b.casas[0].paciente;
    let corpo = |itens: Value| json!({ "id": novo_id(), "paciente_id": p, "itens": itens });
    let nao = medica(&b, "POST", "/receitas", corpo(json!([item(2)]))).await;
    assert_eq!(codigo(&nao), (422, "remedio_na_prescricao"));
    assert_eq!(
        codigo(&assina(&b, &de_remedio, json!([])).await),
        (409, "nao_receita"),
        "a de remédio não se assina aqui"
    );

    let respira = json!({ "nome": "Respiração em quatro tempos", "instrucao": "conte até quatro", "vezes": 2, "dias": 7 });
    let (s, r) = medica(&b, "POST", "/receitas", corpo(json!([respira, { "nome": "Diário do sono" }]))).await;
    assert_eq!((s.as_u16(), &r["cuidado"], &r["avisos"]), (201, &json!(true), &json!([])), "{r}");
    assert_eq!(r["folhas"][0]["tipo"], "cuidado");
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (422, "falta_como_fazer"));

    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let nao =
        medica(&b, "PUT", &rota, json!({ "versao": r["versao"], "itens": [{ "nome": "Rivotril" }] })).await;
    assert_eq!(codigo(&nao), (422, "remedio_na_prescricao"));

    let r = medica(&b, "POST", "/receitas", corpo(json!([respira]))).await.1;
    let (s, r) = assina(&b, &r, json!([])).await;
    assert_eq!((s.as_u16(), &r["situacao"]), (200, &json!("assinada")), "{r}");
    assert_eq!(r["folhas"][0]["papel"]["titulo"], "Prescrição");
    let linha = medica(&b, "GET", &format!("/pacientes/{p}/linha"), Value::Null).await.1;
    assert!(linha["itens"].as_array().unwrap().iter().any(|x| x["tipo"] == "prescricao"), "{linha}");

    // A assinatura confere de novo o que está guardado: rascunho antigo com remédio não vira papel.
    let r = medica(&b, "POST", "/receitas", corpo(json!([respira]))).await.1;
    for dito in
        ["Frontal", "Tomar meio miligrama de alprazolam à noite", "Respirar e, se piorar, usar Rivotril"]
    {
        sqlx::query("update receitas set itens = jsonb_set(itens, '{0,nome}', to_jsonb($2::text)) where id = $1::uuid")
            .bind(r["id"].as_str().unwrap())
            .bind(dito)
            .execute(&b.dono)
            .await
            .unwrap();
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (422, "remedio_na_prescricao"), "{dito}");
    }

    // Quem receita remédio na mesma casa não a vê como remédio em uso.
    b.atende(&["medica"]).await;
    let repetida = cria(&b, json!([{ "nome": "Respiração em quatro tempos", "unidade": "vez", "dose": 1, "vezes": 1, "dias": 1, "quantidade": 1 }])).await;
    assert_eq!((&repetida["cuidado"], &repetida["avisos"]), (&json!(false), &json!([])));
}

/// A dúvida diz o que há contra o remédio nesta pessoa, com a mesma regra da receita, e nunca abre a ficha da vizinha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duvida_de_remedio(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let (st, v) = medica(&b, "GET", "/medicamentos/duvida?busca=amoxicilina", Value::Null).await;
    assert_eq!((st.as_u16(), &v["tipo"], &v["paciente"]), (200, &json!("antibiotico"), &Value::Null), "{v}");
    assert_eq!(v["substancias"], json!(["amoxicilina"]));
    // Pela marca, e com um tamanho que o catálogo não tem.
    for nome in ["Tylenol", "paracetamol%20750"] {
        let (_, v) = medica(&b, "GET", &format!("/medicamentos/duvida?busca={nome}"), Value::Null).await;
        assert_eq!(v["substancias"], json!(["paracetamol"]), "{nome}: {v}");
    }
    let (_, v) = medica(&b, "GET", "/medicamentos/duvida?busca=nadadisso", Value::Null).await;
    assert_eq!(v["itens"], json!([]));

    alergica(&b, "Penicilina").await;
    let rota = format!("/medicamentos/duvida?busca=amoxicilina&paciente_id={p}");
    let (_, v) = medica(&b, "GET", &rota, Value::Null).await;
    assert_eq!(v["paciente"]["avisos"][0]["tipo"], "alergia", "{v}");
    assert_eq!(v["paciente"]["alergias"][0]["substancia"], "Penicilina");
    // Quem escreve pela metade também é avisado, uma vez só.
    let (_, v) =
        medica(&b, "GET", &format!("/medicamentos/duvida?busca=amox&paciente_id={p}"), Value::Null).await;
    assert_eq!(v["paciente"]["avisos"].as_array().unwrap().len(), 1, "{v}");
    let (_, v) =
        medica(&b, "GET", &format!("/medicamentos/duvida?busca=xilaroba&paciente_id={p}"), Value::Null).await;
    assert_eq!(v["paciente"]["avisos"][0]["id"], "nao_comparo:xilaroba", "{v}");
    let r = cria(&b, json!([{ "nome": "Losartana 50 mg", "unidade": "comprimido", "dose": 1, "vezes": 1, "continuo": true, "quantidade": 30 }])).await;
    assert_eq!(assina(&b, &r, json!([])).await.0, 200);
    let (_, v) = medica(&b, "GET", &format!("/medicamentos/duvida?paciente_id={p}"), Value::Null).await;
    assert_eq!(
        (&v["paciente"]["em_uso"][0]["nome"], &v["itens"]),
        (&json!("Losartana 50 mg"), &json!([])),
        "{v}"
    );
    let leu: i64 = sqlx::query_scalar(
        "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(leu, 1, "quem leu fica no histórico, uma vez por hora");

    let vizinha = format!("/medicamentos/duvida?busca=amoxicilina&paciente_id={}", b.casas[1].paciente);
    assert_eq!(medica(&b, "GET", &vizinha, Value::Null).await.0, 404);
    assert_eq!(b.pede(0, Enfermagem, "GET", "/medicamentos/duvida?busca=amoxicilina", None).await.0, 403);
    // Só quem receita remédio.
    for area in ["psicologia", "estetica"] {
        sqlx::query("update profissionais set area = $1").bind(area).execute(&b.dono).await.unwrap();
        sqlx::query("insert into clinica_areas (clinica_id, areas) values ($1, array[$2]) on conflict (clinica_id) do update set areas = excluded.areas")
            .bind(b.casas[0].id).bind(area).execute(&b.dono).await.unwrap();
        let r = medica(&b, "GET", "/medicamentos/duvida?busca=amoxicilina", Value::Null).await;
        assert_eq!((r.0.as_u16(), &r.1["erro"]["codigo"]), (409, &json!("nao_receita")), "{area}: {}", r.1);
    }
}

/// Nome que ninguém conhece não sai como simples por omissão: a pessoa diz, e fica gravado que foi ela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nome_desconhecido_so_se_assina_com_o_tipo_dito(dono: PgPool) {
    let b = banca(dono).await;
    let com = |nome: &str, tipo: Value, dito: bool| {
        let mut i = mao(nome);
        (i["tipo"], i["tipo_dito"]) = (tipo, json!(dito));
        i
    };
    let r = cria(&b, json!([item(2), mao("Xilaroba 10 mg")])).await;
    assert_eq!((&r["falta_tipo"], &r["itens"][1]["tipo"]), (&json!([1]), &Value::Null), "{r}");
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (422, "falta_tipo"));
    for i in [com("Xilaroba 10 mg", json!("simples"), false), com("Xilaroba 10 mg", Value::Null, false)] {
        let r = cria(&b, json!([i])).await;
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (422, "falta_tipo"));
    }
    for (tipo, folha) in
        [("simples", "simples"), ("controlado", "controle_especial"), ("antibiotico", "antimicrobiano")]
    {
        let r = cria(&b, json!([com("Xilaroba 10 mg", json!(tipo), true)])).await;
        assert!(r.get("falta_tipo").is_none(), "{r}");
        let (st, r) = assina(&b, &r, json!([])).await;
        assert_eq!((st.as_u16(), &r["folhas"][0]["tipo"]), (200, &json!(folha)), "{r}");
        assert_eq!(
            (&r["itens"][0]["tipo"], &r["itens"][0]["tipo_dito"]),
            (&json!(tipo), &json!(true)),
            "{r}"
        );
    }
    // Conhecido pela marca: dizer que é simples não rebaixa.
    let r = cria(&b, json!([com("Zoloft 50 mg", json!("simples"), true)])).await;
    assert_eq!(r["folhas"][0]["tipo"], "controle_especial", "{r}");
    assert!(r["itens"][0].get("tipo_dito").is_none() && r.get("falta_tipo").is_none(), "{r}");
}

/// A conta impossível volta como aviso, e só se assina com a ciência de quem escreveu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn posologia_impossivel_pede_confirmacao(dono: PgPool) {
    let b = banca(dono).await;
    let r = cria(
        &b,
        json!([{ "medicamento_id": med(2), "dose": 1000, "vezes": 24, "dias": 365, "quantidade": 15 }]),
    )
    .await;
    assert_eq!(r["avisos"].as_array().unwrap().len(), 1, "{r}");
    let texto = r["avisos"][0]["texto"].as_str().unwrap();
    assert!(texto.contains("1000 comprimidos por vez, 24 vezes por dia"), "{texto}");
    let id = &r["avisos"][0]["id"];
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    // Ritmo que não existe não passa com um toque: pede o porquê escrito, como a alergia forte.
    let so_ciente = assina(&b, &r, json!([{ "id": id }])).await;
    assert_eq!(codigo(&so_ciente), (409, "falta_justificativa"));
    assert!(!so_ciente.1["erro"]["mensagem"].as_str().unwrap().contains("alergia"), "{}", so_ciente.1);
    let com_motivo = json!([{ "id": id, "justificativa": "Protocolo do serviço, conferido" }]);
    assert_eq!(assina(&b, &r, com_motivo).await.0, 200);
}

/// O intervalo do texto que não existe também pede o porquê, e o texto que não bate com os campos pergunta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn intervalo_que_nao_existe_e_texto_que_nao_bate(dono: PgPool) {
    let b = banca(dono).await;
    let com = |vezes: i32, unidade: &str, t: &str| {
        json!([{ "nome": "Dipirona 500 mg", "unidade": unidade, "dose": 1, "vezes": vezes, "dias": 5,
        "instrucao": t }])
    };
    for (vezes, unidade, t, trava) in [
        (8, "comprimido", "A partir de 03 em 01 horas", true),
        (24, "comprimido", "De manhã e à noite", true),
        (12, "comprimido", "", true),
        (2, "comprimido", "De 1 em 2 horas", true),
        (4, "comprimido", "De 5 em 5 horas", true),
        (8, "comprimido", "De 12 em 12 horas", false),
        (24, "gota", "De hora em hora, no olho direito", false),
    ] {
        let r = cria(&b, com(vezes, unidade, t)).await;
        let a = r["avisos"].as_array().unwrap();
        assert_eq!(a.iter().filter(|a| a["tipo"] == "ritmo").count(), 1, "{vezes} {t}: {r}");
        let cientes: Vec<Value> = a.iter().map(|a| json!({ "id": a["id"] })).collect();
        let esperado = if trava { (409, "falta_justificativa") } else { (200, "") };
        assert_eq!(codigo(&assina(&b, &r, json!(cientes)).await), esperado, "{vezes} {t}");
    }
}

/// NPH e regular são dois remédios: não é repetição. O mesmo nome duas vezes é.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn insulina_de_dois_tipos_nao_e_repetida(dono: PgPool) {
    let b = banca(dono).await;
    b.recurso(b.casas[0].id, "alergia_interacao", "ligado").await;
    let i = |nome: &str| json!({ "nome": nome, "unidade": "unidade", "dose": 10, "vezes": 2, "continuo": true, "quantidade": 1 });
    let r = cria(&b, json!([i("Insulina NPH"), i("Insulina regular")])).await;
    assert_eq!((&r["avisos"], r["falta_tipo"].as_array().map_or(0, Vec::len)), (&json!([]), 0), "{r}");
    let r = cria(&b, json!([i("Insulina NPH"), i("Insulina NPH 100 UI/ml")])).await;
    assert_eq!(r["avisos"][0]["tipo"], "repetido", "{r}");
}

/// Abreviação e erro de escrita não escondem o outro remédio, no jeito de tomar nem no nome do item.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn remedio_abreviado_ou_mal_escrito_tambem_nao_passa(dono: PgPool) {
    let b = banca(dono).await;
    alergica(&b, "Penicilina").await;
    for t in ["e amoxi 500 de 8/8h", "e amoxacilina 500 mg de 8/8h", "e clonazepan 2 mg à noite"] {
        let mut i = item(2);
        i["instrucao"] = json!(format!("1 comprimido de 6 em 6 horas {t}"));
        let r = cria(&b, json!([i])).await;
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (422, "remedio_dentro"), "{t}");
    }
    for nome in
        ["Dipirona 500 mg, amoxacilina 500 mg", "Dipirona 500 mg; clonazepan 2 mg", "Dipirona, amoxi 500"]
    {
        let r = cria(&b, json!([mao(nome)])).await;
        let recusa = assina(&b, &r, json!([])).await;
        assert_eq!(codigo(&recusa), (422, "remedio_dentro"), "{nome}");
        assert!(
            recusa.1["erro"]["mensagem"].as_str().unwrap().contains("dois remédios no nome"),
            "{}",
            recusa.1
        );
    }
    // Com "+" pode ser fórmula: pergunta, e confere a alergia e a folha dos dois.
    let r = cria(&b, json!([mao("Dipirona 500 mg + amoxacilina 500 mg")])).await;
    let ids: Vec<&str> = r["avisos"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert!(
        ids.iter().any(|i| i.starts_with("alergia:")) && ids.iter().any(|i| i.starts_with("dois_no_nome:")),
        "{r}"
    );
    assert_eq!(r["falta_tipo"], json!([0]), "{r}");
    let r = cria(&b, json!([mao("Dipirona 500 mg + clonazepam 2 mg")])).await;
    assert_eq!(r["itens"][0]["folha"], "controlado", "{r}");
    // A mistura que existe no registro é um remédio só.
    let r = cria(&b, json!([mao("Losartana 50 mg + hidroclorotiazida 12,5 mg")])).await;
    assert!(!r["avisos"].to_string().contains("dois_no_nome"), "{r}");
}

/// Alergia que a Silvea não conhece volta dita, em vez de calada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_desconhecida_volta_marcada(dono: PgPool) {
    let b = banca(dono).await;
    alergica(&b, "Xaropada da vó").await;
    let r = cria(&b, json!([item(2)])).await;
    let a = &r["avisos"][0];
    assert_eq!(
        (&a["id"], &a["trava"], &a["geral"]),
        (&json!("nao_conheco:xaropada-da-vo"), &json!(false), &json!(true)),
        "{r}"
    );
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    assert_eq!(assina(&b, &r, json!([{ "id": a["id"] }])).await.0, 200);
}

/// O remédio que sobra no jeito de tomar de outro não passa pela conferência de alergia, de tipo nem de folha: assim a
/// receita não se assina. O que é só cuidado ou está em dúvida espera a pessoa confirmar, e fica guardado que confirmou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn remedio_no_jeito_de_tomar_de_outro_nao_se_assina(dono: PgPool) {
    let b = banca(dono).await;
    alergica(&b, "Penicilina").await;
    let com = |t: &str| {
        let mut i = item(2);
        i["instrucao"] = json!(t);
        i
    };
    let r = cria(
        &b,
        json!([item(3), com("1 comprimido de 8 em 8 horas e amoxicilina 500 mg de 12 em 12 horas")]),
    )
    .await;
    let recusa = assina(&b, &r, json!([])).await;
    assert_eq!(codigo(&recusa), (422, "remedio_dentro"));
    let m = recusa.1["erro"]["mensagem"].as_str().unwrap();
    assert!(m.starts_with("Item 2: amoxicilina 500 mg está no jeito de tomar de Paracetamol 500 mg."), "{m}");

    // Em dúvida: pergunta, e a resposta fica na receita.
    let r = cria(&b, json!([com("1 comprimido de 8 em 8 horas por 5 dias. Suspender a dipirona")])).await;
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "aviso_sem_ciencia"));
    let a = &r["avisos"][0];
    assert_eq!((&a["item"], &a["trava"]), (&json!(0), &json!(false)), "{r}");
    assert!(a["id"].as_str().unwrap().starts_with("dentro:dipirona:"), "{a}");
    let (st, r) = assina(&b, &r, json!([{ "id": a["id"] }])).await;
    assert_eq!((st.as_u16(), &r["avisos"][0]["id"]), (200, &a["id"]), "{r}");

    // Jeito de tomar que cita comida, água ou outro remédio como horário não pergunta nada.
    let mut quieta = item(3);
    quieta["instrucao"] =
        json!("1 comprimido com água, 1 hora antes do omeprazol. Não tomar junto com antiácido");
    let r = cria(&b, json!([quieta])).await;
    assert_eq!(r["avisos"], json!([]), "{r}");
    assert_eq!(assina(&b, &r, json!([])).await.0, 200);
}

/// Uma evolução aberta com este texto, e a receita dela com o paracetamol da banca.
async fn consulta(b: &Banca, texto: &str) -> (String, Value) {
    let id = aberto(b).await;
    let r = medica(b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": texto }))
        .await;
    assert_eq!(r.0, 200, "{}", r.1);
    let e = json!({ "paciente_id": b.casas[0].paciente, "atendimento_id": id, "itens": [item(2)] });
    let (st, r) = medica(b, "POST", "/receitas", e).await;
    assert_eq!(st, 201, "{r}");
    (id, r)
}

/// O texto manda usar, a receita não tem: segura a assinatura e o encerrar, até ir para o papel ou alguém dizer que não vai.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_remedio_do_texto_que_ficou_sem_receita_e_perguntado(dono: PgPool) {
    let b = banca(dono).await;
    let (id, r) = consulta(
        &b,
        "Olho seco. Prescrevo dipirona 1 g se dor e sertralina 50 mg à noite. Mãe usa amoxicilina.",
    )
    .await;
    let rota = format!("/atendimentos/{id}/trechos");
    let ve = async || {
        let (st, v) = medica(&b, "GET", &rota, json!({})).await;
        assert_eq!(st, 200, "{v}");
        v
    };
    let faltam = async || -> Vec<String> {
        ve().await["faltam"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["trecho"].as_str().unwrap().into())
            .collect()
    };
    assert_eq!(faltam().await, ["Prescrevo dipirona 1 g se dor", "e sertralina 50 mg à noite"]);
    assert_eq!(ve().await["fora"][0]["classe"], "outro");
    // O relido continua dizendo o que ficou no texto, e a receita não pergunta a mesma coisa duas vezes.
    assert_eq!(r["avisos"], json!([]), "{r}");
    let recusa = assina(&b, &r, json!([])).await;
    assert_eq!(codigo(&recusa), (409, "trecho_sem_resposta"));
    let m = recusa.1["erro"]["mensagem"].as_str().unwrap();
    assert_eq!(m, "O texto da consulta diz dipirona 1 g, e a receita não. Diga se vai para ela.");
    let fecha = json!({ "versao": 2, "pin": PIN });
    let e = medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), fecha.clone()).await;
    assert_eq!(codigo(&e), (409, "trecho_sem_resposta"));

    // Um foi para o papel. Do outro, alguém diz que não vai.
    let receita = format!("/receitas/{}", r["id"].as_str().unwrap());
    let mut sertralina = item(3);
    sertralina["trecho"] = json!("e sertralina 50 mg à noite");
    let (_, r) =
        medica(&b, "PUT", &receita, json!({ "versao": r["versao"], "itens": [item(2), sertralina] })).await;
    assert_eq!(faltam().await, ["Prescrevo dipirona 1 g se dor"]);
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "trecho_sem_resposta"));

    // A vizinha não lê nem responde o que não é dela, e quem não escreve no prontuário também não.
    let corpo = json!({ "trechos": ["Prescrevo dipirona 1 g se dor"] });
    use nucleo::Cargo::{Profissional, Recepcao};
    assert_eq!(b.pede(1, Profissional, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.pede(1, Profissional, "POST", &rota, Some(corpo.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.pede(0, Recepcao, "POST", &rota, Some(corpo.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(faltam().await.len(), 1);

    // Pedaço que o texto não tem não grava. Repetir também não.
    for (trecho, tem) in [
        ("Prescrevo dipirona 2 g", 0),
        ("Prescrevo dipirona 1 g se dor", 1),
        ("prescrevo  dipirona 1 g, se dor", 1),
    ] {
        let (st, _) = medica(&b, "POST", &rota, json!({ "trechos": [trecho] })).await;
        assert_eq!(
            (st.as_u16(), conta(&b, "select count(*) from trechos_respondidos").await),
            (204, tem),
            "{trecho}"
        );
    }
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'deixou_fora_da_receita'").await, 1);
    assert_eq!(ve().await["respondidos"], json!(["Prescrevo dipirona 1 g se dor"]));
    assert_eq!(faltam().await, [""; 0]);
    let (st, r) = assina(&b, &r, json!([])).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(medica(&b, "POST", &format!("/atendimentos/{id}/encerrar"), fecha).await.0, StatusCode::OK);
}

/// Mudou a frase, a resposta de antes não vale. O que se escreve depois e é do mesmo remédio solta o item.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_sobre_o_trecho_vale_enquanto_ele_for_o_mesmo(dono: PgPool) {
    let b = banca(dono).await;
    let (id, r) = consulta(&b, "Prescrevo dipirona 1 g se dor.").await;
    let rota = format!("/atendimentos/{id}/trechos");
    let corpo = json!({ "trechos": ["Prescrevo dipirona 1 g se dor"] });
    assert_eq!(medica(&b, "POST", &rota, corpo).await.0, 204);
    let muda = async |versao: i32, texto: &str| {
        let e = json!({ "versao": versao, "texto": texto });
        assert_eq!(medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), e).await.0, 200);
    };
    muda(2, "Prescrevo dipirona 1 g de 6/6h.").await;
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "trecho_sem_resposta"));
    let mut i = item(2);
    (i["trecho"], i["instrucao"]) = (json!("Prescrevo dipirona 1 g de 6/6h"), json!("de 6/6h"));
    let rota = format!("/receitas/{}", r["id"].as_str().unwrap());
    let (_, r) = medica(&b, "PUT", &rota, json!({ "versao": r["versao"], "itens": [i] })).await;
    assert_eq!(r["soltos"], Value::Null, "{r}");
    muda(3, "Prescrevo dipirona 1 g de 6/6h. Suspender se vermelhidão.").await;
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "receita_mudou"));
}

/// Duas leituras, correção e nome que ninguém conhece também seguram.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_tem_duas_leituras_nao_se_assina_sem_escolha(dono: PgPool) {
    let b = banca(dono).await;
    let (id, r) = consulta(&b, "Exame normal.").await;
    for (versao, texto, porque) in [
        (2, "Prescrevo dipirona 1 g por 5 dias, digo, 7 dias.", "corrige"),
        (3, "Prescrevo dipirona 1 g ou ibuprofeno 600 mg de 8/8h.", "ou"),
        (4, "Prescrevo Zarbinol 20 mg 1 cp à noite.", "nao_sei"),
    ] {
        let rota = format!("/atendimentos/{id}/rascunho");
        let (st, v) = medica(&b, "PUT", &rota, json!({ "versao": versao, "texto": texto })).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        let (_, v) = medica(&b, "GET", &format!("/atendimentos/{id}/trechos"), json!({})).await;
        assert_eq!(v["faltam"][0]["porque"], porque, "{v}");
        assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "trecho_sem_resposta"), "{texto}");
    }
}

/// A alergia do texto segura a assinatura até ir para a ficha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_alergia_do_texto_segura_ate_registrar(dono: PgPool) {
    let b = banca(dono).await;
    let (_, r) = consulta(&b, "Refere alergia a dipirona. Exame normal.").await;
    let e = assina(&b, &r, json!([])).await;
    assert_eq!(codigo(&e), (409, "alergia_no_texto"));
    let m = e.1["erro"]["mensagem"].as_str().unwrap();
    assert!(m.starts_with("O texto da consulta diz alergia a Dipirona, e a ficha não."), "{m}");
    alergica(&b, "Dipirona").await;
    assert_eq!(assina(&b, &r, json!([])).await.0, StatusCode::OK);
}

/// "Não é dela" fica guardado, com o nome de quem disse, e vale enquanto a frase for a mesma.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_alergia_de_outra_pessoa_se_responde_uma_vez(dono: PgPool) {
    let b = banca(dono).await;
    let (id, r) = consulta(&b, "Filho com alergia a dipirona. Exame normal.").await;
    let rota = format!("/atendimentos/{id}/alergias-de-outro");
    let e = json!({ "substancia": "Dipirona" });
    assert_eq!(
        b.pede(1, nucleo::Cargo::Profissional, "POST", &rota, Some(e.clone())).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "alergia_no_texto"), "a vizinha não responde");
    for _ in 0..2 {
        assert_eq!(medica(&b, "POST", &rota, e.clone()).await.0, StatusCode::NO_CONTENT);
    }
    assert_eq!(conta(&b, "select count(*) from alergias_de_outro").await, 1);
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'disse_de_outro'").await, 1);
    let relido = async || medica(&b, "GET", &format!("/atendimentos/{id}/relido"), json!({})).await.1;
    assert_eq!(
        relido().await,
        json!({ "citados": [], "alergias": [], "respondidas": ["dipirona"], "soltos": [], "trocados": [] })
    );
    // O que não está no texto não se responde.
    assert_eq!(
        medica(&b, "POST", &rota, json!({ "substancia": "Penicilina" })).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(conta(&b, "select count(*) from alergias_de_outro").await, 1);

    // Mudou a frase: agora pode ser dela.
    let texto = json!({ "versao": 2, "texto": "Paciente com alergia a dipirona. Exame normal." });
    assert_eq!(medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), texto).await.0, 200);
    assert_eq!(
        relido().await,
        json!({ "citados": [], "alergias": ["Dipirona"], "respondidas": [], "soltos": [], "trocados": [] })
    );
    assert_eq!(codigo(&assina(&b, &r, json!([])).await), (409, "alergia_no_texto"));
    let texto = json!({ "versao": 3, "texto": "Filho com alergia a dipirona. Exame de hoje normal." });
    assert_eq!(medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), texto).await.0, 200);
    assert_eq!(assina(&b, &r, json!([])).await.0, StatusCode::OK);
}

/// Sem unidade no campo, na frase nem no nome, quem diz é a pessoa: "unidade" posta por conta própria sairia no papel.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn unidade_vazia_volta_vazia_e_segura_a_assinatura(dono: PgPool) {
    let b = banca(dono).await;
    let mut i = mao("Losartana 50 mg");
    i["unidade"] = json!(" ");
    let r = cria(&b, json!([i])).await;
    assert_eq!(r["itens"][0]["unidade"], "", "{r}");
    let e = assina(&b, &r, json!([])).await;
    assert_eq!(codigo(&e), (422, "falta_unidade"));
    assert_eq!(e.1["erro"]["mensagem"], "Item 1: diga a unidade, como comprimido, gota ou mL.");
    // No catálogo a unidade já vem do remédio.
    let r = cria(&b, json!([item(2)])).await;
    assert_eq!(assina(&b, &r, json!([])).await.0, StatusCode::OK);
}
