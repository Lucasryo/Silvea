//! Quem atende: nome na agenda, sala, o que faz e em que horário. Pode ter usuário no sistema ou não. Ninguém se
//! apaga: quem sai é desligado, e o que atendeu continua no nome dele.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    novo_id,
    registros::{LETRA_NO_LUGAR, nome_curto, registro_certo, tem_letra_no_lugar},
    sessao::Quem,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    campos::arruma,
    comum::{Mudanca, registra, traduz},
    fichas::{DO_PROFISSIONAL, confere_fones, especialidades},
};

fn pode(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::GerenciarUsuarios)
}

macro_rules! linha {
    ($resto:literal) => {
        concat!(
            "select jsonb_build_object('id', p.id, 'nome', p.nome, 'curto', p.curto, 'conselho', p.conselho, 'sala_id', p.sala_id, \
               'ordem', p.ordem, 'ativo', p.ativo, 'versao', p.versao, 'encaixes_dia', p.encaixes_dia, \
               'usuario', (select jsonb_build_object('id', u.id, 'nome', u.nome, 'cargo', u.cargo, 'ativo', u.ativo) from usuarios u \
                           where u.clinica_id = p.clinica_id and u.id = p.usuario_id), \
               'tipos', (select coalesce(jsonb_agg(jsonb_build_object('id', t.tipo_id, 'duracao_min', t.duracao_min) order by t.tipo_id), '[]') \
                         from profissional_tipos t where t.clinica_id = p.clinica_id and t.profissional_id = p.id), \
               'expediente', (select coalesce(jsonb_agg(jsonb_build_object('dia', e.dia, 'de_min', e.de_min, 'ate_min', e.ate_min) order by e.dia, e.de_min), '[]') \
                              from expedientes e where e.clinica_id = p.clinica_id and e.profissional_id = p.id), \
               'horarios_futuros', (select count(*) from compromissos c where c.clinica_id = p.clinica_id and c.profissional_id = p.id \
                                    and c.inicio > now() and c.situacao in ('marcado','confirmado'))) \
             from profissionais p ",
            $resto
        )
    };
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query_scalar(linha!("where p.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

/// Todos, também os desligados.
pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Value> = sqlx::query_scalar(linha!("order by p.ativo desc, p.ordem, p.nome, p.id limit 500"))
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(p))
}

#[derive(Deserialize, Serialize)]
struct Faz {
    id: Uuid,
    /// Quanto esta pessoa leva. Vazio vale a do tipo.
    duracao_min: Option<i16>,
}

#[derive(Deserialize, Serialize)]
struct Turno {
    /// 0 domingo a 6 sábado.
    dia: i16,
    de_min: i16,
    ate_min: i16,
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    usuario_id: Option<Uuid>,
    nome: String,
    curto: Option<String>,
    sala_id: Option<Uuid>,
    /// Vale para todo tipo que não disser a sua.
    duracao_min: Option<i16>,
    /// Sem a lista, tudo o que a clínica faz.
    tipos: Option<Vec<Faz>>,
    /// Sem a lista, o horário da clínica.
    expediente: Option<Vec<Turno>>,
    /// Pedidos quando a pessoa entra no sistema e ganha registro, ou é da gerência.
    pin: Option<String>,
    motivo: Option<String>,
    /// `conselho`, `numero`, `uf`, `cpf`, `telefone`, `endereco` e `especialidades`: a ficha para os papéis.
    #[serde(flatten)]
    ficha: Map<String, Value>,
}

fn texto(t: &str, max: usize, campo: &str) -> Resposta<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if (2..=max).contains(&t.chars().count()) {
        Ok(t)
    } else {
        Err(Erro::invalido("nome_invalido", format!("{campo}: use de 2 a {max} letras.")))
    }
}

fn duracao(d: Option<i16>) -> Resposta<()> {
    if d.is_none_or(|d| (5..=720).contains(&d)) {
        Ok(())
    } else {
        Err(Erro::invalido("duracao_invalida", "A duração vai de 5 minutos a 12 horas."))
    }
}

