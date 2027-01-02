//! A segunda fila do carteiro: o que a Silvea conta sem ninguém pedir. À equipe, que mexeram na conta ou na clínica; ao
//! paciente, o horário, o documento e o recibo dele.
//!
//! O papel do painel continua sem ler paciente. Ele sabe que há um horário para contar, e mais nada: quem é, para onde
//! vai e se quer receber se lê por dentro da clínica, com o papel dela, e só na hora de mandar.

use nucleo::{Erro, Resposta, auditoria, banco::Tx, desfazer::brl, modulos, sessao::novo_token};
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{
    Date, Duration, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset,
    format_description::well_known::Rfc3339, macros::format_description,
};
use uuid::Uuid;

use crate::{
    Casa,
    cartas::{Carta, Clinica, Hora, Silvea},
    correio::{Conta, JUNTOS, anota, despacha, endereco},
};

#[derive(sqlx::FromRow)]
struct Aviso {
    clinica: Uuid,
    id: Uuid,
    tipo: String,
    usuario: Option<Uuid>,
    para: Option<String>,
    alvo: Option<Uuid>,
    dados: J<Value>,
    versao: i32,
    casa: String,
    dominio: Option<String>,
    criado_em: OffsetDateTime,
    fuso: i32,
}

/// O que fazer com um aviso na hora dele.
#[derive(Default)]
struct Sai {
    vai: Option<(String, Carta)>,
    /// O que a pessoa passa a saber do horário.
    dito: Option<Value>,
}

/// O que está na hora, uma mensagem de cada vez. Um aviso que não montou não segura os outros.
pub(crate) async fn volta(casa: &Casa, c: Option<&Conta>) -> Resposta<usize> {
    let vez: Vec<Aviso> = sqlx::query_as("select * from avisos_na_vez($1, $2)")
        .bind(JUNTOS)
        .bind(i32::from(casa.app.config.correio_por_dia))
        .fetch_all(&casa.banco)
        .await?;
    for a in &vez {
        if let Err(e) = manda(casa, c, a).await {
            tracing::warn!(clinica = %a.clinica, aviso = %a.id, tipo = %a.tipo, erro = %e, "o aviso não montou");
            falhou(casa, a, false).await?;
        }
    }
    Ok(vez.len())
}

/// O que nasce porque o dia chegou, e o que já pode ir embora.
pub(crate) async fn prepara(casa: &Casa, ligado: bool) -> Resposta<()> {
    sqlx::query("select limpa_avisos()").execute(&casa.banco).await?;
    if ligado {
        sqlx::query("select prepara_avisos()").execute(&casa.banco).await?;
        sqlx::query("select prepara_cartas_da_chegada()").execute(&casa.banco).await?;
    }
    Ok(())
}

async fn falhou(casa: &Casa, a: &Aviso, de_vez: bool) -> Resposta<()> {
    sqlx::query("select aviso_falhou($1, $2, $3, $4)")
        .bind(a.clinica)
        .bind(a.id)
        .bind(a.versao)
        .bind(de_vez)
        .execute(&casa.banco)
        .await?;
    Ok(())
}

