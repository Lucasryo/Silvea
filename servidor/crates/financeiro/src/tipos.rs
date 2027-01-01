//! O que as rotas do financeiro dividem: datas, mês, lista, histórico e recado do banco.

use nucleo::{Erro, Resposta, Sessao};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as _};
use sqlx::{Postgres, postgres::PgArguments, query::QueryScalar, types::Json};
use time::{Date, Month, OffsetDateTime};
use uuid::Uuid;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "nucleo::hora")] pub OffsetDateTime);

/// Mês: `2026-12`. No banco é o primeiro dia dele.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct Mes(Date);

const NOMES: [&str; 12] = [
    "janeiro",
    "fevereiro",
    "março",
    "abril",
    "maio",
    "junho",
    "julho",
    "agosto",
    "setembro",
    "outubro",
    "novembro",
    "dezembro",
];

impl Mes {
    pub fn de(d: Date) -> Self {
        Self(d.replace_day(1).unwrap_or(d))
    }
    pub fn antes(self) -> Self {
        Self::de(self.0 - time::Duration::days(1))
    }
    pub fn ultimo(self) -> Dia {
        Dia(self.0.replace_day(self.0.month().length(self.0.year())).unwrap_or(self.0))
    }
    pub fn nome(self) -> &'static str {
        NOMES[usize::from(u8::from(self.0.month())) - 1]
    }
}

impl std::fmt::Display for Mes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}", self.0.year(), u8::from(self.0.month()))
    }
}

impl std::str::FromStr for Mes {
    type Err = ();
    fn from_str(t: &str) -> Result<Self, ()> {
        let (a, m) = t.split_once('-').filter(|(a, m)| a.len() == 4 && m.len() == 2).ok_or(())?;
        let numero = |t: &str| t.bytes().all(|b| b.is_ascii_digit()).then(|| t.parse::<u16>().ok()).flatten();
        let ano = numero(a).filter(|a| (2000..2200).contains(a)).ok_or(())?;
        let mes = numero(m).and_then(|m| u8::try_from(m).ok()).ok_or(())?;
        let mes = Month::try_from(mes).map_err(|_| ())?;
        Date::from_calendar_date(ano.into(), mes, 1).map(Self).map_err(|_| ())
    }
}

impl Serialize for Mes {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Mes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let t = std::borrow::Cow::<str>::deserialize(d)?;
        t.parse().map_err(|()| D::Error::custom("mês"))
    }
}

/// Separa "não veio" (`None`) de "veio vazio" (`Some(None)`): o segundo limpa o campo.
///
/// # Errors
/// Quando o valor não é do tipo certo.
#[allow(clippy::option_option)]
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Debug, Serialize)]
pub struct Lista<T> {
    pub itens: Vec<T>,
    pub cursor: Option<Uuid>,
}

impl<T> Lista<T> {
    /// Quem busca pede um a mais: se ele veio, há outra página.
    pub fn corta(mut itens: Vec<T>, limite: usize, id: impl Fn(&T) -> Uuid) -> Self {
        let tem_mais = itens.len() > limite;
        itens.truncate(limite);
        let cursor = itens.last().filter(|_| tem_mais).map(id);
        Self { itens, cursor }
    }
}

/// Uma pessoa, um convênio ou um procedimento: o id e como se chama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nome {
    pub id: Uuid,
    pub nome: String,
}
pub type NomeDoBanco = Option<Json<Nome>>;

/// Fecha uma escrita com o histórico e o aviso ao vivo no mesmo comando, numa ida só ao banco.
///
/// Vem depois de um `with ... m as (...)`, e `m` devolve `id`, `versao` e `detalhe` de cada linha que mudou.
/// Em toda escrita, `$1` é a clínica, `$2` a pessoa: use `escrita`. O comando devolve a versão nova, ou nada
/// quando nenhuma linha mudou. O aviso leva só o id e a versão.
macro_rules! com_historico {
    ($acao:literal, $alvo:literal) => {
        concat!(
            ", h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                 select $1, id_em_ordem(), $2, '",
            $acao,
            "', '",
            $alvo,
            "', m.id, m.detalhe from m) select avisa('",
            $alvo,
            "', m.id, m.versao) from m"
        )
    };
}
pub(crate) use com_historico;

