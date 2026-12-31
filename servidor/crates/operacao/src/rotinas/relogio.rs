//! O relógio das rotinas. Roda em todo servidor; a vez de cada clínica quem dá é o banco. Cada passo vira uma linha em
//! `rotina_feitos`, com chave única, na mesma transação da mensagem: ou vão as duas, ou nenhuma, e nunca duas vezes.

use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use nucleo::{App, Resposta, auditoria, banco::Tx, limites_plano::cabe, modulos, novo_id};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use time::{Date, Duration, OffsetDateTime};
use tokio::sync::watch;
use uuid::Uuid;

use super::{
    Cena, MODULO, alvos,
    caminho::{Alvo, Evento, Que, Rotina, Trecho, conta_antes, freia, limite_do_normal, na_hora},
    gatilhos::{Fazer, Gatilho, Nivel, Para, Passo, acha},
    ja_pediram, ja_receberam, na_hora_boa,
    prova::alcance,
};

const PAUSA_S: u32 = 30;
/// De quanto em quanto tempo cada clínica é olhada.
const VOLTA: Duration = Duration::minutes(5);
/// Clínicas por volta e casos por transação: nenhuma delas fica aberta muito tempo.
const CLINICAS: i32 = 200;
const POR_VEZ: usize = 200;
/// Mensagem que ninguém aprovou em quatro dias sai da fila: já não é o que a pessoa precisa ler.
const ESPERA_O_SIM: Duration = Duration::days(4);
/// O normal da rotina sai dos últimos dias dela, quando já há o bastante.
const DIAS_DE_HISTORIA: i64 = 7;

/// Roda junto com o servidor até ele parar.
pub async fn roda_sempre(app: App, mut parou: watch::Receiver<bool>) {
    while !*parou.borrow() {
        let t = Instant::now();
        let r = passa(&app, OffsetDateTime::now_utc()).await;
        nucleo::diario::rodou("Rotinas das clínicas", PAUSA_S, r.is_ok(), t.elapsed());
        if let Err(e) = r {
            tracing::error!(erro = %e, "as rotinas não rodaram");
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_secs(PAUSA_S.into())) => {}
            r = parou.changed() => if r.is_err() { break },
        }
    }
}

/// Uma volta por todas as clínicas que estão na hora. Devolve quantos passos deu. A hora vem de fora, para o teste
/// escolher.
///
/// # Errors
/// Quando a lista de clínicas não abre. O erro de uma clínica não para as outras.
pub async fn passa(app: &App, agora: OffsetDateTime) -> Resposta<usize> {
    let casas: Vec<(Uuid, String)> = sqlx::query_as("select id, fuso from clinicas_com_rotina($1, $2)")
        .bind(agora)
        .bind(CLINICAS)
        .fetch_all(&app.banco)
        .await?;
    let mut n = 0;
    for (casa, fuso) in casas {
        match da_clinica(app, casa, &fuso, agora).await {
            Ok(x) => n += x,
            Err(e) => tracing::error!(clinica = %casa, erro = %e, "as rotinas desta clínica não rodaram"),
        }
    }
    Ok(n)
}

async fn da_clinica(app: &App, casa: Uuid, fuso: &str, agora: OffsetDateTime) -> Resposta<usize> {
    let mut tx = app.tx_da_clinica(casa).await?;
    // Quem adianta a hora fica com a vez. Se o servidor cair depois daqui, a próxima volta retoma de onde parou.
    let minha = sqlx::query("update rotina_vez set proxima = $1 where proxima <= $2")
        .bind(agora + VOLTA)
        .bind(agora)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    let regras: Vec<Uuid> = sqlx::query_scalar(
        "select id from regras where $1 and passos is not null and ligada and parou is null order by ordem, id limit 100",
    )
    .bind(minha > 0)
    .fetch_all(&mut *tx)
    .await?;
    // Sem rotina ligada não há o que olhar. Ligar uma traz a clínica de volta para a fila, pelo gatilho do banco.
    if minha > 0 && regras.is_empty() {
        sqlx::query("update rotina_vez set proxima = 'infinity'").execute(&mut *tx).await?;
    }
    tx.commit().await?;
    let ajustes = app.ajustes(casa).await?;
    if regras.is_empty() || !modulos::acha(MODULO).is_some_and(|m| modulos::funciona(&ajustes, m)) {
        return Ok(0);
    }
    let mut n = 0;
    for id in regras {
        // Uma transação por rotina: a que falha não leva as outras.
        match da_regra(app, casa, fuso, id, agora, &ajustes).await {
            Ok(x) => n += x,
            Err(e) => tracing::error!(clinica = %casa, regra = %id, erro = %e, "a rotina não rodou"),
        }
    }
    Ok(n)
}