async fn manda(casa: &Casa, c: Option<&Conta>, a: &Aviso) -> Resposta<()> {
    let sai = match a.alvo {
        Some(alvo) => ao_paciente(casa, a, alvo).await?,
        None if a.tipo.starts_with("chegada_") => {
            let prova = prova_o_email(casa, a).await?;
            let (_, url) = endereco(&casa.app, &a.casa, a.dominio.as_deref());
            let carta =
                crate::chegada::carta(casa, a.clinica, &a.tipo, &url, prova.as_deref().unwrap_or_default());
            Sai { vai: a.para.clone().zip(carta.await?), dito: None }
        }
        None => {
            let prova = prova_o_email(casa, a).await?;
            Sai { vai: a.para.clone().zip(Some(a_equipe(casa, a, prova.as_deref())?)), dito: None }
        }
    };
    let foi = sai.vai.is_some();
    if let Some((para, carta)) = sai.vai {
        let r = despacha(casa, c, &para, carta).await;
        if let Err(e) = &r {
            tracing::warn!(clinica = %a.clinica, usuario = ?a.usuario, aviso = %a.id, tipo = %a.tipo, porque = %e.porque, "o aviso não saiu");
            falhou(casa, a, e.de_vez).await?;
        }
        anota(casa, r.as_ref().err().map(|e| e.porque.as_str())).await?;
        if r.is_err() {
            return Ok(());
        }
    }
    sqlx::query("select aviso_resolvido($1, $2, $3, $4, $5)")
        .bind(a.clinica)
        .bind(a.id)
        .bind(a.versao)
        .bind(foi)
        .bind(sai.dito)
        .execute(&casa.banco)
        .await?;
    if let (true, Some(alvo)) = (foi, a.alvo) {
        let que = match a.tipo.as_str() {
            "documento" => "documento",
            "recibo" => "recibo",
            _ => "compromisso",
        };
        let mut tx = casa.app.tx_da_clinica(a.clinica).await?;
        let d = Some(json!({ "aviso": a.tipo }));
        // A mensagem já saiu: sem a linha no histórico ela não pode sair de novo.
        let r = auditoria::registra_de(&mut tx, a.clinica, None, "mandou_email", que, Some(alvo), d).await;
        if let Err(e) = r {
            tracing::error!(clinica = %a.clinica, aviso = %a.id, erro = %e, "o e-mail saiu e não ficou no histórico");
        } else {
            tx.commit().await?;
        }
    }
    Ok(())
}

fn torto(o_que: &str) -> Erro {
    Erro::Interno(format!("aviso sem {o_que}"))
}

impl Aviso {
    fn texto(&self, campo: &str) -> Resposta<&str> {
        self.dados[campo].as_str().ok_or_else(|| torto(campo))
    }
    fn no_relogio(&self, t: OffsetDateTime) -> Resposta<Hora> {
        let fuso = UtcOffset::from_whole_seconds(self.fuso).map_err(|_| torto("fuso"))?;
        let t = t.to_offset(fuso);
        Ok(Hora(PrimitiveDateTime::new(t.date(), t.time())))
    }
    fn dia(&self, campo: &str) -> Resposta<Hora> {
        Date::parse(self.texto(campo)?, format_description!("[year]-[month]-[day]"))
            .map(meia_noite)
            .map_err(|_| torto(campo))
    }
    fn hora(&self, campo: &str) -> Resposta<Hora> {
        self.no_relogio(quando(&self.dados[campo]).ok_or_else(|| torto(campo))?)
    }
}

fn quando(v: &Value) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(v.as_str()?, &Rfc3339).ok()
}

/// Nas mensagens de quem abriu a clínica, o botão também diz que o e-mail é dela. O segredo nasce aqui, no banco fica só
/// o resumo, e depois do `#` ele não passa por servidor nenhum no caminho. Quem já confirmou recebe o endereço puro.
async fn prova_o_email(casa: &Casa, a: &Aviso) -> Resposta<Option<String>> {
    if !matches!(
        a.tipo.as_str(),
        "boas_vindas" | "falta_pagar" | "email_corrigido" | "chegada_1" | "chegada_3"
    ) {
        return Ok(None);
    }
    let (segredo, resumo) = novo_token()?;
    let guardou: bool = sqlx::query_scalar("select link_do_email($1, $2, $3, $4)")
        .bind(a.clinica)
        .bind(a.usuario)
        .bind(&a.para)
        .bind(resumo.as_slice())
        .fetch_one(&casa.banco)
        .await?;
    Ok(guardou.then(|| format!("/#prova={segredo}")))
}

