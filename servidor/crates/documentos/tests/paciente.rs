#![allow(clippy::unwrap_used)]
mod comum;
use axum::http::{StatusCode, header};
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn link_que_nao_abre_responde_sempre_igual(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let certo = b.link(Recepcao, "chegada", c).await;
    let mut respostas = Vec::new();
    // Data errada, link que não existe, de outra clínica, torto, sem data e aparelho novo.
    respostas.push(b.abre(&mut certo.clone(), "1968-03-15").await);
    respostas.push(b.abre(&mut Celular::novo(&"ab".repeat(32)), NASCIMENTO).await);
    respostas.push(b.abre(&mut Celular { slug: "aroeira", ..certo.clone() }, NASCIMENTO).await);
    respostas.push(b.abre(&mut Celular::novo("curto"), NASCIMENTO).await);
    let (st, v, h) = b.celular(&mut certo.clone(), "POST", "/p/abrir", json!({})).await;
    respostas.push((st, v));
    assert!(h.get(header::SET_COOKIE).is_none());
    let (st, v, _) = b.celular(&mut certo.clone(), "POST", "/p/chegada", json!({})).await;
    respostas.push((st, v));
    sqlx::query("update links set expira_em = now() - interval '1 second'").execute(&b.dono).await.unwrap();
    respostas.push(b.abre(&mut certo.clone(), NASCIMENTO).await);
    assert_eq!(codigo(&respostas[0]), (422, "link_fechado"));
    for r in &respostas {
        assert_eq!(r, &respostas[0]);
    }
    assert_eq!(b.conta("select count(*) from compromissos where situacao = 'marcado'").await, 1);
}

