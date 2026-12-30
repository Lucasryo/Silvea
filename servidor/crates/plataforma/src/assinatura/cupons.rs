//! O cupom de desconto. A clínica digita o código antes de assinar, ao abrir a conta ou em Meu plano, e ele fica
//! guardado com ela. Ao assinar, vira o desconto do contrato, o mesmo que uma pessoa dá pelo painel: daí em diante a
//! receita, a cobrança e a volta ao valor cheio seguem um caminho só.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    clinica::ABRIR,
    erro::{Caminho, Corpo},
    novo_id,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, PgExecutor, types::Json as J};
use time::{Date, Duration, Month};
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::{historia, historia_de, traduz},
    correio,
    quem::{Cobra, Quem},
    recursos::{dia, hoje},
};

/// O que sobra para pagar, em centavos. Menos que isto o fornecedor não cobra, e o cupom não serve naquele plano.
pub const MINIMO: i64 = 50;
/// O desconto termina uns dias antes da primeira cobrança cheia: a hora de lá fora, ou a página paga no dia seguinte,
/// não dão nem tiram um mês. Aberta em 1º de março e contada lá fora em 28 de fevereiro, a diferença chega a quatro dias.
const FOLGA_DIAS: i64 = 5;

/// O mesmo dia, meses depois. Mês mais curto fica no último dia dele, como o fornecedor faz.
fn mais_meses(d: Date, n: u16) -> Date {
    let total = i32::from(u8::from(d.month())) - 1 + i32::from(n);
    let ano = d.year() + total / 12;
    let mes = u8::try_from(total % 12 + 1).ok().and_then(|m| Month::try_from(m).ok()).unwrap_or(d.month());
    Date::from_calendar_date(ano, mes, d.day().min(mes.length(ano))).unwrap_or(d)
}

/// Quantas cobranças mensais, a contar da que cai em `primeira`, ainda saem com o desconto que vale até `ate`.
pub fn vezes(primeira: Date, ate: Date) -> u16 {
    (0..=1200).find(|n| mais_meses(primeira, *n) > ate).unwrap_or(1200)
}

/// O desconto numa mensalidade: quanto sai dela, e o último dia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desconto {
    pub valor: i64,
    pub ate: Date,
    pub cupom: Option<Uuid>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Cupom {
    pub id: Uuid,
    pub codigo: String,
    por_cento: Option<i16>,
    valor: Option<i64>,
    meses: i16,
}

impl Cupom {
    /// O que ele tira de uma mensalidade cuja primeira cobrança cai em `primeira`. Nada, quando sobraria menos que o mínimo.
    pub fn em(&self, cheio: i64, primeira: Date) -> Option<Desconto> {
        let tira = match (self.por_cento, self.valor) {
            (Some(p), _) => (cheio * i64::from(p) + 50) / 100,
            (None, v) => v?,
        };
        let meses = u16::try_from(self.meses).ok()?;
        let ate = mais_meses(primeira, meses) - Duration::days(FOLGA_DIAS);
        (tira > 0 && cheio - tira >= MINIMO).then_some(Desconto { valor: tira, ate, cupom: Some(self.id) })
    }
    pub fn diz(&self) -> Value {
        json!({ "codigo": self.codigo, "por_cento": self.por_cento, "valor": self.valor, "meses": self.meses })
    }
}

/// `R$ 1.234,50`, e `R$ 1.234` quando não há centavos.
pub fn reais(centavos: i64) -> String {
    let (inteiro, resto) = (centavos.unsigned_abs() / 100, centavos.unsigned_abs() % 100);
    let n = inteiro.to_string();
    let mut s = String::from("R$ ");
    for (i, c) in n.chars().enumerate() {
        if i > 0 && (n.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
    }
    if resto == 0 { s } else { format!("{s},{resto:02}") }
}

fn nao_vale() -> Erro {
    Erro::invalido("cupom_nao_vale", "Este cupom não existe ou não vale mais. Confira o código.")
}

/// `volta-20` e `Volta 20` são o mesmo código.
fn codigo(t: &str) -> Resposta<String> {
    let c: String = t
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .take(40)
        .collect();
    let serve =
        (3..=20).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if serve { Ok(c) } else { Err(nao_vale()) }
}

/// O cupom que esta clínica pode digitar agora. Preso até o fim da transação: a última vaga não sai para duas.
async fn acha(tx: &mut Tx, digitado: &str, clinica: Option<Uuid>) -> Resposta<Cupom> {
    let c: Cupom = sqlx::query_as(
        "select id, codigo, por_cento, valor, meses from cupons \
         where codigo = $1 and cortado_em is null and coalesce(vale_ate, $2) >= $2 for update",
    )
    .bind(codigo(digitado)?)
    .bind(hoje())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(nao_vale)?;
    let cabe: bool = sqlx::query_scalar(
        "select usos_ate is null or cupom_tomadas(id, $2) < usos_ate from cupons where id = $1",
    )
    .bind(c.id)
    .bind(clinica)
    .fetch_one(&mut **tx)
    .await?;
    if cabe { Ok(c) } else { Err(nao_vale()) }
}

/// O cupom e quanto cada plano fica com ele. Plano em que ele não serve não aparece.
pub fn com_precos<'a>(c: &Cupom, planos: impl Iterator<Item = (&'a str, i64)>) -> Value {
    let mut v = c.diz();
    v["precos"] = planos
        .filter_map(|(id, preco)| c.em(preco, hoje()).map(|d| (id.to_owned(), json!(preco - d.valor))))
        .collect::<serde_json::Map<_, _>>()
        .into();
    v
}

