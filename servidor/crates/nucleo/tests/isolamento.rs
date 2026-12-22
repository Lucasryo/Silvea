//! O teste mais importante do projeto: nenhuma clínica enxerga a outra, nem com o código errado.
#![allow(clippy::unwrap_used)]
use nucleo::{App, Config, banco::conecta, novo_id};
use sqlx::PgPool;

async fn app(dono: &PgPool) -> App {
    App::novo(Config::de_teste(String::new()), conecta((*dono.connect_options()).clone(), 3).await.unwrap())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn toda_tabela_de_clinica_tem_seguranca_por_linha(dono: PgPool) {
    let soltas: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         where n.nspname = 'public' and c.relkind in ('r','p') \
           and exists (select 1 from pg_attribute a where a.attrelid = c.oid and a.attname = 'clinica_id') \
           and not (c.relrowsecurity and c.relforcerowsecurity \
                    and exists (select 1 from pg_policy p where p.polrelid = c.oid))",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert!(soltas.is_empty(), "falta proteger(): {soltas:?}");
    // Tabela sem clinica_id precisa estar nesta lista, com o motivo escrito na migração.
    let comuns: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         where n.nspname = 'public' and c.relkind in ('r','p') \
           and not exists (select 1 from pg_attribute a where a.attrelid = c.oid and a.attname = 'clinica_id') \
         order by 1",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert_eq!(
        comuns,
        [
            "_sqlx_migrations",
            "clinicas",
            "medicamentos",
            "municipios",
            "passo_tabelas",
            "planos",
            "plataforma_canais",
            "plataforma_chaves",
            "plataforma_dias",
            "plataforma_entradas",
            "plataforma_erros",
            "plataforma_erros_horas",
            "plataforma_falhas",
            "plataforma_fatores",
            "plataforma_incidentes",
            "plataforma_incidentes_notas",
            "plataforma_marcas",
            "plataforma_passes",
            "plataforma_pulsos",
            "plataforma_regras",
            "plataforma_reservas",
            "plataforma_rotas_horas",
            "plataforma_sessoes",
            "plataforma_tarefas",
            "plataforma_usuarios",
            "recursos"
        ]
    );
    // O que é da plataforma fica com ela: o servidor das clínicas só lê o próprio contrato e os planos.
    let abertas: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_class c where c.relnamespace = 'public'::regnamespace and c.relkind = 'r' \
           and c.relname like 'plataforma%' and has_table_privilege('silvea_app', c.oid, 'select,insert,update,delete')",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert!(abertas.is_empty(), "{abertas:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn consulta_sem_filtro_so_ve_a_propria_clinica(dono: PgPool) {
    let app = app(&dono).await;
    let (a, b) = (novo_id(), novo_id());
    for (id, slug) in [(a, "uma"), (b, "outra")] {
        sqlx::query("insert into clinicas (id, slug, nome) values ($1, $2, $2)")
            .bind(id)
            .bind(slug)
            .execute(&dono)
            .await
            .unwrap();
        sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, $3)")
            .bind(id)
            .bind(novo_id())
            .bind(format!("Paciente da {slug}"))
            .execute(&dono)
            .await
            .unwrap();
    }
    let mut tx = app.tx_da_clinica(a).await.unwrap();
    let nomes: Vec<String> =
        sqlx::query_scalar("select nome from pacientes").fetch_all(&mut *tx).await.unwrap();
    assert_eq!(nomes, ["Paciente da uma"]);
    // Escrever na casa do vizinho também é barrado pelo banco.
    let r = sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Intruso')")
        .bind(b)
        .bind(novo_id())
        .execute(&mut *tx)
        .await;
    assert!(r.is_err());
    drop(tx);
    // Conexão devolvida ao grupo não guarda a clínica de quem usou antes.
    let n: i64 = sqlx::query_scalar("select count(*) from pacientes").fetch_one(&app.banco).await.unwrap();
    assert_eq!(n, 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn historico_nao_se_apaga(dono: PgPool) {
    let a = novo_id();
    sqlx::query("insert into auditoria (clinica_id, id, acao, alvo) values ($1, $1, 'teste', 'nada')")
        .bind(a)
        .execute(&dono)
        .await
        .unwrap();
    assert!(sqlx::query("delete from auditoria").execute(&dono).await.is_err());
    assert!(sqlx::query("update auditoria set acao = 'x'").execute(&dono).await.is_err());
}