fn confere_tipos(t: &[Faz]) -> Resposta<()> {
    let mut ids: Vec<Uuid> = t.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() != t.len() || t.len() > 200 {
        return Err(Erro::invalido("tipo_repetido", "O mesmo tipo de atendimento veio duas vezes."));
    }
    t.iter().try_for_each(|t| duracao(t.duracao_min))
}

fn confere_expediente(e: &mut [Turno]) -> Resposta<()> {
    e.sort_by_key(|t| (t.dia, t.de_min));
    let certo =
        |t: &Turno| (0..=6).contains(&t.dia) && t.de_min >= 0 && t.ate_min <= 1440 && t.de_min < t.ate_min;
    if e.len() > 42 || !e.iter().all(certo) {
        return Err(Erro::invalido(
            "expediente_invalido",
            "Confira os horários: o fim vem depois do começo.",
        ));
    }
    if e.windows(2).any(|p| matches!(p, [a, b] if a.dia == b.dia && b.de_min < a.ate_min)) {
        return Err(Erro::invalido(
            "expediente_invalido",
            "Há dois horários do mesmo dia um por cima do outro.",
        ));
    }
    Ok(())
}

/// Só quem atende, e que ainda entra no sistema.
async fn confere_usuario(tx: &mut Tx, s: &Sessao, usuario: Uuid) -> Resposta<()> {
    let u: Option<(Cargo, bool)> =
        sqlx::query_as("select cargo, ativo from usuarios where id = $1 for share")
            .bind(usuario)
            .fetch_optional(&mut **tx)
            .await?;
    match u {
        None => Err(Erro::NaoEncontrado),
        Some((Cargo::Profissional | Cargo::Enfermagem, true)) => Ok(()),
        // A gerente que também atende passa a ler prontuário: só outra gerência, ou ela mesma, liga isto.
        Some((Cargo::Gerencia, true)) if s.cargo == Cargo::Gerencia => Ok(()),
        Some((_, false)) => Err(Erro::conflito("pessoa_desligada", "O acesso desta pessoa está desligado.")),
        Some(_) => Err(Erro::invalido(
            "pessoa_nao_atende",
            "Só Profissional, Enfermagem ou Gerência atende. Mude o cargo antes.",
        )),
    }
}

fn traduz_(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    if e.regra() == Some("profissional_do_usuario") {
        return Erro::conflito("pessoa_ja_atende", "Esta pessoa já está na lista de quem atende.");
    }
    traduz(e)
}

