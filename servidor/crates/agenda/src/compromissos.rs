//! Marcar, mudar de lugar e andar com a fila. Choque de horário e bloqueio são regras do banco.

use std::sync::Arc;

use axum::{Extension, Json, extract::State, http::StatusCode};
use financeiro::{
    fica::{Volta, no_caixa},
    refaz,
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    grade::Memoria,
    situacao::{self, Situacao},
    tipos::{
        Compromisso, Hora, Mudanca, colunas, confere_periodo, confere_quem_paga, le_compromisso, libera_teto,
        registra_e_avisa, texto, traduz, veio,
    },
};

#[derive(Deserialize)]
pub struct Marcar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    profissional_id: Uuid,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    tipo_id: Uuid,
    /// Sem convênio aqui e sem `particular`, vale o da ficha.
    convenio_id: Option<Uuid>,
    #[serde(default)]
    particular: bool,
    equipamento_id: Option<Uuid>,
    inicio: Hora,
    duracao_min: Option<i32>,
    #[serde(default)]
    encaixe: bool,
    nota: Option<String>,
    espera_id: Option<Uuid>,
    /// A pessoa acabou de dizer sim: entra confirmado, sem ligação depois.
    #[serde(default)]
    confirmado: bool,
    /// Só este horário foge do jeito do tipo.
    por_video: Option<bool>,
    /// A gerência passa do limite de encaixes do dia.
    #[serde(default)]
    acima_do_teto: bool,
}

pub fn confere_duracao(d: Option<i32>) -> Resposta<()> {
    if d.is_some_and(|d| !(5..=720).contains(&d)) {
        return Err(Erro::invalido("duracao_invalida", "A duração vai de 5 minutos a 12 horas."));
    }
    Ok(())
}

pub async fn um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Compromisso>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let c = le_compromisso(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(c))
}

pub async fn marca(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Corpo(m): Corpo<Marcar>,
) -> Resposta<(StatusCode, Json<Compromisso>)> {
    s.exige(Permissao::EditarAgenda)?;
    confere_duracao(m.duracao_min)?;
    confere_periodo(m.inicio, Hora(m.inicio.0 + time::Duration::MINUTE))?;
    confere_quem_paga(m.convenio_id, m.particular)?;
    let repetivel = m.id;
    let c = match insere(&app, &s, m).await {
        Ok(c) => c,
        // Pedido repetido pode bater na regra que ele mesmo criou, ou num bloqueio que veio depois.
        Err(e) => match (repetivel, e.regra()) {
            (Some(id), Some(_)) => {
                let mut tx = app.tx(&s).await?;
                let feito = le_compromisso(&mut tx, id).await?;
                tx.commit().await?;
                feito.ok_or_else(|| traduz(e))?
            }
            _ => return Err(traduz(e)),
        },
    };
    memoria.esquece(s.clinica.id).await;
    Ok((StatusCode::CREATED, Json(c)))
}

