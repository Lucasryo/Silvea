#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

mod comum;
use comum::{banca, contrata, entra};

const WINDOWS: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36";
const MAC: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/140.0 Safari/537.36";
const IPHONE: &str =
    "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Version/18.0 Mobile/15E Safari/604.1";
const TABLET: &str = "Mozilla/5.0 (Linux; Android 15; SM-X) Chrome/140.0 Safari/537.36";
/// O iPad no Safari diz as mesmas palavras de um Mac.
const IPAD: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/18.0 Safari/605.1.15";

/// Uma sessão aberta e vista há tantos minutos.
async fn sessao(b: &Banca, casa: usize, quem: Cargo, agente: &str, aberta: i32, vista: i32) {
    sqlx::query(
        "insert into sessoes (clinica_id, token_hash, usuario_id, agente, criada_em, vista_em, expira_em) \
         select $1, sha256(gen_random_uuid()::text::bytea), $2, $3, now() - make_interval(mins => $4), \
           now() - make_interval(mins => $5), now() + interval '8 hours'",
    )
    .bind(b.casas[casa].id)
    .bind(b.casas[casa].pessoas[&quem].id)
    .bind(agente)
    .bind(aberta)
    .bind(vista)
    .execute(&b.dono)
    .await
    .unwrap();
}
/// O dia anotado, tantos dias atrás.
async fn anotado(b: &Banca, casa: usize, quem: Cargo, dias: &[i32], maior: i32) {
    sqlx::query(
        "insert into acessos_juntos (clinica_id, usuario_id, dia, maior) \
         select $1, $2, (now() at time zone 'America/Sao_Paulo')::date - d, $4 from unnest($3::int[]) d",
    )
    .bind(b.casas[casa].id)
    .bind(b.casas[casa].pessoas[&quem].id)
    .bind(dias)
    .bind(maior)
    .execute(&b.dono)
    .await
    .unwrap();
}
/// De quem é, quantos computadores, e se o dia é o de hoje em Brasília.
async fn tudo(b: &Banca) -> Vec<(Uuid, i32, bool)> {
    sqlx::query_as(
        "select usuario_id, maior, dia = (now() at time zone 'America/Sao_Paulo')::date from acessos_juntos order by maior",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap()
}
async fn olha(b: &Banca) {
    plataforma::confere_ja(&b.app).await.unwrap();
}
async fn lista(b: &Banca, c: &str) -> Value {
    let (st, _, v) = b.pede_cru("painel", Some(c), "GET", "/plataforma/senhas-divididas", None).await;
    assert_eq!(st, S::OK, "{v}");
    v
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_computadores_juntos_contam_e_rodar_de_novo_nao_dobra(dono: PgPool) {
    let b = banca(dono).await;
    let nico = b.casas[0].pessoas[&Cargo::Financeiro].id;
    sessao(&b, 0, Cargo::Financeiro, WINDOWS, 120, 1).await;
    sessao(&b, 0, Cargo::Financeiro, MAC, 60, 6).await;
    // Outra pessoa, num computador só.
    sessao(&b, 0, Cargo::Recepcao, WINDOWS, 120, 1).await;
    olha(&b).await;
    assert_eq!(tudo(&b).await, [(nico, 2, true)]);
    // De novo, e os dois servidores na mesma hora.
    let (x, y) = tokio::join!(plataforma::confere_ja(&b.app), plataforma::confere_ja(&b.app));
    x.unwrap();
    y.unwrap();
    assert_eq!(tudo(&b).await, [(nico, 2, true)]);
    // Chega o terceiro, e vale o maior número do dia, mesmo depois que ele sai.
    sessao(&b, 0, Cargo::Financeiro, WINDOWS, 20, 2).await;
    olha(&b).await;
    sqlx::query("delete from sessoes where usuario_id = $1").bind(nico).execute(&b.dono).await.unwrap();
    olha(&b).await;
    assert_eq!(tudo(&b).await, [(nico, 3, true)]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uso_normal_nao_conta(dono: PgPool) {
    let b = banca(dono).await;
    // Computador com o celular e os tablets ao lado.
    for a in [WINDOWS, IPHONE, TABLET, IPAD, ""] {
        sessao(&b, 0, Cargo::Gerencia, a, 120, 1).await;
    }
    // Um de manhã, outro de tarde.
    sessao(&b, 0, Cargo::Recepcao, WINDOWS, 300, 180).await;
    sessao(&b, 0, Cargo::Recepcao, MAC, 60, 1).await;
    // Trocou de sala agora há pouco: o primeiro parou quando o segundo começou.
    sessao(&b, 0, Cargo::Financeiro, WINDOWS, 120, 9).await;
    sessao(&b, 0, Cargo::Financeiro, MAC, 8, 1).await;
    // Duas pessoas, cada uma no seu.
    sessao(&b, 1, Cargo::Gerencia, WINDOWS, 120, 1).await;
    sessao(&b, 1, Cargo::Recepcao, WINDOWS, 120, 1).await;
    olha(&b).await;
    assert_eq!(tudo(&b).await, []);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_entra_na_lista_quem_repetiu_e_sem_nome(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    assert_eq!(lista(&b, &c).await, json!({ "itens": [] }));
    // Uma vez só, dois dias, e três dias em que só dois são do último mês: ninguém disso entra.
    anotado(&b, 0, Cargo::Recepcao, &[0], 2).await;
    anotado(&b, 0, Cargo::Financeiro, &[0, 1], 5).await;
    anotado(&b, 1, Cargo::Recepcao, &[1, 2, 30], 2).await;
    assert_eq!(lista(&b, &c).await["itens"], json!([]));
    anotado(&b, 0, Cargo::Gerencia, &[2, 9, 29], 3).await;
    let conta = async || {
        let v = lista(&b, &c).await;
        assert_eq!(v["itens"].as_array().unwrap().len(), 1, "{v}");
        let x = &v["itens"][0];
        assert_eq!(x["id"], json!(b.casas[0].id));
        ["acessos", "dias", "maior"].map(|k| x[k].as_i64().unwrap())
    };
    assert_eq!(conta().await, [1, 3, 3]);
    // Outro acesso da mesma casa: os dias somam sem repetir.
    anotado(&b, 0, Cargo::Profissional, &[2, 3, 4], 2).await;
    assert_eq!(conta().await, [2, 5, 3]);
    let v = lista(&b, &c).await;
    // Só a conta e a clínica: nenhum nome, e-mail nem número de quem trabalha nela.
    let mut chaves: Vec<_> = v["itens"][0].as_object().unwrap().keys().cloned().collect();
    chaves.sort_unstable();
    assert_eq!(chaves, ["acessos", "dias", "id", "maior", "nome"]);
    let gente: Vec<(Uuid, String, String)> =
        sqlx::query_as("select id, nome, email from usuarios").fetch_all(&b.dono).await.unwrap();
    let texto = v.to_string();
    for (id, nome, email) in gente {
        assert!(![id.to_string(), nome, email].iter().any(|x| texto.contains(x.as_str())), "{texto}");
    }
    // Sem entrar no painel, nada.
    assert_eq!(
        b.pede_cru("painel", None, "GET", "/plataforma/senhas-divididas", None).await.0,
        S::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_nao_ve_a_vizinha_nem_escreve(dono: PgPool) {
    let b = banca(dono).await;
    anotado(&b, 0, Cargo::Recepcao, &[0, 1], 2).await;
    anotado(&b, 1, Cargo::Recepcao, &[0], 2).await;
    let casas = [b.casas[0].id, b.casas[1].id];
    for (n, espera) in [(0, vec![casas[0]; 2]), (1, vec![casas[1]])] {
        let mut tx = b.app.tx_da_clinica(casas[n]).await.unwrap();
        let le: Vec<Uuid> =
            sqlx::query_scalar("select clinica_id from acessos_juntos").fetch_all(&mut *tx).await.unwrap();
        assert_eq!(le, espera);
    }
    for sql in [
        "delete from acessos_juntos",
        "update acessos_juntos set maior = 9",
        "select anota_acessos_juntos()",
        "select * from acessos_juntos_das_clinicas()",
    ] {
        let mut tx = b.app.tx_da_clinica(casas[0]).await.unwrap();
        assert!(sqlx::query(sql).execute(&mut *tx).await.is_err(), "{sql}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_passa_de_90_dias_some(dono: PgPool) {
    let b = banca(dono).await;
    anotado(&b, 0, Cargo::Recepcao, &[90], 2).await;
    anotado(&b, 1, Cargo::Recepcao, &[91], 2).await;
    olha(&b).await;
    let ficou: Vec<Uuid> =
        sqlx::query_scalar("select clinica_id from acessos_juntos").fetch_all(&b.dono).await.unwrap();
    assert_eq!(ficou, [b.casas[0].id]);
}