/// Receita sai com o conselho e o número de quem assina. Quem entra no sistema podendo receitar não fica sem eles.
pub async fn exige_conselho(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    let u: Option<(Cargo, i64, i64)> = sqlx::query_as(
        "select u.cargo, u.permissoes_mais, u.permissoes_menos from profissionais p \
         join usuarios u on u.clinica_id = p.clinica_id and u.id = p.usuario_id and u.ativo \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         where p.id = $1 and p.ativo and num_nonnulls(f.conselho, f.numero, f.uf) < 3 \
           and (f.profissional_id is not null or p.conselho is null or p.conselho !~ '^[A-Z]{2,10} [0-9A-Z./-]{1,20} [A-Z]{2}$')",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let receita =
        u.is_some_and(|(c, mais, menos)| c.permissoes(mais, menos, true).tem(Permissao::Prescrever));
    if receita {
        return Err(Erro::invalido(
            "falta_conselho",
            "Esta pessoa pode receitar. Diga o conselho, o número e o estado, os três.",
        ));
    }
    Ok(())
}

/// Quem passa a atender, ou ganha registro, passa a assinar e a ler prontuário. Quem dá isso a outra pessoa, ou a si mesma
/// sendo gerência, confirma com PIN e motivo. Não há a quem prestar conta quando a pessoa está sozinha na clínica, ou cuida
/// do próprio registro e ninguém mais atende: nada a mais, como no primeiro dia do médico que já tem secretária. Chame fora
/// de transação. Devolve o motivo.
async fn confirma(
    app: &App,
    s: &Sessao,
    precisa: bool,
    de_si: bool,
    pin: Option<&str>,
    motivo: Option<&str>,
) -> Resposta<Option<String>> {
    if !precisa {
        return Ok(None);
    }
    let mut tx = app.tx(s).await?;
    let sozinho: bool =
        sqlx::query_scalar("select not exists (select from usuarios where ativo and id <> $1) \
             or ($2 and not exists (select from profissionais where ativo and usuario_id is distinct from $1))")
            .bind(s.usuario)
            .bind(de_si)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    if sozinho {
        return Ok(None);
    }
    let motivo = motivo.unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    let Some(pin) = pin.filter(|_| !motivo.is_empty()) else {
        return Err(Erro::invalido("pede_pin", "Confirme com o seu PIN e diga o motivo."));
    };
    if !(5..=200).contains(&motivo.chars().count()) {
        return Err(Erro::invalido("falta_motivo", "Escreva o motivo, de 5 a 200 letras."));
    }
    app.exige_pin(s, pin).await?;
    Ok(Some(motivo))
}

/// O histórico guarda o motivo quando houve um.
pub fn com_motivo(mut detalhe: Value, motivo: Option<&str>) -> Value {
    if let Some(m) = motivo {
        detalhe["motivo"] = json!(m);
    }
    detalhe
}

/// O número como a pessoa escreveu, com traço, ponto e letra. Só a caixa muda. Espaço no meio não se adivinha.
pub fn numero_do_registro(ficha: &mut Map<String, Value>) -> Resposta<()> {
    let Some(n) = ficha.get("numero").and_then(Value::as_str).map(str::to_uppercase) else { return Ok(()) };
    if !n.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase() || matches!(b, b'.' | b'/' | b'-')) {
        return Err(Erro::invalido(
            "registro_invalido",
            "No número do registro use só números, ponto, traço, barra e a letra, sem espaço.",
        ));
    }
    ficha.insert("numero".into(), json!(n));
    Ok(())
}

/// O registro, na forma do conselho.
fn confere_registro(conselho: &str, numero: &str, uf: &str) -> Resposta<()> {
    if registro_certo(conselho, numero, uf) {
        Ok(())
    } else if tem_letra_no_lugar(numero) {
        Err(Erro::invalido("registro_invalido", LETRA_NO_LUGAR))
    } else if conselho == "CRM" && uf == "RJ" {
        Err(Erro::invalido(
            "registro_invalido",
            "No Rio, o número do CRM vem depois do 52. Escreva inteiro, como 52-12345-6.",
        ))
    } else {
        Err(Erro::invalido(
            "registro_invalido",
            "Confira o número no conselho. No CRM são até 8 números, sem a sigla.",
        ))
    }
}