async fn insere(app: &App, s: &Sessao, m: Marcar) -> Resposta<Compromisso> {
    let id = m.id.unwrap_or_else(novo_id);
    let nota = texto(m.nota, 500, "Nota")?;
    let mut tx = app.tx(s).await?;
    libera_teto(&mut tx, s, m.acima_do_teto).await?;
    let novo = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, \
                                              inicio, fim, encaixe, nota, criado_por, convenio_id, equipamento_id, situacao, por_video, particular) \
           select $1, $2, $3, d.id, case when $5 then $6 else d.sala_id end, t.id, $8, \
                  $8 + make_interval(mins => coalesce($9, pt.duracao_min, t.duracao_min)), $10, $11, $12, $13, $14, \
                  case when $15 then 'confirmado' else 'marcado' end, nullif($16, t.por_video), $17 \
           from profissionais d join tipos_atendimento t on t.id = $7 and t.ativo \
           left join profissional_tipos pt on pt.profissional_id = d.id and pt.tipo_id = t.id \
           where d.id = $4 and d.ativo \
           on conflict (clinica_id, id) do nothing returning *) \
         select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.paciente_id)
    .bind(m.profissional_id)
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.tipo_id)
    .bind(m.inicio)
    .bind(m.duracao_min)
    .bind(m.encaixe)
    .bind(nota)
    .bind(s.usuario)
    .bind(m.convenio_id)
    .bind(m.equipamento_id)
    .bind(m.confirmado)
    .bind(m.por_video)
    .bind(m.particular)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(c) = novo else {
        // Nada entrou: ou é o mesmo pedido de novo, ou o profissional ou o tipo não existem.
        let feito = le_compromisso(&mut tx, id).await?.ok_or(Erro::NaoEncontrado);
        tx.commit().await?;
        return feito;
    };
    let detalhe = json!({ "inicio": c.inicio, "profissional_id": c.profissional_id, "encaixe": c.encaixe });
    // Primeiro o horário: é ele que dá nome ao passo, e a espera volta junto quando se desfaz.
    registra_e_avisa(&mut tx, s, mudanca("marcou", &c, detalhe)).await?;
    if let Some(espera) = m.espera_id {
        let saiu = sqlx::query(
            "update espera set situacao = 'marcado', compromisso_id = $2, versao = versao + 1 \
             where id = $1 and paciente_id = $3 and situacao = 'esperando'",
        )
        .bind(espera)
        .bind(id)
        .bind(m.paciente_id)
        .execute(&mut *tx)
        .await?;
        // Outra pessoa já marcou este paciente: melhor avisar do que marcar duas vezes.
        if saiu.rows_affected() == 0 {
            return Err(Erro::NaoEncontrado);
        }
        let m = Mudanca {
            acao: "saiu_da_espera",
            alvo: "espera",
            id: espera,
            versao: 0,
            detalhe: json!({ "compromisso_id": id }),
            avisa: true,
        };
        registra_e_avisa(&mut tx, s, m).await?;
    }
    tx.commit().await?;
    Ok(c)
}

pub fn mudanca(acao: &'static str, c: &Compromisso, detalhe: serde_json::Value) -> Mudanca {
    Mudanca { acao, alvo: "compromisso", id: c.id, versao: c.versao, detalhe, avisa: true }
}

pub async fn fecha(
    mut tx: Tx,
    s: &Sessao,
    acao: &'static str,
    c: &Compromisso,
    detalhe: serde_json::Value,
) -> Resposta<()> {
    registra_e_avisa(&mut tx, s, mudanca(acao, c, detalhe)).await?;
    tx.commit().await?;
    Ok(())
}

/// Nenhuma linha mudou. Diz por quê.
pub async fn por_que(tx: &mut Tx, id: Uuid, versao: i32, para: Option<Situacao>) -> Erro {
    let r = sqlx::query_as::<_, (Situacao, i32)>("select situacao, versao from compromissos where id = $1")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await;
    match r {
        Err(e) => e.into(),
        Ok(None) => Erro::NaoEncontrado,
        Ok(Some((_, v))) if v != versao => Erro::VersaoAntiga,
        // A versão está certa e o passo existe: só a evolução encerrada segura quem já terminou.
        Ok(Some((Situacao::Finalizado, _))) if para == Some(Situacao::Atendimento) => Erro::conflito(
            "tem_evolucao",
            "A evolução deste atendimento já foi encerrada. Para completar, escreva um complemento (adendo) no prontuário.",
        ),
        Ok(Some((de, _))) => Erro::conflito(
            "passo_invalido",
            format!("Este horário está como {}. Não dá para fazer isto.", de.nome()),
        ),
    }
}

#[derive(Deserialize, Default)]
pub struct Mover {
    versao: i32,
    inicio: Option<Hora>,
    duracao_min: Option<i32>,
    profissional_id: Option<Uuid>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    sala_id: Option<Option<Uuid>>,
    /// Sem ele, quem era encaixe e foi para uma hora livre deixa de ser.
    encaixe: Option<bool>,
    /// Trocar o tipo não muda o tempo reservado: quem quer outro tempo manda `duracao_min`.
    tipo_id: Option<Uuid>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    convenio_id: Option<Option<Uuid>>,
    /// Escolher um convênio, ou voltar para o da ficha (`convenio_id` nulo), desliga o particular sozinho.
    particular: Option<bool>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    equipamento_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    #[allow(clippy::option_option)]
    nota: Option<Option<String>>,
    por_video: Option<bool>,
    #[serde(default)]
    acima_do_teto: bool,
    /// O atendimento já aconteceu, e a pessoa leu o que a troca faz com a conta dele.
    #[serde(default)]
    conferido: bool,
    /// A guia já foi entregue: `refaz` ou `fica`.
    guia: Option<refaz::Guia>,
}