/// Os que valem agora, dos pedidos.
pub async fn que_valem(tx: &mut Tx, ids: &[Uuid]) -> Resposta<Vec<Cupom>> {
    Ok(sqlx::query_as(
        "select id, codigo, por_cento, valor, meses from cupons c where id = any($1) and cortado_em is null and coalesce(vale_ate, $2) >= $2 \
           and (usos_ate is null or usos_ate > cupom_tomadas(c.id))",
    )
    .bind(ids)
    .bind(hoje())
    .fetch_all(&mut **tx)
    .await?)
}

/// Só confere, para quem ainda está abrindo a conta.
pub async fn serve(tx: &mut Tx, digitado: &str) -> Resposta<Cupom> {
    acha(tx, digitado, None).await
}

/// Guarda com a clínica, no lugar do que ela tinha guardado. `onde` é a tela em que ela digitou.
pub async fn guarda(tx: &mut Tx, clinica: Uuid, digitado: &str, onde: &str) -> Resposta<Cupom> {
    // Dois pedidos da mesma clínica, um de cada vez.
    sqlx::query("select 1 from contratos where clinica_id = $1 for update")
        .bind(clinica)
        .execute(&mut **tx)
        .await?;
    let c = acha(tx, digitado, Some(clinica)).await?;
    let usado: Option<bool> = sqlx::query_scalar(
        "select usado_em is not null from cupom_usos where clinica_id = $1 and cupom_id = $2",
    )
    .bind(clinica)
    .bind(c.id)
    .fetch_optional(&mut **tx)
    .await?;
    match usado {
        Some(true) => return Err(Erro::conflito("cupom_ja_usado", "A clínica já usou este cupom.")),
        Some(false) => {
            // Digitou de novo: os dias em que a vaga fica segura recomeçam.
            sqlx::query("update cupom_usos set em = now() where clinica_id = $1 and cupom_id = $2")
                .bind(clinica)
                .bind(c.id)
                .execute(&mut **tx)
                .await?;
            return Ok(c);
        }
        None => {}
    }
    larga(tx, clinica).await?;
    sqlx::query("insert into cupom_usos (clinica_id, cupom_id) values ($1, $2)")
        .bind(clinica)
        .bind(c.id)
        .execute(&mut **tx)
        .await?;
    let d = json!({ "codigo": c.codigo, "onde": onde });
    historia_de(tx, None, "digitou_cupom", clinica, d, None, None).await?;
    Ok(c)
}

/// Tira o que estava guardado e ainda não foi usado. O lugar dele volta para outra clínica.
pub async fn larga(tx: &mut Tx, clinica: Uuid) -> Resposta<()> {
    sqlx::query("delete from cupom_usos where clinica_id = $1 and usado_em is null")
        .bind(clinica)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// O que ela tem guardado, à espera da assinatura. Passou o prazo da vaga e as outras acabaram, não vale mais.
pub async fn guardado(banco: impl PgExecutor<'_>, clinica: Uuid) -> Resposta<Option<Cupom>> {
    Ok(sqlx::query_as(
        "select c.id, c.codigo, c.por_cento, c.valor, c.meses from cupom_usos u join cupons c on c.id = u.cupom_id \
         where u.clinica_id = $1 and u.usado_em is null \
           and (c.usos_ate is null or cupom_segura(u) or cupom_tomadas(c.id) < c.usos_ate)",
    )
    .bind(clinica)
    .fetch_optional(banco)
    .await?)
}

/// Assinou com ele. Vale mesmo que ela o tenha tirado com a página de pagamento aberta: foi aquele valor que ela aceitou.
pub async fn usou(tx: &mut Tx, clinica: Uuid, cupom: Uuid) -> Resposta<String> {
    sqlx::query(
        "insert into cupom_usos (clinica_id, cupom_id, usado_em) values ($1, $2, now()) \
         on conflict (clinica_id, cupom_id) do update set usado_em = now()",
    )
    .bind(clinica)
    .bind(cupom)
    .execute(&mut **tx)
    .await?;
    Ok(sqlx::query_scalar("select codigo from cupons where id = $1").bind(cupom).fetch_one(&mut **tx).await?)
}

async fn lista_de(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<J<Value>>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select c.id, c.codigo, c.por_cento, c.valor, c.meses, c.vale_ate, c.usos_ate, c.em, c.versao, \
             u.nome as quem, count(s.*) as digitaram, count(s.usado_em) as assinaram, \
             case when c.cortado_em is not null then 'parado' when c.vale_ate < $1 then 'vencido' \
               when cupom_tomadas(c.id) >= c.usos_ate then 'esgotado' else 'vale' end as estado, \
             coalesce(jsonb_agg(jsonb_build_object('id', k.id, 'nome', k.nome, 'em', s.em, 'usado_em', s.usado_em) order by s.em desc) \
               filter (where k.id is not null), '[]') as clinicas \
           from cupons c left join plataforma_usuarios u on u.id = c.por left join cupom_usos s on s.cupom_id = c.id \
             left join clinicas k on k.id = s.clinica_id where $2::uuid is null or c.id = $2 \
           group by c.id, u.nome order by c.em desc limit 200) x",
    )
    .bind(hoje())
    .bind(so)
    .fetch_all(&mut **tx)
    .await?)
}