fn a_equipe(casa: &Casa, a: &Aviso, prova: Option<&str>) -> Resposta<Carta> {
    let (onde, url) = endereco(&casa.app, &a.casa, a.dominio.as_deref());
    let s = Silvea::de(&casa.app);
    let foi = a.no_relogio(a.criado_em)?;
    Ok(match a.tipo.as_str() {
        "boas_vindas" => s.da_abertura(&onde, &url, prova.unwrap_or_default()),
        "falta_pagar" => s.do_que_falta(
            &onde,
            &url,
            prova.unwrap_or_default(),
            // O primeiro vale até 25 horas, e o último sai com três dias.
            a.criado_em < OffsetDateTime::now_utc() - Duration::days(2),
        ),
        "endereco" => s.do_endereco(&onde, &url),
        "equipe" => s.da_equipe(&onde, &url),
        "senha_trocada" => s.da_senha_trocada(&onde, &url, foi),
        "prova_espera" => s.da_prova_que_espera(&onde, &url, foi, a.hora("ate")?),
        "tentativas" => s.das_tentativas(&onde, &url, foi, a.dados["de"] == "pin"),
        "email_trocado" => s.do_email_trocado(&onde, foi, a.texto("novo")?),
        "aparelho" => s.do_aparelho(&onde, &url, foi, a.texto("aparelho")?),
        "dois_passos" => s.dos_dois_passos(&onde, foi),
        "um_passo" => s.do_um_passo(&onde, &url, foi),
        "ajuda" => s.da_ajuda(&url, a.dados["n"].as_i64().ok_or_else(|| torto("n"))?, foi),
        "plano" => s.do_plano(&url, a.texto("antes")?, a.texto("agora")?, foi),
        "vencimento" => s.do_vencimento(&url, a.dia("dia")?),
        "email_corrigido" => s.do_email_corrigido(&onde, &url, prova.unwrap_or_default()),
        "preco" => {
            let valor = |campo: &str| a.dados[campo].as_i64().ok_or_else(|| torto(campo));
            s.do_preco_novo(&url, valor("de")?, valor("para")?, a.dia("em")?)
        }
        "endereco_vai" => s.do_endereco_que_vai(&onde, &url, a.dia("em")?),
        "cobranca_recusada" => s.da_cobranca_recusada(&url, a.dados["valor"].as_i64(), foi),
        "vai_para_leitura" => s.do_so_para_leitura(&url, a.hora("em")?),
        "assinatura_acabou" => s.da_assinatura_que_acabou(&url, foi),
        "devolvido" => {
            let valor = a.dados["valor"].as_i64().ok_or_else(|| torto("valor"))?;
            s.do_dinheiro_que_volta(&url, valor, a.dados["acabou"] == true)
        }
        "nao_devolvido" => {
            s.da_devolucao_que_nao_passou(&url, a.dados["valor"].as_i64().ok_or_else(|| torto("valor"))?)
        }
        "instavel" => s.da_falha(a.hora("em")?, a.texto("o_que")?),
        "de_volta" => s.da_volta(a.hora("em")?, a.hora("voltou")?),
        t => return Err(Erro::Interno(format!("aviso desconhecido: {t}"))),
    })
}

fn meia_noite(d: Date) -> Hora {
    Hora(PrimitiveDateTime::new(d, Time::MIDNIGHT))
}

/// Quem recebe, quando pode receber.
struct Pessoa {
    id: Uuid,
    email: String,
    /// O que ela digita para abrir um link. Sem isto na ficha, o link não abriria.
    chave: Option<String>,
}