/// O que se pergunta antes de trocar o serviço, quem atendeu ou quem paga.
#[derive(Deserialize)]
pub struct Troca {
    tipo_id: Option<Uuid>,
    profissional_id: Option<Uuid>,
    convenio_id: Option<Uuid>,
    particular: Option<bool>,
    /// Voltar para o convênio da ficha.
    #[serde(default)]
    da_ficha: bool,
    guia: Option<refaz::Guia>,
}

/// `GET /agenda/compromissos/{id}/conta`: o que a troca faz com a conta, a guia e o repasse de um atendimento que já
/// aconteceu. Faz a troca inteira e volta atrás: o que se lê aqui é o que acontece.
pub async fn ve_conta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(t): Busca<Troca>,
) -> Resposta<Json<refaz::Mudou>> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar("select versao from compromissos where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let m = Mover {
        versao,
        tipo_id: t.tipo_id,
        profissional_id: t.profissional_id,
        convenio_id: if t.da_ficha { Some(None) } else { t.convenio_id.map(Some) },
        particular: t.particular,
        guia: t.guia,
        ..Mover::default()
    };
    let (_, mudou) = muda(&mut tx, &s, id, m).await?;
    tx.rollback().await?;
    Ok(Json(mudou))
}

pub async fn move_(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mover>,
) -> Resposta<Json<Compromisso>> {
    s.exige(Permissao::EditarAgenda)?;
    let mut tx = app.tx(&s).await?;
    let conferido = m.conferido;
    let (c, mudou) = muda(&mut tx, &s, id, m).await?;
    if mudou.escolhe_guia || !conferido && !mudou.vazio() {
        return Err(Erro::conflito(
            "confira_a_conta",
            format!("Este atendimento já aconteceu. {} Confira antes de trocar.", mudou.por_extenso()),
        ));
    }
    tx.commit().await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(c))
}

/// Quem atendeu só muda depois de atendido se ninguém escreveu: a evolução é de quem assinou.
async fn troca_quem_atendeu(tx: &mut Tx, id: Uuid, novo: Uuid) -> Resposta<()> {
    let de_quem: Option<String> = sqlx::query_scalar(
        "select f.curto from atendimentos a join profissionais f on f.id = a.profissional_id \
         where a.compromisso_id = $1 and a.enganado_em is null and a.profissional_id <> $2 limit 1",
    )
    .bind(id)
    .bind(novo)
    .fetch_optional(&mut **tx)
    .await?;
    match de_quem {
        Some(quem) => Err(Erro::conflito(
            "tem_evolucao",
            format!("A evolução deste atendimento é de {quem}, e quem escreveu é quem atendeu."),
        )),
        None => Ok(()),
    }
}

