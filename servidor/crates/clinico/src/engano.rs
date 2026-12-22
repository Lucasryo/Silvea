//! Prontuário errado. Aberto, o rascunho vai inteiro para a pessoa certa, e a prévia diz o que muda. Encerrado,
//! nada se move nem se apaga: ele ganha a marca de que foi escrito no prontuário errado.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    eventos::publica,
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::texto::aceita;

#[derive(Deserialize)]
pub struct Para {
    paciente_id: Uuid,
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    paciente_id: Uuid,
    motivo: String,
}

/// O que aconteceria, feito de verdade e devolvido: a prévia não promete o que o banco depois recusa.
pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Para>,
) -> Resposta<Json<Value>> {
    let profissional = pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = leva(&mut tx, &s, profissional, id, None, q.paciente_id, None).await;
    tx.rollback().await?;
    Ok(Json(match r {
        Ok(f) => json!({ "pode": true, "por_que_nao": null, "versao": f.antes, "volta": f.frases }),
        // A recusa vira a explicação da prévia. O que não existe continua não existindo.
        Err(Erro::Conflito { mensagem, .. }) => {
            json!({ "pode": false, "por_que_nao": mensagem, "versao": null, "volta": [] })
        }
        Err(e) => return Err(e),
    }))
}

pub async fn move_de_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    let profissional = pode(&s)?;
    let motivo = motivo(e.motivo)?;
    let mut tx = app.tx(&s).await?;
    let f = leva(&mut tx, &s, profissional, id, Some(e.versao), e.paciente_id, Some(&motivo)).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "versao": f.antes + 1, "paciente_id": e.paciente_id, "compromisso_id": f.compromisso, "feito": f.frases }),
    ))
}

fn pode(s: &Sessao) -> Resposta<Uuid> {
    s.exige(Permissao::EditarProntuario)?;
    s.exige_profissional()
}

fn motivo(m: String) -> Resposta<String> {
    let m = aceita(m, 300)?.trim().to_owned();
    if m.chars().count() < 3 { Err(Erro::invalido("falta_motivo", "Diga o que aconteceu.")) } else { Ok(m) }
}

