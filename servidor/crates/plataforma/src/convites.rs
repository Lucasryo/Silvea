//! Do lado da equipe: o convite que vai pelo WhatsApp, a porta de `abrir.<base>`, quem pediu para entrar e até onde
//! cada um foi. Nada de paciente: depois que a clínica nasce, só se sabe que o primeiro paciente entrou.

use std::time::Duration as Espera;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    areas::{self, AREAS},
    banco::Tx,
    clinica::ABRIR,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::novo_token,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::{Duration, OffsetDateTime, PrimitiveDateTime, macros::offset};
use uuid::Uuid;

use crate::{
    Casa,
    abertura::{da_para_pagar, porta},
    cartas::{Hora, Silvea},
    clinicas::{historia, medido, parece_email, traduz},
    correio, prazos,
    quem::{Atende, Manda, Quem},
};

/// A rota é cortada em 10 s, e o link iria junto. O correio tem 5, e com a leitura da conta e a anotação, 6.
const CORREIO: Espera = Espera::from_secs(5);
const TUDO: Espera = Espera::from_secs(6);
/// Quantos dias o funil olha para trás.
const FUNIL_DIAS: i32 = 30;

/// `GET /plataforma/abertura`.
pub async fn tudo(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let v: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object( \
           'porta', (select jsonb_build_object('porta', porta, 'plano', plano_id, 'teste_dias', teste_dias, 'por_dia', por_dia, 'areas', areas, 'versao', versao) from abertura_porta), \
           'interesses', (select coalesce(jsonb_object_agg(area, n), '{}') from (select area, count(*) as n from abertura_interesses group by area) x), \
           'convites', (select coalesce(jsonb_agg(to_jsonb(x) order by x.em desc), '[]') from ( \
              select c.id, c.para, c.plano_id as plano, c.teste_dias, c.area, c.jeito, c.usos, c.usos_ate, c.vale_ate, c.em, u.nome as quem, \
                case when c.cortado_em is not null then 'cortado' when c.usos >= c.usos_ate then 'usado' when c.vale_ate <= now() then 'vencido' else 'vale' end as estado, \
                (select count(*) from abertura_visitas v where v.convite_id = c.id) as aberturas, \
                (select max(v.passo) from abertura_visitas v where v.convite_id = c.id) as foi_ate \
              from abertura_convites c left join plataforma_usuarios u on u.id = c.por order by c.em desc limit 100) x), \
           'pedidos', (select coalesce(jsonb_agg(to_jsonb(x) order by x.em), '[]') from ( \
              select id, nome, telefone, clinica, area, plano_id as plano, em from abertura_pedidos where situacao = 'esperando' and em > now() - interval '90 days' order by em limit 100) x))",
    )
    .fetch_one(&mut *tx)
    .await?;
    let mut v = v.0;
    let agora = porta(&mut tx, false).await?;
    v["porta"]["parou"] = json!(agora.parou);
    v["porta"]["hoje"] =
        json!({ "contam": agora.hoje, "sem_pagar": agora.sem_pagar, "sem_pagar_ate": agora.sem_pagar_ate() });
    v["areas"] = AREAS.iter().map(|a| json!({ "id": a.id, "nome": a.nome })).collect();
    v["funil"] = funil(&mut tx).await?;
    v["testes"] = json!(prazos::em_teste(&mut tx, None).await?);
    tx.commit().await?;
    Ok(Json(v))
}