async fn muda(tx: &mut Tx, s: &Sessao, id: Uuid, m: Mover) -> Resposta<(Compromisso, refaz::Mudou)> {
    confere_duracao(m.duracao_min)?;
    if let Some(i) = m.inicio {
        confere_periodo(i, Hora(i.0 + time::Duration::MINUTE))?;
    }
    confere_quem_paga(m.convenio_id.flatten(), m.particular == Some(true))?;
    let muda_nota = m.nota.is_some();
    let nota = texto(m.nota.flatten(), 500, "Nota")?;
    let muda_lugar = m.inicio.is_some()
        || m.duracao_min.is_some()
        || m.profissional_id.is_some()
        || m.sala_id.is_some()
        || m.equipamento_id.is_some()
        || m.encaixe.is_some();
    let muda_quem_paga = m.convenio_id.is_some() || m.particular.is_some();
    let muda_como = m.tipo_id.is_some() || muda_quem_paga || m.por_video.is_some();
    libera_teto(tx, s, m.acima_do_teto).await?;
    let muda_conta = m.tipo_id.is_some() || m.profissional_id.is_some() || muda_quem_paga;
    let (mut era, mut so_quem_atendeu) = (None, false);
    if muda_conta {
        let atendido: Option<bool> = sqlx::query_scalar(
            "select situacao in ('atendimento','finalizado') from compromissos where id = $1 for no key update",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
        era = refaz::visita(tx, id).await?;
        so_quem_atendeu = atendido == Some(true)
            && m.inicio.is_none()
            && m.duracao_min.is_none()
            && m.sala_id.is_none()
            && m.equipamento_id.is_none()
            && m.encaixe.is_none();
        if let Some(novo) = m.profissional_id.filter(|_| so_quem_atendeu) {
            troca_quem_atendeu(tx, id, novo).await?;
            // O encaixe de um atendimento que já aconteceu não ocupa a agenda de ninguém.
            sqlx::query("select set_config('app.acima_do_teto', 'sim', true)").execute(&mut **tx).await?;
        }
    }
    let c = sqlx::query_as::<_, Compromisso>(concat!(
        "with c as (update compromissos a set \
             inicio = coalesce($3, a.inicio), \
             fim = coalesce($3, a.inicio) + coalesce(make_interval(mins => $4), a.fim - a.inicio), \
             profissional_id = coalesce($5, a.profissional_id), \
             sala_id = case when $6 then $7 \
                            when $5 <> a.profissional_id and not $21 then (select d.sala_id from profissionais d where d.id = $5) \
                            else a.sala_id end, \
             encaixe = coalesce($8, $21 and $5 <> a.profissional_id and exists (select 1 from compromissos o \
                 where o.clinica_id = a.clinica_id and o.id <> a.id and o.situacao not in ('cancelado','faltou') and o.profissional_id = $5 \
                   and o.inicio < a.fim and o.fim > a.inicio) or a.encaixe and ($21 or not $11 or exists (select 1 from compromissos o \
                 where o.clinica_id = a.clinica_id and o.id <> a.id and o.situacao not in ('cancelado','faltou') \
                   and o.inicio > coalesce($3, a.inicio) - interval '12 hours' \
                   and o.inicio < coalesce($3, a.inicio) + coalesce(make_interval(mins => $4), a.fim - a.inicio) and o.fim > coalesce($3, a.inicio) \
                   and (o.profissional_id = coalesce($5, a.profissional_id) \
                        or o.sala_id = case when $6 then $7 when $5 <> a.profissional_id then (select d.sala_id from profissionais d where d.id = $5) else a.sala_id end \
                        or o.equipamento_id = case when $15 then $16 else a.equipamento_id end)))), nota = case when $9 then $10 else a.nota end, \
             tipo_id = coalesce($12, a.tipo_id), convenio_id = case when $20 then null when $13 then $14 else a.convenio_id end, \
             particular = coalesce($20, not $13 and a.particular), \
             equipamento_id = case when $15 then $16 else a.equipamento_id end, \
             situacao = case when a.situacao in ('confirmado','chegou') and ($3::timestamptz at time zone $18)::date <> (a.inicio at time zone $18)::date then 'marcado' else a.situacao end, \
             chegou_em = case when a.situacao = 'chegou' and ($3::timestamptz at time zone $18)::date <> (a.inicio at time zone $18)::date then null else a.chegou_em end, \
             senha = case when a.situacao = 'chegou' and ($3::timestamptz at time zone $18)::date <> (a.inicio at time zone $18)::date then null else a.senha end, \
             por_video = case when $19::boolean is null then a.por_video else nullif($19, \
                 (select t.por_video from tipos_atendimento t where t.id = coalesce($12, a.tipo_id))) end, \
             versao = a.versao + 1 \
           where a.id = $1 and a.versao = $2 \
             and (not $11 or $21 or a.situacao in ('marcado','confirmado','chegou')) \
             and (not $17 or a.situacao not in ('faltou','cancelado')) \
             and ($12 is null or exists (select 1 from tipos_atendimento t where t.id = $12 and t.ativo)) \
           returning *) \
         select ",
        colunas!(),
        " from c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(id)
    .bind(m.versao)
    .bind(m.inicio)
    .bind(m.duracao_min)
    .bind(m.profissional_id)
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.encaixe)
    .bind(muda_nota)
    .bind(nota)
    .bind(muda_lugar)
    .bind(m.tipo_id)
    .bind(m.convenio_id.is_some())
    .bind(m.convenio_id.flatten())
    .bind(m.equipamento_id.is_some())
    .bind(m.equipamento_id.flatten())
    .bind(muda_como)
    .bind(&s.clinica.fuso)
    .bind(m.por_video)
    .bind(m.particular)
    .bind(so_quem_atendeu)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(c) = c else { return Err(por_que(tx, id, m.versao, None).await) };
    let detalhe = json!({ "inicio": c.inicio, "fim": c.fim, "profissional_id": c.profissional_id,
        "sala_id": c.sala_id, "encaixe": c.encaixe, "tipo_id": c.tipo_id, "convenio_id": c.convenio_id, "particular": c.particular, "por_video": c.por_video });
    let acao = match (muda_lugar, m.tipo_id.is_some(), muda_quem_paga) {
        (true, ..) => "mudou_de_lugar",
        (_, true, _) => "mudou_o_tipo",
        (_, _, true) => "mudou_o_convenio",
        _ if m.por_video.is_some() => "mudou_o_jeito",
        _ => "mudou_a_nota",
    };
    registra_e_avisa(tx, s, mudanca(acao, &c, detalhe)).await?;
    let mudou = match era {
        Some(era) => refaz::conta(tx, s, id, &era, m.guia).await?,
        None => refaz::Mudou::default(),
    };
    Ok((c, mudou))
}

#[derive(Deserialize)]
pub struct Passo {
    versao: i32,
    para: Situacao,
    motivo: Option<String>,
    /// Um dos motivos da lista da clínica, para virar relatório.
    motivo_id: Option<Uuid>,
    /// A falta foi dita antes da hora marcada, e a pessoa confirmou que é isso mesmo.
    #[serde(default)]
    antes_da_hora: bool,
}

/// O passo existe e a versão é esta: quem segurou foi o relógio. Chegar, faltar, atender e terminar são do dia do
/// horário, contado no fuso da clínica.
async fn fora_da_hora(tx: &mut Tx, id: Uuid, p: &Passo, fuso: &str, edita: bool) -> Resposta<Option<Erro>> {
    let r: Option<(Situacao, i32, bool, bool, String)> = sqlx::query_as(
        "select situacao, versao, (inicio at time zone $2)::date > (now() at time zone $2)::date, inicio > now(), \
                to_char(inicio at time zone $2, 'DD/MM') from compromissos where id = $1",
    )
    .bind(id)
    .bind(fuso)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((de, versao, outro_dia, cedo, dia)) = r else { return Ok(None) };
    if versao != p.versao || !situacao::pode(de, p.para, edita) {
        return Ok(None);
    }
    Ok(if outro_dia && situacao::so_no_dia(de, p.para) {
        Some(Erro::conflito(
            "ainda_nao",
            format!("Este horário é do dia {dia}. Chegada, falta e atendimento se marcam no dia."),
        ))
    } else if cedo && p.para == Situacao::Faltou && !p.antes_da_hora {
        Some(Erro::conflito(
            "falta_cedo",
            "A hora marcada ainda não chegou. Confirme se é falta mesmo assim.",
        ))
    } else {
        None
    })
}

/// O horário depois do passo, e o que continua no caixa por causa dele.
#[derive(Serialize)]
pub struct Passou {
    #[serde(flatten)]
    c: Compromisso,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fica: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct Andou {
    de: Situacao,
    #[sqlx(flatten)]
    c: Compromisso,
}

pub async fn situacao(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Passo>,
) -> Resposta<Json<Passou>> {
    let edita = s.exige(Permissao::EditarAgenda).is_ok();
    if !edita {
        s.exige(Permissao::MovimentarFila)?;
    }
    let motivo = texto(p.motivo.clone(), 300, "Motivo")?;
    if p.para == Situacao::Cancelado {
        s.exige(Permissao::EditarAgenda)?;
        if motivo.is_none() && p.motivo_id.is_none() {
            return Err(Erro::invalido("falta_motivo", "Diga o motivo do cancelamento."));
        }
    }
    let uso = match p.para {
        Situacao::Cancelado => "cancelamento",
        _ => "falta",
    };
    // A senha é para chamar no balcão sem dizer o nome.
    let da_senha = p.para == Situacao::Chegou && app.modulo_ligado(&s, "painel_chamada").await?;
    let mut tx = app.tx(&s).await?;
    // Voltar um passo apaga a hora do passo desfeito. Cancelar guarda o que já aconteceu.
    let r = sqlx::query_as::<_, Andou>(concat!(
        "with o as (select id, situacao from compromissos where id = $1), \
         c as (update compromissos a set situacao = $3, versao = a.versao + 1, \
             motivo = coalesce($5, (select m.nome from motivos m where m.id = $6)), \
             motivo_id = case when $3 in ('cancelado','faltou') then $6 end, \
             chegou_em = case when $3 in ('chegou','atendimento') then coalesce(a.chegou_em, now()) \
                              when $3 in ('finalizado','cancelado') then a.chegou_em end, \
             comecou_em = case when $3 = 'atendimento' and o.situacao <> 'finalizado' then now() \
                               when $3 in ('finalizado','cancelado','atendimento') then a.comecou_em end, \
             terminou_em = case when $3 = 'finalizado' then now() end, \
             retorno_em = case when $3 = 'finalizado' then coalesce(a.retorno_em, (now() at time zone $9)::date + \
                 (select t.retorno_dias from tipos_atendimento t where t.id = a.tipo_id)) else a.retorno_em end, \
             senha = case when $8 and a.senha is null then proxima_senha(a.clinica_id, (now() at time zone $9)::date) \
                          else a.senha end \
           from o where a.id = o.id and a.versao = $2 and a.situacao = any($4) \
             and (not (a.situacao = any($10)) or (a.inicio at time zone $9)::date <= (now() at time zone $9)::date) \
             and ($3 <> 'faltou' or $11 or a.inicio <= now()) \
             and ($6::uuid is null or exists (select 1 from motivos m where m.id = $6 and m.uso = $7)) \
             and not (a.situacao = 'finalizado' and exists (select 1 from atendimentos t \
                      where t.compromisso_id = $1 and t.situacao = 'encerrado' and t.enganado_em is null)) \
           returning a.*) \
         select o.situacao as de, ",
        colunas!(),
        " from c join o on o.id = c.id join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id"
    ))
    .bind(id)
    .bind(p.versao)
    .bind(p.para.nome())
    .bind(situacao::origens(p.para, edita))
    .bind(&motivo)
    .bind(p.motivo_id)
    .bind(uso)
    .bind(da_senha)
    .bind(&s.clinica.fuso)
    .bind(situacao::origens_do_dia(p.para))
    .bind(p.antes_da_hora)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(Andou { de, c }) = r else {
        if let Some(e) = fora_da_hora(&mut tx, id, &p, &s.clinica.fuso, edita).await? {
            return Err(e);
        }
        let e = por_que(&mut tx, id, p.versao, Some(p.para)).await;
        if p.motivo_id.is_some() && matches!(e, Erro::Conflito { codigo: "passo_invalido", .. }) {
            let da_lista: bool =
                sqlx::query_scalar("select exists (select 1 from motivos where id = $1 and uso = $2)")
                    .bind(p.motivo_id)
                    .bind(uso)
                    .fetch_one(&mut *tx)
                    .await?;
            if !da_lista {
                return Err(Erro::NaoEncontrado);
            }
        }
        return Err(e);
    };
    let detalhe = json!({ "de": de, "para": p.para, "motivo": motivo, "motivo_id": p.motivo_id });
    // Sair da agenda ou andar para trás não mexe no dinheiro da visita. Quem fez fica sabendo.
    let fica = if situacao::deixa_dinheiro(de, p.para) {
        no_caixa(&mut tx, &s, &[id], Volta::default()).await?
    } else {
        vec![]
    };
    fecha(tx, &s, situacao::acao(de, p.para), &c, detalhe).await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(Passou { c, fica }))
}