/// Mudança de registro na ficha: a forma certa e, quando o registro é de outra pessoa ou de quem é gerência, PIN e motivo.
/// Chame antes da transação, e depois dela [`conta_a_quem_atende`].
pub async fn antes_do_registro(
    app: &App,
    s: &Sessao,
    id: Uuid,
    novo: &Map<String, Value>,
    (pin, motivo): (Option<&str>, Option<&str>),
) -> Resposta<Option<String>> {
    const DO_REGISTRO: [&str; 3] = ["conselho", "numero", "uf"];
    if !DO_REGISTRO.iter().any(|c| novo.contains_key(*c)) {
        return Ok(None);
    }
    let mut tx = app.tx(s).await?;
    let de: Option<(Option<Uuid>, Vec<Option<String>>)> = sqlx::query_as(
        "select p.usuario_id, array[coalesce(f.conselho, x.p[1]), coalesce(f.numero, x.p[2]), coalesce(f.uf, x.p[3])] from profissionais p \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         left join lateral (select regexp_match(p.conselho, '^([A-Z]{2,10}) ([0-9A-Z./-]{1,20}) ([A-Z]{2})$') as p) x on true where p.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let (usuario, era) = de.ok_or(Erro::NaoEncontrado)?;
    let fica: Vec<Option<String>> = DO_REGISTRO
        .iter()
        .zip(&era)
        .map(|(c, v)| novo.get(*c).map_or_else(|| v.clone(), |n| n.as_str().map(str::to_owned)))
        .collect();
    if fica == era {
        return Ok(None);
    }
    if let [Some(c), Some(n), Some(u)] = fica.as_slice() {
        confere_registro(c, n, u)?;
    }
    let de_si = usuario == Some(s.usuario);
    let precisa = usuario.is_some() && !(de_si && s.cargo != Cargo::Gerencia);
    confirma(app, s, precisa, de_si, pin, motivo).await
}

/// Quem já atende fica sabendo, com o nome, o registro e quem deu.
pub async fn conta_a_quem_atende(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<()> {
    sqlx::query(
        "select avisa_quem_atende($2, p.usuario_id, 'novo_registro', p.id || ' ' || coalesce(p.conselho, ''), \
           jsonb_build_object('nome', p.nome, 'registro', p.conselho)) from profissionais p where p.id = $1 and p.usuario_id is not null",
    )
    .bind(id)
    .bind(s.usuario)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn grava_tipos(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    t: Option<&[Faz]>,
    padrao: Option<i16>,
) -> Resposta<()> {
    // Lista vazia de `$3` é diferente de nenhuma: nenhuma quer dizer tudo o que a clínica faz e é da especialidade dela.
    // Consulta de gastro não entra sozinha na agenda de quem é do coração.
    let n = sqlx::query(
        "insert into profissional_tipos (clinica_id, profissional_id, tipo_id, duracao_min) \
         select $1, $2, t.id, coalesce(x.duracao_min, $4) from tipos_atendimento t \
         left join jsonb_to_recordset($3) x(id uuid, duracao_min smallint) on x.id = t.id \
         where case when $3 is not null then x.id is not null else t.ativo and (t.especialidade is null or exists ( \
             select 1 from profissionais_ficha f, jsonb_array_elements(f.especialidades) e \
             where f.profissional_id = $2 and sem_acento(e ->> 'nome') = sem_acento(t.especialidade))) end \
         on conflict (clinica_id, profissional_id, tipo_id) do update set duracao_min = excluded.duracao_min",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(t.map(J))
    .bind(padrao)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    // Tipo que não existe, ou que é de outra clínica.
    if t.is_some_and(|t| t.len() as u64 != n) { Err(Erro::NaoEncontrado) } else { Ok(()) }
}

async fn grava_expediente(tx: &mut Tx, s: &Sessao, id: Uuid, e: Option<&[Turno]>) -> Resposta<()> {
    sqlx::query(
        "insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
         select $1, gen_random_uuid(), $2, x.dia, x.de_min, x.ate_min \
         from jsonb_to_recordset($3) x(dia smallint, de_min smallint, ate_min smallint) \
         union all select $1, gen_random_uuid(), $2, h.dia, h.de_min, h.ate_min from horarios_clinica h where $3 is null",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.map(J))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// A agenda aberta busca de novo, e a sessão da pessoa passa a saber em que agenda ela atende.
async fn avisa(tx: &mut Tx, s: &Sessao, id: Uuid, pessoas: &[Uuid]) -> Resposta<()> {
    publica(tx, s.clinica.id, "bloqueio", id, 0).await?;
    for p in pessoas {
        publica(tx, s.clinica.id, "sessao", *p, 0).await?;
    }
    Ok(())
}

async fn esquece(app: &App, s: &Sessao, pessoas: &[Uuid]) {
    for p in pessoas {
        app.esquece_pessoa(s.clinica.id, *p).await;
    }
}

fn do_usuario(p: &Value) -> Option<Uuid> {
    p["usuario"]["id"].as_str().and_then(|i| i.parse().ok())
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let nome = texto(&n.nome, 120, "Nome")?;
    let curto = n.curto.as_deref().map_or_else(|| Ok(nome_curto(&nome)), |c| texto(c, 40, "Nome curto"))?;
    duracao(n.duracao_min)?;
    confere_tipos(n.tipos.as_deref().unwrap_or_default())?;
    if let Some(e) = &mut n.expediente {
        confere_expediente(e)?;
    }
    let lista = n.ficha.remove("especialidades").map(|v| especialidades(&v)).transpose()?;
    let mut ficha = arruma(DO_PROFISSIONAL, &n.ficha)?;
    numero_do_registro(&mut ficha)?;
    confere_fones(DO_PROFISSIONAL, &Value::Null, &ficha, false)?;
    let t = |c: &str| ficha.get(c).and_then(Value::as_str);
    let conselho = match (t("conselho"), t("numero"), t("uf")) {
        (Some(c), Some(n), Some(u)) => {
            confere_registro(c, n, u)?;
            Some(format!("{c} {n} {u}"))
        }
        (None, None, None) => None,
        _ => return Err(Erro::invalido("falta_conselho", "Diga o conselho, o número e o estado, os três.")),
    };
    ficha.insert("especialidades".into(), lista.unwrap_or_else(|| json!([])));

    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let repetido: bool = sqlx::query_scalar("select exists (select from profissionais where id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    // Sem registro, a gerência e quem receita são recusadas logo abaixo, e os outros não assinam nada.
    let precisa = !repetido && n.usuario_id.is_some() && conselho.is_some();
    let motivo =
        confirma(&app, &s, precisa, n.usuario_id == Some(s.usuario), n.pin.as_deref(), n.motivo.as_deref())
            .await?;
    let mut tx = app.tx(&s).await?;
    let ja =
        sqlx::query("select 1 from profissionais where id = $1").bind(id).fetch_optional(&mut *tx).await?;
    if ja.is_some() {
        // A resposta se perdeu e a tela mandou de novo.
        return Ok((StatusCode::CREATED, Json(le(&mut tx, id).await?)));
    }
    if let Some(u) = n.usuario_id {
        confere_usuario(&mut tx, &s, u).await?;
    }
    let nova =
        Ficha { usuario: n.usuario_id, nome: &nome, curto: &curto, conselho, sala: n.sala_id, papel: &ficha };
    nasce(&mut tx, &s, id, nova).await?;
    exige_conselho(&mut tx, id).await?;
    grava_tipos(&mut tx, &s, id, n.tipos.as_deref(), n.duracao_min).await?;
    grava_expediente(&mut tx, &s, id, n.expediente.as_deref()).await?;
    let p = conta_que_nasceu(&mut tx, &s, id, n.usuario_id, motivo.as_deref()).await?;
    tx.commit().await?;
    esquece(&app, &s, n.usuario_id.as_slice()).await;
    Ok((StatusCode::CREATED, Json(p)))
}

/// O que se grava de quem passa a atender. `papel` é a ficha para os papéis.
struct Ficha<'a> {
    usuario: Option<Uuid>,
    nome: &'a str,
    curto: &'a str,
    conselho: Option<String>,
    sala: Option<Uuid>,
    papel: &'a Map<String, Value>,
}

async fn nasce(tx: &mut Tx, s: &Sessao, id: Uuid, f: Ficha<'_>) -> Resposta<()> {
    sqlx::query(
        "with p as (insert into profissionais (clinica_id, id, usuario_id, nome, curto, conselho, sala_id, ordem) \
           select $1, $2, $3, $4, $5, $6, $7, coalesce(max(ordem), 0) + 1 from profissionais returning clinica_id, id) \
         insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf, especialidades, cpf, telefone, endereco) \
         select p.clinica_id, p.id, r.conselho, r.numero, r.uf, r.especialidades, r.cpf, r.telefone, r.endereco \
         from p cross join jsonb_populate_record(null::profissionais_ficha, $8) r",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(f.usuario)
    .bind(f.nome)
    .bind(f.curto)
    .bind(f.conselho)
    .bind(f.sala)
    .bind(J(f.papel))
    .execute(&mut **tx)
    .await
    .map_err(traduz_)?;
    Ok(())
}

/// Quem já atende fica sabendo, o histórico guarda, e as telas abertas buscam de novo.
async fn conta_que_nasceu(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    usuario: Option<Uuid>,
    motivo: Option<&str>,
) -> Resposta<Value> {
    let detalhe = com_motivo(json!({ "usuario_id": usuario }), motivo);
    conta_a_quem_atende(tx, s, id).await?;
    registra(tx, s, Mudanca { acao: "criou", alvo: "profissional", id, detalhe, avisa: None }).await?;
    avisa(tx, s, id, usuario.as_slice()).await?;
    le(tx, id).await
}

#[derive(Deserialize)]
pub struct Meu {
    conselho: String,
    numero: String,
    uf: String,
}

/// `POST /meu-registro`: quem foi convidado para atender diz o próprio registro, e a agenda dele nasce junto. Só quem tem o
/// cargo de quem atende, só para si, e só na primeira vez: depois, o registro muda na ficha.
pub async fn do_proprio(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(m): Corpo<Meu>,
) -> Resposta<(StatusCode, Json<Value>)> {
    if s.cargo != Cargo::Profissional {
        return Err(Erro::SemAcesso);
    }
    let dito = Map::from_iter([
        ("conselho".to_owned(), json!(m.conselho)),
        ("numero".to_owned(), json!(m.numero)),
        ("uf".to_owned(), json!(m.uf)),
    ]);
    let mut ficha = arruma(DO_PROFISSIONAL, &dito)?;
    numero_do_registro(&mut ficha)?;
    let t = |c: &str| ficha.get(c).and_then(Value::as_str);
    let (Some(c), Some(n), Some(u)) = (t("conselho"), t("numero"), t("uf")) else {
        return Err(Erro::invalido("falta_conselho", "Diga o conselho, o número e o estado, os três."));
    };
    confere_registro(c, n, u)?;
    let conselho = Some(format!("{c} {n} {u}"));
    ficha.insert("especialidades".into(), json!([]));
    let nome = texto(&s.nome, 120, "Nome")?;
    let id = novo_id();
    let mut tx = app.tx(&s).await?;
    confere_usuario(&mut tx, &s, s.usuario).await?;
    // Ficha desligada, ou de que tiraram a conta, não renasce por aqui: quem cuida da equipe é que religa.
    let tem: bool =
        sqlx::query_scalar("select exists (select from profissionais where usuario_id = $1 or dona = $1)")
            .bind(s.usuario)
            .fetch_one(&mut *tx)
            .await?;
    if tem {
        return Err(Erro::conflito("pessoa_ja_atende", "Você já está na lista de quem atende."));
    }
    let curto: String = nome_curto(&nome).chars().take(40).collect();
    let nova =
        Ficha { usuario: Some(s.usuario), nome: &nome, curto: &curto, conselho, sala: None, papel: &ficha };
    nasce(&mut tx, &s, id, nova).await?;
    grava_tipos(&mut tx, &s, id, None, None).await?;
    grava_expediente(&mut tx, &s, id, None).await?;
    let p = conta_que_nasceu(&mut tx, &s, id, Some(s.usuario), None).await?;
    tx.commit().await?;
    esquece(&app, &s, &[s.usuario]).await;
    Ok((StatusCode::CREATED, Json(p)))
}

/// Campo que veio nulo é diferente de campo que não veio.
#[expect(clippy::option_option, reason = "são três respostas mesmo: não veio, veio vazio e veio com valor")]
fn veio<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    nome: Option<String>,
    curto: Option<String>,
    ordem: Option<i16>,
    #[serde(default, deserialize_with = "veio")]
    #[expect(clippy::option_option, reason = "nulo tira o usuário")]
    usuario_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "veio")]
    #[expect(clippy::option_option, reason = "nulo tira a sala")]
    sala_id: Option<Option<Uuid>>,
    duracao_min: Option<i16>,
    tipos: Option<Vec<Faz>>,
    expediente: Option<Vec<Turno>>,
    /// Quantos encaixes por dia ela aceita. Nulo tira o limite.
    #[serde(default, deserialize_with = "veio")]
    #[expect(clippy::option_option, reason = "nulo tira o limite")]
    encaixes_dia: Option<Option<i16>>,
    /// Pedidos quando a ficha passa a ser de outra pessoa que entra no sistema.
    pin: Option<String>,
    motivo: Option<String>,
}

/// Prende a linha e confere a versão.
async fn prende(tx: &mut Tx, id: Uuid, versao: i32) -> Resposta<Value> {
    let v: Option<i32> = sqlx::query_scalar("select versao from profissionais where id = $1 for update")
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    if v.ok_or(Erro::NaoEncontrado)? != versao {
        return Err(Erro::VersaoAntiga);
    }
    le(tx, id).await
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let nome = m.nome.as_deref().map(|n| texto(n, 120, "Nome")).transpose()?;
    let curto = m.curto.as_deref().map(|n| texto(n, 40, "Nome curto")).transpose()?;
    duracao(m.duracao_min)?;
    confere_tipos(m.tipos.as_deref().unwrap_or_default())?;
    if let Some(e) = &mut m.expediente {
        confere_expediente(e)?;
    }
    if m.encaixes_dia.flatten().is_some_and(|n| !(0..=50).contains(&n)) {
        return Err(Erro::invalido("fora_do_limite", "O limite de encaixes vai de 0 a 50 por dia."));
    }
    let mut tx = app.tx(&s).await?;
    // Entrar numa ficha é passar a assinar com o nome dela. Quem põe a si mesmo numa que já foi de outra conta, ou que já
    // escreveu, também presta conta, mesmo que ninguém mais atenda.
    let (entra, sem_historia): (bool, bool) = match m.usuario_id.flatten() {
        Some(u) => sqlx::query_as(
            "select usuario_id is distinct from $2, coalesce(dona = $2, not ficha_escreveu(clinica_id, id)) from profissionais where id = $1",
        )
        .bind(id)
        .bind(u)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?,
        None => (false, false),
    };
    tx.commit().await?;
    let de_si = m.usuario_id == Some(Some(s.usuario)) && sem_historia;
    let motivo = confirma(&app, &s, entra, de_si, m.pin.as_deref(), m.motivo.as_deref()).await?;
    let mut tx = app.tx(&s).await?;
    let antes = prende(&mut tx, id, m.versao).await?;
    if let Some(Some(u)) = m.usuario_id
        && do_usuario(&antes) != Some(u)
    {
        confere_usuario(&mut tx, &s, u).await?;
    }
    sqlx::query(
        "update profissionais set nome = coalesce($2, nome), curto = coalesce($3, curto), ordem = coalesce($4, ordem), \
           usuario_id = case when $5 then $6 else usuario_id end, sala_id = case when $7 then $8 else sala_id end, \
           encaixes_dia = case when $9 then $10 else encaixes_dia end, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(nome)
    .bind(curto)
    .bind(m.ordem)
    .bind(m.usuario_id.is_some())
    .bind(m.usuario_id.flatten())
    .bind(m.sala_id.is_some())
    .bind(m.sala_id.flatten())
    .bind(m.encaixes_dia.is_some())
    .bind(m.encaixes_dia.flatten())
    .execute(&mut *tx)
    .await
    .map_err(traduz_)?;
    if m.usuario_id.flatten().is_some() {
        exige_conselho(&mut tx, id).await?;
    }
    if let Some(t) = &m.tipos {
        // Só sai o que ela deixou de fazer: o preço dela em cada tipo mora na mesma linha, e esta tela não o conhece.
        sqlx::query("delete from profissional_tipos where profissional_id = $1 and tipo_id <> all($2)")
            .bind(id)
            .bind(t.iter().map(|t| t.id).collect::<Vec<_>>())
            .execute(&mut *tx)
            .await?;
        grava_tipos(&mut tx, &s, id, Some(t), m.duracao_min).await?;
    } else if let Some(d) = m.duracao_min {
        sqlx::query("update profissional_tipos set duracao_min = $2 where profissional_id = $1")
            .bind(id)
            .bind(d)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(e) = &m.expediente {
        sqlx::query("delete from expedientes where profissional_id = $1").bind(id).execute(&mut *tx).await?;
        grava_expediente(&mut tx, &s, id, Some(e)).await?;
    }
    let p = le(&mut tx, id).await?;
    let campos: Vec<&str> =
        ["nome", "curto", "ordem", "usuario", "sala_id", "tipos", "expediente", "encaixes_dia"]
            .into_iter()
            .filter(|c| antes[c] != p[c])
            .collect();
    let detalhe = com_motivo(json!({ "campos": campos }), motivo.as_deref());
    // A troca de conta tem nome próprio: desfazê-la também pede PIN e motivo. Quem avisa a dona e quem atende é o banco,
    // para valer igual no desfazer.
    let acao = if campos.contains(&"usuario") { "mudou_conta" } else { "mudou" };
    registra(&mut tx, &s, Mudanca { acao, alvo: "profissional", id, detalhe, avisa: None }).await?;
    // O usuário que saiu e o que entrou precisam saber, e quem mudou de conselho também: a profissão vai na sessão.
    let pessoas: Vec<Uuid> =
        if antes["usuario"]["id"] == p["usuario"]["id"] && antes["conselho"] == p["conselho"] {
            vec![]
        } else {
            [do_usuario(&antes), do_usuario(&p)].into_iter().flatten().collect()
        };
    avisa(&mut tx, &s, id, &pessoas).await?;
    tx.commit().await?;
    esquece(&app, &s, &pessoas).await;
    Ok(Json(p))
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn desliga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    troca(&app, &s, id, v.versao, false).await
}

pub async fn religa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    troca(&app, &s, id, v.versao, true).await
}

async fn troca(app: &App, s: &Sessao, id: Uuid, versao: i32, ativo: bool) -> Resposta<Json<Value>> {
    pode(s)?;
    let mut tx = app.tx(s).await?;
    // Na fila da agenda: ninguém marca enquanto se conta o que está marcado.
    sqlx::query("select fila_da_agenda($1)").bind(s.clinica.id).execute(&mut *tx).await?;
    let antes = prende(&mut tx, id, versao).await?;
    if antes["ativo"] == ativo {
        return Err(Erro::conflito(
            "passo_errado",
            if ativo { "Esta pessoa já está atendendo." } else { "Esta pessoa já está desligada." },
        ));
    }
    let marcados = antes["horarios_futuros"].as_i64().unwrap_or(0);
    if !ativo && marcados > 0 {
        let quantos = if marcados == 1 {
            "1 horário marcado".into()
        } else {
            format!("{marcados} horários marcados")
        };
        return Err(Erro::conflito(
            "tem_horarios",
            format!("Há {quantos} daqui para frente. Passe para outra pessoa ou cancele antes."),
        ));
    }
    sqlx::query("update profissionais set ativo = $2, versao = versao + 1 where id = $1")
        .bind(id)
        .bind(ativo)
        .execute(&mut *tx)
        .await?;
    if ativo {
        exige_conselho(&mut tx, id).await?;
    }
    let acao = if ativo { "religou" } else { "desligou" };
    registra(&mut tx, s, Mudanca { acao, alvo: "profissional", id, detalhe: json!({}), avisa: None }).await?;
    let pessoas: Vec<Uuid> = do_usuario(&antes).into_iter().collect();
    avisa(&mut tx, s, id, &pessoas).await?;
    let p = le(&mut tx, id).await?;
    tx.commit().await?;
    esquece(app, s, &pessoas).await;
    Ok(Json(p))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_curto() {
        assert_eq!(nucleo::registros::nome_curto("Dra. Marina Falcão"), "Dra. Marina");
        assert_eq!(nucleo::registros::nome_curto("Paula Reis"), "Paula");
    }

    #[test]
    fn expediente_que_se_atropela() {
        let t = |dia, de_min, ate_min| Turno { dia, de_min, ate_min };
        assert!(confere_expediente(&mut [t(1, 780, 1080), t(1, 480, 720), t(2, 480, 1440)]).is_ok());
        for mut ruim in
            [vec![t(1, 480, 720), t(1, 700, 800)], vec![t(7, 1, 2)], vec![t(1, 5, 5)], vec![t(1, 0, 1441)]]
        {
            assert!(confere_expediente(&mut ruim).is_err());
        }
    }
}