/// O endereço da ficha ou, sendo animal, o do tutor. Quem pediu para não receber mensagem não recebe, e o animal que
/// morreu também não.
async fn pessoa(tx: &mut Tx, id: Uuid) -> Resposta<Option<Pessoa>> {
    let l: Option<(String, Option<String>)> = sqlx::query_as(
        "select x.email, case when k.valor is not null then k.chave end from pacientes p \
           left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id \
           cross join lateral (select coalesce(nullif(trim(p.email), ''), nullif(trim(t.email), '')) as email) x \
           cross join lateral chave_do_paciente(p.id) k \
         where p.id = $1 and x.email is not null and not exists (select from obitos o where o.paciente_id = p.id) \
           and coalesce((select c.aceita from consentimentos c where c.paciente_id = p.id and c.finalidade = 'mensagens' \
             order by c.quando desc, c.id desc limit 1), true)",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(l.map(|(email, chave)| Pessoa { id, email, chave }))
}

/// Um link só do e-mail, ao lado do que a recepção mandou. E-mail se lê dias depois: vale uma semana, e o da chegada,
/// até o fim do dia do horário. Devolve o endereço e até quando vale, no relógio da clínica.
async fn abre_link(
    tx: &mut Tx,
    a: &Aviso,
    url: &str,
    p: &Pessoa,
    assunto: &str,
    alvo: Uuid,
    dia: Option<OffsetDateTime>,
) -> Resposta<Option<(String, Hora)>> {
    if p.chave.is_none() {
        return Ok(None);
    }
    let (segredo, resumo) = novo_token()?;
    // Dois ao mesmo tempo esperam um pelo outro: o índice só aceita um vivo.
    sqlx::query("select 1 from pacientes where id = $1 for no key update")
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
    sqlx::query(
        "update links set encerrado_em = now() where assunto = $1 and assunto_id = $2 and por_email and encerrado_em is null",
    )
    .bind(assunto)
    .bind(alvo)
    .execute(&mut **tx)
    .await?;
    // O link é de alguém da casa: na falta de quem marcou, a gerência.
    let ate: Option<PrimitiveDateTime> = sqlx::query_scalar(
        "insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, criado_por, por_email) \
         select c.id, $2, $3, $4, $5, case $4 \
             when 'chegada' then (date_trunc('day', $6 at time zone c.fuso) + interval '1 day') at time zone c.fuso \
             else now() + interval '7 days' end, \
           g.id, true \
         from clinicas c cross join lateral (select u.id from usuarios u where u.cargo = 'Gerencia' and u.ativo \
             order by u.criado_em, u.id limit 1) g \
         where c.id = $1 \
         returning expira_em at time zone (select fuso from clinicas where id = $1)",
    )
    .bind(a.clinica)
    .bind(resumo.as_slice())
    .bind(p.id)
    .bind(assunto)
    .bind(alvo)
    .bind(dia)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(ate.map(|t| (format!("{url}/p#{segredo}"), Hora(t))))
}

fn funciona(ajustes: &modulos::Ajustes, id: &str) -> bool {
    modulos::acha(id).is_some_and(|m| modulos::funciona(ajustes, m))
}

async fn ao_paciente(casa: &Casa, a: &Aviso, alvo: Uuid) -> Resposta<Sai> {
    let ajustes = casa.app.ajustes(a.clinica).await?;
    if !funciona(&ajustes, "email_paciente") {
        return Ok(Sai::default());
    }
    let (_, url) = endereco(&casa.app, &a.casa, a.dominio.as_deref());
    let mut tx = casa.app.tx_da_clinica(a.clinica).await?;
    let (nome, onde): (String, Option<String>) =
        sqlx::query_as("select nome, nullif(trim(endereco), '') from clinicas where id = $1")
            .bind(a.clinica)
            .fetch_one(&mut *tx)
            .await?;
    let c = Clinica { nome: &nome, endereco: onde.as_deref() };
    let s = Silvea::de(&casa.app);
    let sai = match a.tipo.as_str() {
        "horario" => {
            horario(&mut tx, a, alvo, &url, &s, &c, funciona(&ajustes, "agendamento_online")).await?
        }
        "lembrete" => lembrete(&mut tx, a, alvo, &url, &s, &c).await?,
        "documento" => documento(&mut tx, a, alvo, &url, &s, &c).await?,
        "recibo" => recibo(&mut tx, alvo, &s, &c).await?,
        t => return Err(Erro::Interno(format!("aviso desconhecido: {t}"))),
    };
    // O link precisa existir antes de a mensagem sair.
    tx.commit().await?;
    Ok(sai)
}

/// O que a pessoa sabe de um horário, ou o que a agenda diz dele.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Sabe {
    inicio: OffsetDateTime,
    vivo: bool,
}

#[derive(PartialEq, Eq, Debug)]
enum Diz {
    Marcado,
    Remarcado(OffsetDateTime),
    Cancelado(OffsetDateTime),
}

/// A diferença entre o que a pessoa sabe e o que está na agenda. Foi e voltou ao mesmo lugar, não há o que contar.
fn diferenca(sabe: Option<Sabe>, agenda: Option<Sabe>) -> Option<Diz> {
    match (sabe, agenda.filter(|x| x.vivo)) {
        (Some(s), Some(x)) if s.vivo && s.inicio == x.inicio => None,
        (Some(s), Some(_)) if s.vivo => Some(Diz::Remarcado(s.inicio)),
        (_, Some(_)) => Some(Diz::Marcado),
        (Some(s), None) if s.vivo => Some(Diz::Cancelado(s.inicio)),
        (_, None) => None,
    }
}

#[derive(sqlx::FromRow)]
struct NaAgenda {
    paciente_id: Uuid,
    inicio: OffsetDateTime,
    situacao: String,
    /// Outro da mesma série vem antes: é ele que conta dos demais.
    outro_conta: bool,
    mais: i64,
}

