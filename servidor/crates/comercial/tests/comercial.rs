//! Do primeiro contato ao plano, pelo caminho de verdade. O que se desfaz volta ao que era.
#![allow(clippy::unwrap_used, clippy::panic)]

use apoio::{Banca, PIN};
use axum::http::StatusCode;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const RECEPCAO: Cargo = Cargo::Recepcao;
const GERENCIA: Cargo = Cargo::Gerencia;

async fn cena(dono: PgPool) -> Banca {
    let b = Banca::nova(dono, comercial::rotas()).await;
    for c in &b.casas {
        for m in ["novos_contatos", "campanhas", "planos"] {
            sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, $2, 'ligado')")
                .bind(c.id)
                .bind(m)
                .execute(&b.dono)
                .await
                .unwrap();
        }
    }
    b
}

async fn certo(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Option<Value>) -> Value {
    let (status, r) = b.pede(0, c, metodo, rota, corpo).await;
    assert!(status.is_success(), "{metodo} {rota}: {status} {r}");
    r
}

async fn nega(b: &Banca, c: Cargo, metodo: &str, rota: &str, corpo: Option<Value>) -> String {
    let (status, r) = b.pede(0, c, metodo, rota, corpo).await;
    assert!(status.is_client_error(), "{metodo} {rota} passou: {status} {r}");
    r["erro"]["codigo"].as_str().unwrap().to_owned()
}

async fn sql(b: &Banca, q: &'static str, ids: &[Uuid]) {
    let mut q = sqlx::query(q);
    for i in ids {
        q = q.bind(i);
    }
    q.execute(&b.dono).await.unwrap();
}

/// Dinheiro que entrou, e quanto dele voltou para a pessoa.
async fn entrou(b: &Banca, valor: i64, voltou: i64) -> Uuid {
    let (c, id) = (&b.casas[0], novo_id());
    sqlx::query(
        "with a as (insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
                                             paciente_id, criado_por) \
                    select $1, $2, 'entrada', 'confirmado', 'Consulta', $5, 'pix', d, d, now(), $4, $3, $4 \
                    from (select (now() at time zone 'America/Sao_Paulo')::date as d) h) \
         insert into lancamentos (clinica_id, id, tipo, situacao, descricao, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
                                  paciente_id, criado_por, estorno_de) \
         select $1, gen_random_uuid(), 'saida', 'confirmado', 'Devolução', $6, 'pix', d, d, now(), $4, $3, $4, $2 \
         from (select (now() at time zone 'America/Sao_Paulo')::date as d) h where $6 > 0",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(c.pessoas[&GERENCIA].id)
    .bind(valor)
    .bind(voltou)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

/// Um compromisso amanhã com quem atende na casa 0.
async fn marca(b: &Banca, paciente: Uuid) -> Uuid {
    let (c, tipo, id) = (&b.casas[0], novo_id(), novo_id());
    sql(b, "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta ' || $2, 30)", &[c.id, tipo]).await;
    sql(
        b,
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
         values ($1, $2, $3, $4, $5, now() + interval '1 day', now() + interval '1 day 30 minutes', $6)",
        &[c.id, id, paciente, c.profissional, tipo, c.pessoas[&RECEPCAO].id],
    )
    .await;
    id
}