/// Uma visita por linha: quem abriu o link três vezes conta pela que foi mais longe quando o convite é de um uso só.
async fn funil(tx: &mut Tx) -> Resposta<Value> {
    type Linha = (i16, Option<Uuid>, J<Value>);
    let l: Vec<Linha> = sqlx::query_as(
        "select x.passo, x.clinica_id, to_jsonb(x) - 'clinica_id' from ( \
           select distinct on (case when c.usos_ate = 1 then c.id else v.id end) v.id, v.passo, v.area, v.pediu, v.em, v.mexida_em, v.clinica_id, \
             coalesce(c.para, p.clinica) as para, k.nome as clinica, coalesce(t.a_pagar, false) as a_pagar, \
             coalesce(t.responsavel, p.nome) as pessoa, coalesce(nullif(t.telefone, ''), p.telefone) as telefone, t.email \
           from abertura_visitas v left join abertura_convites c on c.id = v.convite_id left join clinicas k on k.id = v.clinica_id \
             left join contratos t on t.clinica_id = v.clinica_id left join abertura_pedidos p on p.convite_id = v.convite_id \
           where v.em > now() - make_interval(days => $1) \
           order by case when c.usos_ate = 1 then c.id else v.id end, v.passo desc, v.em desc limit 2000) x order by x.a_pagar desc, x.mexida_em desc",
    )
    .bind(FUNIL_DIAS)
    .fetch_all(&mut **tx)
    .await?;
    let ids: Vec<Uuid> = l.iter().filter_map(|x| x.1).collect();
    let feitos: Vec<(Uuid, bool, bool)> =
        sqlx::query_as("select clinica_id, pacientes, atendeu from chegada_das_clinicas($1)")
            .bind(&ids)
            .fetch_all(&mut **tx)
            .await?;
    let fez =
        |id: Option<Uuid>| feitos.iter().find(|f| Some(f.0) == id).map_or((false, false), |f| (f.1, f.2));
    let ate = |p: i16| l.iter().filter(|x| x.0 >= p).count();
    let visitas: Vec<Value> = l
        .iter()
        .take(40)
        .map(|x| {
            let mut v = x.2.0.clone();
            let (paciente, consulta) = fez(x.1);
            v["paciente"] = paciente.into();
            v["consulta"] = consulta.into();
            v
        })
        .collect();
    Ok(json!({
        "dias": FUNIL_DIAS,
        // O 4 é quem já disse o nome dela e o da clínica. A página de antes contava o nome no 3.
        "abriu": ate(1), "profissao": ate(2), "clinica": ate(3), "senha": ate(5), "criou": ate(6),
        "aberta": l.iter().filter(|x| x.0 >= 6 && x.2["a_pagar"] == false).count(),
        "paciente": l.iter().filter(|x| fez(x.1).0).count(), "consulta": l.iter().filter(|x| fez(x.1).1).count(),
        "visitas": visitas,
    }))
}

#[derive(Deserialize)]
pub struct Novo {
    para: String,
    plano: String,
    /// Zero é pagar antes de entrar. Vazio é entrar com a cobrança combinada à parte.
    teste_dias: Option<i16>,
    area: Option<String>,
    jeito: Option<String>,
    usos: Option<i16>,
    vale_dias: Option<i16>,
    /// Para a Silvea mandar o convite. Vazio, quem convida manda o link por onde quiser.
    #[serde(default)]
    email: Option<String>,
}

fn entre(n: i16, de: i16, ate: i16, campo: &str) -> Resposta<i16> {
    if (de..=ate).contains(&n) {
        Ok(n)
    } else {
        Err(Erro::invalido("numero_invalido", format!("{campo}: de {de} a {ate}.")))
    }
}

