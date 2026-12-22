#![allow(clippy::unwrap_used)]
//! O que cerca a agenda: a TV da sala de espera, quem precisa voltar, o encaixe, a lista da clínica e as vagas.

mod comum;

use axum::http::StatusCode;
use comum::{codigo, com, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn liga(p: &comum::Palco, modulo: &str) {
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'ligado') on conflict do nothing")
        .bind(p.b.casas[0].id).bind(modulo).execute(&p.b.dono).await.unwrap();
    p.b.app.esquece_modulos(p.b.casas[0].id).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_precisava_voltar_e_nao_marcou(dono: PgPool) {
    use Cargo::{Enfermagem, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let lista = async |n: usize, quem: Cargo| p.b.pede(n, quem, "GET", "/agenda/retornos", None).await;
    liga(&p, "retorno_no_prazo").await;
    sqlx::query("update tipos_atendimento set retorno_dias = 30 where id = $1")
        .bind(p.tipos[0])
        .execute(&p.b.dono)
        .await
        .unwrap();
    // Atendida há 40 dias, com retorno pedido para 30.
    let id = novo_id();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por, retorno_em) \
         values ($1, $2, $3, $4, $5, now() - interval '40 days', now() - interval '40 days' + interval '30 minutes', 'finalizado', $2, \
                 (now() at time zone 'America/Sao_Paulo')::date - 10)",
    )
    .bind(casa.id).bind(id).bind(casa.paciente).bind(casa.profissional).bind(p.tipos[0])
    .execute(&p.b.dono).await.unwrap();
    let (st, v) = lista(0, Recepcao).await;
    assert_eq!(
        (st, &v["itens"][0]["id"], &v["itens"][0]["atrasado_dias"]),
        (StatusCode::OK, &json!(id), &json!(10)),
        "{v}"
    );
    assert_ne!(lista(1, Recepcao).await.1["itens"][0]["id"], json!(id));

    let rota = format!("/agenda/compromissos/{id}/retorno");
    let curto = json!({ "versao": 1, "dispensa": "x" });
    assert_eq!(codigo(&p.b.pede(0, Recepcao, "POST", &rota, Some(curto)).await), "falta_motivo");
    let dispensa = json!({ "versao": 1, "dispensa": "Teve alta" });
    assert_eq!(p.b.pede(1, Recepcao, "POST", &rota, Some(dispensa.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(p.b.pede(0, Enfermagem, "POST", &rota, Some(dispensa.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(p.b.pede(0, Recepcao, "POST", &rota, Some(dispensa)).await.0, StatusCode::OK);
    assert_eq!(lista(0, Recepcao).await.1["itens"], json!([]));
    let passo = p.b.passo(0).await;
    assert_eq!(p.b.volta(0, Recepcao, passo, "desfazer").await.0, StatusCode::OK);
    assert_eq!(lista(0, Recepcao).await.1["itens"].as_array().unwrap().len(), 1);
    // Marcou: sai da lista sozinha.
    let quando: String =
        sqlx::query_scalar("select to_char(now() + interval '3 days', 'YYYY-MM-DD') || 'T13:00:00Z'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap();
    p.marcado(&quando).await;
    assert_eq!(lista(0, Recepcao).await.1["itens"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encaixe_diz_quem_atrasa(dono: PgPool) {
    use Cargo::Recepcao;
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    liga(&p, "encaixe_certo").await;
    // Segunda, 7/3/2033: 13h e 13h30 em UTC, colados. Depois, folga.
    for h in ["2033-03-07T13:00:00Z", "2033-03-07T13:30:00Z", "2033-03-07T16:00:00Z"] {
        p.marcado(h).await;
    }
    sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) values ($1, $2, $3, 1, 600, 840)")
        .bind(casa.id).bind(novo_id()).bind(casa.profissional).execute(&p.b.dono).await.unwrap();
    let rota = |tipo| {
        format!(
            "/agenda/encaixe?profissional_id={}&tipo_id={tipo}&inicio=2033-03-07T13:00:00Z",
            casa.profissional
        )
    };
    let (st, v) = p.b.pede(0, Recepcao, "GET", &rota(p.tipos[0]), None).await;
    assert_eq!((st, &v["duracao_min"]), (StatusCode::OK, &json!(30)), "{v}");
    // Entra depois da primeira: só a segunda espera, meia hora.
    let quem: Vec<i64> =
        v["atrasados"].as_array().unwrap().iter().map(|a| a["atraso_min"].as_i64().unwrap()).collect();
    assert_eq!(quem, [30], "{v}");
    assert_eq!(
        v["melhores"][0],
        json!({ "inicio": "2033-03-07T14:00:00Z", "atraso_min": 0, "espera_min": 0 }),
        "{v}"
    );
    assert_eq!(
        p.b.pede(0, Recepcao, "GET", &rota(p.tipos[1]), None).await.0,
        StatusCode::NOT_FOUND,
        "tipo da vizinha"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lista_da_clinica_tem_dono_e_nome_unico(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let p = palco(dono).await;
    let id = novo_id();
    let motivo = |versao: i32| json!({ "versao": versao, "uso": "cancelamento", "nome": "Viagem" });
    let poe = async |n: usize, quem: Cargo, rota: String, corpo: Value| {
        p.b.pede(n, quem, "PUT", &rota, Some(corpo)).await
    };
    let rota = format!("/agenda/motivos/{id}");
    assert_eq!(poe(0, Recepcao, rota.clone(), motivo(0)).await.0, StatusCode::FORBIDDEN);
    assert_eq!(poe(0, Gerencia, rota.clone(), motivo(0)).await.0, StatusCode::OK);
    assert_eq!(
        codigo(&poe(0, Gerencia, format!("/agenda/motivos/{}", novo_id()), motivo(0)).await),
        "nome_repetido"
    );
    // Na vizinha o id não existe para mudar, e o nome está livre.
    assert_ne!(poe(1, Gerencia, rota.clone(), motivo(1)).await.0, StatusCode::OK);
    assert_eq!(poe(1, Gerencia, format!("/agenda/motivos/{}", novo_id()), motivo(0)).await.0, StatusCode::OK);
    assert_eq!(poe(0, Gerencia, rota, motivo(7)).await.0, StatusCode::CONFLICT, "versão velha");
    // Profissional da vizinha não entra no tipo daqui.
    let tipo = json!({ "versao": 0, "nome": "Retorno", "duracao_min": 20, "profissionais": [{ "id": p.b.casas[1].profissional }] });
    assert_eq!(poe(0, Gerencia, format!("/agenda/tipos/{}", novo_id()), tipo).await.0, StatusCode::NOT_FOUND);

    let (st, v) = p.b.pede(0, Recepcao, "GET", "/agenda/catalogo", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["motivos"].as_array().unwrap().iter().any(|m| m["id"] == json!(id)), "{v}");

    // O motivo da lista vai para o cancelamento, e o da vizinha não.
    let c = p.marcado(comum::DEZ).await;
    let fora = json!({ "versao": 1, "para": "cancelado", "motivo_id": novo_id() });
    assert_eq!(p.anda(&c, Recepcao, fora).await.0, StatusCode::NOT_FOUND);
    let (st, c) = p.anda(&c, Recepcao, json!({ "versao": 1, "para": "cancelado", "motivo_id": id })).await;
    assert_eq!(st, StatusCode::OK, "{c}");
    // O nome fica escrito: mudar a lista depois não muda a história.
    let ficou: String = sqlx::query_scalar("select motivo from compromissos where motivo_id = $1")
        .bind(id)
        .fetch_one(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(ficou, "Viagem");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn equipamento_e_um_so(dono: PgPool) {
    let p = palco(dono).await;
    let eq = novo_id();
    let (st, v) =
        p.b.pede(
            0,
            Cargo::Gerencia,
            "PUT",
            &format!("/agenda/equipamentos/{eq}"),
            Some(json!({ "versao": 0, "nome": "Ultrassom" })),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let pedido = com(p.pedido(comum::DEZ), json!({ "equipamento_id": eq }));
    // Duas pessoas, dois profissionais, um aparelho: só uma passa.
    let outro = com(pedido.clone(), json!({ "profissional_id": p.davi }));
    let (a, b) = tokio::join!(p.marca(pedido.clone()), p.marca(outro));
    let certos = [&a, &b].iter().filter(|r| r.0 == StatusCode::CREATED).count();
    assert_eq!(certos, 1, "{} {}", a.1, b.1);
    let ruim = if a.0 == StatusCode::CREATED { &b } else { &a };
    assert_eq!(codigo(ruim), "equipamento_ocupado");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vagas_respeitam_o_horario_da_clinica(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    // A doutora atende das 7h às 12h; a clínica abre às 8h, fecha às 9h na segunda e não abre no domingo.
    for dia in 0..2 {
        sqlx::query("insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) values ($1, $2, $3, $4, 420, 720)")
            .bind(casa.id).bind(novo_id()).bind(casa.profissional).bind(dia).execute(&p.b.dono).await.unwrap();
    }
    let vagas = async |dia: &str| {
        let r =
            p.b.pede(
                0,
                Cargo::Recepcao,
                "GET",
                &format!("/agenda/vagas?tipo_id={}&de={dia}&dias=1", p.tipos[0]),
                None,
            )
            .await;
        assert_eq!(r.0, StatusCode::OK, "{}", r.1);
        r.1["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["inicio"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(vagas("2033-03-07").await.len(), 10, "sem horário da clínica, vale o da doutora");
    sqlx::query("insert into horarios_clinica (clinica_id, dia, de_min, ate_min) values ($1, 1, 480, 540)")
        .bind(casa.id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    assert_eq!(vagas("2033-03-07").await, ["2033-03-07T11:00:00Z", "2033-03-07T11:30:00Z"]);
    assert!(vagas("2033-03-06").await.is_empty());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_recepcao_imprime(dono: PgPool) {
    use Cargo::{Enfermagem, Financeiro, Recepcao};
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let c = p.marcado(comum::DEZ).await;
    let id = c["id"].as_str().unwrap();
    sqlx::query(
        "insert into alergias (clinica_id, id, paciente_id, substancia, registrada_por) values ($1, $2, $3, 'Penicilina', $2)",
    )
    .bind(casa.id).bind(novo_id()).bind(casa.paciente).execute(&p.b.dono).await.unwrap();
    let pdf = async |n: usize, quem: Cargo, rota: &str| {
        let (st, h, b) = p.b.pede_arquivo(n, quem, "GET", rota, vec![]).await;
        if st == StatusCode::OK {
            assert_eq!(h["content-type"], "application/pdf", "{rota}");
            assert!(b.starts_with(b"%PDF"), "{rota}");
        }
        if let Ok(onde) = std::env::var("SILVEA_AMOSTRAS") {
            let nome: String = rota.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
            std::fs::write(format!("{onde}/{nome}-{quem:?}.pdf"), &b).unwrap();
        }
        st
    };
    let leu = async || -> i64 {
        sqlx::query_scalar("select count(*) from auditoria where acao = 'leu_prontuario'")
            .fetch_one(&p.b.dono)
            .await
            .unwrap()
    };
    let do_dia = format!("/agenda/imprimir/dia?dia=2026-12-21&profissional_id={}", casa.profissional);
    let da_semana = format!("/agenda/imprimir/semana?dia=2026-12-23&profissional_id={}", casa.profissional);
    let ficha = format!("/agenda/compromissos/{id}/ficha");
    let comprovante = format!("/agenda/compromissos/{id}/comprovante");
    for rota in [&comprovante, &format!("{comprovante}?formato=bobina"), &do_dia, &da_semana, &ficha] {
        assert_eq!(pdf(0, Recepcao, rota).await, StatusCode::OK, "{rota}");
        assert_eq!(pdf(1, Recepcao, rota).await, StatusCode::NOT_FOUND, "{rota}");
    }
    for rota in ["/agenda/imprimir/dia?dia=2026-12-21", "/agenda/imprimir/ficha"] {
        assert_eq!(pdf(0, Recepcao, rota).await, StatusCode::OK, "{rota}");
    }
    // A recepção não lê alergia, e o papel dela não a traz. Quem lê prontuário deixa registro.
    assert_eq!(leu().await, 0);
    assert_eq!(pdf(0, Enfermagem, &ficha).await, StatusCode::OK);
    assert_eq!(leu().await, 1);
    let mut quieto = json!({ "para": "cancelado", "versao": c["versao"], "motivo": "Paciente pediu" });
    quieto["pin"] = json!(apoio::PIN);
    assert_eq!(p.anda(&c, Recepcao, quieto).await.0, StatusCode::OK);
    assert_eq!(codigo(&p.b.pede(0, Financeiro, "GET", &comprovante, None).await), "nao_vale");
}