/// Por vídeo, quem perdeu o link volta com a consulta já aberta. Na clínica, quem já entrou não precisa dele.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegada_por_video_vale_com_a_consulta_aberta(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "atendimento", "0").await;
    let pedido = json!({ "assunto": "chegada", "assunto_id": c });
    let (st, v) = b.pede(0, Recepcao, "POST", "/links", Some(pedido)).await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    sqlx::query("update compromissos set por_video = true").execute(&b.dono).await.unwrap();
    b.aberto(Recepcao, "chegada", c).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cinco_erros_encerram_mesmo_juntos(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let link = b.link(Recepcao, "chegada", c).await;
    for n in 1..=3 {
        assert_eq!(b.abre(&mut link.clone(), "1970-01-01").await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            b.conta("select erros::bigint from links").await,
            n,
            "o erro grava mesmo com o pedido falhando"
        );
    }
    // Três de uma vez: a quarta e a quinta contam, a sexta já encontra fechado.
    let (mut x, mut y, mut z) = (link.clone(), link.clone(), link.clone());
    let r = tokio::join!(
        b.abre(&mut x, "1970-01-01"),
        b.abre(&mut y, "1970-01-02"),
        b.abre(&mut z, "1970-01-03")
    );
    assert_eq!((r.0.0, &r.0, &r.1), (StatusCode::UNPROCESSABLE_ENTITY, &r.1, &r.2));
    assert_eq!(b.conta("select erros::bigint from links where encerrado_em is not null").await, 5);
    assert_eq!(b.abre(&mut link.clone(), NASCIMENTO).await, r.0, "nem a data certa abre mais");
    assert_eq!(b.conta("select count(*) from auditoria where acao = 'link_encerrado_por_erros'").await, 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn segredo_nao_fica_no_banco_e_vale_um_aparelho(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let mut a = b.link(Recepcao, "chegada", c).await;
    let guardado: Vec<u8> =
        sqlx::query_scalar("select token_hash from links").fetch_one(&b.dono).await.unwrap();
    assert_eq!(guardado, nucleo::sessao::resume(&a.segredo));
    let (st, v, h) = b.celular(&mut a, "POST", "/p/abrir", json!({ "nascimento": NASCIMENTO })).await;
    assert_eq!((st, &v["paciente"]), (StatusCode::OK, &json!("Nair")), "{v}");
    let k = h[header::SET_COOKIE].to_str().unwrap();
    assert!(k.contains("HttpOnly") && k.contains("SameSite=Strict") && k.contains("Path=/api/v1/p"), "{k}");
    // Quem cuida dos dados aparece quando a clínica diz quem é.
    assert_eq!(v["encarregado_dados"], Value::Null);
    for (casa, nome) in [(0, "Sofia Lins, dados@lumiar.exemplo"), (1, "da vizinha")] {
        sqlx::query("insert into ajustes (clinica_id, chave, valor) values ($1, 'encarregado_dados', to_jsonb($2::text))")
            .bind(b.casas[casa].id).bind(nome).execute(&b.dono).await.unwrap();
    }
    let v = b.celular(&mut a, "POST", "/p/abrir", json!({})).await.1;
    assert_eq!(v["encarregado_dados"], "Sofia Lins, dados@lumiar.exemplo");
    // Reabre sem a data no mesmo aparelho. Quem abre em outro tira o primeiro.
    assert_eq!(b.celular(&mut a, "POST", "/p/abrir", json!({})).await.0, StatusCode::OK);
    let mut outro = Celular { cookie: None, ..a.clone() };
    assert_eq!(b.abre(&mut outro, NASCIMENTO).await.0, StatusCode::OK);
    assert_eq!(b.celular(&mut a, "POST", "/p/abrir", json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Link novo do mesmo assunto encerra o anterior.
    b.link(Recepcao, "chegada", c).await;
    assert_eq!(
        b.celular(&mut outro, "POST", "/p/chegada", json!({})).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn origem_que_insiste_espera(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let mut bom = b.link(Recepcao, "chegada", c).await;
    assert_eq!(b.abre(&mut bom, NASCIMENTO).await.0, StatusCode::OK);
    let mut ruim = Celular::novo(&"cd".repeat(32));
    for _ in 0..40 {
        assert_eq!(b.abre(&mut ruim, NASCIMENTO).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(b.abre(&mut ruim, NASCIMENTO).await.0, StatusCode::TOO_MANY_REQUESTS);
    ruim.origem = "10.0.0.2";
    assert_eq!(b.abre(&mut ruim, NASCIMENTO).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    // Sem saber a origem não há conta: um estranho não trava os pacientes da clínica inteira.
    ruim.origem = "";
    for _ in 0..45 {
        assert_eq!(b.abre(&mut ruim, NASCIMENTO).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    // Quem acerta não gasta a conta, por mais que abra.
    bom.origem = "10.0.0.3";
    for _ in 0..45 {
        assert_eq!(b.celular(&mut bom, "POST", "/p/abrir", json!({})).await.0, StatusCode::OK);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_celular_diz_o_preparo_ate_a_chegada(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    sqlx::query("update tipos_atendimento set preparo = 'Traga os exames antigos.'")
        .execute(&b.dono)
        .await
        .unwrap();
    for assunto in ["chegada", "preconsulta"] {
        let mut cel = b.link(Recepcao, assunto, c).await;
        let v = b.abre(&mut cel, NASCIMENTO).await.1;
        let v = &v[assunto];
        assert_eq!(v["preparo"], "Traga os exames antigos.", "{v}");
        assert!(v["tipo"].is_string() && v["duracao_min"].as_i64().is_some_and(|m| m > 0), "{v}");
    }
    let (mut cel, _) = b.aberto(Recepcao, "chegada", c).await;
    let (st, v, _) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, &v["preparo"]), (StatusCode::OK, &Value::Null), "quem chegou já se preparou: {v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_cria_link_do_que_esta_pronto(dono: PgPool) {
    let b = banca(dono).await;
    let pede = async |cargo, assunto: &str, id| {
        b.pede(0, cargo, "POST", "/links", Some(json!({ "assunto": assunto, "assunto_id": id }))).await
    };
    let (_, d) = b.doc(Profissional, TERMO, json!({})).await;
    let doc = uuid(&d["id"]);
    assert_eq!(codigo(&pede(Profissional, "documento", doc).await), (409, "sem_link"), "rascunho");
    assert_eq!(
        pede(Recepcao, "documento", doc).await.0,
        StatusCode::FORBIDDEN,
        "leva a palavra do profissional"
    );
    let ontem = b.compromisso(0, "marcado", "-2").await;
    assert_eq!(codigo(&pede(Recepcao, "chegada", ontem).await), (409, "sem_link"));
    let hoje = b.compromisso(0, "marcado", "0").await;
    assert_eq!(pede(Financeiro, "chegada", hoje).await.0, StatusCode::FORBIDDEN);
    assert_eq!(pede(Profissional, "orcamento", hoje).await.0, StatusCode::FORBIDDEN);
    assert_eq!(pede(Recepcao, "receita", hoje).await.0, StatusCode::FORBIDDEN);
    sqlx::query("update pacientes set nascimento = null").execute(&b.dono).await.unwrap();
    assert_eq!(codigo(&pede(Recepcao, "chegada", hoje).await), (422, "falta_nascimento"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paciente_assina_uma_vez_e_nada_muda_depois(dono: PgPool) {
    let b = banca(dono).await;
    let d = b.termo().await;
    assert_eq!(d["situacao"], "aguarda_paciente");
    let (mut c, v) = b.aberto(Profissional, "documento", uuid(&d["id"])).await;
    assert_eq!(v["documento"]["texto"], d["texto"]);
    assert!(v["documento"].get("campos").is_none() && v["documento"].get("versao").is_none());
    let assina = |v: Value| async {
        let mut c = c.clone();
        let r = b.celular(&mut c, "POST", "/p/documento/assinar", v).await;
        (r.0, r.1)
    };
    assert_eq!(codigo(&assina(json!({ "nome": "Nair" })).await), (422, "falta_nome"));
    assert_eq!(
        codigo(&assina(json!({ "nome": "Nair Coelho", "traco": "<svg onload=alert(1)>........" })).await),
        (422, "desenho_invalido")
    );
    let boa = json!({ "nome": "Nair Coelho", "traco": "M10 20 L30 40 L50 60 L70 80" });
    let (st, v) = assina(boa.clone()).await;
    assert_eq!((st, &v["situacao"]), (StatusCode::OK, &json!("assinado")), "{v}");
    assert_eq!(assina(boa).await, (StatusCode::OK, v), "o mesmo pedido de novo");
    assert_eq!(codigo(&assina(json!({ "nome": "Outra Pessoa" })).await), (409, "ja_assinado"));

    // O resumo se refaz só com o que está guardado.
    let (_, d) =
        b.pede(0, Profissional, "GET", &format!("/documentos/{}", d["id"].as_str().unwrap()), None).await;
    let quando =
        sqlx::query_scalar("select paciente_assinou_em from documentos").fetch_one(&b.dono).await.unwrap();
    let emitido: Vec<u8> =
        sqlx::query_scalar("select resumo_hash from documentos").fetch_one(&b.dono).await.unwrap();
    let a = &d["paciente_assinatura"];
    let r = documentos::resumo::do_assinado(
        &emitido,
        d["texto"].as_str().unwrap(),
        quando,
        a["nome"].as_str().unwrap(),
        "dedo",
        a["traco"].as_str(),
    );
    assert_eq!(d["paciente_resumo"], documentos::resumo::hexa(&r));
    assert!(a.get("link").is_none(), "o resumo do link não vai para a tela");
    for sql in [
        "update documentos set texto = 'x'",
        "update documentos set paciente_assinatura = '{}'",
        "delete from documentos",
    ] {
        assert!(b.pelo_sql(sql).await.is_err(), "{sql}");
    }
    // Cancelado: o link para de abrir, com a resposta de sempre.
    let corpo = json!({ "versao": d["versao"], "pin": "2468", "motivo": "Feito em duplicidade" });
    let (st, d) = b
        .pede(
            0,
            Profissional,
            "POST",
            &format!("/documentos/{}/cancelar", d["id"].as_str().unwrap()),
            Some(corpo),
        )
        .await;
    assert_eq!((st, &d["paciente_assinatura"]["nome"]), (StatusCode::OK, &json!("Nair Coelho")), "{d}");
    assert_eq!(b.celular(&mut c, "POST", "/p/abrir", json!({})).await.0, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Quem cria o link tem o segredo na mão e a data de nascimento na ficha. Abrir como se fosse o paciente não mostra o que
/// ele contou: isso só volta ao aparelho dele, ou ao link de quem já lê o prontuário.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_do_paciente_nao_volta_por_um_link_da_recepcao(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (mut cel, v) = b.aberto(Recepcao, "preconsulta", c).await;
    assert_eq!((&v["preconsulta"]["guardadas"], &v["preconsulta"]["respostas"]), (&json!(false), &json!({})));
    let tudo = json!({ "versao": 0, "respostas": { "dados_certos": true, "motivo": "Assunto reservado", "alergia": "nao", "sem_remedio": true,
        "autorizacao": { "nome": "Nair Coelho" }, "chamar": "Nair" } });
    assert_eq!(b.celular(&mut cel, "PUT", "/p/preconsulta", tudo).await.0, StatusCode::OK);

    // O mesmo aparelho continua de onde parou.
    let (_, v) = b.abre(&mut cel, NASCIMENTO).await;
    assert_eq!(v["preconsulta"]["respostas"]["motivo"], "Assunto reservado", "{v}");
    assert_eq!(b.celular(&mut cel, "POST", "/p/preconsulta/enviar", json!({})).await.0, StatusCode::OK);

    // A recepção cria outro e abre com a data que está na ficha.
    let (_, v) = b.aberto(Recepcao, "preconsulta", c).await;
    assert_eq!(
        (&v["preconsulta"]["guardadas"], &v["preconsulta"]["respostas"]),
        (&json!(true), &json!({})),
        "{v}"
    );
    assert!(!v.to_string().contains("Assunto reservado"), "{v}");

    // No aparelho do paciente, o link novo também continua a dele.
    let mut novo = b.link(Recepcao, "preconsulta", c).await;
    novo.cookie = cel.cookie.clone();
    let (_, v) = b.abre(&mut novo, NASCIMENTO).await;
    assert_eq!(v["preconsulta"]["respostas"]["motivo"], "Assunto reservado", "{v}");

    // E de novo, com a data digitada outra vez: o passe troca, e o aparelho é o mesmo.
    let (_, v) = b.abre(&mut novo, NASCIMENTO).await;
    assert_eq!(v["preconsulta"]["respostas"]["motivo"], "Assunto reservado", "{v}");

    // Quem atende já lê isto na ficha: pelo link dele a resposta aparece.
    let (_, v) = b.aberto(Profissional, "preconsulta", c).await;
    assert_eq!(v["preconsulta"]["respostas"]["motivo"], "Assunto reservado", "{v}");

    // E toda abertura diz de quem era o link.
    let quem: Vec<String> = sqlx::query_scalar(
        "select distinct u.cargo from auditoria a join usuarios u on u.id = (a.detalhe->>'criado_por_id')::uuid and a.detalhe->>'link_de' = u.nome \
         where a.acao = 'paciente_abriu_link' and a.alvo_id = $1 order by 1",
    )
    .bind(c)
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(quem, ["Profissional", "Recepcao"]);
    // Na casa ao lado este horário não existe.
    let alheio = Some(json!({ "assunto": "preconsulta", "assunto_id": c }));
    assert_eq!(b.pede(1, Recepcao, "POST", "/links", alheio).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn preconsulta_vira_aviso_e_nunca_registro(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    sqlx::query("insert into alergias (clinica_id, id, paciente_id, substancia, registrada_por) values ($1, $2, $3, 'Penicilina', $2)")
        .bind(b.casas[0].id).bind(c).bind(b.casas[0].paciente).execute(&b.dono).await.unwrap();
    let (mut cel, v) = b.aberto(Recepcao, "preconsulta", c).await;
    assert_eq!(v["preconsulta"]["versao"], 0);
    assert!(!v.to_string().contains("Penicilina"), "o que está no prontuário não vai para o link");

    let mut manda = async |metodo, rota: &str, v| {
        let r = b.celular(&mut cel, metodo, rota, v).await;
        (r.0, r.1)
    };
    assert_eq!(codigo(&manda("POST", "/p/preconsulta/enviar", json!({})).await), (422, "falta_responder"));
    let meio = json!({ "versao": 0, "respostas": { "alergia": "sim", "alergias": [{ "substancia": "Dipirona" }, { "substancia": "PENICILINA" }] } });
    let (st, v) = manda("PUT", "/p/preconsulta", meio.clone()).await;
    assert_eq!((st, &v["versao"]), (StatusCode::OK, &json!(1)), "{v}");
    assert_eq!(manda("PUT", "/p/preconsulta", meio).await, (st, v), "o mesmo envio de novo");
    let tudo = json!({ "dados_certos": true, "cadastro": { "convenio": "Convênio Cedro" }, "motivo": "Retorno", "alergia": "sim",
        "alergias": [{ "substancia": "Dipirona" }, { "substancia": "PENICILINA" }], "sem_remedio": true,
        "autorizacao": { "nome": "Nair Coelho" }, "chamar": "Nair", "ajudas": ["letra"] });
    assert_eq!(
        manda("PUT", "/p/preconsulta", json!({ "versao": 0, "respostas": tudo })).await.0,
        StatusCode::CONFLICT
    );
    let (_, v) = manda("PUT", "/p/preconsulta", json!({ "versao": 1, "respostas": tudo })).await;
    assert_eq!(v["faltam"], json!([]), "{v}");
    let (st, v) = manda("POST", "/p/preconsulta/enviar", json!({})).await;
    assert_eq!((st, &v["enviada"]), (StatusCode::OK, &json!(true)), "{v}");

    assert_eq!(b.conta("select count(*) from alergias").await, 1, "nada vira registro sozinho");
    assert_eq!(b.conta("select count(*) from pacientes where convenio is not null").await, 0);
    let avisos = async |cargo| -> Vec<Value> {
        b.pede(0, cargo, "GET", "/avisos", None).await.1["itens"].as_array().unwrap().clone()
    };
    let (dela, recepcao) = (avisos(Profissional).await, avisos(Recepcao).await);
    assert_eq!((dela.len(), &dela[0]["dados"]["substancia"]), (1, &json!("Dipirona")));
    assert_eq!((recepcao.len(), &recepcao[0]["tipo"]), (1, &json!("cadastro")), "a recepção não vê alergia");

    // Volta atrás depois de enviar: a equipe fica sabendo das duas respostas.
    let mut mudou = tudo.clone();
    mudou["alergia"] = json!("nao");
    mudou["alergias"] = json!([]);
    assert_eq!(
        manda("PUT", "/p/preconsulta", json!({ "versao": 3, "respostas": mudou })).await.0,
        StatusCode::OK
    );
    assert_eq!(manda("POST", "/p/preconsulta/enviar", json!({})).await.0, StatusCode::OK);
    let dela = avisos(Profissional).await;
    assert!(
        dela.iter().any(|a| a["dados"]["substancia"] == "Dipirona" && a["dados"]["retirada"] == true),
        "{dela:?}"
    );
    assert!(dela.iter().any(|a| a["dados"]["nega"] == true), "{dela:?}");

    let rota = format!("/avisos/{}/conferir", dela[0]["id"].as_str().unwrap());
    assert_eq!(
        b.pede(0, Recepcao, "POST", &rota, Some(json!({ "resultado": "visto" }))).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        b.pede(0, Profissional, "POST", &rota, Some(json!({ "resultado": "descartado" }))).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        codigo(&b.pede(0, Profissional, "POST", &rota, Some(json!({ "resultado": "visto" }))).await),
        (409, "ja_conferido")
    );

    let rota = format!("/preconsultas/{c}");
    assert_eq!(b.pede(0, Recepcao, "GET", &rota, None).await.0, StatusCode::FORBIDDEN);
    let (_, q) = b.pede(0, Profissional, "GET", &rota, None).await;
    assert_eq!((&q["situacao"], &q["respostas"]["motivo"]), (&json!("enviada"), &json!("Retorno")), "{q}");
    let (st, _) = b
        .pede(0, Profissional, "POST", &format!("{rota}/conferir"), Some(json!({ "versao": q["versao"] })))
        .await;
    assert_eq!(st, StatusCode::OK);
    let r = manda("PUT", "/p/preconsulta", json!({ "versao": q["versao"], "respostas": {} })).await;
    assert_eq!(codigo(&r), (409, "ja_conferida"));
    assert!(b.pelo_sql("update preconsultas set respostas = '{}'").await.is_err());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegada_uma_vez_so_no_dia(dono: PgPool) {
    let b = banca(dono).await;
    b.compromisso(0, "chegou", "0").await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!((&v["chegada"]["situacao"], &v["chegada"]["posicao"]), (&json!("confirmado"), &json!(null)));
    let (st, v, _) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, &v["posicao"]), (StatusCode::OK, &json!(2)), "{v}");
    assert!(v["previsao"].is_string());
    let (st, de_novo, _) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, &de_novo["chegou_em"]), (StatusCode::OK, &v["chegou_em"]), "não chega duas vezes");
    assert_eq!(
        b.conta("select count(*) from auditoria where acao = 'chegou' and usuario_id is null").await,
        1
    );

    let amanha = b.compromisso(0, "marcado", "1").await;
    let (mut cel, _) = b.aberto(Recepcao, "preconsulta", amanha).await;
    let r = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "ainda_nao"));
    // Link de um assunto não faz o que é de outro.
    let r = b.celular(&mut cel, "POST", "/p/documento/assinar", json!({ "nome": "Nair Coelho" })).await;
    assert_eq!(codigo(&(r.0, r.1)), (422, "link_fechado"));
}

/// A fila é a do dia do horário, da meia-noite à meia-noite da clínica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_fila_so_conta_o_dia_do_horario(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (mut cel, _) = b.aberto(Recepcao, "chegada", c).await;
    // Cada um destes a tantos minutos da primeira ou da última meia-noite do dia de quem espera.
    let mut em_atendimento = c;
    for (situacao, dias, minutos, conta) in [
        ("chegou", 0, 0, true),
        ("chegou", 1, -1, true),
        ("chegou", 0, -1, false),
        ("chegou", 1, 0, false),
        ("atendimento", 0, 1, true),
        ("atendimento", 0, -30, false),
    ] {
        let id = b.compromisso(0, situacao, "0").await;
        sqlx::query(
            "update compromissos k set inicio = d.i, fim = d.i + interval '45 minutes', \
                 comecou_em = case when k.situacao = 'atendimento' then now() + case when $5 then interval '1 hour' else interval '9 hours' end end \
             from compromissos c cross join lateral (select (date_trunc('day', c.inicio at time zone 'America/Sao_Paulo') \
                 + make_interval(days => $3, mins => $4)) at time zone 'America/Sao_Paulo' as i) d where k.id = $1 and c.id = $2",
        )
        .bind(id)
        .bind(c)
        .bind(dias)
        .bind(minutos)
        .bind(conta)
        .execute(&b.dono)
        .await
        .unwrap();
        if situacao == "atendimento" && conta {
            em_atendimento = id;
        }
    }
    // Chegou na mesma hora, na clínica do lado.
    b.compromisso(1, "chegou", "0").await;

    let (st, v, _) = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, &v["posicao"]), (StatusCode::OK, &json!(3)), "{v}");
    // Sai quem está dentro, em 1 h 45, e entram os dois da frente, de 45 minutos cada.
    let espera: i32 = sqlx::query_scalar(
        "select round(extract(epoch from $1::text::timestamptz - comecou_em) / 60)::int from compromissos where id = $2",
    )
    .bind(v["previsao"].as_str())
    .bind(em_atendimento)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(espera, 45 + 2 * 45, "{v}");
    let (_, a, _) = b.celular(&mut cel, "POST", "/p/abrir", json!({})).await;
    assert_eq!((&a["chegada"]["posicao"], &a["chegada"]["previsao"]), (&v["posicao"], &v["previsao"]), "{a}");
}

/// Pagar a própria consulta: o preço é o da clínica, dois toques não cobram duas vezes, e o Pix é só o da casa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paga_a_consulta_pelo_celular(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'pix_consulta', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    let (casa, vizinha) = (&b.casas[0], &b.casas[1]);
    let c = b.compromisso(0, "confirmado", "1").await;
    sqlx::query("update tipos_atendimento set preco = 35000").execute(&b.dono).await.unwrap();
    let chave = "insert into pix_recebe (clinica_id, tipo, chave, nome, cidade) values ($1, 'email', $2, 'Clinica', 'Sao Paulo')";
    sqlx::query(chave).bind(vizinha.id).bind("vizinha@b.exemplo").execute(&b.dono).await.unwrap();

    // Só a vizinha tem chave: aqui não aparece nada, e o pedido não cria cobrança.
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!(v["chegada"]["a_pagar"], Value::Null, "{v}");
    let r = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "nada_a_pagar"));
    assert_eq!(b.conta("select count(*) from lancamentos").await, 0);

    sqlx::query(chave).bind(casa.id).bind("caixa@a.exemplo").execute(&b.dono).await.unwrap();
    let (_, v, _) = b.celular(&mut cel, "POST", "/p/abrir", json!({})).await;
    assert_eq!(v["chegada"]["a_pagar"], json!({ "valor": 35_000, "pago": false, "pix": null }), "{v}");
    // O valor que o celular mandar não vale nada.
    let (st, p, _) = b.celular(&mut cel, "POST", "/p/pagar", json!({ "valor": 1 })).await;
    assert_eq!((st, &p["valor"]), (StatusCode::OK, &json!(35_000)), "{p}");
    let cod = p["pix"]["codigo"].as_str().unwrap();
    assert!(cod.contains("5406350.00") && cod.contains("caixa@a.exemplo"), "{cod}");
    let (_, de_novo, _) = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert_eq!(de_novo, p, "dois toques, uma cobrança");
    assert_eq!(
        b.conta("select count(*) from lancamentos l join compromissos c on c.id = l.compromisso_id and c.paciente_id = l.paciente_id \
             where l.situacao = 'previsto' and l.valor = 35000").await,
        1
    );
    assert_eq!(
        b.conta("select count(*) from auditoria where acao = 'lancou' and usuario_id is null").await,
        1
    );

    // A equipe confirmou: o celular diz que está pago, e não cobra outra vez.
    sqlx::query("update lancamentos set situacao = 'confirmado', forma = 'pix', confirmado_em = now(), confirmado_por = criado_por")
        .execute(&b.dono)
        .await
        .unwrap();
    let (_, v, _) = b.celular(&mut cel, "POST", "/p/abrir", json!({})).await;
    assert_eq!(v["chegada"]["a_pagar"], json!({ "valor": 35_000, "pago": true, "pix": null }), "{v}");
    let r = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "nada_a_pagar"));

    // Convênio não paga por ali, e o link da pré-consulta diz o mesmo.
    let outro = b.compromisso(0, "marcado", "2").await;
    sqlx::query("update tipos_atendimento set preco = 35000").execute(&b.dono).await.unwrap();
    let (_, v) = b.aberto(Recepcao, "preconsulta", outro).await;
    assert_eq!(v["preconsulta"]["a_pagar"]["valor"], json!(35_000), "{v}");
    sqlx::query("update pacientes set convenio = 'Vida Plena'").execute(&b.dono).await.unwrap();
    let (mut cel, v) = b.aberto(Recepcao, "preconsulta", outro).await;
    assert_eq!(v["preconsulta"]["a_pagar"], Value::Null, "{v}");
    let r = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "nada_a_pagar"));
}

/// Com o banco ligado, só abrir a página não cria cobrança nele. Se ele não responde, o código é o da chave da clínica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_toque_faz_nascer_o_codigo_no_banco(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'pix_consulta', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    let c = b.compromisso(0, "confirmado", "1").await;
    sqlx::query("update tipos_atendimento set preco = 35000").execute(&b.dono).await.unwrap();
    for q in [
        "insert into pix_recebe (clinica_id, tipo, chave, nome, cidade) select id, 'email', 'a@b.exemplo', 'Clinica', 'Sao Paulo' from clinicas",
        "insert into pix_banco (clinica_id, ligada, segredos, mostra, ligada_por, ligada_em, lido_ate, olhou_em) \
           select c.id, true, '\\x00', '{\"cria\": true, \"lista\": false}', (select id from usuarios u where u.clinica_id = c.id limit 1), now(), now(), now() from clinicas c",
    ] {
        sqlx::query(q).execute(&b.dono).await.unwrap();
    }
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!(v["chegada"]["a_pagar"], json!({ "valor": 35_000, "pago": false, "pix": null }), "{v}");
    assert_eq!(b.conta("select count(*) from pix_codigos").await, 0);
    let (st, v, _) = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert_eq!((st, &v["pix"]["sozinho"]), (StatusCode::OK, &json!(false)), "{v}");
    assert!(
        v["pix"]["codigo"].as_str().unwrap().contains("a@b.exemplo") && v["pix"]["conta"].is_null(),
        "{v}"
    );
    assert_eq!(b.conta("select count(*) from pix_codigos where situacao = 'nasce'").await, 1);
    // E a página, olhada de novo, não quebra nem mostra número de conta.
    let (_, v, _) = b.celular(&mut cel, "POST", "/p/abrir", json!({})).await;
    assert_eq!(v["chegada"]["a_pagar"]["pix"], Value::Null, "{v}");
}

/// Sem ligar o módulo, o celular não fala de dinheiro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_ligar_ninguem_paga_pelo_celular(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "1").await;
    sqlx::query("update tipos_atendimento set preco = 35000").execute(&b.dono).await.unwrap();
    sqlx::query("insert into pix_recebe (clinica_id, tipo, chave, nome, cidade) select id, 'email', 'a@b.exemplo', 'Clinica', 'Sao Paulo' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!(v["chegada"]["a_pagar"], Value::Null, "{v}");
    let (st, _, _) = b.celular(&mut cel, "POST", "/p/pagar", json!({})).await;
    assert!(st.is_client_error());
    assert_eq!(b.conta("select count(*) from lancamentos").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn atraso_avisa_so_no_dia_e_da_para_voltar(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "confirmado", "0").await;
    let (mut cel, _) = b.aberto(Recepcao, "chegada", c).await;
    for torto in [3, 91, -5] {
        let r = b.celular(&mut cel, "POST", "/p/atraso", json!({ "minutos": torto })).await;
        assert_eq!(codigo(&(r.0, r.1)), (422, "atraso_invalido"));
    }
    for _ in 0..2 {
        let (st, v, _) = b.celular(&mut cel, "POST", "/p/atraso", json!({ "minutos": 20 })).await;
        assert_eq!((st, &v["atraso_min"]), (StatusCode::OK, &json!(20)), "{v}");
    }
    assert_eq!(
        b.conta("select count(*) from auditoria where acao = 'avisou_atraso'").await,
        1,
        "repetir não conta de novo"
    );
    let (st, v, _) = b.celular(&mut cel, "POST", "/p/atraso", json!({ "minutos": 0 })).await;
    assert_eq!((st, &v["atraso_min"]), (StatusCode::OK, &json!(null)));
    b.celular(&mut cel, "POST", "/p/atraso", json!({ "minutos": 30 })).await;
    sqlx::query(
        "update compromissos set inicio = inicio + interval '1 hour', fim = fim + interval '1 hour' where atraso_min = 30",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(
        b.conta("select count(*) from compromissos where atraso_min is not null").await,
        0,
        "remarcou, o aviso cai"
    );

    let amanha = b.compromisso(0, "marcado", "1").await;
    let (mut cel, _) = b.aberto(Recepcao, "preconsulta", amanha).await;
    let r = b.celular(&mut cel, "POST", "/p/atraso", json!({ "minutos": 10 })).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "ainda_nao"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn confirma_desmarca_e_volta_pelo_celular(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "2").await;
    sqlx::query("update compromissos set encaixe = false where id = $1")
        .bind(c)
        .execute(&b.dono)
        .await
        .unwrap();
    let (mut cel, v) = b.aberto(Recepcao, "chegada", c).await;
    assert_eq!(v["chegada"]["pode_voltar"], false);
    let mut diz = async |r: &str| {
        let (st, v, _) = b.celular(&mut cel, "POST", "/p/presenca", json!({ "resposta": r })).await;
        (st, v)
    };
    let espera = "select count(*) from espera where situacao = 'esperando'";
    let passos = "select count(*) from auditoria where alvo = 'compromisso'";
    for _ in 0..2 {
        let (st, v) = diz("vou").await;
        assert_eq!((st, &v["situacao"]), (StatusCode::OK, &json!("confirmado")), "{v}");
    }
    assert_eq!(b.conta(passos).await, 1, "tocar duas vezes não conta de novo");
    // Quer outro dia: solta o horário e entra na lista. Mudou de ideia: volta, e sai da lista.
    for _ in 0..2 {
        let (st, v) = diz("outro_dia").await;
        assert_eq!(
            (st, &v["pode_voltar"], &v["quer_outro"]),
            (StatusCode::OK, &json!(true), &json!(true)),
            "{v}"
        );
        assert_eq!(b.conta(espera).await, 1);
    }
    assert_eq!(diz("vou").await.1["situacao"], "confirmado");
    assert_eq!(b.conta(espera).await, 0);
    assert_eq!(diz("nao_vou").await.1["situacao"], "cancelado");
    assert_eq!(b.conta(espera).await, 0, "só desmarcou, não pediu outro");

    // Outra pessoa ficou com o horário que ela soltou.
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
         select clinica_id, $2, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por from compromissos where id = $1",
    )
    .bind(c)
    .bind(nucleo::novo_id())
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(codigo(&diz("vou").await), (409, "horario_ocupado"));
    // Quem a clínica cancelou não se marca de novo sozinho.
    let outro = b.compromisso(0, "marcado", "3").await;
    let (mut cel, _) = b.aberto(Recepcao, "chegada", outro).await;
    sqlx::query("update compromissos set situacao = 'cancelado', motivo = 'A doutora viajou' where id = $1")
        .bind(outro)
        .execute(&b.dono)
        .await
        .unwrap();
    let r = b.celular(&mut cel, "POST", "/p/presenca", json!({ "resposta": "vou" })).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "mudou"));
    let r = b.celular(&mut cel, "POST", "/p/chegada", json!({})).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "desmarcado"));
    let ontem = b.compromisso(0, "marcado", "0").await;
    let (mut cel, _) = b.aberto(Recepcao, "chegada", ontem).await;
    let r = b.celular(&mut cel, "POST", "/p/presenca", json!({ "resposta": "nao_vou" })).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "passou"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn resposta_do_orcamento_avisa_e_nao_fecha(dono: PgPool) {
    let b = banca(dono).await;
    let (o, casa) = (nucleo::novo_id(), &b.casas[0]);
    sqlx::query("insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, criado_por) values ($1, $2, $3, 'Coroa', 'enviado', 120000, $2)")
        .bind(casa.id).bind(o).bind(casa.paciente).execute(&b.dono).await.unwrap();
    let (mut c, v) = b.aberto(Recepcao, "orcamento", o).await;
    assert_eq!(v["orcamento"]["total"], 120_000);
    for (resposta, texto) in [("pensando", "Vou falar em casa"), ("quero", "Pode marcar")] {
        let (st, v, _) = b
            .celular(&mut c, "POST", "/p/orcamento/resposta", json!({ "resposta": resposta, "texto": texto }))
            .await;
        assert_eq!(st, StatusCode::OK, "{v}");
    }
    assert_eq!(
        b.conta(
            "select count(*) from orcamentos where situacao = 'enviado' and versao = 1 and visto_vezes = 1"
        )
        .await,
        1
    );
    let (_, l) = b.pede(0, Financeiro, "GET", "/avisos", None).await;
    assert_eq!(
        (l["itens"].as_array().unwrap().len(), &l["itens"][0]["dados"]["resposta"]),
        (1, &json!("quero")),
        "{l}"
    );
    sqlx::query("update orcamentos set situacao = 'fechado'").execute(&b.dono).await.unwrap();
    let r = b.celular(&mut c, "POST", "/p/orcamento/resposta", json!({ "resposta": "nao_quero" })).await;
    assert_eq!(codigo(&(r.0, r.1)), (409, "orcamento_fechado"));
    // Fechado também vai para o celular, mesmo com a validade da proposta vencida: é por ali que se paga.
    sqlx::query("update orcamentos set valido_ate = current_date - 9").execute(&b.dono).await.unwrap();
    let (mut c, _) = b.aberto(Recepcao, "orcamento", o).await;

    // Fechou: o mesmo endereço mostra a próxima parcela, e com a chave cadastrada, o Pix dela.
    for (n, situacao, dia) in
        [(1, "confirmado", "2026-12-01"), (2, "previsto", "2027-01-01"), (3, "previsto", "2027-02-01")]
    {
        sqlx::query(
            "insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, paciente_id, \
                 orcamento_id, parcela, parcelas, criado_por, situacao, forma, confirmado_em, confirmado_por) \
             values ($1, $2, 'entrada', 'Coroa', 'orcamentos', 40000, $3::text::date, $3::text::date, $4, $5, $6, 3, $5, $7, \
                 case when $7 = 'confirmado' then 'pix' end, case when $7 = 'confirmado' then now() end, \
                 case when $7 = 'confirmado' then $5 end)",
        )
        .bind(casa.id).bind(nucleo::novo_id()).bind(dia).bind(casa.paciente).bind(o).bind(n as i16).bind(situacao)
        .execute(&b.dono).await.unwrap();
    }
    let (_, v, _) = b.celular(&mut c, "POST", "/p/abrir", json!({})).await;
    let a = &v["orcamento"]["a_pagar"];
    assert_eq!((&a["valor"], &a["parcela"], &a["pix"]), (&json!(40_000), &json!(2), &Value::Null), "{v}");
    sqlx::query("insert into pix_recebe (clinica_id, tipo, chave, nome, cidade) values ($1, 'email', 'a@b.exemplo', 'Clinica', 'Sao Paulo')")
        .bind(casa.id).execute(&b.dono).await.unwrap();
    let (_, v, _) = b.celular(&mut c, "POST", "/p/abrir", json!({})).await;
    let cod = v["orcamento"]["a_pagar"]["pix"]["codigo"].as_str().unwrap();
    assert!(cod.contains("5406400.00") && cod.contains("a@b.exemplo"), "{cod}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn receita_sem_o_que_e_da_equipe(dono: PgPool) {
    let b = banca(dono).await;
    let (r, casa) = (nucleo::novo_id(), &b.casas[0]);
    sqlx::query(
        "insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, avisos_vistos, assinada_em, assinada_por, resumo_hash) \
         values ($1, $2, $3, $4, 'assinada', '[{\"nome\": \"Paracetamol 500 mg\", \"medicamento_id\": \"01a2d375-6b54-77d5-a4a2-b86e5ac072e6\"}]', \
             '[{\"texto\": \"segredo da equipe\"}]', now(), $2, '\\x00')",
    )
    .bind(casa.id).bind(r).bind(casa.paciente).bind(casa.profissional).execute(&b.dono).await.unwrap();
    let (_, v) = b.aberto(Profissional, "receita", r).await;
    let i = &v["receita"]["itens"][0];
    assert_eq!((&i["nome"], &i["medicamento_id"]), (&json!("Paracetamol 500 mg"), &Value::Null), "{v}");
    assert!(!v.to_string().contains("segredo"));
}

/// A frase da evolução prende o item dentro da clínica, e não sai no celular: ali vai só a do papel.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_trecho_da_consulta_nao_sai_no_link_da_receita(dono: PgPool) {
    let b = banca(dono).await;
    let (r, casa) = (nucleo::novo_id(), &b.casas[0]);
    let itens = json!([{ "nome": "Paracetamol 500 mg", "unidade": "comprimido", "jeito": "texto",
        "instrucao": "1 comprimido se dor", "trecho": "Briga em casa. Receito paracetamol 1 comprimido se dor" }]);
    sqlx::query(
        "insert into receitas (clinica_id, id, paciente_id, profissional_id, situacao, itens, avisos_vistos, assinada_em, assinada_por, resumo_hash) \
         values ($1, $2, $3, $4, 'assinada', $5, '[]', now(), $2, '\\x00')",
    )
    .bind(casa.id).bind(r).bind(casa.paciente).bind(casa.profissional).bind(itens).execute(&b.dono).await.unwrap();
    let (_, v) = b.aberto(Profissional, "receita", r).await;
    assert_eq!(v["receita"]["itens"][0]["instrucao"], "1 comprimido se dor", "{v}");
    assert!(!v.to_string().contains("Briga"), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn escrita_de_outro_site_nao_entra(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let (cel, _) = b.aberto(Recepcao, "preconsulta", c).await;
    let mut fora = Celular { marca: false, ..cel };
    for (metodo, rota) in [
        ("POST", "/p/abrir"),
        ("PUT", "/p/preconsulta"),
        ("POST", "/p/preconsulta/enviar"),
        ("POST", "/p/chegada"),
        ("POST", "/p/documento/assinar"),
        ("POST", "/p/orcamento/resposta"),
        ("POST", "/p/para-casa/marcar"),
        ("POST", "/p/para-casa/desmarcar"),
    ] {
        let (st, v, _) = b.celular(&mut fora, metodo, rota, json!({})).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{rota}: {v}");
    }
    assert_eq!(b.conta("select count(*) from compromissos where situacao = 'chegou'").await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_alimentar_abre_no_celular_enquanto_vale(dono: PgPool) {
    let b = banca(dono).await;
    let plano = uuid::Uuid::now_v7();
    sqlx::query(
        "insert into planos_alimentares (clinica_id, id, paciente_id, nome, criado_por) values ($1, $2, $3, 'Plano', $4)",
    )
    .bind(b.casas[0].id)
    .bind(plano)
    .bind(b.casas[0].paciente)
    .bind(b.casas[0].pessoas[&Profissional].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let pede = async |casa, cargo| {
        b.pede(
            casa,
            cargo,
            "POST",
            "/links",
            Some(json!({ "assunto": "plano_alimentar", "assunto_id": plano })),
        )
        .await
    };
    assert_eq!(codigo(&pede(0, Profissional).await), (403, "modulo_desligado"));
    b.atende(&["nutricao"]).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'nutricao', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    for c in &b.casas {
        b.app.esquece_modulos(c.id).await;
    }
    assert_eq!(codigo(&pede(0, Profissional).await), (409, "rascunho"));
    assert_eq!(pede(0, Recepcao).await.0, StatusCode::FORBIDDEN);
    assert_eq!(pede(1, Profissional).await.0, StatusCode::NOT_FOUND);
    sqlx::query(
        "update planos_alimentares set situacao = 'valendo', valendo_em = now(), profissional_id = $1, alimentos = '{}', \
             celular = '{\"nome\": \"Plano\", \"compras_dias\": 7}', ate = (now() at time zone 'America/Sao_Paulo')::date + 10",
    )
    .bind(b.casas[0].profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    let mut c = b.link(Profissional, "plano_alimentar", plano).await;
    let v = b.abre(&mut c, NASCIMENTO).await.1;
    assert_eq!(
        (&v["assunto"], &v["plano_alimentar"]),
        (&json!("plano_alimentar"), &json!({ "nome": "Plano", "compras_dias": 7 })),
        "{v}"
    );
    let dias: f64 = sqlx::query_scalar(
        "select (extract(epoch from expira_em - now()) / 86400)::float8 from links where encerrado_em is null",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert!((9.0..=11.1).contains(&dias), "acaba com o plano: {dias}");
    // Encerrado, o link fecha junto.
    sqlx::query("update planos_alimentares set situacao = 'encerrado', encerrado_em = now()")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(codigo(&b.abre(&mut c, NASCIMENTO).await), (422, "link_fechado"));
}

/// Um programa andando, com um exercício duas vezes ao dia e um diário. Devolve o id e os itens.
async fn programa(b: &Prova) -> (uuid::Uuid, [uuid::Uuid; 3]) {
    b.atende(&["fisioterapia"]).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'para_casa', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    for c in &b.casas {
        b.app.esquece_modulos(c.id).await;
    }
    let (id, itens) = (uuid::Uuid::now_v7(), [(); 3].map(|()| uuid::Uuid::now_v7()));
    sqlx::query(
        "insert into casa_programas (clinica_id, id, paciente_id, nome, de, ate, andando_desde, recado, criado_por, itens) \
         select c.id, $2, $3, 'Joelho em casa', h.d, h.d + 10, h.d, 'Devagar', $4, jsonb_build_array( \
             jsonb_build_object('id', $5::uuid, 'tipo', 'fazer', 'nome', 'Ponte', 'como', 'Suba o quadril', 'quantas', '3 vezes de 12', \
                 'dias', '[]'::jsonb, 'vezes_por_dia', 2, 'pergunta', 'dor', 'desde', h.d), \
             jsonb_build_object('id', $6::uuid, 'tipo', 'registrar', 'nome', 'O que comeu', 'como', null, 'quantas', null, \
                 'dias', '[]'::jsonb, 'vezes_por_dia', 6, 'pergunta', null, 'desde', h.d), \
             jsonb_build_object('id', $7::uuid, 'tipo', 'fazer', 'nome', 'Só amanhã', 'como', null, 'quantas', null, \
                 'dias', jsonb_build_array(extract(dow from h.d + 1)::int), 'vezes_por_dia', 1, 'pergunta', null, 'desde', h.d)) \
         from clinicas c cross join lateral (select (now() at time zone c.fuso)::date as d) h where c.id = $1",
    )
    .bind(b.casas[0].id)
    .bind(id)
    .bind(b.casas[0].paciente)
    .bind(b.casas[0].pessoas[&Profissional].id)
    .bind(itens[0])
    .bind(itens[1])
    .bind(itens[2])
    .execute(&b.dono)
    .await
    .unwrap();
    (id, itens)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn para_casa_marca_e_desmarca_no_celular(dono: PgPool) {
    let b = banca(dono).await;
    let (prog, [ponte, diario, amanha]) = programa(&b).await;
    let (mut c, v) = b.aberto(Profissional, "para_casa", prog).await;
    let mut ouve = sqlx::postgres::PgListener::connect_with(&b.dono).await.unwrap();
    ouve.listen("silvea").await.unwrap();
    let v = &v["para_casa"];
    assert_eq!((&v["nome"], &v["recado"]), (&json!("Joelho em casa"), &json!("Devagar")), "{v}");
    assert_eq!(v["hoje"].as_array().unwrap().len(), 2, "o de amanhã não aparece hoje: {v}");
    assert!(v["hoje"][0].get("desde").is_none() && v["hoje"][0].get("dias").is_none(), "{v}");
    assert_eq!((&v["hoje"][0]["marcas"], &v["semana"][0]["total"]), (&json!([]), &json!(8)), "{v}");
    let dia = v["dia"].clone();
    assert_ne!(v["proximo_dia"], dia);

    let marcar = "/p/para-casa/marcar";
    let id = uuid::Uuid::now_v7();
    let um = json!({ "id": id, "item_id": ponte, "nota": 4, "texto": " Puxou atrás ", "dia": dia });
    let (st, v, _) = b.celular(&mut c, "POST", marcar, um.clone()).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let m = &v["hoje"][0]["marcas"][0];
    assert_eq!((&m["vez"], &m["nota"], &m["texto"]), (&json!(1), &json!(4), &json!("Puxou atrás")), "{v}");
    assert_eq!(v["semana"][0]["feitos"], 1);
    let (st, de_novo, _) = b.celular(&mut c, "POST", marcar, um.clone()).await;
    assert_eq!((st, &de_novo), (StatusCode::OK, &v), "o mesmo toque conta uma vez");
    // O consultório fica sabendo do paciente, e uma vez só.
    sqlx::raw_sql("select pg_notify('silvea', 'fim')").execute(&b.dono).await.unwrap();
    let mut avisos = vec![];
    loop {
        let n = ouve.recv().await.unwrap().payload().to_owned();
        if n == "fim" {
            break;
        }
        let n: Value = serde_json::from_str(&n).unwrap();
        if n["tipo"] == "para_casa" {
            avisos.push(n["id"].clone());
        }
    }
    assert_eq!(avisos, [json!(b.casas[0].paciente)]);

    let recusa = async |c: &mut Celular, corpo: Value, certo: (u16, &str)| {
        let (st, v, _) = b.celular(c, "POST", marcar, corpo).await;
        assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str().unwrap()), certo, "{v}");
    };
    recusa(&mut c, json!({ "item_id": ponte, "vez": 1 }), (409, "ja_marcado")).await;
    recusa(&mut c, json!({ "item_id": ponte, "vez": 3 }), (422, "fora_da_faixa")).await;
    recusa(&mut c, json!({ "item_id": ponte, "nota": 11 }), (422, "fora_da_faixa")).await;
    recusa(&mut c, json!({ "item_id": ponte, "dia": "2020-01-01" }), (409, "virou_o_dia")).await;
    recusa(&mut c, json!({ "item_id": amanha }), (409, "nao_e_de_hoje")).await;
    recusa(&mut c, json!({ "item_id": diario }), (422, "falta_texto")).await;
    recusa(&mut c, json!({ "item_id": diario, "nota": 5 }), (422, "sem_nota")).await;
    recusa(&mut c, json!({ "item_id": diario, "texto": "x".repeat(601) }), (422, "texto_longo")).await;
    let (st, v, _) = b.celular(&mut c, "POST", marcar, json!({ "item_id": ponte })).await;
    assert_eq!((st, &v["hoje"][0]["marcas"][1]["vez"]), (StatusCode::OK, &json!(2)), "a próxima que falta");
    recusa(&mut c, json!({ "item_id": ponte }), (409, "ja_marcado")).await;
    let (st, v, _) =
        b.celular(&mut c, "POST", marcar, json!({ "item_id": diario, "texto": "Pão, café e mamão" })).await;
    assert_eq!((st, &v["hoje"][1]["marcas"][0]["texto"]), (StatusCode::OK, &json!("Pão, café e mamão")));

    // Desmarcar libera a vez, e o que estava escrito fica no banco.
    let desmarcar = "/p/para-casa/desmarcar";
    for _ in 0..2 {
        let (st, v, _) = b.celular(&mut c, "POST", desmarcar, json!({ "id": id })).await;
        assert_eq!((st, v["hoje"][0]["marcas"].as_array().unwrap().len()), (StatusCode::OK, 1), "{v}");
    }
    let (_, v, _) = b.celular(&mut c, "POST", marcar, um).await;
    assert_eq!(v["hoje"][0]["marcas"].as_array().unwrap().len(), 1, "o toque velho não marca de novo: {v}");
    let (st, v, _) = b.celular(&mut c, "POST", marcar, json!({ "item_id": ponte })).await;
    assert_eq!((st, &v["hoje"][0]["marcas"][0]["vez"]), (StatusCode::OK, &json!(1)));
    assert_eq!(b.conta("select count(*) from casa_marcas").await, 4);
    let (st, ..) = b.celular(&mut c, "POST", desmarcar, json!({ "id": uuid::Uuid::now_v7() })).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // O programa mudou e o item saiu: o que ele marcou continua contado para a equipe, e a tela só mostra o que há.
    sqlx::query("update casa_programas set itens = itens - 0").execute(&b.dono).await.unwrap();
    recusa(&mut c, json!({ "item_id": ponte }), (409, "nao_e_de_hoje")).await;
    // Encerrado, ou com o módulo desligado, o link não abre e não marca.
    sqlx::query("update modulos_clinica set estado = 'desligado'").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    assert_eq!(codigo(&b.abre(&mut c, NASCIMENTO).await), (422, "link_fechado"));
    let (st, ..) = b.celular(&mut c, "POST", marcar, json!({ "item_id": diario, "texto": "Sopa" })).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(b.conta("select count(*) from casa_marcas").await, 4);
    sqlx::query("update modulos_clinica set estado = 'ligado'").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    assert_eq!(b.abre(&mut c, NASCIMENTO).await.0, StatusCode::OK);
    sqlx::query("update casa_programas set situacao = 'encerrado', encerrado_em = now()")
        .execute(&b.dono)
        .await
        .unwrap();
    recusa(&mut c, json!({ "item_id": diario, "texto": "Sopa" }), (422, "link_fechado")).await;
    let r = b
        .pede(0, Profissional, "POST", "/links", Some(json!({ "assunto": "para_casa", "assunto_id": prog })))
        .await;
    assert_eq!(codigo(&r), (409, "encerrado"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn para_casa_nao_passa_do_dono(dono: PgPool) {
    let b = banca(dono).await;
    let (prog, [ponte, ..]) = programa(&b).await;
    let corpo = json!({ "assunto": "para_casa", "assunto_id": prog });
    assert_eq!(b.pede(1, Profissional, "POST", "/links", Some(corpo.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.pede(0, Recepcao, "POST", "/links", Some(corpo)).await.0, StatusCode::FORBIDDEN);
    let (cel, _) = b.aberto(Profissional, "para_casa", prog).await;
    // Sem a data conferida neste aparelho, com o segredo no endereço da vizinha, e com link de outro assunto.
    let compromisso = b.compromisso(0, "marcado", "0").await;
    let (outro, _) = b.aberto(Recepcao, "preconsulta", compromisso).await;
    for (mut c, quem) in [
        (Celular { cookie: None, ..cel.clone() }, "sem data"),
        (Celular { slug: "aroeira", ..cel.clone() }, "vizinha"),
        (outro, "outro assunto"),
    ] {
        for (rota, corpo) in [
            ("/p/para-casa/marcar", json!({ "item_id": ponte })),
            ("/p/para-casa/desmarcar", json!({ "id": uuid::Uuid::now_v7() })),
        ] {
            let (st, v, _) = b.celular(&mut c, "POST", rota, corpo).await;
            assert!(st.is_client_error(), "{quem} {rota}: {st} {v}");
            assert!(v.get("hoje").is_none(), "{v}");
        }
    }
    assert_eq!(b.conta("select count(*) from casa_marcas").await, 0);
    // Dois toques juntos, de ids diferentes, não ocupam a mesma vez nem dão erro de banco.
    let (mut a, mut d) = (cel.clone(), cel);
    let toque = json!({ "item_id": ponte });
    let (x, y) = tokio::join!(
        b.celular(&mut a, "POST", "/p/para-casa/marcar", toque.clone()),
        b.celular(&mut d, "POST", "/p/para-casa/marcar", toque)
    );
    assert_eq!((x.0, y.0), (StatusCode::OK, StatusCode::OK), "{} {}", x.1, y.1);
    assert_eq!(b.conta("select count(distinct vez) from casa_marcas").await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_so_para_leitura_nao_fecha_o_papel_do_paciente(dono: PgPool) {
    let b = banca(dono).await;
    let c = b.compromisso(0, "marcado", "0").await;
    let mut link = b.link(Recepcao, "chegada", c).await;
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, situacao, aviso, responsavel) \
         select $1, id, 'suspensa', 'Falta o pagamento.', 'Sofia Lins' from planos limit 1",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece(b.casas[0].id).await;
    let (st, v) = b.abre(&mut link, NASCIMENTO).await;
    assert_eq!((st, &v["paciente"]), (StatusCode::OK, &json!("Nair")), "{v}");
    // Escrever não dá, e o motivo não é assunto do paciente.
    let (st, v, _) = b.celular(&mut link, "POST", "/p/chegada", json!({})).await;
    assert_eq!((st, &v["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("agora_nao")), "{v}");
}

/// O termo leva o nome de quem não é dono dele: com a página já aberta no celular, também não se assina mais.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn termo_do_paciente_errado_nao_recebe_assinatura(dono: PgPool) {
    let b = banca(dono).await;
    let d = b.termo().await;
    let id = uuid(&d["id"]);
    let atendimento = uuid::Uuid::now_v7();
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id) \
         select clinica_id, $2, paciente_id, profissional_id from documentos where id = $1",
    )
    .bind(id)
    .bind(atendimento)
    .execute(&b.dono)
    .await
    .unwrap();
    // O papel emitido não muda por nenhuma rota: sem os gatilhos, só para montar o caso.
    let mut c = b.dono.acquire().await.unwrap();
    let mut roda = async |sql: &'static str| sqlx::query(sql).execute(&mut *c).await.unwrap();
    roda("set session_replication_role = replica").await;
    roda("update documentos set atendimento_id = (select id from atendimentos)").await;
    let (mut cel, _) = b.aberto(Profissional, "documento", id).await;
    roda(
        "update atendimentos set enganado_em = now(), enganado_motivo = 'Era a irmã', \
             enganado_por = (select criado_por from documentos)",
    )
    .await;
    roda("set session_replication_role = origin").await;
    let r = b.celular(&mut cel, "POST", "/p/documento/assinar", json!({ "nome": "Nair Coelho" })).await;
    assert_ne!(r.0, StatusCode::OK, "{}", r.1);
    let corpo = json!({ "assunto": "documento", "assunto_id": id });
    let r = b.pede(0, Profissional, "POST", "/links", Some(corpo)).await;
    assert_eq!(codigo(&r), (409, "sem_link"));
    let situacao: String =
        sqlx::query_scalar("select situacao from documentos").fetch_one(&b.dono).await.unwrap();
    assert_eq!(situacao, "aguarda_paciente");
}