/// Cria e devolve o link, que só aparece agora: no banco fica o resumo.
async fn faz(casa: &Casa, tx: &mut Tx, q: &Quem, n: Novo) -> Resposta<Value> {
    let para = medido(&n.para, 2, 80, "Para quem")?;
    let area = n
        .area
        .as_deref()
        .map(|a| {
            areas::acha(a)
                .map(|a| a.id)
                .ok_or_else(|| Erro::invalido("area_desconhecida", "Escolha uma área da lista."))
        })
        .transpose()?;
    let jeito = n.jeito.as_deref().map(areas::jeito).transpose()?;
    let teste = n.teste_dias.map(|d| entre(d, 0, 90, "Dias grátis")).transpose()?;
    let usos = entre(n.usos.unwrap_or(1), 1, 50, "Quantas clínicas")?;
    let vale = entre(n.vale_dias.unwrap_or(7), 1, 60, "Validade em dias")?;
    let (segredo, resumo) = novo_token()?;
    let id = novo_id();
    sqlx::query(
        "insert into abertura_convites (id, resumo, para, plano_id, teste_dias, area, jeito, usos_ate, vale_ate, por) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, now() + make_interval(days => $9), $10)",
    )
    .bind(id)
    .bind(resumo.as_slice())
    .bind(&para)
    .bind(&n.plano)
    .bind(teste)
    .bind(area)
    .bind(jeito)
    .bind(usos)
    .bind(i32::from(vale))
    .bind(q.id)
    .execute(&mut **tx)
    .await
    .map_err(|e| {
        let e = traduz(e);
        if e.regra() == Some("abertura_convites_plano_id_fkey") {
            Erro::invalido("plano_desconhecido", "Escolha um plano da lista.")
        } else {
            e
        }
    })?;
    if teste == Some(0) && !da_para_pagar(tx, &n.plano).await? {
        return Err(Erro::invalido(
            "falta_como_pagar",
            "Para pagar antes de entrar, ligue a cobrança em Stripe e e-mail e ponha o preço deste plano em Planos.",
        ));
    }
    let d = json!({ "convite": id, "para": para, "plano": n.plano, "teste_dias": teste, "area": area, "usos": usos, "vale_dias": vale });
    historia(tx, q, "criou_convite", None, d).await?;
    // O segredo vai depois do `#`: o navegador não manda essa parte para servidor nenhum, nem fica em registro.
    Ok(
        json!({ "id": id, "para": para, "endereco": format!("{ABRIR}.{}", casa.app.config.dominio_base), "segredo": segredo, "vale_dias": vale, "teste_dias": teste }),
    )
}

/// Se saiu. Nada do que falha aqui vira erro da rota: o convite já está gravado, e o link só aparece nesta resposta.
async fn tenta(casa: &Casa, r: &Value, para: &str, usos: i16) -> bool {
    let mut foi = false;
    match tokio::time::timeout(TUDO, leva(casa, r, para, usos, &mut foi)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!(convite = %r["id"], erro = %e, "o e-mail do convite não se conferiu"),
        Err(_) => tracing::warn!(convite = %r["id"], "o e-mail do convite demorou"),
    }
    foi
}

async fn leva(casa: &Casa, r: &Value, para: &str, usos: i16, foi: &mut bool) -> Resposta<()> {
    let conta = correio::conta(casa).await?;
    if conta.is_none() && casa.app.config.correio_pasta.is_none() {
        return Ok(());
    }
    let (_, url) = correio::endereco(&casa.app, ABRIR, None);
    let link = format!("{url}/abrir/#{}", r["segredo"].as_str().unwrap_or_default());
    let vale = OffsetDateTime::now_utc().to_offset(offset!(-3))
        + Duration::days(r["vale_dias"].as_i64().unwrap_or(0));
    let vale = Hora(PrimitiveDateTime::new(vale.date(), vale.time()));
    let carta = Silvea::de(&casa.app).do_convite(&link, vale, usos);
    let saiu = tokio::time::timeout(CORREIO, correio::despacha(casa, conta.as_ref(), para, carta)).await;
    let porque = match saiu {
        Ok(r) => r.err().map(|e| e.porque),
        Err(_) => Some("o serviço de e-mail não respondeu a tempo".into()),
    };
    *foi = porque.is_none();
    if let Some(porque) = &porque {
        tracing::warn!(convite = %r["id"], %porque, "o convite não saiu por e-mail");
    }
    correio::anota(casa, porque.as_deref()).await
}