struct Feito {
    antes: i32,
    compromisso: Option<Uuid>,
    frases: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct Aberto {
    versao: i32,
    situacao: String,
    profissional_id: Uuid,
    paciente_id: Uuid,
    de: String,
    compromisso_id: Option<Uuid>,
    para: Option<String>,
    com_texto: bool,
    /// O horário de hoje da pessoa certa, com o mesmo profissional.
    outro: Option<Uuid>,
    outro_hora: Option<String>,
    assinados: i64,
    receitas: i64,
    documentos: i64,
}

async fn leva(
    tx: &mut Tx,
    s: &Sessao,
    profissional: Uuid,
    id: Uuid,
    versao: Option<i32>,
    para: Uuid,
    motivo: Option<&str>,
) -> Resposta<Feito> {
    sqlx::query("select from atendimentos where id = $1 for update").bind(id).execute(&mut **tx).await?;
    let a = sqlx::query_as::<_, Aberto>(
        "select a.versao, a.situacao, a.profissional_id, a.paciente_id, a.compromisso_id, coalesce(p.nome_social, p.nome) as de, \
             (select coalesce(q.nome_social, q.nome) from pacientes q where q.id = $2) as para, \
             a.texto <> '' or a.marcas <> '[]' or a.exame <> '{}' as com_texto, o.id as outro, o.hora as outro_hora, \
             (select count(*) from receitas r where r.atendimento_id = a.id and r.situacao = 'assinada') + \
             (select count(*) from documentos d where d.atendimento_id = a.id and d.situacao not in ('rascunho', 'cancelado')) as assinados, \
             (select count(*) from receitas r where r.atendimento_id = a.id and r.situacao = 'rascunho') as receitas, \
             (select count(*) from documentos d where d.atendimento_id = a.id and d.situacao = 'rascunho') as documentos \
         from atendimentos a join pacientes p on p.id = a.paciente_id \
         left join lateral (select c.id, to_char(c.inicio at time zone $3, 'HH24:MI') as hora from compromissos c \
             where c.paciente_id = $2 and c.profissional_id = a.profissional_id and c.situacao in ('marcado', 'confirmado', 'chegou') \
                 and c.inicio >= date_trunc('day', now() at time zone $3) at time zone $3 \
                 and c.inicio < (date_trunc('day', now() at time zone $3) + interval '1 day') at time zone $3 \
             order by (c.situacao = 'chegou') desc, abs(extract(epoch from c.inicio - now())) limit 1 for update) o on true \
         where a.id = $1",
    )
    .bind(id)
    .bind(para)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let nome = a.para.as_deref().ok_or(Erro::NaoEncontrado)?;
    if a.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if a.situacao != "aberto" {
        return Err(Erro::conflito(
            "encerrado",
            "Este atendimento já foi encerrado e não sai do lugar. Marque como registrado no paciente errado.",
        ));
    }
    if versao.is_some_and(|v| v != a.versao) {
        return Err(Erro::VersaoAntiga);
    }
    if a.paciente_id == para {
        return Err(Erro::conflito("mesmo_paciente", "O atendimento já é desta pessoa."));
    }
    if a.assinados > 0 {
        return Err(Erro::conflito(
            "tem_assinado",
            format!("Já saiu receita ou documento assinado para {}. Cancele antes de mudar.", a.de),
        ));
    }
    let nome_do_passo =
        json!({ "acao": "mudou_de_paciente", "alvo": "atendimento", "id": id, "motivo": motivo });
    // Os dois horários mudam junto: quem não foi atendido volta a esperar, e quem está na sala entra.
    let (sai, entra): (Option<i32>, Option<i32>) = sqlx::query_as(
        "with nome as materialized (select set_config('app.passo_nome', $7::text, true)), \
         a as (update atendimentos set paciente_id = $3, compromisso_id = $4, versao = versao + 1 from nome where id = $2), \
         r as (update receitas set paciente_id = $3, versao = versao + 1 where atendimento_id = $2 and situacao = 'rascunho'), \
         d as (delete from documentos where atendimento_id = $2 and situacao = 'rascunho'), \
         sai as (update compromissos set situacao = case when chegou_em < comecou_em then 'chegou' \
                 when exists (select 1 from auditoria h where h.clinica_id = $1 and h.alvo_id = $5 and h.acao = 'confirmou') then 'confirmado' \
                 else 'marcado' end, \
                 chegou_em = case when chegou_em < comecou_em then chegou_em end, comecou_em = null, versao = versao + 1 \
             where id = $5 and situacao = 'atendimento' returning id, versao), \
         entra as (update compromissos set situacao = 'atendimento', chegou_em = coalesce(chegou_em, now()), \
                 comecou_em = now(), versao = versao + 1 where id = $4 returning id, versao), \
         hist as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             values ($1, $6, $8, 'mudou_de_paciente', 'atendimento', $2, jsonb_build_object('de', $9::uuid, 'para', $3::uuid))) \
         select (select avisa('compromisso', id, versao) from sai), (select avisa('compromisso', id, versao) from entra)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(para)
    .bind(a.outro)
    .bind(a.compromisso_id)
    .bind(novo_id())
    .bind(nome_do_passo.to_string())
    .bind(s.usuario)
    .bind(a.paciente_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("atendimento_avulso_aberto") {
            Erro::conflito("ja_aberto", format!("{nome} já tem um atendimento aberto com você. Continue por ele."))
        } else {
            e
        }
    })?;
    publica(tx, s.clinica.id, "atendimento", id, a.versao + 1).await?;

    let mut frases = vec![if a.com_texto {
        format!("O texto, as marcas e o exame saem de {} e vão para {nome}.", a.de)
    } else {
        format!("O atendimento sai de {} e vai para {nome}.", a.de)
    }];
    if sai.is_some() {
        frases.push(format!("{} volta a esperar na fila.", a.de));
    }
    if let (Some(_), Some(hora)) = (entra, &a.outro_hora) {
        frases.push(format!("O horário das {hora} de {nome} entra em atendimento."));
    } else {
        frases.push(format!("{nome} não tem horário com você hoje: o atendimento fica sem horário."));
    }
    if a.receitas > 0 {
        frases.push(format!("A receita em rascunho vai junto. Confira as alergias de {nome}."));
    }
    if a.documentos > 0 {
        frases.push(format!("O documento em rascunho sai, porque leva os dados de {}.", a.de));
    }
    Ok(Feito { antes: a.versao, compromisso: a.outro, frases })
}

#[derive(Deserialize)]
pub struct Engano {
    versao: i32,
    pin: String,
    motivo: String,
}

/// Quem escreveu marca o próprio; o dos outros, quem pode desfazer o dos outros. O texto, a assinatura e o
/// resumo ficam como estão.
pub async fn marca(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Engano>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarProntuario)?;
    let motivo = motivo(e.motivo)?;
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    type Achado = (Uuid, String, i32, bool);
    let (de, situacao, versao, marcado): Achado = sqlx::query_as(
        "select profissional_id, situacao, versao, enganado_em is not null from atendimentos where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if s.profissional != Some(de) {
        s.exige(Permissao::DesfazerDosOutros)?;
    }
    if situacao == "aberto" {
        return Err(Erro::conflito(
            "aberto",
            "Este atendimento ainda está aberto. Leve o texto para a pessoa certa.",
        ));
    }
    if marcado {
        return Err(Erro::conflito("ja_marcado", "Este registro já está marcado como do paciente errado."));
    }
    if versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let versao: i32 = sqlx::query_scalar(
        "with a as (update atendimentos set enganado_em = now(), enganado_por = $3, enganado_motivo = $4, versao = versao + 1 \
             where id = $2 returning versao), \
         hist as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             values ($1, $5, $3, 'marcou_engano', 'atendimento', $2)) \
         select avisa('atendimento', $2, versao) from a",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(motivo)
    .bind(novo_id())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "versao": versao })))
}
