#![allow(clippy::unwrap_used, clippy::too_many_lines)]
//! A rotina que o fiscal pede: temperatura, ocorrência, roteiro, validade, lote e pasta.

use apoio::Banca;
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const RECEPCAO: Cargo = Cargo::Recepcao;
const ENFERMAGEM: Cargo = Cargo::Enfermagem;
const GERENCIA: Cargo = Cargo::Gerencia;

async fn modulo(b: &Banca, n: usize, modulo: &str, estado: &str) {
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, $3) \
         on conflict (clinica_id, modulo) do update set estado = excluded.estado",
    )
    .bind(b.casas[n].id)
    .bind(modulo)
    .bind(estado)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece_modulos(b.casas[n].id).await;
}

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, vigilancia::rotas(), vigilancia::area()).await;
    for n in 0..2 {
        for m in ["vigilancia", "esterilizacao"] {
            modulo(&b, n, m, "ligado").await;
        }
    }
    b
}

/// Pede e cobra que deu certo.
async fn faz(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
    let corpo = (metodo != "GET").then_some(corpo);
    let (st, v) = b.pede(0, c, metodo, rota, corpo).await;
    assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
    v
}

/// Pede e cobra a recusa certa.
async fn nega(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Value, codigo: &str) {
    let (st, v) = b.pede(0, c, metodo, rota, Some(corpo)).await;
    assert!(st.is_client_error(), "{metodo} {rota}: {st} {v}");
    assert_eq!(v["erro"]["codigo"].as_str().or(v["codigo"].as_str()), Some(codigo), "{metodo} {rota}: {v}");
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

async fn geladeira(b: &Banca) -> String {
    let c = json!({ "nome": "Geladeira de vacinas", "onde": "Sala 2", "tipo": "geladeira_vacina", "faixa": { "de": 2, "ate": 8 },
                    "turnos": ["manha", "tarde", "noite"], "todo_dia": true });
    id(&faz(b, GERENCIA, "POST", "/aparelhos", c).await)
}

async fn autoclave(b: &Banca) -> String {
    id(&faz(b, GERENCIA, "POST", "/aparelhos", json!({ "nome": "Autoclave", "tipo": "autoclave" })).await)
}

async fn lote(b: &Banca, aparelho: &str, quantos: u32, dias: i64) -> Value {
    let vence = sqlx::query_scalar::<_, String>("select (current_date + $1::int)::text")
        .bind(i32::try_from(dias).unwrap())
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let c = json!({ "aparelho_id": aparelho, "metodo": "Vapor 134 °C",
                    "pacotes": [{ "o_que": "Kit curativo", "vence_em": vence, "quantos": quantos }] });
    faz(b, ENFERMAGEM, "POST", "/ciclos", c).await
}

async fn libera(b: &Banca, l: &Value) -> Value {
    let (rota, v) = (format!("/ciclos/{}", id(l)), l["versao"].clone());
    let l =
        faz(b, ENFERMAGEM, "POST", &format!("{rota}/resultado"), json!({ "versao": v, "quimico": "passou" }))
            .await;
    faz(b, ENFERMAGEM, "POST", &format!("{rota}/liberar"), json!({ "versao": l["versao"] })).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn leitura_fora_da_faixa_abre_uma_ocorrencia_que_so_fecha_inteira(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    let hoje = faz(&b, ENFERMAGEM, "GET", "/vigilancia/hoje", Value::Null).await;
    assert_eq!(hoje["itens"][0]["tipo"], "leitura", "{hoje}");
    assert_eq!(hoje["itens"][0]["urgencia"], "agora");

    let rota = format!("/aparelhos/{a}/leituras");
    let r = faz(&b, ENFERMAGEM, "POST", &rota, json!({ "atual": 9.4, "minima": 3, "maxima": 9.6 })).await;
    assert_eq!(r["leitura"]["fora"], true);
    assert_eq!(r["ocorrencia"]["o_que"], "Geladeira de vacinas marcou 9,4 °C. A faixa é de 2 a 8 °C.");
    let turno = r["leitura"]["turno"].clone();
    let agora =
        r["aparelho"]["hoje"].as_array().unwrap().iter().find(|t| t["turno"] == turno).unwrap().clone();
    assert_eq!((&agora["falta"], &agora["leitura"]["atual"]), (&json!(false), &json!(9.4)));
    // A segunda fora da faixa entra na mesma ocorrência.
    let r2 = faz(&b, RECEPCAO, "POST", &rota, json!({ "atual": 8.5 })).await;
    assert_eq!(r2["ocorrencia"]["id"], r["ocorrencia"]["id"]);
    assert_eq!(r2["ocorrencia"]["leituras"].as_array().unwrap().len(), 2);

    let o = format!("/ocorrencias/{}", id(&r["ocorrencia"]));
    let v = r2["ocorrencia"]["versao"].clone();
    let conferir = format!("{o}/conferir");
    let como = |v: &Value| json!({ "versao": v, "como_ficou": "Voltou para 5 °C em uma hora." });
    nega(&b, GERENCIA, "POST", &conferir, como(&v), "falta_acao").await;
    let m = faz(&b, ENFERMAGEM, "PATCH", &o, json!({ "versao": v, "acao": "Troquei a borracha da porta." }))
        .await;
    nega(&b, GERENCIA, "POST", &conferir, como(&m["versao"]), "falta_responsavel").await;
    nega(&b, GERENCIA, "PATCH", &o, json!({ "versao": v, "acao": "Outra" }), "versao_antiga").await;
    let quem = b.casas[0].pessoas[&ENFERMAGEM].id;
    let m = faz(&b, ENFERMAGEM, "PATCH", &o, json!({ "versao": m["versao"], "responsavel_id": quem })).await;
    assert_eq!(m["situacao"], "andando");
    let f = faz(&b, GERENCIA, "POST", &conferir, como(&m["versao"])).await;
    assert_eq!(f["situacao"], "fechada");
    nega(&b, GERENCIA, "PATCH", &o, json!({ "versao": f["versao"], "acao": "Mudei" }), "ja_fechada").await;
    let l = faz(&b, GERENCIA, "GET", "/ocorrencias", Value::Null).await;
    assert!(l["itens"].as_array().unwrap().is_empty());
    let l = faz(&b, GERENCIA, "GET", "/ocorrencias?situacao=fechadas", Value::Null).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn leitura_nao_se_apaga_e_a_correcao_fica_ao_lado(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    let rota = format!("/aparelhos/{a}/leituras");
    let meu = novo_id();
    // Longe demais da faixa: só entra depois de alguém olhar de novo o visor.
    let torto = json!({ "id": meu, "atual": 45 });
    nega(&b, ENFERMAGEM, "POST", &rota, torto, "confirme_a_temperatura").await;
    let corpo = json!({ "id": meu, "atual": 45, "confirmo": true });
    let r = faz(&b, ENFERMAGEM, "POST", &rota, corpo.clone()).await;
    // O mesmo pedido chegando de novo não grava outra.
    let de_novo = faz(&b, ENFERMAGEM, "POST", &rota, corpo).await;
    assert_eq!(de_novo["leitura"]["id"], r["leitura"]["id"]);
    nega(&b, ENFERMAGEM, "POST", &rota, json!({ "id": meu, "atual": 4 }), "id_repetido").await;

    nega(&b, ENFERMAGEM, "POST", &rota, json!({ "atual": 4.5, "corrige": meu }), "falta_motivo").await;
    let c = faz(
        &b,
        ENFERMAGEM,
        "POST",
        &rota,
        json!({ "atual": 4.5, "corrige": meu, "motivo": "Faltou a vírgula" }),
    )
    .await;
    assert_eq!((&c["leitura"]["fora"], &c["leitura"]["corrige"]), (&json!(false), &json!(meu)));
    // A ocorrência que a errada abriu diz que foi corrigida, e mostra a leitura que vale agora.
    let o = &faz(&b, ENFERMAGEM, "GET", "/ocorrencias", Value::Null).await["itens"][0];
    assert_eq!(
        (&o["ultima"]["atual"], &o["corrigida"]),
        (&json!(4.5), &json!({ "atual": 4.5, "motivo": "Faltou a vírgula" })),
        "{o}"
    );
    // A correção não é de ocorrência nenhuma, e ainda assim entra na lista, em cima da que ela corrige.
    let l: Vec<_> = o["leituras"].as_array().unwrap().iter().map(|l| &l["id"]).collect();
    assert_eq!(l, [&c["leitura"]["id"], &json!(meu)], "{o}");
    let outra = json!({ "atual": 5, "corrige": meu, "motivo": "De novo" });
    nega(&b, ENFERMAGEM, "POST", &rota, outra, "ja_corrigida").await;
    let l = faz(&b, ENFERMAGEM, "GET", &rota, Value::Null).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 2);
    assert_eq!(l["itens"][1]["corrigida_por"], c["leitura"]["id"]);

    let (st, p) = b.pede(0, ENFERMAGEM, "GET", &format!("/passos/{}/desfazer", b.passo(0).await), None).await;
    assert_eq!((st, &p["pode"]), (StatusCode::OK, &json!(false)), "{p}");
    for sql in ["delete from vig_leituras", "update vig_leituras set atual = 4"] {
        let mut tx = b.dono.begin().await.unwrap();
        sqlx::query("set local role silvea_app").execute(&mut *tx).await.unwrap();
        assert!(sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&mut *tx).await.is_err(), "{sql}");
    }
    nega(&b, ENFERMAGEM, "POST", &rota, json!({ "atual": 5, "minima": 6 }), "minima_e_maxima").await;
    nega(&b, ENFERMAGEM, "POST", &rota, json!({ "atual": 999 }), "temperatura_impossivel").await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn turno_e_dia_sao_os_da_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let a: Uuid = geladeira(&b).await.parse().unwrap();
    // 14:30 em Greenwich ainda é manhã em Rio Branco e já é outro dia em Kiritimati.
    for (fuso, dia, turno) in [
        ("America/Rio_Branco", "2026-12-21", "manha"),
        ("America/Sao_Paulo", "2026-12-21", "manha"),
        ("America/Noronha", "2026-12-21", "tarde"),
        ("Pacific/Kiritimati", "2026-12-22", "manha"),
    ] {
        sqlx::query("update clinicas set fuso = $2 where id = $1")
            .bind(b.casas[0].id)
            .bind(fuso)
            .execute(&b.dono)
            .await
            .unwrap();
        let utc = "2026-12-21T14:30:00Z";
        let (d, t): (String, String) = sqlx::query_as(
            "insert into vig_leituras (clinica_id, id, aparelho_id, atual, por, quando) values ($1, $2, $3, 5, $4, $5::timestamptz) \
             returning dia::text, turno",
        )
        .bind(b.casas[0].id).bind(novo_id()).bind(a).bind(b.casas[0].pessoas[&ENFERMAGEM].id).bind(utc)
        .fetch_one(&b.dono).await.unwrap();
        assert_eq!((d.as_str(), t.as_str()), (dia, turno), "{fuso}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn turno_sem_leitura_aparece_como_falta(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    // O aparelho entrou há três dias, e só ontem de manhã alguém leu.
    sqlx::query("alter table vig_exige disable trigger user").execute(&b.dono).await.unwrap();
    sqlx::query("update vig_exige set desde = now() - interval '3 days'").execute(&b.dono).await.unwrap();
    sqlx::query(
        "insert into vig_leituras (clinica_id, id, aparelho_id, atual, por, quando) values ($1, $2, $3::uuid, 5, $4, \
             (((now() at time zone 'America/Sao_Paulo')::date - 1) + time '08:00') at time zone 'America/Sao_Paulo')",
    )
    .bind(b.casas[0].id).bind(novo_id()).bind(a.parse::<Uuid>().unwrap()).bind(b.casas[0].pessoas[&ENFERMAGEM].id)
    .execute(&b.dono).await.unwrap();
    let l = faz(&b, ENFERMAGEM, "GET", &format!("/aparelhos/{a}/leituras"), Value::Null).await;
    let ontem = l["itens"][0]["dia"].clone();
    let faltas: Vec<_> = l["faltas"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["dia"] == ontem)
        .map(|f| f["turno"].clone())
        .collect();
    assert_eq!(faltas, [json!("noite"), json!("tarde")], "a da manhã não dispensa as outras: {l}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn roteiro_pede_tudo_e_o_nao_vira_ocorrencia_num_toque(dono: PgPool) {
    let b = banca(dono).await;
    let l = faz(&b, ENFERMAGEM, "GET", "/listas", Value::Null).await;
    let norma = l["itens"].as_array().unwrap().iter().find(|x| x["id"] == "funcionamento").unwrap().clone();
    assert!(norma["norma"]["nome"].as_str().unwrap().contains("63"), "{norma}");
    let itens: Vec<String> = norma["itens"].as_array().unwrap().iter().map(id).collect();
    nega(
        &b,
        ENFERMAGEM,
        "POST",
        "/listas/funcionamento/respostas",
        json!({ "respostas": { &itens[0]: "sim" } }),
        "falta_item",
    )
    .await;
    let mut r = serde_json::Map::new();
    for i in &itens {
        r.insert(i.clone(), "sim".into());
    }
    r.insert(itens[0].clone(), "nao".into());
    r.insert(itens[1].clone(), "nao_se_aplica".into());
    let corpo = json!({ "respostas": r, "notas": { &itens[0]: "Vence amanhã." } });
    let g = faz(&b, ENFERMAGEM, "POST", "/listas/funcionamento/respostas", corpo).await;
    assert_eq!((g["nao"].as_i64(), g["sim"].as_u64()), (Some(1), Some(itens.len() as u64 - 2)));
    let vira = |i: &str| json!({ "resposta_id": g["id"], "item": i });
    nega(&b, ENFERMAGEM, "POST", "/ocorrencias", vira(&itens[2]), "item_em_ordem").await;
    let o = faz(&b, ENFERMAGEM, "POST", "/ocorrencias", vira(&itens[0])).await;
    assert_eq!(o["origem"], "lista");
    assert!(o["o_que"].as_str().unwrap().ends_with("Vence amanhã."), "{o}");
    nega(&b, ENFERMAGEM, "POST", "/ocorrencias", vira(&itens[0]), "ja_aberta").await;
    let h = faz(&b, ENFERMAGEM, "GET", "/listas/respostas?lista=funcionamento", Value::Null).await;
    assert_eq!(h["itens"][0]["itens"][0]["ocorrencia_id"], o["id"]);

    // O da clínica muda, e o que já foi respondido não.
    let c = json!({ "nome": "Abertura da sala", "itens": [{ "texto": "Lixo trocado?" }], "cada_dias": 7 });
    nega(&b, ENFERMAGEM, "POST", "/listas", c.clone(), "sem_acesso").await;
    let n = faz(&b, GERENCIA, "POST", "/listas", c).await;
    let item = id(&n["itens"][0]);
    let rota = format!("/listas/{}", id(&n));
    faz(&b, ENFERMAGEM, "POST", &format!("{rota}/respostas"), json!({ "respostas": { &item: "sim" } })).await;
    let m = json!({ "versao": 1, "itens": [{ "id": item, "texto": "Lixo e pia limpos?" }] });
    assert_eq!(faz(&b, GERENCIA, "PATCH", &rota, m).await["itens"][0]["id"], json!(item));
    let h = faz(&b, ENFERMAGEM, "GET", &format!("/listas/respostas?lista={}", id(&n)), Value::Null).await;
    assert_eq!(h["itens"][0]["itens"][0]["texto"], "Lixo trocado?");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_avisa_sessenta_trinta_e_sete_dias_antes(dono: PgPool) {
    let b = banca(dono).await;
    for (dias, aviso) in
        [(-1, json!("vencido")), (7, json!("7")), (30, json!("30")), (60, json!("60")), (61, Value::Null)]
    {
        let vence: String =
            sqlx::query_scalar("select ((now() at time zone 'America/Sao_Paulo')::date + $1::int)::text")
                .bind(dias)
                .fetch_one(&b.dono)
                .await
                .unwrap();
        let c = json!({ "nome": format!("Papel {dias}"), "tipo": "alvara", "vence_em": vence });
        assert_eq!(faz(&b, RECEPCAO, "POST", "/papeis-da-casa", c).await["aviso"], aviso, "{dias}");
    }
    let hoje = faz(&b, RECEPCAO, "GET", "/vigilancia/hoje", Value::Null).await;
    let p: Vec<_> = hoje["itens"].as_array().unwrap().iter().filter(|i| i["tipo"] == "papel").collect();
    assert_eq!(p.len(), 4);
    assert_eq!((&p[0]["urgencia"], &p[0]["porque"]), (&json!("atrasado"), &json!("Venceu ontem.")));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_so_libera_com_indicador_e_pacote_so_se_usa_uma_vez(dono: PgPool) {
    let b = banca(dono).await;
    let a = autoclave(&b).await;
    let l = lote(&b, &a, 2, 30).await;
    assert_eq!(l["conta"]["esperando"], 2);
    let cod: Vec<_> =
        l["pacotes"].as_array().unwrap().iter().map(|p| p["codigo"].as_str().unwrap().to_owned()).collect();
    let paciente = b.casas[0].paciente;
    let em = |p: Uuid| json!({ "paciente_id": p });
    let usar = |c: &str| format!("/pacotes/{c}/usar");
    nega(&b, ENFERMAGEM, "POST", &usar(&cod[0]), em(paciente), "pacote_esperando").await;
    nega(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("/ciclos/{}/liberar", id(&l)),
        json!({ "versao": 1 }),
        "falta_indicador",
    )
    .await;
    let l = libera(&b, &l).await;
    assert_eq!(l["conta"]["pronto"], 2);
    let u = faz(&b, ENFERMAGEM, "POST", &usar(&cod[0].replace('-', "%20")), em(paciente)).await;
    assert_eq!((&u["situacao"], &u["usado"]["paciente"]["nome"]), (&json!("usado"), &json!("Nair Coelho")));
    nega(&b, ENFERMAGEM, "POST", &usar(&cod[0]), em(paciente), "pacote_usado").await;
    nega(&b, ENFERMAGEM, "POST", &usar(&cod[1]), em(b.casas[1].paciente), "nao_encontrado").await;
    // Direto no banco também não passa.
    let r = sqlx::query(
        "insert into vig_usos (clinica_id, id, pacote_id, paciente_id, por) values ($1, $2, $3, $4, $5)",
    )
    .bind(b.casas[0].id)
    .bind(novo_id())
    .bind(id(&l["pacotes"][0]).parse::<Uuid>().unwrap())
    .bind(paciente)
    .bind(b.casas[0].pessoas[&ENFERMAGEM].id)
    .execute(&b.dono)
    .await;
    assert!(r.is_err());
    let r = faz(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("/pacotes/{}/recolher", cod[1]),
        json!({ "versao": 1, "motivo": "Caiu no chão" }),
    )
    .await;
    assert_eq!(r["situacao"], "recolhido");
    nega(&b, ENFERMAGEM, "POST", &usar(&cod[1]), em(paciente), "pacote_recolhido").await;
    // Número que não está na etiqueta de nenhum pacote: a resposta fala da etiqueta.
    nega(&b, ENFERMAGEM, "GET", "/pacotes/999-99", Value::Null, "etiqueta_nao_achada").await;

    let v = lote(&b, &a, 1, 1).await;
    let v = libera(&b, &v).await;
    sqlx::query("alter table vig_pacotes disable trigger user").execute(&b.dono).await.unwrap();
    sqlx::query("update vig_pacotes set vence_em = current_date - 3 where ciclo_id = $1")
        .bind(id(&v).parse::<Uuid>().unwrap())
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("alter table vig_pacotes enable trigger user").execute(&b.dono).await.unwrap();
    nega(
        &b,
        ENFERMAGEM,
        "POST",
        &usar(v["pacotes"][0]["codigo"].as_str().unwrap()),
        em(paciente),
        "pacote_vencido",
    )
    .await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_reprovado_recolhe_tudo_e_diz_em_quem_foi_usado(dono: PgPool) {
    let b = banca(dono).await;
    let a = autoclave(&b).await;
    let vence = "2099-01-01";
    let c = json!({ "aparelho_id": a, "metodo": "Vapor", "implante": true, "pacotes": [{ "o_que": "Kit", "vence_em": vence }] });
    nega(&b, ENFERMAGEM, "POST", "/ciclos", c, "implante_pede_biologico").await;
    let c = json!({ "aparelho_id": a, "metodo": "Vapor", "biologico": true, "pacotes": [{ "o_que": "Kit", "vence_em": vence, "quantos": 3 }] });
    let l = faz(&b, ENFERMAGEM, "POST", "/ciclos", c).await;
    let l = libera(&b, &l).await;
    let cod = l["pacotes"][0]["codigo"].as_str().unwrap().to_owned();
    faz(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("/pacotes/{cod}/usar"),
        json!({ "paciente_id": b.casas[0].paciente }),
    )
    .await;
    let sql = "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario'";
    let antes: i64 = sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap();
    let r = format!("/ciclos/{}", id(&l));
    // A leitura é anotada uma vez por hora e pessoa: quem usou já tem a dela, quem reprova ainda não.
    let f = faz(
        &b,
        GERENCIA,
        "POST",
        &format!("{r}/resultado"),
        json!({ "versao": l["versao"], "biologico": "positivo" }),
    )
    .await;
    assert_eq!(
        (&f["situacao"], &f["conta"]["recolhido"], &f["conta"]["usado"]),
        (&json!("reprovado"), &json!(2), &json!(1))
    );
    assert_eq!(f["pacotes"][0]["usado"]["paciente"]["nome"], "Nair Coelho");
    assert!(!f["pacotes"][0]["recolhido"].is_null(), "usado também fica marcado: {f}");
    let depois: i64 = sqlx::query_scalar(sql).fetch_one(&b.dono).await.unwrap();
    assert!(depois > antes, "ver em quem foi usado fica no histórico");
    nega(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("{r}/liberar"),
        json!({ "versao": f["versao"] }),
        "ciclo_reprovado",
    )
    .await;
    let o = faz(&b, ENFERMAGEM, "GET", "/ocorrencias", Value::Null).await;
    assert_eq!((&o["itens"][0]["origem"], &o["itens"][0]["ciclo_id"]), (&json!("ciclo"), &f["id"]));
    let m =
        faz(&b, ENFERMAGEM, "GET", &format!("/pacientes/{}/pacotes", b.casas[0].paciente), Value::Null).await;
    assert_eq!(m["itens"][0]["codigo"], json!(cod));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uso_segue_o_atendimento_que_muda_de_paciente(dono: PgPool) {
    let b = banca(dono).await;
    let l = lote(&b, &autoclave(&b).await, 1, 30).await;
    let l = libera(&b, &l).await;
    let casa = &b.casas[0];
    let (at, outro) = (novo_id(), novo_id());
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Otávio Prado')")
        .bind(casa.id)
        .bind(outro)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into atendimentos (clinica_id, id, paciente_id, profissional_id) values ($1, $2, $3, $4)",
    )
    .bind(casa.id)
    .bind(at)
    .bind(casa.paciente)
    .bind(casa.profissional)
    .execute(&b.dono)
    .await
    .unwrap();
    let cod = l["pacotes"][0]["codigo"].as_str().unwrap();
    let u =
        faz(&b, ENFERMAGEM, "POST", &format!("/pacotes/{cod}/usar"), json!({ "atendimento_id": at })).await;
    assert_eq!(u["usado"]["paciente_id"], json!(casa.paciente));
    sqlx::query("update atendimentos set paciente_id = $2 where id = $1")
        .bind(at)
        .bind(outro)
        .execute(&b.dono)
        .await
        .unwrap();
    let u = faz(&b, ENFERMAGEM, "GET", &format!("/pacotes/{cod}"), Value::Null).await;
    assert_eq!(u["usado"]["paciente"]["nome"], "Otávio Prado");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pasta_e_etiqueta_saem_sem_nome_de_paciente(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    faz(&b, ENFERMAGEM, "POST", &format!("/aparelhos/{a}/leituras"), json!({ "atual": 9 })).await;
    let c = json!({ "o_que": "A Nair Coêlho escorregou na rampa", "acao": "Rampa seca e placa posta" });
    faz(&b, RECEPCAO, "POST", "/ocorrencias", c).await;
    let l = lote(&b, &autoclave(&b).await, 2, 30).await;
    let l = libera(&b, &l).await;
    let cod = l["pacotes"][0]["codigo"].as_str().unwrap();
    faz(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("/pacotes/{cod}/usar"),
        json!({ "paciente_id": b.casas[0].paciente }),
    )
    .await;
    let (st, t) = b.papel(0, GERENCIA, "/vigilancia/pasta").await;
    assert_eq!(st, StatusCode::OK, "{t}");
    for x in
        ["Vigilância em dia", "Geladeira de vacinas", "9 às", "fora da faixa", "um paciente", "RDC 197/2017"]
    {
        assert!(t.contains(x), "{x}: {t}");
    }
    assert!(!t.contains("Nair") && !t.to_lowercase().contains("coêlho"), "{t}");
    assert_eq!(b.impressos(0, "clinica").await, 1);

    let rota = format!("/ciclos/{}/etiquetas", id(&l));
    for r in [rota.clone(), format!("{rota}?papel=a4")] {
        let (st, t) = b.papel(0, ENFERMAGEM, &r).await;
        assert_eq!(st, StatusCode::OK, "{t}");
        assert!(t.contains(cod) && t.contains("Kit curativo") && !t.contains("Nair"), "{t}");
    }
    b.papel_do_vizinho(&rota).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_acao_vai_e_volta(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    let auto = autoclave(&b).await;
    let ap = json!({ "nome": "Freezer", "tipo": "freezer", "turnos": ["manha"] });
    b.vai_e_volta(GERENCIA, "POST", "/aparelhos", ap).await;
    let m =
        json!({ "versao": 1, "nome": "Geladeira nova", "faixa": { "de": 3, "ate": 7 }, "turnos": ["tarde"] });
    b.vai_e_volta(GERENCIA, "PATCH", &format!("/aparelhos/{a}"), m).await;
    b.vai_e_volta(RECEPCAO, "POST", "/ocorrencias", json!({ "o_que": "Pia vazando" })).await;
    let o = faz(&b, RECEPCAO, "POST", "/ocorrencias", json!({ "o_que": "Pia vazando de novo" })).await;
    let quem = b.casas[0].pessoas[&RECEPCAO].id;
    let rota = format!("/ocorrencias/{}", id(&o));
    let curta = json!({ "o_que": "Pia vazando", "acao": "ok" });
    nega(&b, RECEPCAO, "POST", "/ocorrencias", curta, "falta_texto").await;
    nega(&b, RECEPCAO, "PATCH", &rota, json!({ "versao": 1, "acao": "ok" }), "falta_texto").await;
    let m =
        json!({ "versao": 1, "acao": "Chamei o encanador", "responsavel_id": quem, "prazo": "2099-01-01" });
    b.vai_e_volta(RECEPCAO, "PATCH", &rota, m.clone()).await;
    let v = |r: &Value| r["versao"].clone();
    let agora = faz(&b, RECEPCAO, "GET", "/ocorrencias", Value::Null).await;
    let mut m = m;
    m["versao"] = v(&agora["itens"][0]);
    let o = faz(&b, RECEPCAO, "PATCH", &rota, m).await;
    b.vai_e_volta(
        RECEPCAO,
        "POST",
        &format!("{rota}/conferir"),
        json!({ "versao": v(&o), "como_ficou": "Seca" }),
    )
    .await;

    let l = json!({ "nome": "Copa", "itens": [{ "texto": "Limpa?" }] });
    b.vai_e_volta(GERENCIA, "POST", "/listas", l).await;
    let l =
        faz(&b, GERENCIA, "POST", "/listas", json!({ "nome": "Banheiro", "itens": [{ "texto": "Limpo?" }] }))
            .await;
    let rota = format!("/listas/{}", id(&l));
    b.vai_e_volta(GERENCIA, "PATCH", &rota, json!({ "versao": 1, "itens": [{ "texto": "Com sabão?" }] }))
        .await;
    let r = json!({ "respostas": { id(&l["itens"][0]): "nao" } });
    b.vai_e_volta(ENFERMAGEM, "POST", &format!("{rota}/respostas"), r).await;

    let p = json!({ "nome": "Alvará", "tipo": "alvara", "vence_em": "2099-01-01" });
    b.vai_e_volta(RECEPCAO, "POST", "/papeis-da-casa", p.clone()).await;
    let p = faz(&b, RECEPCAO, "POST", "/papeis-da-casa", p).await;
    let m = json!({ "versao": 1, "vence_em": "2099-06-01", "onde": "Pasta azul" });
    b.vai_e_volta(RECEPCAO, "PATCH", &format!("/papeis-da-casa/{}", id(&p)), m).await;

    let c = json!({ "aparelho_id": auto, "metodo": "Vapor", "pacotes": [{ "o_que": "Kit", "vence_em": "2099-01-01", "quantos": 2 }] });
    let (_, previa) = b.vai_e_volta(ENFERMAGEM, "POST", "/ciclos", c.clone()).await;
    assert_eq!(previa["volta"].as_array().unwrap().len(), 1, "os pacotes não repetem: {previa}");
    let l = faz(&b, ENFERMAGEM, "POST", "/ciclos", c).await;
    let rota = format!("/ciclos/{}", id(&l));
    b.vai_e_volta(
        ENFERMAGEM,
        "POST",
        &format!("{rota}/resultado"),
        json!({ "versao": 1, "quimico": "passou" }),
    )
    .await;
    let l = faz(&b, ENFERMAGEM, "GET", &rota, Value::Null).await;
    let l = faz(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("{rota}/resultado"),
        json!({ "versao": v(&l), "quimico": "passou" }),
    )
    .await;
    b.vai_e_volta(ENFERMAGEM, "POST", &format!("{rota}/liberar"), json!({ "versao": v(&l) })).await;
    let l = faz(&b, ENFERMAGEM, "GET", &rota, Value::Null).await;
    let l = faz(&b, ENFERMAGEM, "POST", &format!("{rota}/liberar"), json!({ "versao": v(&l) })).await;
    let liberou = b.passo(0).await;
    let cod = |i: usize| l["pacotes"][i]["codigo"].as_str().unwrap().to_owned();
    b.vai_e_volta(
        ENFERMAGEM,
        "POST",
        &format!("/pacotes/{}/recolher", cod(1)),
        json!({ "versao": 1, "motivo": "Molhou" }),
    )
    .await;
    let em = json!({ "paciente_id": b.casas[0].paciente });
    let usar = format!("/pacotes/{}/usar", cod(0));
    let (_, previa) = b.vai_e_volta(ENFERMAGEM, "POST", &usar, em.clone()).await;
    assert!(previa["volta"][0].as_str().unwrap().contains("Nair Coelho"), "{previa}");

    // Com pacote usado, liberar não volta, e o uso de lote reprovado fica como prova.
    faz(&b, ENFERMAGEM, "POST", &usar, em).await;
    let usou = b.passo(0).await;
    let (_, p) = b.pede(0, ENFERMAGEM, "GET", &format!("/passos/{liberou}/desfazer"), None).await;
    assert!(p["pode"] == false || !p["junto"].as_array().unwrap().is_empty(), "{p}");
    let l = faz(&b, ENFERMAGEM, "GET", &rota, Value::Null).await;
    faz(
        &b,
        ENFERMAGEM,
        "POST",
        &format!("{rota}/reprovar"),
        json!({ "versao": v(&l), "motivo": "Pacote molhado" }),
    )
    .await;
    let reprovou = b.passo(0).await;
    for passo in [usou, reprovou] {
        let (st, p) = b.pede(0, ENFERMAGEM, "GET", &format!("/passos/{passo}/desfazer"), None).await;
        assert_eq!((st, &p["pode"]), (StatusCode::OK, &json!(false)), "{p}");
        assert!(p["por_que_nao"].as_str().unwrap().contains("reprovado"), "{p}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn financeiro_vizinho_e_modulo_desligado_nao_entram(dono: PgPool) {
    let b = banca(dono).await;
    let a = geladeira(&b).await;
    let auto = autoclave(&b).await;
    let l = lote(&b, &auto, 1, 30).await;
    let l = libera(&b, &l).await;
    let cod = l["pacotes"][0]["codigo"].as_str().unwrap();
    let o = faz(&b, RECEPCAO, "POST", "/ocorrencias", json!({ "o_que": "Pia vazando" })).await;
    let li =
        faz(&b, GERENCIA, "POST", "/listas", json!({ "nome": "Copa", "itens": [{ "texto": "Limpa?" }] }))
            .await;
    let p = faz(
        &b,
        RECEPCAO,
        "POST",
        "/papeis-da-casa",
        json!({ "nome": "Alvará", "tipo": "alvara", "vence_em": "2099-01-01" }),
    )
    .await;
    let (a, o, li, p, c) = (
        format!("/aparelhos/{a}"),
        format!("/ocorrencias/{}", id(&o)),
        format!("/listas/{}", id(&li)),
        format!("/papeis-da-casa/{}", id(&p)),
        format!("/ciclos/{}", id(&l)),
    );
    let s = String::from;
    let paciente = b.casas[1].paciente;
    let com_id = [
        ("PATCH", a.clone(), json!({ "versao": 1 })),
        ("POST", format!("{a}/leituras"), json!({ "atual": 5 })),
        ("GET", format!("{a}/leituras"), Value::Null),
        ("PATCH", o.clone(), json!({ "versao": 1 })),
        ("POST", format!("{o}/conferir"), json!({ "versao": 1, "como_ficou": "Bem" })),
        ("PATCH", li.clone(), json!({ "versao": 1 })),
        ("POST", format!("{li}/respostas"), json!({ "respostas": {} })),
        ("PATCH", p.clone(), json!({ "versao": 1 })),
        ("GET", c.clone(), Value::Null),
        ("POST", format!("{c}/resultado"), json!({ "versao": 1, "quimico": "passou" })),
        ("POST", format!("{c}/liberar"), json!({ "versao": 1 })),
        ("POST", format!("{c}/reprovar"), json!({ "versao": 1, "motivo": "Teste" })),
        ("GET", format!("{c}/etiquetas"), Value::Null),
        ("GET", format!("/pacotes/{cod}"), Value::Null),
        ("POST", format!("/pacotes/{cod}/usar"), json!({ "paciente_id": paciente })),
        ("POST", format!("/pacotes/{cod}/recolher"), json!({ "versao": 1, "motivo": "Teste" })),
        ("GET", format!("/pacientes/{}/pacotes", b.casas[0].paciente), Value::Null),
    ];
    let sem_id = [
        ("GET", s("/aparelhos"), Value::Null),
        ("POST", s("/aparelhos"), json!({ "nome": "Aaa", "tipo": "outro" })),
        ("GET", s("/ocorrencias"), Value::Null),
        ("POST", s("/ocorrencias"), json!({ "o_que": "Aaa" })),
        ("GET", s("/listas"), Value::Null),
        ("GET", s("/listas/respostas"), Value::Null),
        ("POST", s("/listas"), json!({ "nome": "Aaa", "itens": [{ "texto": "Aaa" }] })),
        ("GET", s("/papeis-da-casa"), Value::Null),
        ("POST", s("/papeis-da-casa"), json!({ "nome": "Aaa", "tipo": "outro", "vence_em": "2099-01-01" })),
        ("GET", s("/vigilancia/hoje"), Value::Null),
        ("GET", s("/vigilancia/pasta"), Value::Null),
        ("GET", s("/ciclos"), Value::Null),
        ("POST", s("/ciclos"), json!({ "aparelho_id": auto, "metodo": "Vapor", "pacotes": [] })),
    ];
    let corpo = |c: &Value| (!c.is_null()).then(|| c.clone());
    for (m, r, c) in &com_id {
        let (st, v) = b.pede(1, GERENCIA, m, r, corpo(c)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "vizinho {m} {r}: {v}");
    }
    for r in ["/aparelhos", "/ocorrencias", "/papeis-da-casa", "/ciclos", "/listas/respostas"] {
        let (_, v) = b.pede(1, GERENCIA, "GET", r, None).await;
        assert_eq!(v["itens"], json!([]), "vizinho {r}");
    }
    for (m, r, c) in com_id.iter().chain(&sem_id) {
        let (st, v) = b.pede(0, Cargo::Financeiro, m, r, corpo(c)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "financeiro {m} {r}: {v}");
    }
    modulo(&b, 0, "esterilizacao", "desligado").await;
    let da_esterilizacao =
        |r: &str| r.starts_with("/ciclos") || r.starts_with("/pacotes") || r.starts_with("/pacientes");
    for (m, r, c) in com_id.iter().chain(&sem_id).filter(|x| da_esterilizacao(&x.1)) {
        let (st, v) = b.pede(0, GERENCIA, m, r, corpo(c)).await;
        assert!(
            st.is_client_error() && st != StatusCode::UNPROCESSABLE_ENTITY,
            "desligado {m} {r}: {st} {v}"
        );
    }
    let h = faz(&b, GERENCIA, "GET", "/listas", Value::Null).await;
    assert!(h["itens"].as_array().unwrap().iter().all(|x| x["id"] != "esterilizacao"));
    modulo(&b, 0, "vigilancia", "desligado").await;
    for (m, r, c) in com_id.iter().chain(&sem_id) {
        let (st, v) = b.pede(0, GERENCIA, m, r, corpo(c)).await;
        assert!(
            st.is_client_error() && st != StatusCode::UNPROCESSABLE_ENTITY,
            "desligado {m} {r}: {st} {v}"
        );
    }
}

/// Quem atende sem sala de procedimento tem os papéis que vencem, e nada de geladeira, lote ou roteiro.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn psicologia_tem_so_os_papeis(dono: PgPool) {
    let b = banca(dono).await;
    b.atende(&["psicologia"]).await;
    let novo = json!({ "nome": "Registro no CRP", "tipo": "conselho", "vence_em": "2099-01-01" });
    let (st, _) = b.pede(0, GERENCIA, "POST", "/papeis-da-casa", Some(novo.clone())).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "a vigilância não é desta profissão, nem ligada");
    modulo(&b, 0, "papeis_em_dia", "ligado").await;
    let p = faz(&b, GERENCIA, "POST", "/papeis-da-casa", novo).await;
    let l = faz(&b, RECEPCAO, "GET", "/papeis-da-casa", Value::Null).await;
    assert_eq!((l["itens"].as_array().map(Vec::len), &l["ajuda"]), (Some(1), &json!([])), "{l}");
    assert!(l["tipos"].as_array().unwrap().iter().all(|t| t != "agua" && t != "pragas"), "{l}");
    let rota = format!("/papeis-da-casa/{}", id(&p));
    let c = json!({ "versao": 1, "vence_em": "2100-01-01" });
    assert_eq!(
        b.pede(1, GERENCIA, "PATCH", &rota, Some(c.clone())).await.0,
        StatusCode::FORBIDDEN,
        "vizinha"
    );
    modulo(&b, 1, "papeis_em_dia", "ligado").await;
    assert_eq!(b.pede(1, GERENCIA, "PATCH", &rota, Some(c.clone())).await.0, StatusCode::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Financeiro, "GET", "/papeis-da-casa", None).await.0, StatusCode::FORBIDDEN);
    assert_eq!(faz(&b, GERENCIA, "PATCH", &rota, c).await["vence_em"], "2100-01-01");
    for r in [
        "/vigilancia/hoje",
        "/vigilancia/pasta?de=2026-12-01&ate=2026-12-02",
        "/aparelhos",
        "/listas",
        "/ciclos",
    ] {
        assert!(!b.pede(0, GERENCIA, "GET", r, None).await.0.is_success(), "{r}");
    }
}
