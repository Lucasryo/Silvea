//! As rotinas com o relógio na mão do teste: o dia é inventado, longe no futuro, e a hora é a que o teste diz.
#![allow(clippy::unwrap_used, clippy::needless_pass_by_value)]
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use operacao::passa_rotinas;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime, macros::datetime};
use uuid::Uuid;

const G: Cargo = Cargo::Gerencia;
/// Terça, 16:02 em Brasília. A consulta é amanhã às 14h.
const TARDE: OffsetDateTime = datetime!(2030-06-11 16:02 -3);
const AMANHA: OffsetDateTime = datetime!(2030-06-12 14:00 -3);

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    sqlx::raw_sql(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select id, id, 'Consulta', 45 from clinicas; \
         update pacientes set telefone = '5511988' || lpad((row_number_ % 1000000)::text, 6, '0') \
           from (select id as i, row_number() over () as row_number_ from pacientes) x where id = x.i;",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    b
}

async fn certo(b: &Banca, metodo: &str, rota: &str, corpo: Value) -> Value {
    let (st, v) = b.pede(0, G, metodo, rota, (!corpo.is_null()).then_some(corpo)).await;
    assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
    v
}

async fn gente(b: &Banca, nome: &str, telefone: Option<&str>) -> Uuid {
    let id = novo_id();
    sqlx::query("insert into pacientes (clinica_id, id, nome, telefone, nascimento) values ($1, $2, $3, $4, '1980-06-12')")
        .bind(b.casas[0].id)
        .bind(id)
        .bind(nome)
        .bind(telefone)
        .execute(&b.dono)
        .await
        .unwrap();
    id
}

async fn marca(b: &Banca, paciente: Uuid, inicio: OffsetDateTime, situacao: &str) -> Uuid {
    let id = novo_id();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por, criado_em) \
         values ($1, $2, $3, $4, $1, $5, $5 + interval '45 minutes', $6, true, $7, least(now(), $5 - interval '20 days'))",
    )
    .bind(b.casas[0].id)
    .bind(id)
    .bind(paciente)
    .bind(b.casas[0].profissional)
    .bind(inicio)
    .bind(situacao)
    .bind(b.casas[0].pessoas[&G].id)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

/// A agenda mudou de estado, com a linha no histórico que o sistema escreveria.
async fn anota(b: &Banca, compromisso: Uuid, situacao: &str, acao: &str, quando: OffsetDateTime) {
    sqlx::query(
        "with c as (update compromissos set situacao = $3 where id = $2 returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, quando) select $1, $4, $5, $6, 'compromisso', id, $7 from c",
    )
    .bind(b.casas[0].id)
    .bind(compromisso)
    .bind(situacao)
    .bind(novo_id())
    .bind(b.casas[0].pessoas[&G].id)
    .bind(acao)
    .bind(quando)
    .execute(&b.dono)
    .await
    .unwrap();
}

async fn liga(b: &Banca, quando: &str, nivel: &str) -> Value {
    certo(
        b,
        "POST",
        "/regras",
        json!({ "id": novo_id(), "quando": quando, "acao": "rotina", "nivel": nivel }),
    )
    .await
}

/// Como se a clínica estivesse na hora de novo: vale para a volta seguinte e para o servidor que caiu.
async fn corre(b: &Banca, agora: OffsetDateTime) -> usize {
    sqlx::query("update rotina_vez set proxima = '-infinity'").execute(&b.dono).await.unwrap();
    passa_rotinas(&b.app, agora).await.unwrap()
}

