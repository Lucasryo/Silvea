#![allow(clippy::unwrap_used)]
//! O que cerca a agenda: a TV da sala de espera, quem precisa voltar, o encaixe, a lista da clínica e as vagas.

mod comum;

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

use axum::http::StatusCode;
use comum::{Palco, codigo, com, palco};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use tracing::{
    Event, Metadata, Subscriber,
    span::{Attributes, Id, Record},
};
use uuid::Uuid;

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
    // Prazo longo: aparece no dia da visita, para marcar na saída, e volta quando faltarem 14 dias.
    // Prazo vencido há mais de 180 dias só aparece se a visita é de hoje.
    for (atras, prazo, n) in [(0, -200, 1), (3, -200, 0), (0, 45, 1), (3, 45, 0)] {
        sqlx::query(
            "update compromissos set inicio = now() - $2 * interval '1 day', fim = now() - $2 * interval '1 day' + interval '30 minutes', \
                    retorno_em = (now() at time zone 'America/Sao_Paulo')::date + $3 where id = $1",
        )
        .bind(id)
        .bind(atras)
        .bind(prazo)
        .execute(&p.b.dono)
        .await
        .unwrap();
        assert_eq!(lista(0, Recepcao).await.1["itens"].as_array().unwrap().len(), n);
    }
    sqlx::query("update compromissos set retorno_em = (now() at time zone 'America/Sao_Paulo')::date + 5 where id = $1")
        .bind(id)
        .execute(&p.b.dono)
        .await
        .unwrap();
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
    // O fim do calendário não tem minuto seguinte: a conta quebrava, em vez de dizer o que conferir.
    let fim = "9999-12-31T23:59:59Z";
    let (c, t) = (casa.profissional, p.tipos[0]);
    let marca = json!({ "paciente_id": casa.paciente, "profissional_id": c, "tipo_id": t, "inicio": fim });
    let serie = json!({ "profissional_id": c, "tipo_id": t, "inicios": ["2033-03-07T13:00:00Z", fim] });
    let encaixe = format!("/agenda/encaixe?profissional_id={c}&tipo_id={t}&inicio={fim}");
    for (metodo, rota, corpo) in [
        ("POST", "/agenda/compromissos", Some(marca)),
        ("POST", "/agenda/series/ver", Some(serie)),
        ("GET", encaixe.as_str(), None),
    ] {
        assert_eq!(codigo(&p.b.pede(0, Recepcao, metodo, rota, corpo).await), "pedido_invalido", "{rota}");
    }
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

/// Conta as idas ao banco: o `sqlx` escreve uma linha de registro por comando.
#[derive(Clone, Default)]
struct Idas(Arc<AtomicUsize>);

