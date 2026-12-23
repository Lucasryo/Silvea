//! Os remédios que o médico acha ao receitar e os alimentos do plano alimentar, iguais para todas as clínicas. Os
//! remédios vêm dos dados abertos da Anvisa pelo `ferramentas/anvisa.py`. Entram no banco com `silvea migrar`: catálogo
//! novo não pede migração nova.

use sqlx::PgConnection;

const REMEDIOS: &str = include_str!("../../../banco/catalogo/medicamentos.tsv");
/// Da TACO, pelo `ferramentas/alimentos.py`. A licença está em `banco/catalogo/ALIMENTOS-ORIGEM.md`.
const ALIMENTOS: &str = include_str!("../../../banco/catalogo/alimentos.tsv");

/// Põe os que faltam e acerta os que mudaram. Nenhum sai: receita antiga ainda aponta para ele.
pub async fn grava(con: &mut PgConnection) -> Result<u64, sqlx::Error> {
    let colunas =
        |n: usize| REMEDIOS.lines().map(|l| l.split('\t').nth(n).unwrap_or_default()).collect::<Vec<_>>();
    let feito = sqlx::query(
        "insert into medicamentos (id, nome, busca, unidade, tipo, lista, substancias) \
         select md5('med/' || nome)::uuid, nome, sem_acento(nome), unidade, tipo, nullif(lista, ''), \
             string_to_array(substancias, '|') \
         from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[]) \
             x(nome, unidade, tipo, lista, substancias) \
         on conflict (id) do update set unidade = excluded.unidade, tipo = excluded.tipo, lista = excluded.lista, \
             substancias = excluded.substancias \
         where (medicamentos.unidade, medicamentos.tipo, medicamentos.lista, medicamentos.substancias) \
             is distinct from (excluded.unidade, excluded.tipo, excluded.lista, excluded.substancias)",
    )
    .bind(colunas(0))
    .bind(colunas(1))
    .bind(colunas(2))
    .bind(colunas(3))
    .bind(colunas(4))
    .execute(con)
    .await?
    .rows_affected();
    tracing::info!(feito, "catálogo de remédios em dia");
    Ok(feito)
}

/// O mesmo para os alimentos. Plano que já vale leva os próprios números: acertar aqui não muda nenhum deles.
pub async fn grava_alimentos(con: &mut PgConnection) -> Result<u64, sqlx::Error> {
    let colunas =
        |n: usize| ALIMENTOS.lines().map(|l| l.split('\t').nth(n).unwrap_or_default()).collect::<Vec<_>>();
    let feito = sqlx::query(
        "insert into alimentos (id, nome, busca, grupo, fonte, por_100g) \
         select md5('alimento/' || nome)::uuid, nome, sem_acento(nome), grupo, fonte, por_100g::jsonb \
         from unnest($1::text[], $2::text[], $3::text[], $4::text[]) x(nome, grupo, fonte, por_100g) \
         on conflict (id) do update set grupo = excluded.grupo, fonte = excluded.fonte, por_100g = excluded.por_100g \
         where (alimentos.grupo, alimentos.fonte, alimentos.por_100g) \
             is distinct from (excluded.grupo, excluded.fonte, excluded.por_100g)",
    )
    .bind(colunas(0))
    .bind(colunas(1))
    .bind(colunas(2))
    .bind(colunas(3))
    .execute(con)
    .await?
    .rows_affected();
    tracing::info!(feito, "catálogo de alimentos em dia");
    Ok(feito)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn alimentos_entram_uma_vez_e_com_a_fonte(banco: sqlx::PgPool) {
        let mut con = banco.acquire().await.unwrap();
        let total = u64::try_from(ALIMENTOS.lines().count()).unwrap();
        assert!(total > 500, "{total}");
        assert_eq!(grava_alimentos(&mut con).await.unwrap(), total);
        assert_eq!(grava_alimentos(&mut con).await.unwrap(), 0, "segunda vez não muda nada");
        let (sem_fonte, sem_energia): (i64, i64) = sqlx::query_as(
            "select count(*) filter (where fonte not like 'TACO%'), count(*) filter (where not por_100g ? 'kcal') from alimentos",
        )
        .fetch_one(&banco)
        .await
        .unwrap();
        assert_eq!(sem_fonte, 0);
        assert!(sem_energia < 10, "{sem_energia}");
        let achou: Vec<String> = sqlx::query_scalar(
            "select a.nome from acha_alimentos('{feijao,cozido}', null, null, 5) f join alimentos a using (id) order by f.ordem",
        )
        .fetch_all(&banco)
        .await
        .unwrap();
        assert!(achou.contains(&"Feijão, carioca, cozido".to_owned()), "{achou:?}");
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn catalogo_entra_uma_vez_e_diz_a_folha_certa(banco: sqlx::PgPool) {
        let mut con = banco.acquire().await.unwrap();
        let total = u64::try_from(REMEDIOS.lines().count()).unwrap();
        assert!(total > 1500, "{total}");
        assert_eq!(grava(&mut con).await.unwrap(), total);
        assert_eq!(grava(&mut con).await.unwrap(), 0, "segunda vez não muda nada");

        let folha = async |nome: &str| {
            sqlx::query_as::<_, (String, Option<String>)>(
                "select tipo, lista from medicamentos where nome = $1",
            )
            .bind(nome)
            .fetch_one(&banco)
            .await
            .unwrap()
        };
        assert_eq!(folha("Losartana 50 mg").await, ("simples".into(), None));
        assert_eq!(folha("Amoxicilina 500 mg").await, ("antibiotico".into(), None));
        assert_eq!(folha("Clonazepam 2 mg").await, ("controlado".into(), Some("B1".into())));
        assert_eq!(folha("Sertralina 50 mg").await, ("controlado".into(), Some("C1".into())));
        // Codeína com paracetamol e tramadol: controle especial em duas vias, sem talonário.
        assert_eq!(folha("Tramadol 50 mg").await, ("controlado".into(), None));
    }

    /// A força de cada substância fica do lado do nome dela, mesmo com o arquivo oficial em outra ordem.
    #[test]
    fn associacao_nao_troca_a_forca_de_lugar() {
        let tem = |t: &str| REMEDIOS.lines().any(|l| l.split('\t').next() == Some(t));
        for certo in [
            "Amoxicilina com clavulanato 875 mg + 125 mg",
            "Valsartana com anlodipino 80 mg + 5 mg",
            "Metformina com sitagliptina 1.000 mg + 50 mg",
            "Paracetamol com codeína 500 mg + 30 mg",
        ] {
            assert!(tem(certo), "falta {certo}");
        }
        assert!(!tem("Anlodipino com valsartana 80 mg + 5 mg"));
    }
}
