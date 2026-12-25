//! A forma única de todo relatório: números, tabelas com coluna tipada, total e o que cada número quer dizer.

use nucleo::{Erro, Resposta, banco::Tx};
use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::{Date, OffsetDateTime, UtcOffset};

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Texto,
    Numero,
    /// Centavos.
    Dinheiro,
    /// Centésimos: 4000 é 40%.
    Porcento,
    Minutos,
    Dia,
    /// `21/12/2026 10:20`, já na hora da clínica.
    Hora,
}

/// O que a coluna mostra na linha de total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Total {
    Nada,
    Soma,
    /// Porcentagem entre os totais de duas colunas. Média de porcentagem daria número errado.
    Por(usize, usize),
    /// Notas boas menos ruins, em cada cem respostas.
    Nps(usize, usize, usize),
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Coluna {
    pub nome: &'static str,
    pub tipo: Tipo,
    #[serde(skip)]
    pub total: Total,
}

#[derive(Debug, Serialize)]
pub struct Tabela {
    pub colunas: Cow<'static, [Coluna]>,
    pub linhas: Vec<Vec<Value>>,
    pub total: Option<Vec<Value>>,
    /// Havia mais linhas do que cabem. O total é só do que veio, e a tela precisa dizer.
    pub cortada: bool,
}

/// De 0 a 10000, ou nada quando não há de quê.
pub fn porcento(parte: i64, todo: i64) -> Option<i64> {
    let r = (i128::from(parte) * 20_000 / i128::from(todo.max(1)) + 1).div_euclid(2);
    (todo > 0).then(|| i64::try_from(r).unwrap_or(i64::MAX))
}

/// De -100 a 100, ou nada sem resposta.
pub fn nps(bom: i64, ruim: i64, n: i64) -> Option<i64> {
    // Dobrar e somar um arredonda para o mais perto também abaixo de zero.
    (n > 0).then(|| ((bom - ruim) * 200 + n).div_euclid(2 * n))
}

pub fn totais(colunas: &[Coluna], linhas: &[Vec<Value>]) -> Option<Vec<Value>> {
    if linhas.is_empty() || colunas.iter().all(|c| c.total == Total::Nada) {
        return None;
    }
    let soma = |i: usize| linhas.iter().filter_map(|l| l.get(i)?.as_i64()).sum::<i64>();
    Some(
        colunas
            .iter()
            .enumerate()
            .map(|(i, c)| match c.total {
                Total::Nada if i == 0 => "Total".into(),
                Total::Nada => Value::Null,
                Total::Soma => soma(i).into(),
                Total::Por(a, b) => porcento(soma(a), soma(b)).into(),
                Total::Nps(bom, ruim, n) => nps(soma(bom), soma(ruim), soma(n)).into(),
            })
            .collect(),
    )
}

/// Um trecho de dias na hora da clínica. Os instantes saem prontos daqui: com a conta de fuso dentro da
/// comparação o banco não usaria o índice.
#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct Trecho {
    pub hoje: Dia,
    pub i_de: OffsetDateTime,
    pub i_ate: OffsetDateTime,
}

impl Trecho {
    /// Quanto a hora da clínica anda longe de Londres. `de` é o primeiro dia do trecho.
    pub fn deslocamento(&self, de: Dia) -> UtcOffset {
        let d = de.0.midnight().assume_utc() - self.i_de;
        i32::try_from(d.whole_seconds())
            .ok()
            .and_then(|s| UtcOffset::from_whole_seconds(s).ok())
            .unwrap_or(UtcOffset::UTC)
    }
}

/// Pouco mais de um ano: compara dezembro com dezembro sem deixar ninguém somar a vida inteira da clínica.
const DIAS: i64 = 400;

pub async fn trecho(tx: &mut Tx, fuso: &str, de: Dia, ate: Dia) -> Resposta<Trecho> {
    if ate < de || (ate.0 - de.0).whole_days() >= DIAS || !(2000..2100).contains(&de.0.year()) {
        return Err(Erro::invalido("periodo_invalido", "Escolha um período de até um ano."));
    }
    let t = sqlx::query_as(
        "select (now() at time zone $1)::date as hoje, $2::date::timestamp at time zone $1 as i_de, \
                ($3::date + 1)::timestamp at time zone $1 as i_ate",
    )
    .bind(fuso)
    .bind(de)
    .bind(ate)
    .fetch_one(&mut **tx)
    .await?;
    Ok(t)
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn total_de_porcentagem_vem_dos_totais() {
        let c = |tipo, total| Coluna { nome: "x", tipo, total };
        let colunas = [
            c(Tipo::Texto, Total::Nada),
            c(Tipo::Numero, Total::Soma),
            c(Tipo::Numero, Total::Soma),
            c(Tipo::Porcento, Total::Por(1, 2)),
        ];
        let linhas = vec![
            vec![json!("Marina"), json!(1), json!(1), json!(10000)],
            vec![json!("Davi"), json!(0), json!(9), json!(0)],
        ];
        // A média das duas daria 50%.
        assert_eq!(totais(&colunas, &linhas), Some(vec![json!("Total"), json!(1), json!(10), json!(1000)]));
        assert_eq!(totais(&colunas, &[]), None);
        assert_eq!(totais(&colunas[..1], &linhas), None);
    }

    #[test]
    fn nps_vai_de_menos_cem_a_cem() {
        assert_eq!((nps(2, 0, 3), nps(0, 2, 3), nps(1, 1, 2)), (Some(67), Some(-67), Some(0)));
        assert_eq!((nps(0, 4, 4), nps(4, 0, 4), nps(0, 0, 0)), (Some(-100), Some(100), None));
    }

    #[test]
    fn porcento_arredonda_e_nao_divide_por_zero() {
        assert_eq!((porcento(1, 3), porcento(2, 3), porcento(0, 5)), (Some(3333), Some(6667), Some(0)));
        assert_eq!((porcento(3, 0), porcento(15, 10)), (None, Some(15000)));
        assert_eq!(porcento(i64::MAX / 2, i64::MAX), Some(5000));
    }
}