async fn horario(
    tx: &mut Tx,
    a: &Aviso,
    alvo: Uuid,
    url: &str,
    s: &Silvea,
    c: &Clinica<'_>,
    online: bool,
) -> Resposta<Sai> {
    let h: Option<NaAgenda> = sqlx::query_as(
        "select x.paciente_id, x.inicio, x.situacao, \
           coalesce(bool_or(o.inicio < x.inicio), false) as outro_conta, count(o.id) filter (where o.inicio > x.inicio) as mais \
         from compromissos x left join compromissos o on o.serie_id = x.serie_id and o.id <> x.id and o.inicio > now() \
           and o.situacao in ('marcado', 'confirmado') \
         where x.id = $1 group by x.id, x.clinica_id",
    )
    .bind(alvo)
    .fetch_optional(&mut **tx)
    .await?;
    let sabia = &a.dados["dito"];
    let sabe = quando(&sabia["inicio"]).map(|inicio| Sabe { inicio, vivo: sabia["vivo"] == true });
    let agenda = h.as_ref().map(|h| Sabe { inicio: h.inicio, vivo: h.situacao != "cancelado" });
    let agora = OffsetDateTime::now_utc();
    let Some(diz) = diferenca(sabe, agenda) else { return Ok(Sai::default()) };
    let apagado = || a.dados["paciente"].as_str().and_then(|t| t.parse().ok());
    let Some(paciente) = h.as_ref().map(|h| h.paciente_id).or_else(apagado) else {
        return Ok(Sai::default());
    };
    // Já começou, ou a pessoa já está lá: contar agora só confunde.
    let na_frente = |h: &NaAgenda| h.inicio > agora && matches!(&*h.situacao, "marcado" | "confirmado");
    let (dito, carta, para) = match (diz, h.filter(na_frente)) {
        (Diz::Cancelado(era), _) if era > agora => {
            let Some(p) = pessoa(tx, paciente).await? else { return Ok(Sai::default()) };
            let link =
                if online { abre_link(tx, a, url, &p, "agendar", paciente, None).await? } else { None };
            let q = no_fuso(tx, a.clinica, era).await?;
            (
                Sabe { inicio: era, vivo: false },
                s.do_cancelado(c, q, link.as_ref().map(|l| l.0.as_str())),
                p.email,
            )
        }
        (diz @ (Diz::Marcado | Diz::Remarcado(_)), Some(h)) => {
            let Some(p) = pessoa(tx, paciente).await? else { return Ok(Sai::default()) };
            let dito = Sabe { inicio: h.inicio, vivo: true };
            if sabe.is_none() && h.outro_conta {
                // A pessoa soube pela carta do primeiro da série.
                return Ok(Sai { vai: None, dito: Some(dito.guarda()?) });
            }
            let link = abre_link(tx, a, url, &p, "chegada", alvo, Some(h.inicio)).await?;
            let link = link.as_ref().map(|l| l.0.as_str());
            let q = no_fuso(tx, a.clinica, h.inicio).await?;
            let carta = match diz {
                Diz::Remarcado(era) => s.do_remarcado(c, no_fuso(tx, a.clinica, era).await?, q, link),
                _ => s.do_marcado(c, q, link, h.mais),
            };
            (dito, carta, p.email)
        }
        _ => return Ok(Sai::default()),
    };
    Ok(Sai { vai: Some((para, carta)), dito: Some(dito.guarda()?) })
}

impl Sabe {
    fn guarda(self) -> Resposta<Value> {
        let t = self.inicio.format(&Rfc3339).map_err(|_| torto("hora"))?;
        Ok(json!({ "inicio": t, "vivo": self.vivo }))
    }
}

/// O fuso é o do dia do horário, não o de hoje: há clínica onde o relógio muda no meio do ano.
async fn no_fuso(tx: &mut Tx, clinica: Uuid, t: OffsetDateTime) -> Resposta<Hora> {
    let t = sqlx::query_scalar("select $2 at time zone fuso from clinicas where id = $1")
        .bind(clinica)
        .bind(t)
        .fetch_one(&mut **tx)
        .await?;
    Ok(Hora(t))
}