/// `GET /plataforma/cupons`. `link` leva à abertura com o código já digitado: falta só ele no fim.
pub async fn lista(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens = lista_de(&mut tx, None).await?;
    let porta: String = sqlx::query_scalar("select porta from abertura_porta").fetch_one(&mut *tx).await?;
    tx.commit().await?;
    let (_, url) = correio::endereco(&casa.app, ABRIR, None);
    Ok(Json(json!({ "link": format!("{url}/abrir/?cupom="), "porta": porta, "itens": itens })))
}

async fn um(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    lista_de(tx, Some(id)).await?.pop().map(|v| v.0).ok_or(Erro::NaoEncontrado)
}

fn prazo(vale_ate: Option<&str>) -> Resposta<Option<Date>> {
    let d = vale_ate.filter(|d| !d.is_empty()).map(dia).transpose()?;
    if d.is_some_and(|d| d > hoje() + Duration::days(1100)) {
        return Err(Erro::invalido("dia_invalido", "Escolha um dia de até três anos à frente."));
    }
    Ok(d)
}
fn quantas(usos_ate: Option<i32>) -> Resposta<Option<i32>> {
    if usos_ate.is_none_or(|n| (1..=10_000).contains(&n)) {
        Ok(usos_ate)
    } else {
        Err(Erro::invalido("numero_invalido", "Quantas clínicas: de 1 a 10000."))
    }
}

#[derive(Deserialize)]
pub struct Novo {
    codigo: String,
    /// Um dos dois: a porcentagem, ou quanto sai por mês, em centavos.
    por_cento: Option<i16>,
    valor: Option<i64>,
    meses: i16,
    vale_ate: Option<String>,
    usos_ate: Option<i32>,
}

/// `POST /plataforma/cupons`.
pub async fn cria(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let codigo = codigo(&n.codigo).map_err(|_| {
        Erro::invalido("codigo_invalido", "O código tem de 3 a 20 letras e números, sem acento.")
    })?;
    let certo = match (n.por_cento, n.valor) {
        (Some(p), None) => (1..=90).contains(&p),
        (None, Some(v)) => (1..=100_000_000).contains(&v),
        _ => false,
    };
    if !certo {
        return Err(Erro::invalido("desconto_invalido", "Diga de 1 a 90 por cento, ou um valor em reais."));
    }
    if !(1..=36).contains(&n.meses) {
        return Err(Erro::invalido("meses_invalidos", "Por quantos meses: de 1 a 36."));
    }
    let (vale_ate, usos_ate) = (prazo(n.vale_ate.as_deref())?, quantas(n.usos_ate)?);
    if vale_ate.is_some_and(|d| d < hoje()) {
        return Err(Erro::invalido("dia_invalido", "Este dia já passou."));
    }
    let id = novo_id();
    let mut tx = casa.tx().await?;
    sqlx::query(
        "insert into cupons (id, codigo, por_cento, valor, meses, vale_ate, usos_ate, por) values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(&codigo)
    .bind(n.por_cento)
    .bind(n.valor)
    .bind(n.meses)
    .bind(vale_ate)
    .bind(usos_ate)
    .bind(q.id)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = traduz(e);
        if e.regra() == Some("cupons_codigo_key") {
            Erro::conflito("codigo_repetido", "Já existe um cupom com este código.")
        } else {
            e
        }
    })?;
    let d = json!({ "codigo": codigo, "por_cento": n.por_cento, "valor": n.valor, "meses": n.meses,
        "vale_ate": vale_ate.map(|d| d.to_string()), "usos_ate": usos_ate });
    historia(&mut tx, &q, "criou_cupom", None, d).await?;
    let v = um(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    vale_ate: Option<String>,
    usos_ate: Option<i32>,
    parado: bool,
}