async fn conta(b: &Banca, de: &'static str) -> i64 {
    sqlx::query_scalar(de).fetch_one(&b.dono).await.unwrap()
}
const PRONTAS: &str = "select count(*) from mensagens where situacao = 'pronta'";
const TODAS: &str = "select count(*) from mensagens";
const FEITOS: &str = "select count(*) from rotina_feitos where situacao = 'fez'";

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_vez_so_mesmo_com_dois_servidores_e_uma_queda(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    let c = marca(&b, nair, AMANHA, "marcado").await;
    // Sem rotina ligada, o relógio nem abre a clínica.
    assert_eq!(corre(&b, TARDE).await, 0);
    liga(&b, "r_confirma", "prepara").await;
    assert_eq!(passa_rotinas(&b.app, TARDE - Duration::minutes(10)).await.unwrap(), 0, "ainda não são 16h");

    sqlx::query("update rotina_vez set proxima = '-infinity'").execute(&b.dono).await.unwrap();
    let (x, y) = tokio::join!(passa_rotinas(&b.app, TARDE), passa_rotinas(&b.app, TARDE));
    assert_eq!(x.unwrap() + y.unwrap(), 1, "dois servidores, uma mensagem");
    // A máquina caiu e voltou: olha tudo de novo, e não repete.
    for _ in 0..3 {
        assert_eq!(corre(&b, TARDE + Duration::minutes(5)).await, 0);
    }
    let (texto, situacao, assunto, sobre): (String, String, String, Uuid) =
        sqlx::query_as("select texto, situacao, assunto, assunto_id from mensagens")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(texto.starts_with("Olá, Nair.") && texto.contains("é amanhã, às 14:00"), "{texto}");
    assert_eq!((situacao.as_str(), assunto.as_str(), sobre), ("pronta", "confirmacao", c));

    // Não confirmou: na manhã seguinte vem o segundo passo e, depois, a tarefa.
    corre(&b, datetime!(2030-06-12 11:01 -3)).await;
    corre(&b, datetime!(2030-06-12 12:31 -3)).await;
    assert_eq!((conta(&b, TODAS).await, conta(&b, FEITOS).await), (2, 3));
    let tarefa: String = sqlx::query_scalar("select texto from tarefas").fetch_one(&b.dono).await.unwrap();
    assert!(tarefa.starts_with("Ligar para Nair Coelho") && tarefa.contains("hoje, às 14:00"), "{tarefa}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn para_quando_a_pessoa_confirma_responde_ou_o_horario_muda(dono: PgPool) {
    let b = banca(dono).await;
    let mut l = vec![];
    for (nome, tel) in
        [("Nair Coelho", "5511988887771"), ("Raul Pimenta", "5511988887772"), ("Lia Mota", "5511988887773")]
    {
        let p = gente(&b, nome, Some(tel)).await;
        l.push(marca(&b, p, AMANHA, "marcado").await);
    }
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    assert_eq!(conta(&b, PRONTAS).await, 3);
    // Uma confirma, uma escreve de volta, uma muda de dia.
    anota(&b, l[0], "confirmado", "confirmou", TARDE + Duration::hours(1)).await;
    sqlx::query("insert into mensagens_recebidas (clinica_id, id, fora_id, telefone, texto, quando) values ($1, $2, 'x1', '5511988887772', 'Pode ser às 15?', $3)")
        .bind(b.casas[0].id).bind(novo_id()).bind(TARDE + Duration::hours(1)).execute(&b.dono).await.unwrap();
    sqlx::query("update compromissos set inicio = inicio + interval '20 days', fim = fim + interval '20 days' where id = $1")
        .bind(l[2]).execute(&b.dono).await.unwrap();
    corre(&b, datetime!(2030-06-12 11:01 -3)).await;
    assert_eq!(
        (conta(&b, PRONTAS).await, conta(&b, TODAS).await),
        (0, 3),
        "as três saíram da fila, e nenhuma nova entrou"
    );
    let mut p: Vec<String> =
        sqlx::query_scalar("select porque from rotina_feitos where situacao = 'retirou'")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    p.sort();
    assert_eq!(
        p,
        ["A pessoa confirmou antes.", "A pessoa respondeu, e a conversa é com a equipe.", "O horário mudou."]
    );
    let v = certo(&b, "GET", "/regras/feitos", Value::Null).await;
    assert_eq!(
        (&v["itens"][0]["retirou"], &v["itens"][0]["voltaram"]),
        (&json!(3), &json!(0)),
        "nada saiu, nada se conta: {v}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn freios_somam_todas_as_rotinas(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    let sem = gente(&b, "Ivo Sem Telefone", None).await;
    let nao = gente(&b, "Rita Não Quer", Some("5511988886666")).await;
    sqlx::query("insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) values ($1, $2, $3, 'mensagens', false, 'balcão')")
        .bind(b.casas[0].id).bind(novo_id()).bind(nao).execute(&b.dono).await.unwrap();
    for p in [nair, sem, nao] {
        marca(&b, p, AMANHA, "marcado").await;
    }
    // Outra mensagem qualquer, escrita por gente, já conta na semana dela.
    sqlx::query("insert into mensagens (clinica_id, id, paciente_id, texto, assunto, criada_em) values ($1, $2, $3, 'Oi', 'aviso', $4)")
        .bind(b.casas[0].id).bind(novo_id()).bind(nair).bind(TARDE - Duration::days(1)).execute(&b.dono).await.unwrap();
    certo(&b, "PUT", "/ajustes/mensagens_semana", json!({ "valor": 1, "versao": 0 })).await;
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    let mut p: Vec<String> =
        sqlx::query_scalar("select porque from rotina_feitos where situacao = 'segurou'")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    p.sort();
    assert_eq!(
        p,
        [
            "Já tinha recebido 1 mensagem em sete dias.",
            "Não há telefone na ficha.",
            "Pediu para não receber mensagens."
        ]
    );
    assert_eq!(conta(&b, TODAS).await, 1);

    // De noite ninguém recebe nada.
    for i in 0..3 {
        let p = gente(&b, "Outra Pessoa", Some(&format!("551197777000{i}"))).await;
        marca(&b, p, AMANHA, "marcado").await;
    }
    corre(&b, datetime!(2030-06-11 22:00 -3)).await;
    assert_eq!(conta(&b, TODAS).await, 1);
    // De manhã, sai o que ficou devendo, até o teto do dia.
    certo(&b, "PUT", "/ajustes/mensagens_dia", json!({ "valor": 10, "versao": 0 })).await;
    corre(&b, datetime!(2030-06-12 8:01 -3)).await;
    assert_eq!(conta(&b, TODAS).await, 4);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn teto_do_dia_espera_o_dia_virar(dono: PgPool) {
    let b = banca(dono).await;
    let ontem = TARDE - Duration::days(1) - Duration::hours(6);
    for i in 0..12 {
        let p = gente(&b, &format!("Pessoa {i}"), Some(&format!("55119777700{i:02}"))).await;
        let c = marca(&b, p, ontem, "marcado").await;
        anota(&b, c, "faltou", "faltou", ontem + Duration::hours(1)).await;
    }
    certo(&b, "PUT", "/ajustes/mensagens_dia", json!({ "valor": 10, "versao": 0 })).await;
    liga(&b, "r_falta", "prepara").await;
    corre(&b, TARDE).await;
    assert_eq!(conta(&b, TODAS).await, 10);
    corre(&b, TARDE + Duration::hours(1)).await;
    assert_eq!(conta(&b, TODAS).await, 10, "o dia já fechou");
    corre(&b, TARDE + Duration::hours(17)).await;
    assert_eq!(conta(&b, TODAS).await, 12, "as duas que esperavam");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn para_sozinha_quando_sai_do_normal(dono: PgPool) {
    let b = banca(dono).await;
    let r = liga(&b, "r_confirma", "prepara").await;
    let normal: Value = sqlx::query_scalar("select normal from regras where passos is not null")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(normal, json!({ "media": 0.0, "pico": 0 }));
    sqlx::query(
        "with p as (insert into pacientes (clinica_id, id, nome, telefone) select $1, gen_random_uuid(), 'Pessoa ' || n, '55119' || lpad(n::text, 8, '0') \
             from generate_series(1, 300) n returning id) \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, encaixe, criado_por) \
         select $1, gen_random_uuid(), id, $2, $1, $3, $3 + interval '45 minutes', true, $4 from p",
    )
    .bind(b.casas[0].id).bind(b.casas[0].profissional).bind(AMANHA).bind(b.casas[0].pessoas[&G].id)
    .execute(&b.dono).await.unwrap();
    certo(&b, "PUT", "/ajustes/mensagens_dia", json!({ "valor": 500, "versao": 0 })).await;
    corre(&b, TARDE).await;
    assert_eq!((conta(&b, TODAS).await, conta(&b, FEITOS).await), (0, 0), "parou antes da primeira");
    corre(&b, TARDE + Duration::minutes(5)).await;
    assert_eq!(conta(&b, TODAS).await, 0, "e continua parada");

    let l = certo(&b, "GET", "/regras", Value::Null).await;
    let i = &l["itens"][0];
    assert_eq!(i["parou"]["porque"], "Ia agir 300 vezes num dia só, e quase nunca age. Nada saiu.");
    let p = certo(&b, "GET", "/painel", Value::Null).await;
    let d =
        p["decisoes"].as_array().unwrap().iter().find(|d| d["tipo"] == "rotina").expect("aparece no Hoje");
    assert_eq!((&d["acao"]["tela"], &d["acao"]["id"]), (&json!("regras"), &r["id"]));
    let (_, da_recepcao) = b.pede(0, Cargo::Recepcao, "GET", "/painel", None).await;
    assert!(!da_recepcao["decisoes"].as_array().unwrap().iter().any(|d| d["tipo"] == "rotina"));

    // Alguém viu o número e deixou: vale para o dia de hoje, que aqui é o do servidor.
    let v = certo(
        &b,
        "PATCH",
        &format!("/regras/{}", r["id"].as_str().unwrap()),
        json!({ "versao": i["versao"], "segue": true }),
    )
    .await;
    assert!(v["parou"].is_null() && v["ligada"] == json!(true), "{v}");
    sqlx::query("update regras set folga = jsonb_set(folga, '{dia}', '\"2030-06-11\"')")
        .execute(&b.dono)
        .await
        .unwrap();
    corre(&b, TARDE + Duration::minutes(10)).await;
    corre(&b, TARDE + Duration::minutes(15)).await;
    assert_eq!(conta(&b, TODAS).await, 300);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tres_niveis_e_o_botao_que_para_tudo(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    marca(&b, nair, AMANHA, "marcado").await;
    let r = liga(&b, "r_confirma", "mostra").await;
    let rota = format!("/regras/{}", r["id"].as_str().unwrap());
    corre(&b, TARDE).await;
    assert_eq!(
        (
            conta(&b, TODAS).await,
            conta(&b, "select count(*) from rotina_feitos where situacao = 'mostrou'").await
        ),
        (0, 1)
    );

    // Sozinha, sem conta de WhatsApp: a mensagem fica pronta, e a tela diz por quê.
    let r = certo(&b, "PATCH", &rota, json!({ "versao": 1, "nivel": "sozinha" })).await;
    assert!(r["frase"].as_str().unwrap().ends_with("Faz sozinha."), "{r}");
    let raul = gente(&b, "Raul Pimenta", Some("5511988886666")).await;
    marca(&b, raul, AMANHA, "marcado").await;
    corre(&b, TARDE).await;
    assert_eq!(conta(&b, PRONTAS).await, 1);
    assert_eq!(certo(&b, "GET", "/regras", Value::Null).await["rotinas"]["whatsapp"], json!(false));

    // Com a conta ligada, ela já sai aprovada.
    sqlx::query("insert into ligacoes (clinica_id, ligacao, ligada, segredos) values ($1, 'whatsapp_oficial', true, '\\x00')")
        .bind(b.casas[0].id).execute(&b.dono).await.unwrap();
    let lia = gente(&b, "Lia Mota", Some("5511988885555")).await;
    marca(&b, lia, AMANHA, "marcado").await;
    corre(&b, TARDE).await;
    let aprovada = "select count(*) from mensagens where situacao = 'aprovada' and aprovada_por is null";
    assert_eq!(conta(&b, aprovada).await, 1);

    // Para tudo: o que ainda não saiu volta a esperar, e o relógio não anda.
    b.vai_e_volta(G, "PUT", "/ajustes/rotinas", json!({ "valor": "paradas", "versao": 0 })).await;
    assert_eq!(conta(&b, aprovada).await, 1, "desfazer traz de volta");
    let v: i32 = sqlx::query_scalar("select coalesce(max(versao), 0) from ajustes where chave = 'rotinas'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    certo(&b, "PUT", "/ajustes/rotinas", json!({ "valor": "paradas", "versao": v })).await;
    assert_eq!((conta(&b, aprovada).await, conta(&b, PRONTAS).await), (0, 2));
    corre(&b, datetime!(2030-06-12 11:01 -3)).await;
    assert_eq!(conta(&b, TODAS).await, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dinheiro_e_saude_esperam_sempre_o_sim(dono: PgPool) {
    let b = banca(dono).await;
    for q in ["r_orcamento", "r_conta", "r_preparo"] {
        let (st, v) = b
            .pede(0, G, "POST", "/regras", Some(json!({ "quando": q, "acao": "rotina", "nivel": "sozinha" })))
            .await;
        assert_eq!((st, v["erro"]["codigo"].as_str()), (S::CONFLICT, Some("precisa_do_sim")), "{q}");
    }
    let c = &b.casas[0];
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    sqlx::query(
        "insert into orcamentos (clinica_id, id, paciente_id, titulo, situacao, total, enviado_em, criado_por) \
         values ($1, $2, $3, 'Plano', 'enviado', 1000, $4, $5)",
    )
    .bind(c.id).bind(novo_id()).bind(nair).bind(TARDE - Duration::days(3)).bind(c.pessoas[&G].id)
    .execute(&b.dono).await.unwrap();
    sqlx::query(
        "insert into lancamentos (clinica_id, id, paciente_id, tipo, descricao, valor, dia, vence_em, forma, criado_por) \
         select $1, $2, $3, 'entrada', 'Consulta', 1000, $4, $4, x.forma, $5 from (select 'pix'::text as forma) x",
    )
    .bind(c.id).bind(novo_id()).bind(nair).bind((TARDE - Duration::days(3)).date()).bind(c.pessoas[&G].id)
    .execute(&b.dono).await.unwrap();
    liga(&b, "r_orcamento", "prepara").await;
    liga(&b, "r_conta", "prepara").await;
    corre(&b, TARDE).await;
    let t: Vec<String> =
        sqlx::query_scalar("select texto from mensagens where situacao = 'pronta' order by texto")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(t.iter().all(|t| !t.contains("R$") && !t.contains("1000")), "sem valor escrito: {t:?}");
    assert!(t.iter().any(|t| t.contains("venceu em 08/06")), "{t:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aniversario_so_com_permissao(dono: PgPool) {
    let b = banca(dono).await;
    let com = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    gente(&b, "Raul Pimenta", Some("5511988886666")).await;
    sqlx::query("insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) values ($1, $2, $3, 'campanhas', true, 'balcão')")
        .bind(b.casas[0].id).bind(novo_id()).bind(com).execute(&b.dono).await.unwrap();
    liga(&b, "r_aniversario", "prepara").await;
    corre(&b, datetime!(2030-06-12 9:31 -3)).await;
    let t: Vec<(String, String, Option<Uuid>)> =
        sqlx::query_as("select texto, assunto, paciente_id from mensagens").fetch_all(&b.dono).await.unwrap();
    assert_eq!(t.len(), 1, "{t:?}");
    assert!(
        t[0].0.starts_with("Nair, hoje é dia de festa.") && t[0].0.ends_with("responda SAIR."),
        "{}",
        t[0].0
    );
    assert_eq!((t[0].1.as_str(), t[0].2), ("campanha", Some(com)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_uma_pessoa_por_vez(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let dela = gente(&b, "Quem Desmarcou", Some("5511988880000")).await;
    let x = marca(&b, dela, AMANHA, "marcado").await;
    for (i, nome) in ["Ana Prado", "Beto Reis"].iter().enumerate() {
        let p = gente(&b, nome, Some(&format!("551198888111{i}"))).await;
        sqlx::query("insert into espera (clinica_id, id, paciente_id, tipo_id, criado_em) values ($1, $2, $3, $1, now() - make_interval(mins => $4))")
            .bind(c.id).bind(novo_id()).bind(p).bind(100 - i32::try_from(i).unwrap())
            .execute(&b.dono).await.unwrap();
    }
    liga(&b, "r_vaga", "prepara").await;
    anota(&b, x, "cancelado", "cancelou", TARDE).await;
    corre(&b, TARDE + Duration::minutes(6)).await;
    let nomes = "select string_agg(p.nome, ', ' order by m.criada_em) from mensagens m join pacientes p on p.id = m.paciente_id";
    let quem = async || -> Option<String> { sqlx::query_scalar(nomes).fetch_one(&b.dono).await.unwrap() };
    assert_eq!(quem().await.as_deref(), Some("Ana Prado"));
    corre(&b, TARDE + Duration::minutes(70)).await;
    assert_eq!(quem().await.as_deref(), Some("Ana Prado, Beto Reis"));
    let texto: String =
        sqlx::query_scalar("select texto from mensagens limit 1").fetch_one(&b.dono).await.unwrap();
    assert!(texto.contains("Abriu um horário com") && texto.contains("amanhã, às 14:00"), "{texto}");
    // A vaga foi ocupada: a mensagem que ninguém mandou sai da fila.
    marca(&b, dela, AMANHA, "marcado").await;
    sqlx::query("update compromissos set criado_em = $1 where situacao = 'marcado'")
        .bind(TARDE + Duration::minutes(75))
        .execute(&b.dono)
        .await
        .unwrap();
    corre(&b, TARDE + Duration::minutes(80)).await;
    assert_eq!(conta(&b, PRONTAS).await, 0);
}

/// Quem disse que não pode naquele dia não é chamado, e quando a recepção pega a vaga a rotina para.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_respeita_quando_a_pessoa_pode_e_quem_ja_cuida(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let dela = gente(&b, "Quem Desmarcou", Some("5511988880000")).await;
    let x = marca(&b, dela, AMANHA, "marcado").await;
    // A vaga é amanhã às 14:00. Os três primeiros não servem: outro dia, outra hora, aviso maior que o tempo que há.
    let dia: i32 = sqlx::query_scalar("select extract(dow from $1 at time zone 'America/Sao_Paulo')::int")
        .bind(AMANHA)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let espera = [
        ("Outro Dia", Some((dia + 1) % 7), None, None),
        ("Só De Manhã", None, Some("manha"), None),
        ("Avisa Antes", None, None, Some(10_000)),
        ("Ana Prado", Some(dia), Some("tarde"), Some(60)),
        ("Beto Reis", None, None, None),
    ];
    for (i, (nome, d, periodo, aviso)) in espera.into_iter().enumerate() {
        let p = gente(&b, nome, Some(&format!("551198888111{i}"))).await;
        sqlx::query(
            "insert into espera (clinica_id, id, paciente_id, tipo_id, criado_em, dias, periodos, aviso_min) \
             values ($1, $2, $3, $1, now() - make_interval(mins => $4), case when $5::int is not null then array[$5]::smallint[] end, \
                     case when $6::text is not null then array[$6] end, $7)",
        )
        .bind(c.id)
        .bind(novo_id())
        .bind(p)
        .bind(100 - i32::try_from(i).unwrap())
        .bind(d)
        .bind(periodo)
        .bind(aviso)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    liga(&b, "r_vaga", "prepara").await;
    anota(&b, x, "cancelado", "cancelou", TARDE).await;
    corre(&b, TARDE + Duration::minutes(6)).await;
    let nomes = "select string_agg(p.nome, ', ' order by m.criada_em) from mensagens m join pacientes p on p.id = m.paciente_id";
    let quem = async || -> Option<String> { sqlx::query_scalar(nomes).fetch_one(&b.dono).await.unwrap() };
    assert_eq!(quem().await.as_deref(), Some("Ana Prado"));
    // Alguém da recepção pegou a vaga: ninguém mais é chamado pela rotina, e a mensagem parada sai da fila.
    let vaga = novo_id();
    sqlx::query(
        "insert into vagas_abertas (clinica_id, id, profissional_id, inicio, fim, compromisso_id) \
                 select clinica_id, $2, profissional_id, inicio, fim, id from compromissos where id = $1 \
                 on conflict on constraint uma_vaga_por_horario do nothing",
    )
    .bind(x)
    .bind(vaga)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into auditoria (clinica_id, id, quando, acao, alvo, alvo_id) \
                 select clinica_id, $1, $2, 'pegou', 'vaga', id from vagas_abertas where clinica_id = $3",
    )
    .bind(novo_id())
    .bind(TARDE + Duration::minutes(20))
    .bind(c.id)
    .execute(&b.dono)
    .await
    .unwrap();
    corre(&b, TARDE + Duration::minutes(70)).await;
    assert_eq!(quem().await.as_deref(), Some("Ana Prado"));
    assert_eq!(conta(&b, PRONTAS).await, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn retorno_resumo_estoque_e_preparo(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    let velho = marca(&b, nair, TARDE - Duration::days(30), "finalizado").await;
    sqlx::query("update compromissos set retorno_em = '2030-06-11' where id = $1")
        .bind(velho)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update tipos_atendimento set preparo = 'Venha em jejum de 8 horas.' where clinica_id = $1")
        .bind(c.id)
        .execute(&b.dono)
        .await
        .unwrap();
    let raul = gente(&b, "Raul Pimenta", Some("5511988886666")).await;
    marca(&b, raul, AMANHA + Duration::days(1), "marcado").await;
    marca(&b, raul, AMANHA, "confirmado").await;
    let item = novo_id();
    sqlx::query("insert into estoque_itens (clinica_id, id, nome, unidade, unidades, entrega_dias) values ($1, $2, 'Luva M', 'caixa', 'caixas', 10)")
        .bind(c.id).bind(item).execute(&b.dono).await.unwrap();
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("select set_config('app.clinica', $1::text, true)")
        .bind(c.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "with l as (insert into estoque_lotes (clinica_id, id, item_id, lote) values ($1, $2, $2, 'L1') returning id) \
         insert into estoque_movimentos (clinica_id, id, item_id, lote_id, pedido, tipo, quantidade, usuario_id, quando) \
         select $1, gen_random_uuid(), $2, l.id, gen_random_uuid(), x.tipo, x.q, $3, $4 - make_interval(days => x.ha) \
         from l, (values ('entrada', 40, 40), ('uso', -20, 20), ('uso', -14, 2)) x(tipo, q, ha)",
    )
    .bind(c.id).bind(item).bind(c.pessoas[&G].id).bind(TARDE).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    for (q, n) in [
        ("r_retorno", "prepara"),
        ("r_preparo", "prepara"),
        ("r_resumo", "sozinha"),
        ("r_estoque", "sozinha"),
    ] {
        liga(&b, q, n).await;
    }
    corre(&b, datetime!(2030-06-11 9:01 -3)).await;
    corre(&b, TARDE).await;
    corre(&b, datetime!(2030-06-11 18:01 -3)).await;
    let mut m: Vec<String> =
        sqlx::query_scalar("select texto from mensagens").fetch_all(&b.dono).await.unwrap();
    m.sort();
    // O preparo de amanhã devia ter ido ontem às 10h e ainda vale; o de quinta sai hoje. E o retorno da Nair.
    assert_eq!(m.len(), 3, "{m:?}");
    assert!(
        m.iter()
            .any(|t| t.starts_with("Olá, Raul.") && t.ends_with("Antes de vir: Venha em jejum de 8 horas.")),
        "{m:?}"
    );
    assert!(
        m.iter().any(|t| t.starts_with("Olá, Nair.") && t.contains("pediu para ver você de novo")),
        "{m:?}"
    );
    let t: Vec<(String, Option<Uuid>, Option<String>)> =
        sqlx::query_as("select texto, para, para_cargo from tarefas order by texto")
            .fetch_all(&b.dono)
            .await
            .unwrap();
    assert_eq!(t.len(), 2, "{t:?}");
    assert_eq!(t[0].0, "Pedir Luva M: restam 6 caixas, e uma entrega leva 10 dias.");
    assert_eq!(t[0].2.as_deref(), Some("Gerencia"));
    assert_eq!(t[1].0, "Ver o dia de amanhã: 1 horário, às 14:00. Todos confirmaram.");
    assert_eq!(t[1].1, Some(c.pessoas[&Cargo::Profissional].id), "vai para quem atende");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_prova_mostra_o_passado_e_nao_grava_nada(dono: PgPool) {
    let b = banca(dono).await;
    // Às 14h de Brasília, para a conta não depender da hora em que o teste roda.
    let agora = OffsetDateTime::now_utc().replace_hour(17).unwrap();
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    // Quatro consultas em quatro dias, na semana passada, sem confirmar nenhuma: seriam oito mensagens.
    for d in 5..9 {
        marca(&b, nair, agora - Duration::days(d), "faltou").await;
    }
    let raul = gente(&b, "Raul Pimenta", Some("5511988886666")).await;
    marca(&b, raul, agora - Duration::days(20), "finalizado").await;
    let antes = b.foto(0).await;
    let v = certo(&b, "POST", "/regras/provar", json!({ "quando": "r_confirma", "dias": 30 })).await;
    assert_eq!(b.foto(0).await, antes, "a prova não grava");
    assert_eq!(
        conta(&b, "select count(*) from rotina_feitos").await
            + conta(&b, "select count(*) from auditoria where alvo = 'regra'").await,
        0
    );
    let x = &v["exageros"][0];
    assert_eq!(x["nome"], "Nair Coelho", "{v}");
    assert!(x["seriam"].as_i64().unwrap() >= 7, "sem freio: {x}");
    assert!(x["recebe"].as_i64().unwrap() <= 3, "com freio: {x}");
    assert_eq!(v["pessoas"], 2);
    assert!(v["segurou"].as_i64().unwrap() > 0 && v["gravou"] == json!(false));
    assert_eq!(v["fatos"][0], "4 pessoas faltaram no período. Todas teriam recebido o lembrete antes.");
    let soma: i64 = v["pontos"].as_array().unwrap().iter().map(|p| p["vai"].as_i64().unwrap()).sum();
    assert_eq!(soma, v["mensagens"].as_i64().unwrap(), "todo ponto tem gente atrás");
    // Abrir um dia mostra quem, a hora e o texto.
    let dia = v["maior_dia"]["dia"].clone();
    let d =
        certo(&b, "POST", "/regras/provar", json!({ "quando": "r_confirma", "dias": 30, "dia": dia })).await;
    let c = d["casos"].as_array().unwrap();
    assert!(!c.is_empty() && c.iter().all(|c| c["quando"].as_str().is_some()), "{d}");
    assert!(c.iter().any(|c| c["texto"].as_str().is_some_and(|t| t.contains("Nair"))), "{d}");
    for q in [
        "r_falta",
        "r_vaga",
        "r_retorno",
        "r_orcamento",
        "r_conta",
        "r_aniversario",
        "r_preparo",
        "r_resumo",
        "r_estoque",
    ] {
        for dias in [30, 90] {
            certo(&b, "POST", "/regras/provar", json!({ "quando": q, "dias": dias })).await;
        }
    }
    let (st, _) =
        b.pede(0, G, "POST", "/regras/provar", Some(json!({ "quando": "r_confirma", "dias": 400 }))).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_o_que_voltou_so_com_prova(dono: PgPool) {
    let b = banca(dono).await;
    let agora = OffsetDateTime::now_utc();
    let (nair, raul) = (
        gente(&b, "Nair Coelho", Some("5511988887777")).await,
        gente(&b, "Raul Pimenta", Some("5511988886666")).await,
    );
    let (x, y) = (marca(&b, nair, AMANHA, "marcado").await, marca(&b, raul, AMANHA, "marcado").await);
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    // Só a da Nair saiu de verdade. O Raul confirmou também, mas a mensagem dele ainda estava na fila.
    sqlx::query("update mensagens set situacao = 'enviada', enviada_em = $2 where paciente_id = $1")
        .bind(nair)
        .bind(TARDE + Duration::minutes(5))
        .execute(&b.dono)
        .await
        .unwrap();
    anota(&b, x, "confirmado", "confirmou", TARDE + Duration::hours(1)).await;
    anota(&b, y, "confirmado", "confirmou", TARDE + Duration::hours(1)).await;
    let v = certo(&b, "GET", "/regras/feitos", Value::Null).await;
    let i = &v["itens"][0];
    assert_eq!(
        (&i["voltaram"], &i["voltou"], &i["sairam"], &i["esperam"]),
        (&json!(1), &json!("confirmou"), &json!(1), &json!(1)),
        "{v}"
    );
    let casos = i["casos"].as_array().unwrap();
    let com: Vec<_> = casos.iter().filter(|c| !c["voltou_em"].is_null()).collect();
    assert_eq!((com.len(), &com[0]["nome"]), (1, &json!("Nair Coelho")), "o caso está atrás do número");
    assert_eq!(
        i["frase"],
        "1 mensagem saiu para pacientes. 1 mensagem espera o seu sim. 1 confirmou depois da mensagem."
    );
    let p = certo(&b, "GET", "/painel", Value::Null).await;
    assert!(p["rotinas"]["texto"].as_str().unwrap().contains("1 mensagem saiu"), "{}", p["rotinas"]);
    assert!(b.pede(0, Cargo::Recepcao, "GET", "/painel", None).await.1["rotinas"].is_null());

    // Desfaz o que ainda dá, e diz que o resto já foi.
    let ids: Vec<&Value> = casos.iter().map(|c| &c["id"]).collect();
    let r = b.vai_e_volta(G, "POST", "/regras/feitos/desfazer", json!({ "ids": ids })).await.0;
    assert_eq!(r, json!({ "desfeitos": 1, "ja_tinham_ido": 1 }));
    let ja = com[0]["id"].clone();
    let (st, e) = b.pede(0, G, "POST", "/regras/feitos/desfazer", Some(json!({ "ids": [ja] }))).await;
    assert_eq!((st, e["erro"]["codigo"].as_str()), (S::CONFLICT, Some("ja_saiu")));
    let _ = agora;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn regra_com_passos_vai_e_volta(dono: PgPool) {
    let b = banca(dono).await;
    let nova = |q: &str| json!({ "id": novo_id(), "quando": q, "acao": "rotina", "nivel": "prepara" });
    b.vai_e_volta(G, "POST", "/regras", nova("r_confirma")).await;
    let r = certo(&b, "POST", "/regras", nova("r_confirma")).await;
    assert_eq!((r["passos"].as_array().unwrap().len(), &r["cumpre"]), (3, &json!(true)));
    let rota = format!("/regras/{}", r["id"].as_str().unwrap());
    // Tirar um passo e pôr outro: cada um guarda o seu número.
    let mut passos = r["passos"].clone();
    passos.as_array_mut().unwrap().remove(1);
    passos
        .as_array_mut()
        .unwrap()
        .push(json!({ "dias": -2, "hora": 600, "fazer": "mensagem", "texto": "Oi, {nome}. Até {dia}." }));
    let v =
        b.vai_e_volta(G, "PATCH", &rota, json!({ "versao": 1, "passos": passos, "nivel": "mostra" })).await.0;
    assert_eq!(
        v["passos"].as_array().unwrap().iter().map(|p| p["n"].as_i64().unwrap()).collect::<Vec<_>>(),
        [3, 0, 2]
    );
    let versao = certo(&b, "GET", "/regras", Value::Null).await["itens"][0]["versao"].clone();
    b.vai_e_volta(G, "PATCH", &rota, json!({ "versao": versao, "ligada": false })).await;

    let nao = async |corpo: Value, codigo: &str| {
        let (st, v) = b.pede(0, G, "POST", "/regras", Some(corpo)).await;
        assert!(st.is_client_error() && v["erro"]["codigo"] == codigo, "{st} {v}");
    };
    nao(nova("r_confirma"), "ja_ha_uma").await;
    nao(nova("r_inventada"), "regra_desconhecida").await;
    nao(
        json!({ "quando": "r_falta", "acao": "rotina", "passos": [{ "min": -60, "fazer": "mensagem" }] }),
        "passo_nao_serve",
    )
    .await;
    nao(json!({ "quando": "r_falta", "acao": "rotina", "passos": [{ "min": 60, "fazer": "mensagem", "texto": "Oi {fulano}" }] }), "lacuna").await;

    // Já agiu: criar não se desfaz mais, e a barra diz o que fazer.
    let passo: Uuid =
        sqlx::query_scalar("select id from passos where clinica_id = $1 order by id limit 1 offset 1")
            .bind(b.casas[0].id)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    marca(&b, nair, AMANHA, "marcado").await;
    corre(&b, TARDE).await;
    let _ = passo;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_configura_e_so_a_propria_casa(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    marca(&b, nair, AMANHA, "marcado").await;
    let r = liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    let feito: Uuid = sqlx::query_scalar("select id from rotina_feitos").fetch_one(&b.dono).await.unwrap();
    let pedidos = [
        ("POST", "/regras/entender", json!({ "texto": "avise quem não confirmou" })),
        ("POST", "/regras/provar", json!({ "quando": "r_confirma", "dias": 30 })),
        ("GET", "/regras/feitos", Value::Null),
        ("POST", "/regras/feitos/desfazer", json!({ "ids": [feito] })),
    ];
    for (m, rota, corpo) in &pedidos {
        for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
            let (st, _) = b.pede(0, c, m, rota, (!corpo.is_null()).then(|| corpo.clone())).await;
            assert_eq!(st, S::FORBIDDEN, "{c:?} {rota}");
        }
    }
    // A vizinha não vê, não prova com dado daqui e não desfaz.
    let (_, v) = b.pede(1, G, "GET", "/regras/feitos", None).await;
    assert_eq!(v["itens"], json!([]));
    let (_, v) =
        b.pede(1, G, "POST", "/regras/provar", Some(json!({ "quando": "r_confirma", "dias": 30 }))).await;
    assert_eq!((&v["mensagens"], &v["casos"]), (&json!(0), &json!([])));
    let (st, _) = b.pede(1, G, "POST", "/regras/feitos/desfazer", Some(json!({ "ids": [feito] }))).await;
    assert_eq!(st, S::NOT_FOUND);
    let (st, _) = b
        .pede(
            1,
            G,
            "PATCH",
            &format!("/regras/{}", r["id"].as_str().unwrap()),
            Some(json!({ "versao": 1, "ligada": false })),
        )
        .await;
    assert_eq!(st, S::NOT_FOUND);
    let (st, _) = b
        .pede(
            1,
            G,
            "POST",
            "/regras/provar",
            Some(json!({ "quando": "r_confirma", "dias": 30, "profissional_id": b.casas[0].profissional })),
        )
        .await;
    assert_eq!(st, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn entende_a_frase_e_desenha_a_regra(dono: PgPool) {
    let b = banca(dono).await;
    let le = async |t: &str| certo(&b, "POST", "/regras/entender", json!({ "texto": t })).await;
    let v = le("avise quem não confirmou até as 16h do dia anterior").await;
    assert_eq!(
        (&v["entendi"], &v["quando"], &v["nivel"]),
        (&json!(true), &json!("r_confirma"), &json!("prepara"))
    );
    assert_eq!(v["passos"], json!([{ "n": 0, "dias": -1, "hora": 960, "fazer": "mensagem" }]));
    assert_eq!(
        v["frase"],
        "Quando o paciente não confirmou a consulta, mensagem para o paciente no dia anterior, às 16h. Deixa pronta e espera o sim."
    );
    // O que ele entendeu entra direto no criar e no provar.
    let corpo =
        json!({ "quando": v["quando"], "acao": "rotina", "passos": v["passos"], "nivel": v["nivel"] });
    certo(&b, "POST", "/regras", corpo).await;

    let v = le("cobre sozinha a conta em aberto").await;
    assert_eq!((&v["quando"], &v["nivel"]), (&json!("r_conta"), &json!("prepara")));
    assert_eq!(v["faltou"][0], "É dinheiro. A Silvea escreve, e alguém da equipe manda.");
    let v = le("quando esperar mais de 25 minutos, avise quem atende").await;
    assert_eq!((&v["tipo"], &v["quando"], &v["limite"]), (&json!("regra"), &json!("espera"), &json!(25)));
    let v = le("toque um samba").await;
    assert_eq!((&v["entendi"], &v["sobrou"]), (&json!(false), &json!(["toque", "samba"])));

    // As palavras mudam com a profissão, e o que é de outra não aparece.
    b.atende(&["veterinaria"]).await;
    let v = le("avise quem não confirmou na véspera às 16h").await;
    assert!(
        v["frase"].as_str().unwrap().contains("o animal não confirmou a consulta, mensagem para o tutor"),
        "{v}"
    );
    b.atende(&["psicologia"]).await;
    let l = certo(&b, "GET", "/regras", Value::Null).await;
    assert_eq!(l["rotinas"]["voz"]["ato"], "sessão");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_na_hora_em_que_costuma_responder(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    let raul = gente(&b, "Raul Pimenta", Some("5511988886666")).await;
    marca(&b, nair, AMANHA, "marcado").await;
    marca(&b, raul, AMANHA + Duration::hours(1), "marcado").await;
    // A Nair responde perto das 9h25, em três dias. O Raul respondeu três vezes seguidas, num dia só: não é costume.
    for (fone, i, quando) in [
        ("5511988887777", 1, datetime!(2030-06-03 9:20 -3)),
        ("5511988887777", 2, datetime!(2030-06-05 9:25 -3)),
        ("5511988887777", 3, datetime!(2030-06-07 11:00 -3)),
        ("5511988886666", 4, datetime!(2030-06-07 9:00 -3)),
        ("5511988886666", 5, datetime!(2030-06-07 9:01 -3)),
        ("5511988886666", 6, datetime!(2030-06-07 9:02 -3)),
    ] {
        sqlx::query("insert into mensagens_recebidas (clinica_id, id, fora_id, telefone, texto, quando) values ($1, $2, $3, $4, 'Oi', $5)")
            .bind(b.casas[0].id)
            .bind(novo_id())
            .bind(format!("fora-{i}"))
            .bind(fone)
            .bind(quando)
            .execute(&b.dono)
            .await
            .unwrap();
    }
    liga(&b, "r_confirma", "prepara").await;
    let nove_e_meia = datetime!(2030-06-11 9:30 -3);
    assert_eq!(corre(&b, nove_e_meia).await, 0, "o módulo nasce desligado");
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'hora_do_lembrete', 'ligado')",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    assert_eq!(corre(&b, nove_e_meia).await, 1, "só a Nair, na hora dela");
    assert_eq!(corre(&b, TARDE).await, 1, "o Raul, na hora que a clínica escreveu");
}

/// Uma clínica com um horário de amanhã às 14h, a rotina da vaga ligada e quem espera, na ordem, com o aviso de cada um.
async fn com_espera(b: &Banca, nomes: &[(&str, Option<i32>)]) -> (Uuid, Vec<Uuid>) {
    let c = &b.casas[0];
    let dela = gente(b, "Quem Desmarcou", Some("5511988880000")).await;
    let x = marca(b, dela, AMANHA, "marcado").await;
    let mut gentes = vec![];
    for (i, (nome, aviso)) in nomes.iter().enumerate() {
        let p = gente(b, nome, Some(&format!("551198888111{i}"))).await;
        espera(b, p, 100 - i32::try_from(i).unwrap(), *aviso).await;
        gentes.push(p);
    }
    assert_eq!(c.id, b.casas[0].id);
    liga(b, "r_vaga", "prepara").await;
    (x, gentes)
}

async fn espera(b: &Banca, paciente: Uuid, ha: i32, aviso: Option<i32>) {
    sqlx::query(
        "insert into espera (clinica_id, id, paciente_id, tipo_id, criado_em, aviso_min) \
                 values ($1, $2, $3, $1, now() - make_interval(mins => $4), $5)",
    )
    .bind(b.casas[0].id)
    .bind(novo_id())
    .bind(paciente)
    .bind(ha)
    .bind(aviso)
    .execute(&b.dono)
    .await
    .unwrap();
}

async fn chamados(b: &Banca) -> Vec<String> {
    sqlx::query_scalar(
        "select p.nome from mensagens m join pacientes p on p.id = m.paciente_id order by m.criada_em",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap()
}

/// Quem desmarca pelo WhatsApp ou pela ligação solta o horário do mesmo jeito que a recepção.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_de_quem_desmarcou_pela_resposta_tambem_e_oferecida(dono: PgPool) {
    let b = banca(dono).await;
    let (x, _) = com_espera(&b, &[("Ana Prado", None)]).await;
    anota(&b, x, "cancelado", "cancelou_pela_resposta", TARDE).await;
    corre(&b, TARDE + Duration::minutes(6)).await;
    assert_eq!(chamados(&b).await, ["Ana Prado"]);
}

/// A série desmarcada de uma vez deixa um registro só, no nome dela. O que está perto é oferecido, o que está longe não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_da_serie_desmarcada_tambem_e_oferecida(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let (x, _) = com_espera(&b, &[("Ana Prado", None), ("Beto Reis", None)]).await;
    let dono: Uuid = sqlx::query_scalar("select paciente_id from compromissos where id = $1")
        .bind(x)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let longe = marca(&b, dono, AMANHA + Duration::days(28), "marcado").await;
    let serie = novo_id();
    sqlx::query(
        "insert into series (clinica_id, id, paciente_id, total, criado_por) values ($1, $2, $3, 2, $4)",
    )
    .bind(c.id)
    .bind(serie)
    .bind(dono)
    .bind(c.pessoas[&G].id)
    .execute(&b.dono)
    .await
    .unwrap();
    for (n, id) in [(1_i16, x), (2, longe)] {
        sqlx::query(
            "update compromissos set serie_id = $2, serie_n = $3, situacao = 'cancelado' where id = $1",
        )
        .bind(id)
        .bind(serie)
        .bind(n)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    sqlx::query("update compromissos set cancelado_em = $1").bind(TARDE).execute(&b.dono).await.unwrap();
    sqlx::query("insert into auditoria (clinica_id, id, acao, alvo, alvo_id, quando) values ($1, $2, 'cancelou', 'serie', $3, $4)")
        .bind(c.id).bind(novo_id()).bind(serie).bind(TARDE).execute(&b.dono).await.unwrap();
    corre(&b, TARDE + Duration::minutes(6)).await;
    assert_eq!(chamados(&b).await, ["Ana Prado"], "uma pessoa, para o horário de amanhã");
}

/// Quem atende ficou doente: a recepção bloqueou o dia e desmarcou. Ninguém é convidado para um horário fechado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_em_hora_bloqueada_nao_e_oferecida(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let (x, _) = com_espera(&b, &[("Ana Prado", None), ("Beto Reis", None)]).await;
    anota(&b, x, "cancelado", "cancelou", TARDE).await;
    corre(&b, TARDE + Duration::minutes(6)).await;
    assert_eq!(conta(&b, PRONTAS).await, 1);
    sqlx::query(
        "insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por) \
                 values ($1, $2, $3, $4, 'Feriado', true, $5)",
    )
    .bind(c.id)
    .bind(novo_id())
    .bind(AMANHA - Duration::hours(14))
    .bind(AMANHA + Duration::hours(10))
    .bind(c.pessoas[&G].id)
    .execute(&b.dono)
    .await
    .unwrap();
    corre(&b, TARDE + Duration::minutes(70)).await;
    assert_eq!((conta(&b, TODAS).await, conta(&b, PRONTAS).await), (1, 0), "e o convite parado sai da fila");
}

/// A mesma pessoa espera em duas linhas, com quem atende e com qualquer um: é um convite só, e a vez passa adiante.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_nao_chama_a_mesma_pessoa_duas_vezes(dono: PgPool) {
    let b = banca(dono).await;
    let (x, g) = com_espera(&b, &[("Ana Prado", None), ("Beto Reis", None)]).await;
    espera(&b, g[0], 101, Some(30)).await;
    anota(&b, x, "cancelado", "cancelou", TARDE).await;
    corre(&b, TARDE + Duration::minutes(6)).await;
    corre(&b, TARDE + Duration::minutes(70)).await;
    corre(&b, TARDE + Duration::minutes(130)).await;
    assert_eq!(chamados(&b).await, ["Ana Prado", "Beto Reis"]);
}

/// O aviso conta de quando a pessoa é chamada, não de quando o horário abriu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vaga_nao_chama_em_cima_da_hora_quem_pediu_aviso(dono: PgPool) {
    let b = banca(dono).await;
    let (x, _) = com_espera(&b, &[("Ana Prado", None), ("Beto Reis", Some(180))]).await;
    // Abriu às 10h45 para as 14h: há 195 minutos. Quando chega a vez do Beto, faltam 130.
    let abriu = AMANHA - Duration::minutes(195);
    anota(&b, x, "cancelado", "cancelou", abriu).await;
    corre(&b, abriu + Duration::minutes(6)).await;
    corre(&b, abriu + Duration::minutes(65)).await;
    assert_eq!(chamados(&b).await, ["Ana Prado"]);
}

/// O que a recepção pede à mão e o que a rotina pede são a mesma pergunta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_rotina_nao_pede_o_sim_que_a_recepcao_acabou_de_pedir(dono: PgPool) {
    let b = banca(dono).await;
    let mut horario = vec![];
    for (i, nome) in ["Nair Coelho", "Raul Pimenta", "Ana Prado", "Beto Reis"].iter().enumerate() {
        let p = gente(&b, nome, Some(&format!("551198888111{i}"))).await;
        horario.push(marca(&b, p, AMANHA, "marcado").await);
    }
    let pede = async |c: Uuid, por: &str, resposta: Option<&str>, quando: OffsetDateTime| {
        sqlx::query(
            "insert into pedidos_confirmacao (clinica_id, id, compromisso_id, paciente_id, inicio, por, resposta, quando) \
             select clinica_id, $2, id, paciente_id, inicio, $3, $4, $5 from compromissos where id = $1",
        )
        .bind(c)
        .bind(novo_id())
        .bind(por)
        .bind(resposta)
        .bind(quando)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    let antes = TARDE - Duration::minutes(30);
    pede(horario[0], "mensagem", None, antes).await;
    pede(horario[1], "ligacao", Some("nao_atendeu"), antes).await;
    pede(horario[2], "ligacao", Some("vai_ver"), antes).await;
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    assert_eq!(chamados(&b).await.len(), 2, "{:?}", chamados(&b).await);
    let vezes = async |nome: &str| chamados(&b).await.iter().filter(|n| *n == nome).count();
    assert_eq!(
        (vezes("Raul Pimenta").await, vezes("Beto Reis").await),
        (1, 1),
        "quem não atendeu ainda não foi perguntado"
    );
    // A mensagem do Beto espera o sim da gerência, e a recepção liga antes: a escrita sai da fila.
    pede(horario[3], "ligacao", None, TARDE + Duration::minutes(20)).await;
    corre(&b, TARDE + Duration::minutes(30)).await;
    assert_eq!(conta(&b, PRONTAS).await, 1);
    // No dia seguinte a segunda pergunta sai para quem ainda deve o sim, e não para quem disse que vai ver.
    corre(&b, datetime!(2030-06-12 11:01 -3)).await;
    assert_eq!((vezes("Nair Coelho").await, vezes("Ana Prado").await, vezes("Beto Reis").await), (1, 0, 2));
}

/// A mensagem que a recepção já mandou pela fila também é o pedido, e só vale para o horário dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_rotina_ve_a_mensagem_que_a_recepcao_mandou(dono: PgPool) {
    let b = banca(dono).await;
    for (nome, tel, mandou) in
        [("Nair Coelho", "5511988881111", true), ("Raul Pimenta", "5511988881112", false)]
    {
        let p = gente(&b, nome, Some(tel)).await;
        let c = marca(&b, p, AMANHA, "marcado").await;
        sqlx::query(
            "insert into mensagens (clinica_id, id, paciente_id, texto, situacao, assunto, assunto_id, criada_em, enviada_em) \
             values ($1, $2, $3, 'Você vem?', 'enviada', 'confirmacao', $4, $5, $5)",
        )
        .bind(b.casas[0].id)
        .bind(novo_id())
        .bind(p)
        // A do Raul é de outra consulta dele.
        .bind(if mandou { c } else { novo_id() })
        .bind(TARDE - Duration::minutes(30))
        .execute(&b.dono)
        .await
        .unwrap();
    }
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    let l: Vec<String> = sqlx::query_scalar(
        "select p.nome from mensagens m join pacientes p on p.id = m.paciente_id where m.situacao = 'pronta'",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(l, ["Raul Pimenta"]);
}

/// O sim que veio pela resposta do WhatsApp conta como volta da mensagem.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_sim_do_whatsapp_conta_como_volta(dono: PgPool) {
    let b = banca(dono).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    let x = marca(&b, nair, AMANHA, "marcado").await;
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    sqlx::query("update mensagens set situacao = 'enviada', enviada_em = $1")
        .bind(TARDE + Duration::minutes(5))
        .execute(&b.dono)
        .await
        .unwrap();
    anota(&b, x, "confirmado", "confirmou_pela_resposta", TARDE + Duration::hours(1)).await;
    let v = certo(&b, "GET", "/regras/feitos", Value::Null).await;
    assert_eq!(v["itens"][0]["voltaram"], 1, "{v}");
}

/// Duas ligadas para o mesmo assunto mandam a mesma mensagem duas vezes para a mesma pessoa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn duas_rotinas_iguais_nao_ligam_juntas(dono: PgPool) {
    let b = banca(dono).await;
    let nova = || json!({ "id": novo_id(), "quando": "r_confirma", "acao": "rotina", "nivel": "prepara" });
    // Os dois aparelhos já conferiram que não havia nenhuma, e ainda não gravaram.
    let mut porta = b.dono.begin().await.unwrap();
    sqlx::query("lock table regras in share mode").execute(&mut *porta).await.unwrap();
    let solta = async {
        for _ in 0..200 {
            let esperam: i64 = sqlx::query_scalar(
                "select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'",
            )
            .fetch_one(&b.dono)
            .await
            .unwrap();
            if esperam == 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        porta.commit().await.unwrap();
    };
    let pede = |v: Value| b.pede(0, G, "POST", "/regras", Some(v));
    let (um, dois, ()) = tokio::join!(pede(nova()), pede(nova()), solta);
    let (fez, nao) = if um.0 == S::CREATED { (um, dois) } else { (dois, um) };
    assert_eq!((fez.0, nao.0), (S::CREATED, S::CONFLICT), "{} {}", fez.1, nao.1);
    assert_eq!(nao.1["erro"]["codigo"], "ja_ha_uma");
}

/// Desligou, ligou outra no lugar, e quer desfazer o desligar: o lugar já tem dono.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn desfazer_nao_liga_duas_rotinas_iguais(dono: PgPool) {
    let b = banca(dono).await;
    let r = liga(&b, "r_confirma", "prepara").await;
    let rota = format!("/regras/{}", r["id"].as_str().unwrap());
    certo(&b, "PATCH", &rota, json!({ "versao": r["versao"], "ligada": false })).await;
    let passo = b.passo(0).await;
    liga(&b, "r_confirma", "prepara").await;
    let (_, v) = b.volta(0, G, passo, "desfazer").await;
    let ligadas: i64 =
        sqlx::query_scalar("select count(*) from regras where quando = 'r_confirma' and ligada")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!((ligadas, &v["pode"]), (1, &json!(false)), "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains("ocupado"), "{v}");
}

/// Conta as idas ao banco: o `sqlx` escreve uma linha de registro por comando.
#[derive(Clone, Default)]
struct Idas(Arc<AtomicUsize>);

impl tracing::Subscriber for Idas {
    fn enabled(&self, m: &tracing::Metadata<'_>) -> bool {
        m.target() == "sqlx::query"
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        // Conexão que nasce no meio da conta traz o preparo dela: não é ida da rotina.
        let mut preparo = false;
        e.record(&mut |c: &tracing::field::Field, v: &dyn std::fmt::Debug| {
            preparo |= c.name() == "summary" && format!("{v:?}").contains("set role");
        });
        if !preparo {
            self.0.fetch_add(1, Relaxed);
        }
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Uma volta: quantos passos deu e quantas idas ao banco custou.
async fn volta(b: &Banca, agora: OffsetDateTime) -> (usize, usize) {
    sqlx::query("update rotina_vez set proxima = '-infinity'").execute(&b.dono).await.unwrap();
    let idas = Idas::default();
    // Dois ouvintes vivos: com um só, o `tracing` pergunta ao teste que roda ao lado, que não ouve nada, e a conta dá zero.
    let _outro = tracing::Dispatch::new(idas.clone());
    let _conta = tracing::subscriber::set_default(idas.clone());
    let n = passa_rotinas(&b.app, agora).await.unwrap();
    (n, idas.0.load(Relaxed))
}

/// A volta de cinco em cinco minutos só lê o que vai usar. Sem caso eram 13 idas, com caso e nada a mandar eram 14.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn volta_sem_nada_na_hora_custa_pouco(dono: PgPool) {
    let b = banca(dono).await;
    liga(&b, "r_confirma", "prepara").await;
    corre(&b, TARDE).await;
    let sem_caso = volta(&b, TARDE).await;
    let nair = gente(&b, "Nair Coelho", Some("5511988887777")).await;
    marca(&b, nair, AMANHA, "marcado").await;
    let cedo = volta(&b, TARDE - Duration::hours(2)).await;
    let noite = volta(&b, TARDE + Duration::hours(6)).await;
    let manda = volta(&b, TARDE).await;
    let feita = volta(&b, TARDE + Duration::minutes(5)).await;
    assert_eq!((sem_caso, cedo, noite, manda, feita), ((0, 9), (0, 12), (0, 12), (1, 17), (0, 12)));
    // A consulta foi para longe e não há mais caso nenhum: o que esperava o sim ainda sai da fila.
    sqlx::query(
        "update compromissos set inicio = inicio + interval '90 days', fim = fim + interval '90 days'",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    volta(&b, TARDE + Duration::minutes(10)).await;
    assert_eq!(conta(&b, PRONTAS).await, 0, "o horário mudou");

    for q in ["r_falta", "r_vaga", "r_orcamento", "r_conta", "r_aniversario", "r_preparo", "r_retorno"] {
        liga(&b, q, "prepara").await;
    }
    assert_eq!(volta(&b, TARDE + Duration::minutes(15)).await, (0, 46), "com oito rotinas eram 76");
}