impl Subscriber for Idas {
    fn enabled(&self, m: &Metadata<'_>) -> bool {
        m.target() == "sqlx::query"
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, e: &Event<'_>) {
        // Conexão que nasce no meio da conta traz o preparo dela: não é ida do pedido.
        let mut preparo = false;
        e.record(&mut |c: &tracing::field::Field, v: &dyn std::fmt::Debug| {
            preparo |= c.name() == "summary" && format!("{v:?}").contains("set role");
        });
        if !preparo {
            self.0.fetch_add(1, Relaxed);
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

/// O que a prévia de uma série diz de cada data: por que não cabe e os livres mais perto, na hora da clínica.
async fn previa(p: &Palco, corpo: Value) -> Vec<String> {
    let c = p.b.casas[0].profissional;
    let corpo = com(json!({ "profissional_id": c, "tipo_id": p.tipos[0] }), corpo);
    let (st, v) = p.b.pede(0, Cargo::Recepcao, "POST", "/agenda/series/ver", Some(corpo)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let hora = |v: &Value| {
        use time::format_description::well_known::Rfc3339;
        let t =
            time::OffsetDateTime::parse(v.as_str().unwrap(), &Rfc3339).unwrap() - time::Duration::hours(3);
        format!("{:02}/{:02} {:02}:{:02}", t.day(), u8::from(t.month()), t.hour(), t.minute())
    };
    let uma = |i: &Value| {
        let perto: Vec<String> = i["perto"].as_array().unwrap().iter().map(|v| hora(&v["inicio"])).collect();
        format!("{} {}: {}", hora(&i["inicio"]), i["por_que"].as_str().unwrap_or("livre"), perto.join(", "))
    };
    v["itens"].as_array().unwrap().iter().map(uma).collect()
}

/// As datas que não cabem se procuram todas de uma vez. O que sai é o mesmo de procurar uma por uma.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn previa_da_serie_acha_os_mesmos_livres(dono: PgPool) {
    let p = palco(dono).await;
    let casa = &p.b.casas[0];
    let semanas = json!({ "inicio": "2033-03-07T13:00:00Z", "cada_dias": 7, "vezes": 8 });
    // Sem expediente não há para onde ir.
    assert!(previa(&p, semanas.clone()).await.iter().all(|i| i.ends_with("fora_do_horario: ")));
    p.expediente(480, 720).await;
    p.expediente(840, 1080).await;
    let ocupa = async |quem: Uuid, sala: Option<Uuid>, de: &str, min: i32| {
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, criado_por) \
             values ($1, $2, $3, $4, $5, $6, $7::timestamptz, $7::timestamptz + make_interval(mins => $8), $9)",
        )
        .bind(casa.id)
        .bind(novo_id())
        .bind(casa.paciente)
        .bind(quem)
        .bind(sala)
        .bind(p.tipos[0])
        .bind(de)
        .bind(min)
        .bind(casa.pessoas[&Cargo::Recepcao].id)
        .execute(&p.b.dono)
        .await
        .unwrap();
    };
    let fecha = async |quem: Option<Uuid>, de: &str, ate: &str| {
        sqlx::query("insert into bloqueios (clinica_id, id, profissional_id, inicio, fim, motivo, criado_por) values ($1, $2, $3, $4::timestamptz, $5::timestamptz, 'Fechado', $6)")
            .bind(casa.id).bind(novo_id()).bind(quem).bind(de).bind(ate).bind(casa.pessoas[&Cargo::Recepcao].id)
            .execute(&p.b.dono).await.unwrap();
    };
    let eu = casa.profissional;
    // Uma pessoa às 10h, um feriado, um dia cheio, a manhã fechada só para ela, a sala com outro, e mais dois ocupados.
    ocupa(eu, None, "2033-03-14T13:00:00Z", 30).await;
    fecha(None, "2033-03-21T03:00:00Z", "2033-03-22T03:00:00Z").await;
    ocupa(eu, None, "2033-03-28T10:00:00Z", 720).await;
    fecha(Some(eu), "2033-04-04T11:00:00Z", "2033-04-04T15:00:00Z").await;
    ocupa(p.davi, Some(casa.sala), "2033-04-11T13:10:00Z", 40).await;
    ocupa(eu, None, "2033-04-18T12:30:00Z", 90).await;
    ocupa(eu, None, "2033-04-25T13:00:00Z", 30).await;
    let certo = [
        "07/03 10:00 livre: ",
        "14/03 10:00 ocupado: 14/03 09:00, 14/03 09:30, 14/03 10:30, 14/03 11:00",
        "21/03 10:00 bloqueado: 20/03 16:00, 20/03 16:30, 20/03 17:00, 20/03 17:30",
        "28/03 10:00 ocupado: 27/03 16:00, 27/03 16:30, 27/03 17:00, 27/03 17:30",
        "04/04 10:00 bloqueado: 04/04 14:00, 04/04 14:30, 04/04 15:00, 04/04 15:30",
        "11/04 10:00 ocupado: 11/04 09:00, 11/04 09:30, 11/04 10:50, 11/04 11:20",
        "18/04 10:00 ocupado: 18/04 08:30, 18/04 09:00, 18/04 11:00, 18/04 11:30",
        "25/04 10:00 ocupado: ",
    ];
    assert_eq!(previa(&p, semanas.clone()).await, certo);
    // Seis datas procuram lugar, e o banco é chamado para abrir, conferir, procurar e fechar.
    let idas = Idas::default();
    // Dois ouvintes vivos: com um só, o `tracing` pergunta ao teste que roda ao lado, que não ouve nada, e a conta dá zero.
    let outro = tracing::Dispatch::new(idas.clone());
    let conta = tracing::subscriber::set_default(idas.clone());
    previa(&p, semanas).await;
    drop((conta, outro));
    assert_eq!(idas.0.load(Relaxed), 4);

    // A primeira tem outro tempo, e as outras são de outro serviço. Dias seguidos olham quase os mesmos dias.
    let longo = novo_id();
    sqlx::query("with t as (insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Sessão', 50)) \
                 insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values ($1, $3, $2)")
        .bind(casa.id).bind(longo).bind(eu).execute(&p.b.dono).await.unwrap();
    let dias =
        ["2033-03-14T13:00:00Z", "2033-03-21T13:00:00Z", "2033-03-28T13:00:00Z", "2033-03-29T10:00:00Z"];
    let duas = json!({ "inicios": dias, "duracao_min": 20, "depois_tipo_id": longo });
    let v = previa(&p, duas).await;
    let certo = [
        "14/03 10:00 ocupado: 14/03 09:20, 14/03 09:40, 14/03 10:30, 14/03 10:50",
        "21/03 10:00 bloqueado: 20/03 14:00, 20/03 14:50, 20/03 15:40, 20/03 16:30",
        "28/03 10:00 ocupado: 27/03 14:00, 27/03 14:50, 27/03 15:40, 27/03 16:30",
        "29/03 07:00 fora_do_horario: 29/03 08:00, 29/03 08:50, 29/03 09:40, 29/03 10:30",
    ];
    assert_eq!(v, certo);
    let mut uma = previa(&p, json!({ "inicios": [dias[0]], "duracao_min": 20 })).await;
    for d in &dias[1..] {
        uma.extend(previa(&p, json!({ "inicios": [d], "tipo_id": longo })).await);
    }
    assert_eq!(v, uma, "cada data sozinha diz o mesmo");
}