/// `POST /plataforma/abertura/convites`.
pub async fn cria(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Corpo(n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let para = n.email.as_deref().map(str::trim).filter(|e| !e.is_empty()).map(str::to_lowercase);
    if para.as_deref().is_some_and(|e| !parece_email(e)) {
        return Err(Erro::invalido("email_invalido", "Confira o e-mail de quem você convida."));
    }
    let usos = n.usos.unwrap_or(1);
    let mut tx = casa.tx().await?;
    let mut r = faz(&casa, &mut tx, &q, n).await?;
    tx.commit().await?;
    if let Some(para) = para {
        // O convite já vale. O segredo não fica guardado, então o e-mail sai agora ou não sai: quem convidou vê, e tem o link.
        r["email"] = json!({ "foi": tenta(&casa, &r, &para, usos).await });
    }
    Ok((StatusCode::CREATED, Json(r)))
}

/// `DELETE /plataforma/abertura/convites/{id}`: para de valer agora. Quem já abriu a clínica continua com ela.
pub async fn corta(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let para: Option<String> = sqlx::query_scalar(
        "update abertura_convites set cortado_em = now() where id = $1 and cortado_em is null returning para",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let para = para.ok_or(Erro::NaoEncontrado)?;
    historia(&mut tx, &q, "cortou_convite", None, json!({ "convite": id, "para": para })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Porta {
    versao: i32,
    porta: String,
    plano: String,
    teste_dias: i16,
    por_dia: i16,
    /// As profissões que a venda aceita. Vazio deixa como está.
    areas: Option<Vec<String>>,
}

/// `PUT /plataforma/abertura/porta`: só o dono. Nasce fechada.
pub async fn muda_porta(
    State(casa): State<Casa>,
    Manda(q): Manda,
    Corpo(p): Corpo<Porta>,
) -> Resposta<StatusCode> {
    if !["fechada", "fila", "aberta"].contains(&p.porta.as_str()) {
        return Err(Erro::invalido("porta_desconhecida", "Escolha fechada, por pedido ou aberta."));
    }
    let teste = entre(p.teste_dias, 0, 90, "Dias grátis")?;
    let por_dia = entre(p.por_dia, 1, 500, "Clínicas por dia")?;
    let areas = p.areas.as_ref().map(|l| {
        // Na ordem da lista, e cada uma uma vez.
        let v: Vec<&str> = AREAS.iter().map(|a| a.id).filter(|a| l.iter().any(|x| x == a)).collect();
        if v.is_empty() || l.iter().any(|x| areas::acha(x).is_none()) {
            return Err(Erro::invalido("area_desconhecida", "Escolha pelo menos uma profissão da lista."));
        }
        Ok(v)
    });
    let areas = areas.transpose()?;
    let mut tx = casa.tx().await?;
    let antes: String = sqlx::query_scalar("select porta from abertura_porta").fetch_one(&mut *tx).await?;
    let n = sqlx::query(
        "update abertura_porta set porta = $1, plano_id = $2, teste_dias = $3, por_dia = $4, areas = coalesce($6, areas), versao = versao + 1 where versao = $5",
    )
    .bind(&p.porta)
    .bind(&p.plano)
    .bind(teste)
    .bind(por_dia)
    .bind(p.versao)
    .bind(&areas)
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("abertura_porta_plano_id_fkey") {
            Erro::invalido("plano_desconhecido", "Escolha um plano da lista.")
        } else {
            e
        }
    })?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let d = json!({ "de": antes, "para": p.porta, "plano": p.plano, "teste_dias": teste, "por_dia": por_dia, "areas": areas });
    historia(&mut tx, &q, "mudou_porta", None, d).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /plataforma/abertura/interesses`: quem espera a vez da profissão dele, para avisar. Some sozinho em um ano.
pub async fn interesses(State(casa): State<Casa>, _q: Atende) -> Resposta<Json<Value>> {
    let itens: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', id, 'email', email, 'area', area, 'em', em) order by em desc), '[]') \
         from (select * from abertura_interesses order by em desc limit 1000) x",
    )
    .fetch_one(&casa.banco)
    .await?;
    Ok(Json(json!({ "itens": itens })))
}

/// `DELETE /plataforma/abertura/interesses/{id}`: já foi avisado, ou pediu para sair da lista.
pub async fn esquece_interesse(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let area: Option<String> =
        sqlx::query_scalar("delete from abertura_interesses where id = $1 returning area")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let area = area.ok_or(Erro::NaoEncontrado)?;
    historia(&mut tx, &q, "apagou_interesse", None, json!({ "area": area })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Aprovar {
    /// Quem aprova já leu que a clínica entra sem pagar, com a cobrança combinada à parte.
    #[serde(default)]
    sem_cobrar: bool,
}

/// `POST /plataforma/abertura/pedidos/{id}/aprovar`: vira um convite de um uso só, com o que a pessoa já disse. Quem
/// aprova manda pelo WhatsApp do telefone que ela deixou, e com isso o telefone fica conferido.
pub async fn aprova(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
    Corpo(a): Corpo<Aprovar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let mut tx = casa.tx().await?;
    let p: Option<(String, String, String, String, Option<String>)> = sqlx::query_as(
        "select nome, clinica, area, telefone, plano_id from abertura_pedidos where id = $1 and situacao = 'esperando' for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (nome, clinica, area, telefone, pediu) = p.ok_or(Erro::NaoEncontrado)?;
    let (da_porta, teste): (String, i16) =
        sqlx::query_as("select plano_id, teste_dias from abertura_porta").fetch_one(&mut *tx).await?;
    let plano = pediu.unwrap_or(da_porta);
    // Paga antes de entrar, mas não há como pagar: a clínica entraria de graça sem ninguém ter escolhido isso.
    let teste = if teste == 0 && !da_para_pagar(&mut tx, &plano).await? {
        if !a.sem_cobrar {
            return Err(Erro::conflito(
                "aprova_sem_cobrar",
                "Agora não dá para cobrar: a clínica entraria sem pagar. Ligue a cobrança e ponha preço no plano, ou aprove assim mesmo.",
            ));
        }
        None
    } else {
        Some(teste)
    };
    let novo = Novo {
        para: clinica.clone(),
        plano,
        teste_dias: teste,
        area: Some(area),
        jeito: None,
        usos: None,
        vale_dias: None,
        email: None,
    };
    let mut r = faz(&casa, &mut tx, &q, novo).await?;
    let convite: Uuid = serde_json::from_value(r["id"].clone()).map_err(|e| Erro::Interno(e.to_string()))?;
    responde(&mut tx, &q, id, "aprovado", Some(convite)).await?;
    historia(&mut tx, &q, "aprovou_pedido", None, json!({ "convite": convite, "para": clinica })).await?;
    tx.commit().await?;
    r["nome"] = nome.into();
    r["telefone"] = telefone.into();
    Ok((StatusCode::CREATED, Json(r)))
}

async fn responde(
    tx: &mut Tx,
    q: &Quem,
    id: Uuid,
    situacao: &str,
    convite: Option<Uuid>,
) -> Resposta<String> {
    let c: Option<String> = sqlx::query_scalar(
        "update abertura_pedidos set situacao = $2, convite_id = $3, por = $4, respondido_em = now() \
         where id = $1 and situacao = 'esperando' returning clinica",
    )
    .bind(id)
    .bind(situacao)
    .bind(convite)
    .bind(q.id)
    .fetch_optional(&mut **tx)
    .await?;
    c.ok_or(Erro::NaoEncontrado)
}

/// `POST /plataforma/abertura/pedidos/{id}/recusar`: sai da fila. A pessoa não recebe nada sozinha.
pub async fn recusa(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let clinica = responde(&mut tx, &q, id, "recusado", None).await?;
    historia(&mut tx, &q, "recusou_pedido", None, json!({ "para": clinica })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