fn coluna<'a>(q: &'a Value, passo: &str) -> &'a Value {
    q["colunas"].as_array().unwrap().iter().find(|c| c["passo"] == passo).unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cartao_anda_com_a_agenda_e_volta_quando_desfaz(dono: PgPool) {
    let b = cena(dono).await;
    let ficha = json!({ "nome": "Célia Prado", "telefone": "(11) 98888-7777", "interesse": "Consulta", "valor": 35000 });
    let c = certo(&b, RECEPCAO, "POST", "/contatos", Some(ficha)).await;
    let rota = format!("/contatos/{}", c["id"].as_str().unwrap());
    assert_eq!((c["passo"].as_str(), c["telefone"].as_str()), (Some("novo"), Some("11988887777")));

    // Ligar já conta como conversa.
    let c = certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/passos"),
        Some(json!({ "versao": 1, "tipo": "ligacao", "texto": "Pediu preço" })),
    )
    .await;
    assert_eq!(c["passo"], "conversa");
    assert_eq!(
        nega(&b, RECEPCAO, "POST", &format!("{rota}/etapa"), Some(json!({ "versao": 2, "etapa": "marcou" })))
            .await,
        "etapa_da_agenda"
    );

    let c = certo(&b, RECEPCAO, "POST", &format!("{rota}/paciente"), Some(json!({ "versao": 2 }))).await;
    let paciente: Uuid = c["paciente"]["id"].as_str().unwrap().parse().unwrap();
    let compromisso = marca(&b, paciente).await;
    let q = certo(&b, RECEPCAO, "GET", "/contatos/quadro", None).await;
    assert_eq!(
        (&coluna(&q, "marcou")["quantos"], &coluna(&q, "marcou")["valor"]),
        (&json!(1), &json!(35000))
    );

    let id = [b.casas[0].id, compromisso];
    sql(
        &b,
        "update compromissos set situacao = 'chegou', chegou_em = now() where clinica_id = $1 and id = $2",
        &id,
    )
    .await;
    assert_eq!(certo(&b, RECEPCAO, "GET", &rota, None).await["contato"]["passo"], "veio");
    // A recepção desfez a chegada, depois cancelou: o cartão volta um passo de cada vez, sem ninguém mexer nele.
    sql(
        &b,
        "update compromissos set situacao = 'marcado', chegou_em = null where clinica_id = $1 and id = $2",
        &id,
    )
    .await;
    assert_eq!(certo(&b, RECEPCAO, "GET", &rota, None).await["contato"]["passo"], "marcou");
    sql(
        &b,
        "update compromissos set situacao = 'cancelado', motivo = 'teste' where clinica_id = $1 and id = $2",
        &id,
    )
    .await;
    assert_eq!(certo(&b, RECEPCAO, "GET", &rota, None).await["contato"]["passo"], "conversa");

    // Desistiu, voltou atrás, e soltou da ficha.
    assert_eq!(
        nega(
            &b,
            RECEPCAO,
            "POST",
            &format!("{rota}/etapa"),
            Some(json!({ "versao": 3, "etapa": "perdido" }))
        )
        .await,
        "falta_texto"
    );
    let c = certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/etapa"),
        Some(json!({ "versao": 3, "etapa": "perdido", "motivo": "Achou caro" })),
    )
    .await;
    assert_eq!(c["passo"], "perdido");
    let c = certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/etapa"),
        Some(json!({ "versao": 4, "etapa": "conversa" })),
    )
    .await;
    assert_eq!((&c["passo"], &c["motivo"]), (&json!("conversa"), &Value::Null));
    let c = certo(&b, RECEPCAO, "POST", &format!("{rota}/soltar"), Some(json!({ "versao": 5 }))).await;
    assert_eq!(c["paciente"], Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn telefone_repetido_aparece_e_apagar_leva_tudo(dono: PgPool) {
    let b = cena(dono).await;
    let c = certo(
        &b,
        RECEPCAO,
        "POST",
        "/contatos",
        Some(json!({ "nome": "Célia Prado", "telefone": "5511988887777" })),
    )
    .await;
    sql(
        &b,
        "update pacientes set telefone = '(11) 98888-7777' where clinica_id = $1 and id = $2",
        &[b.casas[0].id, b.casas[0].paciente],
    )
    .await;
    let r = certo(&b, RECEPCAO, "GET", "/contatos/parecidos?telefone=11%2098888-7777", None).await;
    assert_eq!((&r["contatos"][0]["id"], &r["pacientes"][0]["nome"]), (&c["id"], &json!("Nair Coelho")));

    let rota = format!("/contatos/{}", c["id"].as_str().unwrap());
    certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/passos"),
        Some(json!({ "versao": 1, "tipo": "anotacao", "texto": "Mora perto" })),
    )
    .await;
    let errado = json!({ "versao": 2, "pin": "0000", "motivo": "Pediu para sair" });
    b.pede(0, RECEPCAO, "POST", &format!("{rota}/apagar"), Some(errado))
        .await
        .0
        .is_client_error()
        .then_some(())
        .unwrap();
    certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/apagar"),
        Some(json!({ "versao": 2, "pin": PIN, "motivo": "Pediu para sair" })),
    )
    .await;
    assert_eq!(b.pede(0, RECEPCAO, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    let sobrou: i64 = sqlx::query_scalar(
        "select (select count(*) from contato_passos) + (select count(*) from contatos where telefone is not null or nome like 'Célia%')",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(sobrou, 0);
}

/// O DDD 55 é de verdade: só o primeiro 55 é do país.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn telefone_de_ddd_55_tambem_aparece(dono: PgPool) {
    let b = cena(dono).await;
    let c = json!({ "nome": "Rui Prado", "telefone": "5555999998888" });
    let c = certo(&b, RECEPCAO, "POST", "/contatos", Some(c)).await;
    assert_eq!(c["telefone"], "55999998888");
    for busca in ["5555999998888", "55999998888", "055%2099999-8888"] {
        let r = certo(&b, RECEPCAO, "GET", &format!("/contatos/parecidos?telefone={busca}"), None).await;
        assert_eq!(r["contatos"][0]["id"], c["id"], "{busca}: {r}");
    }
}

/// Quem cuidava do contato saiu da clínica: a ficha continua mudando, e só não dá para passar para quem já saiu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn contato_de_quem_saiu_da_clinica_ainda_muda(dono: PgPool) {
    let b = cena(dono).await;
    let quem = b.casas[0].pessoas[&RECEPCAO].id;
    let ficha = |nome: &str, versao: i32| json!({ "nome": nome, "versao": versao, "responsavel": quem });
    let c = certo(&b, GERENCIA, "POST", "/contatos", Some(ficha("Célia Prado", 1))).await;
    let outro = certo(&b, GERENCIA, "POST", "/contatos", Some(json!({ "nome": "Rui Prado" }))).await;
    sql(&b, "update usuarios set ativo = false where clinica_id = $1 and id = $2", &[b.casas[0].id, quem])
        .await;
    let rota = |c: &Value| format!("/contatos/{}", c["id"].as_str().unwrap());
    let r = certo(&b, GERENCIA, "PUT", &rota(&c), Some(ficha("Célia Prado Reis", 1))).await;
    assert_eq!(r["nome"], "Célia Prado Reis");
    assert!(!nega(&b, GERENCIA, "PUT", &rota(&outro), Some(ficha("Rui Prado", 1))).await.is_empty());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn origem_mostra_quanto_custou_cada_pessoa(dono: PgPool) {
    let b = cena(dono).await;
    let origem = novo_id();
    certo(&b, GERENCIA, "PUT", &format!("/origens/{origem}"), Some(json!({ "nome": "Instagram" }))).await;
    assert_eq!(
        nega(&b, GERENCIA, "PUT", &format!("/origens/{}", novo_id()), Some(json!({ "nome": "INSTAGRAM" })))
            .await,
        "nome_repetido"
    );
    let hoje: time::Date = sqlx::query_scalar("select (now() at time zone 'America/Sao_Paulo')::date")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let mes = format!("{}-{:02}", hoje.year(), u8::from(hoje.month()));
    let vazio = certo(&b, GERENCIA, "GET", &format!("/origens/{origem}/gastos/{mes}"), None).await;
    assert!(vazio.is_null());
    certo(&b, GERENCIA, "PUT", &format!("/origens/{origem}/gastos/{mes}"), Some(json!({ "valor": 20000 })))
        .await;
    assert_eq!(
        nega(&b, GERENCIA, "PUT", &format!("/origens/{origem}/gastos/{mes}"), Some(json!({ "valor": 1 })))
            .await,
        "versao_antiga"
    );
    for i in 0..2 {
        let c = certo(
            &b,
            RECEPCAO,
            "POST",
            "/contatos",
            Some(json!({ "nome": format!("Pessoa {i}"), "origem_id": origem })),
        )
        .await;
        if i == 0 {
            let p = json!({ "versao": 1, "paciente_id": b.casas[0].paciente });
            certo(
                &b,
                RECEPCAO,
                "POST",
                &format!("/contatos/{}/paciente", c["id"].as_str().unwrap()),
                Some(p),
            )
            .await;
        }
    }
    let k = marca(&b, b.casas[0].paciente).await;
    sql(
        &b,
        "update compromissos set situacao = 'finalizado' where clinica_id = $1 and id = $2",
        &[b.casas[0].id, k],
    )
    .await;
    entrou(&b, 30000, 10000).await;
    let r = certo(&b, GERENCIA, "GET", &format!("/origens/resultado?de={mes}-01&ate={hoje}"), None).await;
    let l = &r["itens"][0];
    assert_eq!(l["recebido"], 20000, "o que voltou para a pessoa não é recebido");
    assert_eq!(
        (&l["contatos"], &l["vieram"], &l["gasto"], &l["custo_por_pessoa"]),
        (&json!(2), &json!(1), &json!(20000), &json!(20000))
    );
    // A recepção vê o caminho das pessoas, sem o dinheiro.
    let r = certo(&b, RECEPCAO, "GET", &format!("/origens/resultado?de={mes}-01&ate={hoje}"), None).await;
    let l = &r["itens"][0];
    assert_eq!((&l["vieram"], &l["gasto"], &l["recebido"]), (&json!(1), &Value::Null, &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn campanha_so_vai_para_quem_disse_sim_e_se_recolhe(dono: PgPool) {
    let b = cena(dono).await;
    let c = &b.casas[0];
    // Nasceram há 32 anos: de 29 de fevereiro se volta a outro 29 de fevereiro.
    // Quatro aniversariantes: um disse sim, um disse sim e depois não, um nunca respondeu, um disse sim e não tem telefone.
    for (nome, telefone, respostas) in [
        ("Ana Maria Reis", Some("11911112222"), &[true][..]),
        ("Beto Lima", Some("11922223333"), &[true, false]),
        ("Caio Dias", Some("11933334444"), &[]),
        ("Duda Melo", None, &[true]),
    ] {
        let id = novo_id();
        sqlx::query("insert into pacientes (clinica_id, id, nome, telefone, nascimento) values ($1, $2, $3, $4, (now() at time zone 'America/Sao_Paulo')::date - interval '32 years')")
            .bind(c.id).bind(id).bind(nome).bind(telefone).execute(&b.dono).await.unwrap();
        for (i, r) in (0i32..).zip(respostas) {
            sqlx::query("insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem, quando) values ($1, $2, $3, 'campanhas', $4, 'no balcão', now() - make_interval(mins => 10 - $5))")
                .bind(c.id).bind(novo_id()).bind(id).bind(r).bind(i).execute(&b.dono).await.unwrap();
        }
    }
    let id = novo_id();
    let rota = format!("/campanhas/{id}");
    let mut k = json!({ "nome": "Parabéns", "publico": "aniversario", "dias": 7, "texto": "Oi, {nome}! Feliz aniversário, da {clinica}." });
    k["texto"] = json!("Oi, {doenca}, venha nos ver");
    assert_eq!(nega(&b, RECEPCAO, "PUT", &rota, Some(k.clone())).await, "chave_desconhecida");
    k["texto"] = json!("Oi, {nome}! Feliz aniversário, da {clinica}.");
    certo(&b, RECEPCAO, "PUT", &rota, Some(k.clone())).await;
    let p = certo(&b, RECEPCAO, "GET", &format!("{rota}/previa"), None).await;
    assert_eq!(
        (&p["publico"], &p["sem_permissao"], &p["sem_telefone"], &p["vao_receber"]),
        (&json!(4), &json!(2), &json!(1), &json!(1))
    );

    let r = certo(&b, RECEPCAO, "POST", &format!("{rota}/preparar"), Some(json!({ "versao": 1 }))).await;
    assert_eq!((&r["situacao"], &r["na_fila"]), (&json!("preparada"), &json!(1)));
    let texto: String = sqlx::query_scalar("select texto from mensagens where assunto = 'campanha'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(texto, "Oi, Ana! Feliz aniversário, da lumiar.\n\nPara não receber mais, responda SAIR.");

    let r = certo(&b, RECEPCAO, "POST", &format!("{rota}/recolher"), Some(json!({ "versao": 2 }))).await;
    assert_eq!((&r["situacao"], &r["na_fila"]), (&json!("rascunho"), &json!(0)));
    // Recolhida não conta como recebida: dá para preparar de novo. Mandada, encerra e a pessoa descansa.
    certo(&b, RECEPCAO, "POST", &format!("{rota}/preparar"), Some(json!({ "versao": 3 }))).await;
    sqlx::query("update mensagens set situacao = 'enviada', enviada_em = now() where situacao = 'pronta'")
        .execute(&b.dono)
        .await
        .unwrap();
    let r = certo(&b, RECEPCAO, "POST", &format!("{rota}/recolher"), Some(json!({ "versao": 4 }))).await;
    assert_eq!((&r["situacao"], &r["enviadas"]), (&json!("encerrada"), &json!(1)));
    let outra = format!("/campanhas/{}", novo_id());
    certo(&b, RECEPCAO, "PUT", &outra, Some(k)).await;
    assert_eq!(certo(&b, RECEPCAO, "GET", &format!("{outra}/previa"), None).await["receberam_ha_pouco"], 1);
    assert_eq!(
        nega(&b, RECEPCAO, "POST", &format!("{outra}/preparar"), Some(json!({ "versao": 1 }))).await,
        "ninguem_para_receber"
    );
}

struct Vendido {
    b: Banca,
    adesao: Uuid,
    procedimento: Uuid,
}

/// Nair compra um plano de R$ 89 por mês com uma limpeza por mês e um dependente.
async fn vendido(dono: PgPool, carencia: i16) -> Vendido {
    let b = cena(dono).await;
    let (plano, procedimento, adesao) = (novo_id(), novo_id(), novo_id());
    sql(
        &b,
        "insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, 'Limpeza', 15000)",
        &[b.casas[0].id, procedimento],
    )
    .await;
    let p = json!({ "nome": "Sorriso", "preco": 8900, "carencia_dias": carencia, "dependentes": 1, "desconto": 10,
                    "inclui": [{ "procedimento_id": procedimento, "vezes": 1, "cada": "mes" }] });
    assert_eq!(
        b.pede(0, RECEPCAO, "PUT", &format!("/clube/planos/{plano}"), Some(p.clone())).await.0,
        StatusCode::FORBIDDEN
    );
    let p = certo(&b, GERENCIA, "PUT", &format!("/clube/planos/{plano}"), Some(p)).await;
    assert_eq!(p["na_tabela"], 15000);
    let v = json!({ "id": adesao, "plano_id": plano, "paciente_id": b.casas[0].paciente, "dia_vence": 10 });
    let r = certo(&b, RECEPCAO, "POST", "/clube/adesoes", Some(v.clone())).await;
    assert_eq!(r["mensalidades"].as_array().unwrap().len(), 12);
    // Dois cliques: a segunda venda encontra a primeira.
    let r = certo(&b, RECEPCAO, "POST", "/clube/adesoes", Some(v)).await;
    assert_eq!(r["mensalidades"].as_array().unwrap().len(), 12);
    let l = certo(&b, RECEPCAO, "GET", "/clube/planos", None).await;
    assert_eq!((&l["itens"][0]["por_mes"], &l["itens"][0]["titulares"]), (&json!(8900), &json!(1)));
    Vendido { b, adesao, procedimento }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn plano_conta_o_uso_e_o_desfazer_devolve(dono: PgPool) {
    let Vendido { b, adesao, procedimento } = vendido(dono, 0).await;
    let rota = format!("/clube/adesoes/{adesao}/usos");
    let uso = json!({ "paciente_id": b.casas[0].paciente, "procedimento_id": procedimento });
    let u = certo(&b, RECEPCAO, "POST", &rota, Some(uso.clone())).await;
    assert_eq!(u["saldo"][0]["usadas"], 1);
    assert_eq!(nega(&b, RECEPCAO, "POST", &rota, Some(uso.clone())).await, "limite_usado");
    let desfaz = format!("/clube/usos/{}/desfazer", u["id"].as_str().unwrap());
    assert_eq!(
        certo(&b, RECEPCAO, "POST", &desfaz, Some(json!({ "versao": 1 }))).await["saldo"][0]["usadas"],
        0
    );
    assert_eq!(nega(&b, RECEPCAO, "POST", &desfaz, Some(json!({ "versao": 1 }))).await, "versao_antiga");
    certo(&b, RECEPCAO, "POST", &rota, Some(uso.clone())).await;
    // Liberar fora da regra é de quem cuida do dinheiro, e o motivo fica.
    let mut liberado = uso;
    liberado["liberado"] = json!("Cortesia da casa");
    assert_eq!(b.pede(0, RECEPCAO, "POST", &rota, Some(liberado.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(certo(&b, GERENCIA, "POST", &rota, Some(liberado)).await["saldo"][0]["usadas"], 2);

    // Vizinho não vê nem usa.
    let (outra, estranho) = (&b.casas[1], novo_id());
    for (metodo, rota, corpo) in [
        ("GET", format!("/clube/adesoes/{adesao}"), None),
        ("GET", format!("/clube/adesoes/{adesao}/conta"), None),
        (
            "POST",
            rota.clone(),
            Some(json!({ "paciente_id": outra.paciente, "procedimento_id": procedimento })),
        ),
        (
            "POST",
            format!("/clube/adesoes/{adesao}/cancelar"),
            Some(json!({ "versao": 1, "motivo": "invasão" })),
        ),
        (
            "PUT",
            format!("/clube/adesoes/{adesao}/pessoas/{estranho}"),
            Some(json!({ "versao": 1, "dentro": true })),
        ),
    ] {
        assert_eq!(
            b.pede(1, GERENCIA, metodo, &rota, corpo).await.0,
            StatusCode::NOT_FOUND,
            "{metodo} {rota}"
        );
    }
}

/// Terminou a visita e só depois alguém marcou o plano: a pessoa não fica devendo o que o plano já paga.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_marcado_depois_da_visita_tira_a_cobranca(dono: PgPool) {
    let Vendido { b, adesao, procedimento } = vendido(dono, 0).await;
    let c = &b.casas[0];
    let (tipo, visita) = (novo_id(), novo_id());
    sql(&b, "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ($1, $2, 'Limpeza', 30, 15000)", &[c.id, tipo])
        .await;
    sql(
        &b,
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por) \
         values ($1, $2, $3, $4, $5, now(), now() + interval '30 minutes', 'atendimento', $6)",
        &[c.id, visita, c.paciente, c.profissional, tipo, c.pessoas[&RECEPCAO].id],
    )
    .await;
    sql(
        &b,
        "update compromissos set situacao = 'finalizado' where clinica_id = $1 and id = $2",
        &[c.id, visita],
    )
    .await;
    let deve = async || -> i64 {
        sqlx::query_scalar("select coalesce(sum(valor), 0)::bigint from producao where situacao = 'aguarda'")
            .fetch_one(&b.dono)
            .await
            .unwrap()
    };
    assert_eq!(deve().await, 15000);
    let uso = json!({ "paciente_id": c.paciente, "procedimento_id": procedimento });
    let u = certo(&b, RECEPCAO, "POST", &format!("/clube/adesoes/{adesao}/usos"), Some(uso)).await;
    assert_eq!(deve().await, 0, "o plano já paga esta visita");
    let desfaz = format!("/clube/usos/{}/desfazer", u["id"].as_str().unwrap());
    certo(&b, RECEPCAO, "POST", &desfaz, Some(json!({ "versao": 1 }))).await;
    assert_eq!(deve().await, 15000, "sem o plano, a visita volta a ser cobrada uma vez");
}

/// A mensalidade paga em duas formas, com uma parte devolvida.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_de_sair_soma_o_que_ficou_na_clinica(dono: PgPool) {
    let Vendido { b, adesao, .. } = vendido(dono, 0).await;
    let c = &b.casas[0];
    let inteira = entrou(&b, 5000, 1000).await;
    let parte = entrou(&b, 3900, 0).await;
    sql(
        &b,
        "update clube_mensalidades set lancamento_id = $2 where adesao_id = $1 and numero = 1",
        &[adesao, inteira],
    )
    .await;
    sqlx::query("alter table lancamentos disable trigger user").execute(&b.dono).await.unwrap();
    sql(
        &b,
        "update lancamentos set parte_de = $3 where clinica_id = $1 and id = $2",
        &[c.id, parte, inteira],
    )
    .await;
    let r = certo(&b, RECEPCAO, "GET", &format!("/clube/adesoes/{adesao}/conta"), None).await;
    assert_eq!((&r["pago"], &r["meses_pagos"]), (&json!(7900), &json!(1)), "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn espera_e_atraso_barram_o_uso(dono: PgPool) {
    let Vendido { b, adesao, procedimento } = vendido(dono, 30).await;
    let rota = format!("/clube/adesoes/{adesao}/usos");
    let uso = json!({ "paciente_id": b.casas[0].paciente, "procedimento_id": procedimento });
    assert_eq!(nega(&b, RECEPCAO, "POST", &rota, Some(uso.clone())).await, "na_espera");
    // O tempo passou e a primeira mensalidade ficou sem pagar.
    sqlx::query("alter table clube_adesoes disable trigger contrato_vendido").execute(&b.dono).await.unwrap();
    sqlx::query("update clube_adesoes set inicio = inicio - 40").execute(&b.dono).await.unwrap();
    sqlx::query("update lancamentos set vence_em = vence_em - 40 where id = (select lancamento_id from clube_mensalidades where numero = 1)")
        .execute(&b.dono).await.unwrap();
    assert_eq!(nega(&b, RECEPCAO, "POST", &rota, Some(uso)).await, "em_atraso");
    let l = certo(&b, RECEPCAO, "GET", "/clube/adesoes?situacao=atrasada", None).await;
    assert_eq!(l["itens"][0]["atrasadas"], 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelar_tira_do_caixa_e_reabrir_devolve_igual(dono: PgPool) {
    let Vendido { b, adesao, .. } = vendido(dono, 0).await;
    let rota = format!("/clube/adesoes/{adesao}");
    let filho = novo_id();
    sql(
        &b,
        "insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Tomé Coelho')",
        &[b.casas[0].id, filho],
    )
    .await;
    certo(
        &b,
        RECEPCAO,
        "PUT",
        &format!("{rota}/pessoas/{filho}"),
        Some(json!({ "versao": 1, "dentro": true })),
    )
    .await;
    let demais = format!("{rota}/pessoas/{}", novo_id());
    assert_eq!(
        nega(&b, RECEPCAO, "PUT", &demais, Some(json!({ "versao": 2, "dentro": true }))).await,
        "dependentes_demais"
    );

    // A clínica já tinha tirado um mês do caixa: reabrir não pode trazer este de volta.
    sqlx::query("update lancamentos set situacao = 'cancelado', cancelado_em = now(), cancelado_motivo = 'Cortesia', cancelado_por = criado_por where id = (select lancamento_id from clube_mensalidades where numero = 5)")
        .execute(&b.dono).await.unwrap();
    let previstas = "select count(*) from lancamentos where situacao = 'previsto'";
    let quantas = async || sqlx::query_scalar::<_, i64>(previstas).fetch_one(&b.dono).await.unwrap();
    assert_eq!(quantas().await, 11);
    let r = certo(
        &b,
        RECEPCAO,
        "POST",
        &format!("{rota}/cancelar"),
        Some(json!({ "versao": 2, "motivo": "Mudou de cidade" })),
    )
    .await;
    assert_eq!((&r["adesao"]["situacao"], quantas().await), (&json!("cancelada"), 0));
    assert_eq!(
        certo(&b, RECEPCAO, "GET", &format!("/pacientes/{filho}/clube"), None).await["clube"],
        Value::Null
    );
    let r = certo(&b, RECEPCAO, "POST", &format!("{rota}/reabrir"), Some(json!({ "versao": 3 }))).await;
    assert_eq!((&r["adesao"]["situacao"], quantas().await), (&json!("ativa"), 11));
    let volta = certo(&b, RECEPCAO, "GET", &format!("/pacientes/{filho}/clube"), None).await;
    assert_eq!(volta["clube"]["adesao"]["pessoas"].as_array().unwrap().len(), 2);
    assert_eq!(
        nega(&b, RECEPCAO, "POST", &format!("{rota}/renovar"), Some(json!({ "versao": 4 }))).await,
        "cedo_demais"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_e_modulo_desligado(dono: PgPool) {
    let b = cena(dono).await;
    let c = certo(&b, RECEPCAO, "POST", "/contatos", Some(json!({ "nome": "Célia Prado" }))).await;
    let k = novo_id();
    certo(
        &b,
        RECEPCAO,
        "PUT",
        &format!("/campanhas/{k}"),
        Some(json!({ "nome": "Volte", "publico": "sumiu", "dias": 180, "texto": "Oi, {nome}, faz tempo" })),
    )
    .await;
    let id = c["id"].as_str().unwrap();
    for (metodo, rota, corpo) in [
        ("GET", format!("/contatos/{id}"), None),
        ("PUT", format!("/contatos/{id}"), Some(json!({ "versao": 1, "nome": "Outra" }))),
        ("POST", format!("/contatos/{id}/etapa"), Some(json!({ "versao": 1, "etapa": "conversa" }))),
        ("POST", format!("/contatos/{id}/passos"), Some(json!({ "versao": 1, "tipo": "ligacao" }))),
        ("POST", format!("/contatos/{id}/paciente"), Some(json!({ "versao": 1 }))),
        ("POST", format!("/contatos/{id}/soltar"), Some(json!({ "versao": 1 }))),
        (
            "POST",
            format!("/contatos/{id}/apagar"),
            Some(json!({ "versao": 1, "motivo": "Teste de acesso", "pin": PIN })),
        ),
        ("GET", format!("/campanhas/{k}"), None),
        ("POST", format!("/campanhas/{k}/recolher"), Some(json!({ "versao": 1 }))),
        ("GET", format!("/campanhas/{k}/previa"), None),
        ("POST", format!("/campanhas/{k}/preparar"), Some(json!({ "versao": 1 }))),
    ] {
        assert_eq!(
            b.pede(1, GERENCIA, metodo, &rota, corpo).await.0,
            StatusCode::NOT_FOUND,
            "{metodo} {rota}"
        );
    }
    assert_eq!(b.pede(1, RECEPCAO, "GET", "/contatos", None).await.1["itens"], json!([]));
    // Paciente do vizinho não entra no contato daqui.
    let alheio = json!({ "versao": 1, "paciente_id": b.casas[1].paciente });
    assert_eq!(
        b.pede(0, RECEPCAO, "POST", &format!("/contatos/{id}/paciente"), Some(alheio)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(b.pede(0, Cargo::Enfermagem, "GET", "/contatos/quadro", None).await.0, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn contrato_no_papel(dono: PgPool) {
    let Vendido { b, adesao, .. } = vendido(dono, 30).await;
    let rota = format!("/clube/adesoes/{adesao}/papel");
    let (st, t) = b.papel(0, RECEPCAO, &rota).await;
    assert_eq!(st, StatusCode::OK, "{t}");
    for tem in ["Sorriso", "Nair Coelho", "Limpeza", "R$ 89,00", "30 dias", "Não é plano de saúde", "Titular"]
    {
        assert!(t.contains(tem), "falta {tem}: {t}");
    }
    assert!(!t.contains("Este plano foi cancelado"));
    let v = certo(&b, RECEPCAO, "GET", &format!("/clube/adesoes/{adesao}"), None).await["adesao"]["versao"]
        .clone();
    let fim = json!({ "versao": v, "motivo": "Mudou de cidade" });
    certo(&b, GERENCIA, "POST", &format!("/clube/adesoes/{adesao}/cancelar"), Some(fim)).await;
    assert!(b.papel(0, RECEPCAO, &rota).await.1.contains("Este plano foi cancelado"));
    assert_eq!(b.impressos(0, "clube").await, 2);
    b.papel_do_vizinho(&rota).await;
}