/// `PUT /plataforma/cupons/{id}`: o prazo, quantas clínicas, e parar ou voltar. O desconto em si não muda.
pub async fn muda(
    State(casa): State<Casa>,
    Cobra(q): Cobra,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<Json<Value>> {
    let (vale_ate, usos_ate) = (prazo(m.vale_ate.as_deref())?, quantas(m.usos_ate)?);
    let mut tx = casa.tx().await?;
    let antes = um(&mut tx, id).await?;
    let mudou = sqlx::query(
        "update cupons set vale_ate = $3, usos_ate = $4, versao = versao + 1, \
           cortado_em = case when $5 then coalesce(cortado_em, now()) end where id = $1 and versao = $2",
    )
    .bind(id)
    .bind(m.versao)
    .bind(vale_ate)
    .bind(usos_ate)
    .bind(m.parado)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let estava = antes["estado"] == "parado";
    let faz = match (estava, m.parado) {
        (false, true) => "parou",
        (true, false) => "voltou",
        _ => "mudou",
    };
    let d = json!({ "codigo": antes["codigo"], "faz": faz, "vale_ate": vale_ate.map(|d| d.to_string()), "usos_ate": usos_ate });
    historia(&mut tx, &q, "mudou_cupom", None, d).await?;
    let v = um(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use time::macros::date;

    use super::*;

    fn cupom(por_cento: Option<i16>, valor: Option<i64>, meses: i16) -> Cupom {
        Cupom { id: Uuid::nil(), codigo: "VOLTA20".into(), por_cento, valor, meses }
    }

    #[test]
    fn mes_curto_fica_no_ultimo_dia() {
        assert_eq!(mais_meses(date!(2027 - 01 - 31), 1), date!(2027 - 02 - 28));
        assert_eq!(mais_meses(date!(2027 - 01 - 31), 2), date!(2027 - 03 - 31));
        assert_eq!(mais_meses(date!(2026 - 12 - 30), 14), date!(2028 - 02 - 29));
        assert_eq!(mais_meses(date!(2026 - 12 - 05), 0), date!(2026 - 12 - 05));
    }

    /// O cupom de tantos meses dá exatamente tantas cobranças, qualquer que seja o dia, e um dia para cá ou para lá não
    /// muda a conta.
    #[test]
    fn tantos_meses_sao_tantas_cobrancas() {
        let mut dia = date!(2026 - 12 - 01);
        for _ in 0..800 {
            for meses in [1, 2, 3, 12, 36] {
                let ate = cupom(Some(20), None, meses).em(20_000, dia).unwrap().ate;
                for primeira in [dia.previous_day().unwrap(), dia, dia.next_day().unwrap()] {
                    assert_eq!(i32::from(vezes(primeira, ate)), i32::from(meses), "{dia} {primeira}");
                }
            }
            dia = dia.next_day().unwrap();
        }
        assert_eq!(vezes(date!(2027 - 02 - 01), date!(2027 - 01 - 31)), 0, "acabou antes da primeira");
    }

    #[test]
    fn a_conta_do_desconto() {
        let dia = date!(2027 - 01 - 14);
        let tira = |c: &Cupom, cheio| c.em(cheio, dia).map(|d| d.valor);
        assert_eq!(tira(&cupom(Some(20), None, 3), 19_990), Some(3_998));
        assert_eq!(tira(&cupom(Some(15), None, 3), 333), Some(50), "meio centavo sobe");
        assert_eq!(tira(&cupom(None, Some(5_000), 3), 19_990), Some(5_000));
        // Sobraria menos do que dá para cobrar: neste plano ele não serve.
        assert_eq!(tira(&cupom(None, Some(5_000), 3), 5_049), None);
        assert_eq!(tira(&cupom(None, Some(5_000), 3), 5_050), Some(5_000));
        assert_eq!(tira(&cupom(None, Some(5_000), 3), 100), None);
    }

    #[test]
    fn dinheiro_como_se_le() {
        assert_eq!(reais(19_990), "R$ 199,90");
        assert_eq!(reais(123_400), "R$ 1.234");
        assert_eq!(reais(123_456_705), "R$ 1.234.567,05");
    }

    #[test]
    fn o_codigo_como_a_pessoa_digita() {
        assert_eq!(codigo(" volta-20 ").unwrap(), "VOLTA20");
        assert_eq!(codigo("Volta 20").unwrap(), "VOLTA20");
        for ruim in ["", "ab", "VOLTÁ20", "a_b_c", &"X".repeat(21)] {
            assert!(codigo(ruim).is_err(), "{ruim}");
        }
    }
}
