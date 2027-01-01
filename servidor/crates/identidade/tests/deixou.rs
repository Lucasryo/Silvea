//! O que a pessoa criou sai com ela, a não ser o que quem encerra disser que fica.
#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_sai_leva_o_que_criou_e_so_fica_o_que_se_disser(dono: PgPool) {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let (c, nico) = (b.casas[0].id, b.casas[0].pessoas[&Cargo::Financeiro].id);
    let g = b.casas[0].pessoas[&Cargo::Gerencia].id;
    let ids: Vec<Uuid> = (0..6).map(|_| novo_id()).collect();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into ligacoes_chaves (clinica_id, id, nome, resumo, comeco, alcance, criada_por, expira_em, modo) values \
           ('{c}', '{}', 'Site', sha256('um'), 'slc_abc', '{{agenda.ler}}', '{nico}', now() + interval '9 days', null), \
           ('{c}', '{}', 'Planilha', sha256('dois'), 'slc_abd', '{{agenda.ler}}', '{nico}', now() + interval '9 days', null), \
           ('{c}', '{}', 'Minha IA', sha256('tres'), 'slc_abe', '{{agenda.ler}}', '{nico}', now() + interval '9 days', 'pede'); \
         insert into ligacoes_calendarios (clinica_id, id, mostra, resumo, criado_por) values ('{c}', '{}', 'ocupado', sha256('quatro'), '{nico}'); \
         insert into ligacoes_avisos (clinica_id, id, nome, endereco, dica, eventos, segredo, criado_por) \
           values ('{c}', '{}', 'Aviso do site', 'x', 'exemplo.com', array[(eventos_que_existem())[1]], 'y', '{nico}'); \
         insert into pontes (clinica_id, id, maquina, programa, resumo, pareada_por) values ('{c}', '{}', 'Sala de exame', '1', sha256('seis'), '{nico}'); \
         insert into aparelhos_confiaveis (clinica_id, usuario_id, token_hash, id, nome, expira_em) \
           values ('{c}', '{nico}', sha256('sete'), gen_random_uuid(), 'Chrome', now() + interval '9 days')",
        ids[0], ids[1], ids[2], ids[3], ids[4], ids[5]
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let entra = async |x: &str| {
        sqlx::query_scalar::<_, Uuid>("select criada_por from chave_entra($1, sha256($2::bytea))")
            .bind(c)
            .bind(x)
            .fetch_optional(&b.dono)
            .await
            .unwrap()
    };
    assert_eq!(entra("um").await, Some(nico));

    let rota = format!("/equipe/{nico}/deixou");
    let (s, v) = b.pede(0, Cargo::Gerencia, "GET", &rota, None).await;
    let tipos: Vec<&str> =
        v["itens"].as_array().unwrap().iter().map(|i| i["tipo"].as_str().unwrap()).collect();
    assert_eq!((s, tipos), (S::OK, vec!["aparelho", "aviso", "calendario", "chave", "chave", "ia"]), "{v}");
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, Cargo::Gerencia, "GET", &rota, None).await.0, S::NOT_FOUND);

    // Saiu por qualquer caminho, a chave dela para, mesmo sem ninguém ter cortado.
    sqlx::query("update usuarios set ativo = false where id = $1").bind(nico).execute(&b.dono).await.unwrap();
    assert_eq!(entra("um").await, None, "chave de quem saiu não entra");
    sqlx::query("update usuarios set ativo = true where id = $1").bind(nico).execute(&b.dono).await.unwrap();

    let sai = |fica: Value| Some(json!({ "versao": 1, "ativo": false, "fica": fica }));
    let muda = format!("/equipe/{nico}");
    let (s, v) = b.pede(0, Cargo::Gerencia, "PATCH", &muda, sai(json!([novo_id()]))).await;
    assert_eq!((s, &v["erro"]["codigo"]), (S::CONFLICT, &json!("lista_mudou")));
    let (s, v) = b.pede(0, Cargo::Gerencia, "PATCH", &muda, sai(json!([ids[0]]))).await;
    assert_eq!(s, S::OK, "{v}");
    assert_eq!(
        (entra("um").await, entra("dois").await, entra("tres").await),
        (Some(g), None, None),
        "a que ficou responde por quem encerrou"
    );
    let resta: i64 = sqlx::query_scalar(
        "select (select count(*) from ligacoes_chaves where cortada_em is null) + (select count(*) from ligacoes_calendarios) \
           + (select count(*) from ligacoes_avisos) + (select count(*) from pontes where cortada_em is null) + (select count(*) from aparelhos_confiaveis)",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(resta, 1, "sem dizer nada, sai");
    let ditos: i64 = sqlx::query_scalar(
        "select count(*) from auditoria where acao in ('cortou', 'apagou') and usuario_id = $1",
    )
    .bind(g)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(ditos, 5, "cada um no histórico");
}
