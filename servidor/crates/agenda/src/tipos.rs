//! O que as rotas da agenda dividem: datas, o compromisso e a escrita do histórico.

use nucleo::{Erro, Resposta, Sessao, banco::Tx, novo_id};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::situacao::Situacao;

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// Dia puro da clínica: `2026-12-21`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Dia(#[serde(with = "dia")] pub Date);

/// Instante com fuso: `2026-12-21T10:15:00Z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, sqlx::Type)]
#[serde(transparent)]
#[sqlx(transparent)]
pub struct Hora(#[serde(with = "time::serde::rfc3339")] pub OffsetDateTime);

/// Separa "não veio" (`None`) de "veio vazio" (`Some(None)`): o segundo limpa o campo.
///
/// # Errors
/// Quando o valor não é do tipo certo.
#[allow(clippy::option_option)]
pub fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Serialize)]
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

#[derive(Debug, Serialize, FromRow)]
pub struct Pessoa {
    #[sqlx(rename = "paciente_id")]
    pub id: Uuid,
    #[sqlx(rename = "paciente_nome")]
    pub nome: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Compromisso {
    pub id: Uuid,
    #[sqlx(flatten)]
    pub paciente: Pessoa,
    pub profissional_id: Uuid,
    pub sala_id: Option<Uuid>,
    pub tipo_id: Uuid,
    pub inicio: Hora,
    pub fim: Hora,
    pub situacao: Situacao,
    pub encaixe: bool,
    pub nota: Option<String>,
    pub chegou_em: Option<Hora>,
    pub comecou_em: Option<Hora>,
    pub terminou_em: Option<Hora>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub convenio_id: Option<Uuid>,
    /// Desta vez a pessoa paga do bolso dela, mesmo com convênio na ficha. Sem isto e sem convênio, vale a ficha.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub particular: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub equipamento_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serie_id: Option<Uuid>,
    /// Qual da série é este: o 3 de "3 de 10".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serie_n: Option<i16>,
    /// A senha que a pessoa recebeu ao chegar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub senha: Option<i16>,
    /// Quantos minutos o paciente avisou que vai atrasar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atraso_min: Option<i16>,
    /// Foi a própria pessoa quem confirmou ou desmarcou, no celular dela.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pelo_celular: bool,
    /// Foi a própria pessoa quem marcou, pelo link.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub marcou_sozinho: bool,
    /// Pelo tipo, ou porque este horário foi combinado assim.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub por_video: bool,
    pub versao: i32,
}

/// Colunas do `Compromisso`, com `c` compromissos e `p` pacientes.
macro_rules! colunas {
    () => {
        "c.id, c.paciente_id, coalesce(p.nome_social, p.nome) as paciente_nome, c.profissional_id, c.sala_id, \
         c.tipo_id, c.inicio, c.fim, c.situacao, c.encaixe, c.nota, c.chegou_em, c.comecou_em, c.terminou_em, \
         c.convenio_id, c.particular, c.equipamento_id, c.serie_id, c.serie_n, c.senha, c.atraso_min, \
         coalesce(c.motivo in ('Confirmou pelo celular', 'Desmarcou pelo celular', 'Pediu outro dia pelo celular'), false) \
         as pelo_celular, c.marcou_sozinho, \
         coalesce(c.por_video, (select t.por_video from tipos_atendimento t where t.id = c.tipo_id)) as por_video, c.versao"
    };
}
pub(crate) use colunas;

pub async fn le_compromisso(tx: &mut Tx, id: Uuid) -> Resposta<Option<Compromisso>> {
    Ok(sqlx::query_as(concat!(
        "select ",
        colunas!(),
        " from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
          where c.id = $1"
    ))
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Uma mudança: o que vai para o histórico e o aviso que sai para as telas.
pub struct Mudanca {
    pub acao: &'static str,
    /// Serve de alvo no histórico e de tipo no aviso.
    pub alvo: &'static str,
    pub id: Uuid,
    pub versao: i32,
    pub detalhe: Value,
    pub avisa: bool,
}

/// Faz `auditoria::registra` e `eventos::publica` numa ida só ao banco: sem isto, marcar um horário custaria
/// cinco idas, e a regra é quatro. `avisa` é a função do banco com o mesmo recado do núcleo.
pub async fn registra_e_avisa(tx: &mut Tx, s: &Sessao, m: Mudanca) -> Resposta<()> {
    sqlx::query(
        "with h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
                    values ($1, $2, $3, $4, $5, $6, $7)) \
         select avisa($5, $6, $8) where $9",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(m.acao)
    .bind(m.alvo)
    .bind(m.id)
    .bind(m.detalhe)
    .bind(m.versao)
    .bind(m.avisa)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Troca a regra do banco que barrou por um recado claro.
pub fn traduz(e: Erro) -> Erro {
    match e.regra() {
        Some("sem_choque_profissional") => Erro::conflito(
            "horario_ocupado",
            "Este horário já tem alguém. Escolha outro ou marque como encaixe.",
        ),
        Some("sem_choque_sala") => Erro::conflito(
            "sala_ocupada",
            "A sala está ocupada neste horário. Escolha outra sala ou outro horário.",
        ),
        Some("sem_choque_equipamento") => Erro::conflito(
            "equipamento_ocupado",
            "O equipamento está em uso neste horário. Escolha outro horário ou outro equipamento.",
        ),
        Some("teto_de_encaixe") => Erro::conflito(
            "teto_de_encaixe",
            "Os encaixes deste dia já chegaram ao limite de quem atende. Escolha outro dia ou fale com a gerência.",
        ),
        Some("um_chamado_por_pessoa") => {
            Erro::conflito("ja_chamado", "Esta pessoa já foi chamada para esta vaga e ainda não respondeu.")
        }
        Some("motivo_repetido") => Erro::conflito("nome_repetido", "Já existe um com este nome."),
        Some("bloqueado") => {
            Erro::conflito("bloqueado", "Este horário está bloqueado. Escolha outro ou tire o bloqueio.")
        }
        Some("tem_compromisso") => Erro::conflito(
            "tem_compromisso",
            "Já há gente marcada neste período. Remarque antes ou bloqueie assim mesmo.",
        ),
        Some("paciente_cpf") => Erro::conflito(
            "cpf_repetido",
            "Este CPF já está em outra ficha. Procure a pessoa antes de criar.",
        ),
        // Id que não existe ou é de outra clínica dá no mesmo: não contamos qual dos dois.
        Some(r) if r.ends_with("_fkey") => Erro::NaoEncontrado,
        _ => e,
    }
}

/// A gerência pode passar do limite de encaixes que ela mesma definiu, dizendo que é isso que quer.
pub async fn libera_teto(tx: &mut Tx, s: &Sessao, acima: bool) -> Resposta<()> {
    if acima {
        s.exige(nucleo::Permissao::GerenciarEquipe)?;
        sqlx::query("select set_config('app.acima_do_teto', 'sim', true)").execute(&mut **tx).await?;
    }
    Ok(())
}

/// Tira espaço das pontas, vazio vira nada, e recusa o que passa do limite.
pub fn texto(t: Option<String>, limite: usize, campo: &str) -> Resposta<Option<String>> {
    let t = t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if t.as_ref().is_some_and(|t| t.chars().count() > limite) {
        return Err(Erro::invalido("texto_longo", format!("{campo}: use até {limite} letras.")));
    }
    Ok(t)
}

/// Um horário tem um pagador só: ou o convênio escolhido, ou a própria pessoa.
pub fn confere_quem_paga(convenio: Option<Uuid>, particular: bool) -> Resposta<()> {
    if particular && convenio.is_some() {
        return Err(Erro::invalido("quem_paga_invalido", "Escolha particular ou um convênio, não os dois."));
    }
    Ok(())
}

/// Período com pé no chão: erro de digitação no ano não vira linha no banco.
pub fn confere_periodo(inicio: Hora, fim: Hora) -> Resposta<()> {
    if fim <= inicio || !(2000..2200).contains(&inicio.0.year()) || !(2000..2200).contains(&fim.0.year()) {
        return Err(Erro::invalido("periodo_invalido", "Confira a data e a hora."));
    }
    Ok(())
}