#[derive(FromRow)]
struct Linha {
    quando: String,
    passos: Jsonb<Vec<Passo>>,
    nivel: String,
    profissional_id: Option<Uuid>,
    criada_por: Uuid,
    valendo_em: Option<OffsetDateTime>,
    normal: Option<Jsonb<Value>>,
    folga: Option<Jsonb<Value>>,
}

async fn da_regra(
    app: &App,
    casa: Uuid,
    fuso: &str,
    id: Uuid,
    agora: OffsetDateTime,
    ajustes: &modulos::Ajustes,
) -> Resposta<usize> {
    let mut tx = app.tx_da_clinica(casa).await?;
    let l: Option<Linha> = sqlx::query_as(
        "select quando, passos, nivel, profissional_id, criada_por, valendo_em, normal, folga from regras \
         where id = $1 and passos is not null and ligada and parou is null for no key update skip locked",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(l) = l else { return Ok(0) };
    let Some(g) = acha(&l.quando) else { return Ok(0) };
    let cena = Cena::le(&mut tx, fuso, agora).await?.com(ajustes);
    if cena.paradas || !cena.serve(g, ajustes) {
        return Ok(0);
    }
    let passos = &l.passos.0;
    let (atras, frente) = alcance(passos);
    let mut casos =
        alvos::le(&mut tx, g, agora - atras - ESPERA_O_SIM, agora + frente, l.profissional_id, fuso).await?;
    na_hora_boa(&mut tx, &cena, &mut casos).await?;
    ja_pediram(&mut tx, g, &mut casos, agora).await?;
    // Sem caso, só falta tirar da fila o que ficou para trás.
    if !casos.is_empty() {
        responderam(&mut tx, id, &mut casos, agora).await?;
    }
    let mudou = retira(&mut tx, id, &casos, agora).await?;

    let ja = if casos.is_empty() { HashSet::new() } else { ja_feitos(&mut tx, id, &casos).await? };
    let validade = agora - Duration::minutes(g.validade_min);
    let t = Trecho {
        de: l.valendo_em.map_or(validade, |v| v.max(validade)),
        ate: cena.agora,
        off: cena.off,
        sai_agora: true,
    };
    let r = Rotina { g, passos };
    let mut plano = na_hora(r, &casos, &cena.freios, t, &ja);
    // O que cada um já recebeu é a leitura mais cara, e só serve a quem vai receber agora.
    if conta_antes(passos, &plano.eventos) {
        let antes = ja_receberam(&mut tx, agora - Duration::days(7), agora, cena.off, None).await?;
        freia(r, &casos, &cena.freios, cena.off, &antes, &mut plano.eventos);
    }
    let vao: Vec<&Evento> = plano.eventos.iter().filter(|e| e.que != Que::Espera).collect();

    let hoje = cena.agora.date();
    let conta = vao.iter().filter(|e| e.que == Que::Vai).count();
    if let Some(p) = fora_do_normal(&mut tx, id, &l, hoje, conta).await? {
        para(&mut tx, casa, id, agora, &p).await?;
        tx.commit().await?;
        return Ok(0);
    }

    let vez = &vao[..vao.len().min(POR_VEZ)];
    let feitos = if vez.is_empty() {
        (0, 0)
    } else {
        let nivel = Nivel::de(&l.nivel).min(g.teto);
        let sozinha =
            nivel == Nivel::Sozinha && cena.whatsapp && cabe(&mut tx, casa, "mensagens_mes").await?;
        grava(&mut tx, casa, id, &l, g, &cena, &casos, vez, nivel, sozinha).await?
    };
    if vao.len() > POR_VEZ {
        sqlx::query("update rotina_vez set proxima = $1").bind(agora).execute(&mut *tx).await?;
    }
    if feitos.0 + feitos.1 > 0 || mudou > 0 {
        let d = json!({ "mensagens": feitos.0, "tarefas": feitos.1, "retirou": mudou });
        auditoria::registra_de(&mut tx, casa, None, "rodou", "regra", Some(id), Some(d)).await?;
        sqlx::query("select avisa('mensagem', $1, 1), avisa('tarefa', $1, 1)")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(vez.len())
}

/// Escreveu para a clínica depois da nossa mensagem: daí em diante é conversa de gente, e o caminho para.
async fn responderam(tx: &mut Tx, id: Uuid, casos: &mut [Alvo], agora: OffsetDateTime) -> Resposta<()> {
    let l: Vec<(String, OffsetDateTime)> = sqlx::query_as(
        "select f.alvo, min(r.quando) from rotina_feitos f join mensagens m on m.id = f.mensagem_id \
         join pacientes p on p.id = f.paciente_id \
         join mensagens_recebidas r on fim_do_telefone(r.telefone) = fim_do_telefone(p.telefone) \
           and r.quando > coalesce(m.enviada_em, m.criada_em) and r.quando <= $2 \
         where f.regra_id = $1 and f.situacao = 'fez' and f.quando > $2 - interval '70 days' group by f.alvo",
    )
    .bind(id)
    .bind(agora)
    .fetch_all(&mut **tx)
    .await?;
    let l: HashMap<String, OffsetDateTime> = l.into_iter().collect();
    for a in casos {
        if let Some(t) = l.get(&a.chave)
            && a.parou_em.is_none_or(|p| *t < p)
        {
            a.parou_em = Some(*t);
            a.parou_por = Some("respondeu".into());
        }
    }
    Ok(())
}

fn por_que_parou(por: Option<&str>) -> &'static str {
    match por.unwrap_or_default() {
        "confirmou" | "confirmado" => "A pessoa confirmou antes.",
        "cancelou" | "cancelado" => "Foi desmarcado antes.",
        "chegou" | "comecou" => "A pessoa já tinha chegado.",
        "remarcou" => "A pessoa remarcou antes.",
        "marcou" => "A pessoa marcou antes.",
        "respondeu" => "A pessoa respondeu, e a conversa é com a equipe.",
        "ocupado" => "O horário já foi ocupado.",
        "bloqueado" => "Este horário não está mais aberto na agenda.",
        "com_gente" => "A equipe já está cuidando desta vaga.",
        "fechado" | "recusado" => "O orçamento já teve resposta.",
        _ => "Já tinha se resolvido.",
    }
}

/// O feito, o caso, quando foi, a mensagem e a tarefa que ainda estão com a clínica.
type NaFila = (Uuid, String, OffsetDateTime, Option<Uuid>, Option<Uuid>);

/// O que ainda espera o sim, ou a hora de sair, e já não faz sentido: a pessoa confirmou, o horário mudou, o dia passou.
async fn retira(tx: &mut Tx, id: Uuid, casos: &[Alvo], agora: OffsetDateTime) -> Resposta<usize> {
    let l: Vec<NaFila> = sqlx::query_as(
        "select f.id, f.alvo, f.quando, m.id, t.id from rotina_feitos f \
         left join mensagens m on m.id = f.mensagem_id and m.situacao in ('pronta', 'aprovada', 'falhou') \
         left join tarefas t on t.id = f.tarefa_id and t.feita_em is null \
         where f.regra_id = $1 and f.situacao = 'fez' and (m.id is not null or t.id is not null) order by f.quando limit 2000",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let casos: HashMap<&str, &Alvo> = casos.iter().map(|a| (a.chave.as_str(), a)).collect();
    let (mut ids, mut porques, mut mensagens, mut tarefas) = (vec![], vec![], vec![], vec![]);
    for (feito, chave, quando, mensagem, tarefa) in l {
        let caso = casos.get(chave.as_str());
        let porque = match caso {
            Some(a) if a.parou_em.is_some_and(|t| t <= agora) => por_que_parou(a.parou_por.as_deref()),
            Some(a) if mensagem.is_some() && a.pediram.iter().any(|q| *q > quando && *q <= agora) => {
                "A equipe já pediu esta confirmação."
            }
            // Tarefa de gente só sai quando o caso se resolveu: atrasada, ela continua valendo.
            _ if tarefa.is_some() => continue,
            Some(a) if a.prazo <= agora => "Passou da hora de mandar.",
            _ if agora - quando > ESPERA_O_SIM => "Ninguém aprovou em quatro dias.",
            None => "O horário mudou.",
            _ => continue,
        };
        ids.push(feito);
        porques.push(porque);
        mensagens.extend(mensagem);
        tarefas.extend(tarefa);
    }
    if ids.is_empty() {
        return Ok(0);
    }
    sqlx::query(
        "with m as (update mensagens set situacao = 'cancelada', versao = versao + 1 \
                    where id = any($3) and situacao in ('pronta', 'aprovada', 'falhou')) \
         update rotina_feitos f set situacao = 'retirou', porque = x.porque, versao = f.versao + 1 \
         from unnest($1::uuid[], $2::text[]) x(id, porque) where f.id = x.id",
    )
    .bind(&ids)
    .bind(&porques)
    .bind(&mensagens)
    .execute(&mut **tx)
    .await?;
    if !tarefas.is_empty() {
        sqlx::query("select tira_tarefas_da_rotina($1)").bind(&tarefas).execute(&mut **tx).await?;
    }
    Ok(ids.len())
}

async fn ja_feitos(tx: &mut Tx, id: Uuid, casos: &[Alvo]) -> Resposta<HashSet<(String, i16)>> {
    let chaves: Vec<&str> = casos.iter().map(|a| a.chave.as_str()).collect();
    let l: Vec<(String, i16)> =
        sqlx::query_as("select alvo, passo from rotina_feitos where regra_id = $1 and alvo = any($2)")
            .bind(id)
            .bind(chaves)
            .fetch_all(&mut **tx)
            .await?;
    Ok(l.into_iter().collect())
}

struct Demais {
    ia: usize,
    normal: f64,
}

/// Compara o dia de hoje com o que esta rotina costuma fazer. Ela para antes da primeira, não depois da última.
#[allow(clippy::cast_precision_loss)]
async fn fora_do_normal(
    tx: &mut Tx,
    id: Uuid,
    l: &Linha,
    hoje: Date,
    vao: usize,
) -> Resposta<Option<Demais>> {
    if vao == 0 {
        return Ok(None);
    }
    let (de_hoje, dias, media, pico): (i64, i64, f64, i64) = sqlx::query_as(
        "select coalesce(max(n) filter (where dia = $2), 0), count(*) filter (where dia < $2), \
                coalesce(avg(n) filter (where dia < $2), 0)::float8, coalesce(max(n) filter (where dia < $2), 0) \
         from (select dia, count(*) as n from rotina_feitos where regra_id = $1 and dia > $2 - 29 \
                 and situacao <> 'segurou' group by dia) d",
    )
    .bind(id)
    .bind(hoje)
    .fetch_one(&mut **tx)
    .await?;
    let da_prova = |k: &str| l.normal.as_ref().and_then(|n| n.0[k].as_f64()).unwrap_or(0.0);
    let (media, pico) =
        if dias >= DIAS_DE_HISTORIA { (media, pico as f64) } else { (da_prova("media"), da_prova("pico")) };
    let total = usize::try_from(de_hoje).unwrap_or(0) + vao;
    let deixou = l
        .folga
        .as_ref()
        .filter(|f| f.0["dia"].as_str() == Some(&hoje.to_string()))
        .and_then(|f| f.0["ate"].as_u64())
        .is_some_and(|n| total as u64 <= n);
    Ok((total > limite_do_normal(media, pico) && !deixou).then_some(Demais { ia: total, normal: media }))
}

async fn para(tx: &mut Tx, casa: Uuid, id: Uuid, agora: OffsetDateTime, p: &Demais) -> Resposta<()> {
    let quando = crate::tipos::Hora(agora);
    let d = json!({ "em": quando, "ia": p.ia, "normal": p.normal.round() });
    sqlx::query("update regras set parou = $2, versao = versao + 1 where id = $1")
        .bind(id)
        .bind(&d)
        .execute(&mut **tx)
        .await?;
    auditoria::registra_de(tx, casa, None, "parou_sozinha", "regra", Some(id), Some(d)).await?;
    sqlx::query("select avisa('regra', $1, 1)").bind(id).execute(&mut **tx).await?;
    Ok(())
}

/// A linha do que foi feito e a mensagem, ou a tarefa, num comando só. Quem perde a corrida não escreve nenhuma das duas.
#[allow(clippy::too_many_arguments)]
async fn grava(
    tx: &mut Tx,
    casa: Uuid,
    regra: Uuid,
    l: &Linha,
    g: &Gatilho,
    cena: &Cena,
    casos: &[Alvo],
    vez: &[&Evento],
    nivel: Nivel,
    sozinha: bool,
) -> Resposta<(i64, i64)> {
    let mut itens = Vec::with_capacity(vez.len());
    for e in vez {
        let (a, p) = (&casos[e.alvo], &l.passos.0[e.passo]);
        let (mut situacao, mut porque) = match &e.que {
            Que::Segura(t) => ("segurou", Some(t.clone())),
            _ if nivel == Nivel::Mostra => ("mostrou", None),
            _ => ("fez", None),
        };
        let texto = cena.escreve(g, p, e.passo, a, cena.agora);
        if situacao == "fez" && g.id == "r_preparo" && a.campos["preparo"].as_str().is_none_or(str::is_empty)
        {
            (situacao, porque) = ("segurou", Some("O tipo não tem preparo escrito.".into()));
        }
        let faz = situacao == "fez";
        let para = p.para.unwrap_or(Para::Recepcao);
        let pessoa = a.usuario_id.filter(|_| para == Para::Quem);
        itens.push(json!({
            "id": novo_id(), "alvo": a.chave, "passo": p.n.unwrap_or(i16::try_from(e.passo).unwrap_or(0)), "situacao": situacao, "porque": porque,
            "sobre": a.sobre, "paciente_id": a.paciente_id,
            "mensagem_id": (faz && p.fazer == Fazer::Mensagem).then(novo_id),
            "tarefa_id": (faz && p.fazer == Fazer::Tarefa).then(novo_id),
            "texto": texto, "tarefa": texto.chars().take(500).collect::<String>(),
            "para": pessoa, "para_cargo": pessoa.is_none().then(|| para.cargo()),
        }));
    }
    let agora = cena.agora;
    Ok(sqlx::query_as(
        "with e as (select * from jsonb_to_recordset($3) x(id uuid, alvo text, passo smallint, situacao text, porque text, \
                      sobre uuid, paciente_id uuid, mensagem_id uuid, tarefa_id uuid, texto text, tarefa text, para uuid, para_cargo text)), \
              f as (insert into rotina_feitos (clinica_id, id, regra_id, alvo, passo, dia, quando, situacao, porque, sobre, paciente_id, \
                      mensagem_id, tarefa_id) \
                    select $1, id, $2, alvo, passo, $4, $5, situacao, porque, sobre, paciente_id, mensagem_id, tarefa_id from e \
                    on conflict (clinica_id, regra_id, alvo, passo) do nothing returning id), \
              m as (insert into mensagens (clinica_id, id, paciente_id, texto, situacao, assunto, assunto_id, sair_em, criada_em) \
                    select $1, e.mensagem_id, e.paciente_id, e.texto, case when $6 then 'aprovada' else 'pronta' end, $7, \
                           case when $7 <> 'campanha' then e.sobre end, $5, $5 \
                    from e join f using (id) where e.mensagem_id is not null returning id), \
              t as (insert into tarefas (clinica_id, id, texto, de, para, para_cargo, paciente_id, prazo, criada_em) \
                    select $1, e.tarefa_id, e.tarefa, $8, e.para, e.para_cargo, e.paciente_id, $5 + interval '4 hours', $5 \
                    from e join f using (id) where e.tarefa_id is not null returning id) \
         select (select count(*) from m), (select count(*) from t)",
    )
    .bind(casa)
    .bind(regra)
    .bind(Jsonb(itens))
    .bind(cena.agora.date())
    .bind(agora)
    .bind(sozinha)
    .bind(g.assunto)
    .bind(l.criada_por)
    .fetch_one(&mut **tx)
    .await?)
}
