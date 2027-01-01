//! A confirmação com memória: quem pediu, quando, por onde e o que ouviu. A fila junta o que a equipe pediu à mão
//! com o que saiu pela fila de mensagens, para ninguém pedir duas vezes a mesma coisa.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::tipos::{Dia, Hora, Mudanca, Pessoa, registra_e_avisa, traduz};

/// Hora do dia de trabalho anterior até quando se espera o sim.
const LIMITE_PADRAO: i32 = 17;
const PAGINA: i64 = 300;

/// A última resposta da pessoa sobre receber mensagem. Quem nunca respondeu aceita, como no resto do sistema.
pub async fn aceita_mensagem(tx: &mut Tx, paciente: Uuid) -> Resposta<bool> {
    Ok(sqlx::query_scalar(
        "select coalesce((select c.aceita from consentimentos c where c.paciente_id = $1 and c.finalidade = 'mensagens' \
                          order by c.quando desc, c.id desc limit 1), true)",
    )
    .bind(paciente)
    .fetch_one(&mut **tx)
    .await?)
}

pub fn nao_quer() -> Erro {
    Erro::conflito(
        "paciente_nao_quer",
        "Esta pessoa pediu para não receber mensagens. Ligue ou fale com ela.",
    )
}

#[derive(Serialize, FromRow)]
pub struct Falta {
    compromisso_id: Uuid,
    #[sqlx(flatten)]
    paciente: Pessoa,
    profissional_id: Uuid,
    tipo_id: Uuid,
    inicio: Hora,
    versao: i32,
    por_video: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    telefone: Option<String>,
    aceita_mensagem: bool,
    quantos: i64,
    /// `{id, por, quando, quem, resposta}`. Sem `quem`, foi a rotina que mandou.
    ultimo: Option<Jsonb<Value>>,
    /// Até quando a clínica espera o sim. Quem marcou depois da hora limite acabou de dizer que vem: vale até o horário.
    ate: Hora,
    passou: bool,
}

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Periodo>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let dias = (q.ate.0 - q.de.0).whole_days();
    if !(0..=14).contains(&dias) {
        return Err(Erro::invalido("periodo_longo", "Escolha até 15 dias."));
    }
    let mut tx = app.tx(&s).await?;
    let limite: i32 =
        sqlx::query_scalar("select (valor #>> '{}')::int from ajustes where chave = 'confirma_ate'")
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or(LIMITE_PADRAO);
    let itens: Vec<Falta> = sqlx::query_as(
        "select c.id as compromisso_id, c.paciente_id, coalesce(p.nome_social, p.nome) as paciente_nome, c.profissional_id, \
                c.tipo_id, c.inicio, c.versao, \
                coalesce(c.por_video, (select t.por_video from tipos_atendimento t where t.clinica_id = c.clinica_id and t.id = c.tipo_id)) as por_video, \
                case when $5 then p.telefone end as telefone, \
                coalesce(k.aceita, true) as aceita_mensagem, coalesce(u.quantos, 0) as quantos, u.ultimo, l.ate, l.ate <= now() as passou \
         from compromissos c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
         left join lateral (select x.aceita from consentimentos x where x.clinica_id = c.clinica_id and x.paciente_id = c.paciente_id \
                              and x.finalidade = 'mensagens' order by x.quando desc, x.id desc limit 1) k on true \
         left join lateral ( \
           select count(*) as quantos, (array_agg(jsonb_build_object('id', y.id, 'por', y.por, 'quando', y.quando, 'quem', y.quem, 'resposta', y.resposta) \
                                         order by y.quando desc))[1] as ultimo \
           from (select d.id, d.por, d.quando, (select e.nome from usuarios e where e.id = d.usuario_id) as quem, d.resposta \
                 from pedidos_confirmacao d where d.clinica_id = c.clinica_id and d.compromisso_id = c.id and d.inicio = c.inicio \
                 union all \
                 select null, 'mensagem', coalesce(m.enviada_em, m.criada_em), (select e.nome from usuarios e where e.id = m.aprovada_por), null \
                 from mensagens m where m.clinica_id = c.clinica_id and m.paciente_id = c.paciente_id \
                   and m.assunto = 'confirmacao' and m.assunto_id = c.id and m.situacao in ('aprovada','enviada') \
                   and coalesce(m.enviada_em, m.criada_em) >= coalesce(( \
                     select min(h.quando) from auditoria h where h.clinica_id = c.clinica_id and h.alvo_id = c.id and h.alvo = 'compromisso' \
                       and h.acao = 'mudou_de_lugar' and (h.detalhe ->> 'inicio')::timestamptz = c.inicio), '-infinity')) y) u on true \
         cross join lateral (select greatest(c.criado_em, (select max(h.quando) from auditoria h where h.clinica_id = c.clinica_id \
                              and h.alvo_id = c.id and h.alvo = 'compromisso' and h.acao = 'mudou_de_lugar')) as em) marcou \
         cross join lateral ( \
           select (coalesce((select max(g.d)::date from generate_series((c.inicio at time zone $3)::date - 7, (c.inicio at time zone $3)::date - 1, interval '1 day') g(d) \
                             where exists (select 1 from horarios_clinica h where h.dia = extract(dow from g.d)::int) \
                               and not exists (select 1 from feriados f where f.dia = g.d::date)), \
                            (c.inicio at time zone $3)::date - 1) + make_interval(hours => $4)) at time zone $3 as ate) k0 \
         cross join lateral (select case when marcou.em < k0.ate then k0.ate else c.inicio end as ate) l \
         where c.situacao = 'marcado' and c.inicio > now() \
           and c.inicio >= $1::date::timestamp at time zone $3 and c.inicio < ($2::date + 1)::timestamp at time zone $3 \
         order by c.inicio, c.id limit $6",
    )
    .bind(q.de)
    .bind(q.ate)
    .bind(&s.clinica.fuso)
    .bind(limite)
    .bind(s.exige(Permissao::VerFichaPaciente).is_ok())
    .bind(PAGINA)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "limite_hora": limite, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Pedir {
    id: Option<Uuid>,
    por: Por,
    /// O que se ouviu, quando ainda não é sim nem não.
    resposta: Option<Ouviu>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Por {
    Mensagem,
    Ligacao,
    Pessoalmente,
}

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Ouviu {
    NaoAtendeu,
    VaiVer,
}

pub async fn pede(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
    Corpo(p): Corpo<Pedir>,
) -> Resposta<(StatusCode, Json<Value>)> {
    if s.exige(Permissao::EditarAgenda).is_err() {
        s.exige(Permissao::MovimentarFila)?;
    }
    let id = p.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let c: Option<(Uuid, String)> =
        sqlx::query_as("select paciente_id, situacao from compromissos where id = $1")
            .bind(compromisso)
            .fetch_optional(&mut *tx)
            .await?;
    let (paciente, situacao) = c.ok_or(Erro::NaoEncontrado)?;
    if situacao != "marcado" {
        return Err(Erro::conflito("passo_invalido", "Este horário já não espera confirmação."));
    }
    if p.por == Por::Mensagem && !aceita_mensagem(&mut tx, paciente).await? {
        return Err(nao_quer());
    }
    let novo = sqlx::query(
        "insert into pedidos_confirmacao (clinica_id, id, compromisso_id, paciente_id, inicio, por, resposta, usuario_id) \
         select $1, $2, c.id, c.paciente_id, c.inicio, $4, $5, $6 from compromissos c where c.id = $3 \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(compromisso)
    .bind(p.por)
    .bind(p.resposta)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if novo.rows_affected() > 0 {
        let detalhe = json!({ "compromisso_id": compromisso, "por": p.por, "resposta": p.resposta });
        let m = Mudanca { acao: "pediu", alvo: "confirmacao", id, versao: 1, detalhe, avisa: true };
        registra_e_avisa(&mut tx, &s, m).await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}