async fn lembrete(
    tx: &mut Tx,
    a: &Aviso,
    alvo: Uuid,
    url: &str,
    s: &Silvea,
    c: &Clinica<'_>,
) -> Resposta<Sai> {
    let l: Option<(Uuid, OffsetDateTime, String)> = sqlx::query_as(
        "select x.paciente_id, x.inicio, x.situacao from compromissos x join clinicas c on c.id = x.clinica_id \
         where x.id = $1 and x.situacao in ('marcado', 'confirmado') \
           and (x.inicio at time zone c.fuso)::date = (now() at time zone c.fuso)::date + 1",
    )
    .bind(alvo)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((paciente, inicio, situacao)) = l else { return Ok(Sai::default()) };
    let Some(p) = pessoa(tx, paciente).await? else { return Ok(Sai::default()) };
    let link = abre_link(tx, a, url, &p, "chegada", alvo, Some(inicio)).await?;
    let q = no_fuso(tx, a.clinica, inicio).await?;
    let carta = s.do_lembrete(c, q, link.as_ref().map(|l| l.0.as_str()), situacao == "confirmado");
    Ok(Sai { vai: Some((p.email, carta)), dito: None })
}

async fn documento(
    tx: &mut Tx,
    a: &Aviso,
    alvo: Uuid,
    url: &str,
    s: &Silvea,
    c: &Clinica<'_>,
) -> Resposta<Sai> {
    let paciente: Option<Uuid> = sqlx::query_scalar(
        "select paciente_id from documentos where id = $1 and situacao in ('emitido', 'aguarda_paciente', 'assinado')",
    )
    .bind(alvo)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(paciente) = paciente else { return Ok(Sai::default()) };
    let Some(p) = pessoa(tx, paciente).await? else { return Ok(Sai::default()) };
    let link = abre_link(tx, a, url, &p, "documento", alvo, None).await?;
    let chave = match p.chave.as_deref() {
        Some("telefone") => "os 4 últimos números do telefone do tutor",
        _ => "a data de nascimento",
    };
    let carta = s.do_documento(c, link.as_ref().map(|(l, ate)| (l.as_str(), chave, *ate)));
    Ok(Sai { vai: Some((p.email, carta)), dito: None })
}

async fn recibo(tx: &mut Tx, alvo: Uuid, s: &Silvea, c: &Clinica<'_>) -> Resposta<Sai> {
    type Linha = (Uuid, i64, Date, String, J<Vec<(String, i64)>>);
    let l: Option<Linha> = sqlx::query_as(
        "select paciente_id, valor, pago_em, ano || '/' || lpad(numero::text, 5, '0'), dados -> 'formas' from recibos \
         where id = $1 and tipo = 'recibo' and paciente_id is not null and cancelado_em is null",
    )
    .bind(alvo)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((paciente, valor, dia, numero, J(formas))) = l else { return Ok(Sai::default()) };
    let Some(p) = pessoa(tx, paciente).await? else { return Ok(Sai::default()) };
    let formas = formas.into_iter().map(|f| f.0).collect::<Vec<_>>().join(" e ");
    Ok(Sai {
        vai: Some((p.email, s.do_recibo(c, &brl(valor), &formas, meia_noite(dia), &numero))),
        dito: None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use time::macros::datetime;

    #[test]
    fn so_conta_o_que_a_pessoa_nao_sabe() {
        let (t1, t2) = (datetime!(2027-01-14 18:30 UTC), datetime!(2027-01-21 18:30 UTC));
        let s = |inicio, vivo| Some(Sabe { inicio, vivo });
        for (sabe, agenda, diz) in [
            (None, s(t1, true), Some(Diz::Marcado)),
            // Marcou e desmarcou antes de a mensagem sair.
            (None, s(t1, false), None),
            (None, None, None),
            (s(t1, true), s(t1, true), None),
            (s(t1, true), s(t2, true), Some(Diz::Remarcado(t1))),
            (s(t1, true), s(t1, false), Some(Diz::Cancelado(t1))),
            // Mudou e depois cancelou: o que a pessoa conhece é o de antes.
            (s(t1, true), s(t2, false), Some(Diz::Cancelado(t1))),
            (s(t1, true), None, Some(Diz::Cancelado(t1))),
            (s(t1, false), s(t1, false), None),
            (s(t1, false), None, None),
            // Cancelou e voltou atrás.
            (s(t1, false), s(t1, true), Some(Diz::Marcado)),
        ] {
            assert_eq!(diferenca(sabe, agenda), diz, "{sabe:?} {agenda:?}");
        }
    }
}