/// Comando de escrita já com `$1` clínica e `$2` pessoa. Os outros valores começam em `$3`.
pub fn escrita<'q>(sql: &'static str, s: &Sessao) -> QueryScalar<'q, Postgres, i32, PgArguments> {
    sqlx::query_scalar(sql).bind(s.clinica.id).bind(s.usuario)
}

pub fn tem_recibo() -> Erro {
    Erro::conflito("tem_recibo", "Este pagamento tem recibo valendo. Cancele o recibo antes.")
}
pub fn tem_nota() -> Erro {
    Erro::conflito("tem_nota", "Este pagamento tem nota de serviço. Tire a nota da fila ou cancele antes.")
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: Erro) -> Erro {
    match e.regra() {
        Some("convenio_repetido" | "procedimento_repetido") => {
            Erro::conflito("nome_repetido", "Já existe um com este nome.")
        }
        Some("desconto_maior") => Erro::invalido("desconto_maior", "O desconto passa do total."),
        Some("total_alto") => Erro::invalido("valor_alto", "O total passa do limite do sistema."),
        Some("parcelas_demais") => Erro::invalido("parcelas_demais", "São parcelas demais para este valor."),
        Some("taxa_maior") => Erro::invalido("taxa_maior", "A taxa passa do valor."),
        Some("desconto_da_linha") => {
            Erro::invalido("desconto_maior", "Os descontos passam do valor do atendimento.")
        }
        Some("sessoes_demais") => Erro::invalido("sessoes_demais", "Passou das sessões autorizadas."),
        Some("estorno_maior") => {
            Erro::invalido("estorno_maior", "A devolução passa do que ainda resta deste pagamento.")
        }
        Some("ja_devolvido") => Erro::conflito(
            "ja_devolvido",
            "Parte deste dinheiro já foi devolvida. Desfaça a devolução, ou devolva o que falta.",
        ),
        Some("tem_recibo") => tem_recibo(),
        Some("tem_nota") => tem_nota(),
        Some("uma_regra_por_vez") => Erro::conflito(
            "regra_repetida",
            "Já existe uma regra assim valendo neste período. Encerre aquela antes.",
        ),
        Some("mes_fechado") => {
            Erro::conflito("mes_fechado", "Este mês já foi fechado. Lance um ajuste no mês seguinte.")
        }
        Some("caixa_fechado") => Erro::conflito(
            "caixa_fechado",
            "O caixa deste mês já foi fechado. Use um dia do mês aberto, ou reabra o mês antes.",
        ),
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.contains("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    Ok(t)
}

/// Texto que não pode faltar, com um mínimo de letras.
pub fn texto_certo(t: String, minimo: usize, limite: usize, campo: &str) -> Resposta<String> {
    texto(Some(t), limite, campo)?
        .filter(|t| t.chars().count() >= minimo)
        .ok_or_else(|| Erro::invalido("falta_texto", format!("{campo}: escreva ao menos {minimo} letras.")))
}

/// Motivo de quem desfaz: vai para o histórico e para o ajuste do repasse.
pub fn motivo(t: Option<String>) -> Resposta<String> {
    texto(t, 200, "Motivo")?
        .filter(|t| t.chars().count() >= 5)
        .ok_or_else(|| Erro::invalido("falta_motivo", "Diga o motivo."))
}

/// Dia com pé no chão: erro de digitação no ano não vira linha no banco.
pub fn confere_dia(d: Option<Dia>) -> Resposta<()> {
    if d.is_some_and(|d| !(2000..2200).contains(&d.0.year())) {
        return Err(Erro::invalido("dia_invalido", "Confira a data."));
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mes_vai_e_volta() {
        let m: Mes = serde_json::from_str("\"2026-12\"").unwrap();
        assert_eq!((m.to_string(), m.nome()), ("2026-12".into(), "dezembro"));
        assert_eq!(serde_json::to_string(&m.ultimo()).unwrap(), "\"2026-12-31\"");
        let f: Mes = "2028-02".parse().unwrap();
        assert_eq!(serde_json::to_string(&f.ultimo()).unwrap(), "\"2028-02-29\"");
        for ruim in
            ["2026-13", "2026-00", "26-12", "2026-1", "1999-12", "2026-12-01", "", "+026-12", "2026-+1"]
        {
            assert!(ruim.parse::<Mes>().is_err(), "{ruim}");
        }
    }
}
