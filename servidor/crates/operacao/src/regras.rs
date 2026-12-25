//! As frases que a clínica escreve. A lista do que dá para dizer mora em `frases`.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    modulos, novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    dia,
    frases::{
        self, ACOES, EXCETO, FIXAS, Fixa, QUANDO, Quando, Regra, acao_de, exceto_de, frase, vencida_por,
    },
    rotinas::{
        self, Cena,
        caminho::Rotina,
        entende, feitos,
        gatilhos::{self, GATILHOS, Gatilho, Nivel, Passo, numera},
        prova::no_passado,
    },
    tipos::{Hora, Mudanca, registra, texto, traduz, veio},
};

const MAXIMO: usize = 60;

#[derive(FromRow)]
pub struct Linha {
    id: Uuid,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    profissional: Option<String>,
    ligada: bool,
    versao: i32,
    historico: Jsonb<Vec<Versao>>,
    nivel: String,
    passos: Option<Jsonb<Vec<Passo>>>,
    parou: Option<Jsonb<Value>>,
}

#[derive(Serialize, Deserialize)]
struct Versao {
    versao: i32,
    quem: String,
    quando: Hora,
    dados: Value,
}

impl Linha {
    fn regra(&self) -> Regra {
        Regra {
            id: self.id,
            quando: self.quando.clone(),
            limite: self.limite,
            acao: self.acao.clone(),
            exceto: self.exceto.clone(),
            profissional: self.profissional_id,
            ligada: self.ligada,
        }
    }
}

#[derive(Serialize)]
pub struct Item {
    id: Uuid,
    frase: String,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    ligada: bool,
    fixa: bool,
    /// O sistema já cumpre. Falso é regra escrita que ainda espera a tela que a cumpre.
    cumpre: bool,
    /// Outra regra, acima, manda o contrário. Vale a de cima.
    vencida_por: Option<Uuid>,
    historico: Vec<Versao>,
    versao: i32,
    /// Só a rotina tem: até onde vai sozinha, o caminho e por que parou.
    #[serde(skip_serializing_if = "Option::is_none")]
    nivel: Option<Nivel>,
    #[serde(skip_serializing_if = "Option::is_none")]
    passos: Option<Vec<Passo>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parou: Option<Value>,
}

async fn todas(tx: &mut Tx) -> Resposta<Vec<Item>> {
    let l: Vec<Linha> = sqlx::query_as(
        "select r.id, r.quando, r.limite, r.acao, r.exceto, r.profissional_id, p.curto as profissional, r.ligada, \
                r.versao, r.nivel, r.passos, r.parou, coalesce(h.itens, '[]') as historico \
         from regras r left join profissionais p on p.clinica_id = r.clinica_id and p.id = r.profissional_id \
         left join lateral (select jsonb_agg(jsonb_build_object('versao', v.versao, 'quem', u.nome, \
                     'quando', v.quando, 'dados', v.dados) order by v.versao desc) as itens \
                   from (select * from regra_versoes where regra_id = r.id order by versao desc limit 20) v \
                   join usuarios u on u.clinica_id = v.clinica_id and u.id = v.usuario_id) h on true \
         order by r.ordem, r.id limit 100",
    )
    .fetch_all(&mut **tx)
    .await?;
    let regras: Vec<Regra> = l.iter().map(Linha::regra).collect();
    let voz = gatilhos::Voz::da(&nucleo::areas::da_casa(tx).await?);
    Ok(l.into_iter()
        .enumerate()
        .map(|(i, l)| Item {
            frase: match (gatilhos::acha(&l.quando), &l.passos) {
                (Some(g), Some(p)) => g.frase(&voz, &p.0, Nivel::de(&l.nivel), l.profissional.as_deref()),
                _ => frase(&regras[i], l.profissional.as_deref()),
            },
            cumpre: l.passos.is_some() || frases::quando(&l.quando).is_some_and(|q| q.cumpre),
            vencida_por: vencida_por(&regras, i),
            id: l.id,
            quando: l.quando,
            limite: l.limite,
            acao: l.acao,
            exceto: l.exceto,
            profissional_id: l.profissional_id,
            ligada: l.ligada,
            fixa: false,
            historico: l.historico.0,
            versao: l.versao,
            nivel: l.passos.is_some().then(|| Nivel::de(&l.nivel)),
            passos: l.passos.map(|p| p.0),
            parou: l.parou.map(|Jsonb(p)| {
                let n = |k: &str| p[k].as_f64().unwrap_or(0.0).round();
                #[allow(clippy::cast_possible_truncation)]
                let porque = feitos::porque_parou(n("ia") as i64, n("normal") as i64);
                json!({ "em": p["em"], "ia": p["ia"], "normal": p["normal"], "porque": porque })
            }),
        })
        .collect())
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let itens = todas(&mut tx).await?;
    let areas = nucleo::areas::da_casa(&mut tx).await?;
    let ajustes = app.ajustes(s.clinica.id).await?;
    let cena = Cena::le(&mut tx, &s.clinica.fuso, OffsetDateTime::now_utc()).await?;
    tx.commit().await?;
    let rotinas = app.modulo_ligado(&s, rotinas::MODULO).await?.then(|| catalogo(&cena, &ajustes));
    let receita = nucleo::areas::alguma(&areas, modulos::RECEITA);
    let da_casa = |f: &&Fixa| f.modulo.and_then(modulos::acha).is_none_or(|m| m.serve(&areas));
    let quando: Vec<Value> = QUANDO
        .iter()
        .filter(|q| q.area != "receita" || receita)
        .map(|q| json!({ "id": q.id, "area": q.area, "faixa": q.faixa, "texto": q.exemplo(), "cumpre": q.cumpre }))
        .collect();
    Ok(Json(json!({
        "itens": itens, "fixas": FIXAS.iter().filter(da_casa).collect::<Vec<_>>(),
        // Do que a frase pode ser feita. A tela monta os botões com isto.
        "pecas": { "quando": quando, "acoes": ACOES, "exceto": EXCETO },
        "rotinas": rotinas,
    })))
}

/// As rotinas que esta clínica pode ligar, já com as palavras dela, e os freios que valem para todas.
fn catalogo(cena: &Cena, ajustes: &modulos::Ajustes) -> Value {
    let prontas: Vec<Value> = GATILHOS
        .iter()
        .filter(|g| cena.serve(g, ajustes))
        .map(|g| {
            let passos: Vec<Value> = g
                .passos
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut v = json!(p);
                    v["texto_da_casa"] = g.texto(p, i).into();
                    v
                })
                .collect();
            json!({ "id": g.id, "nome": g.nome, "serve": g.serve, "quando": g.quando(&cena.voz), "para_quando": g.para_quando,
                "lado": g.lado, "teto": g.teto, "porque_teto": g.porque_teto, "convite": g.convite, "de_casa": g.de_casa,
                "passos": passos, "escolhas": entende::escolhas(g) })
        })
        .collect();
    let lacunas: Vec<Value> =
        gatilhos::LACUNAS.iter().map(|(id, texto)| json!({ "id": id, "texto": texto })).collect();
    json!({
        "prontas": prontas, "voz": cena.voz, "lacunas": lacunas, "paradas": cena.paradas, "whatsapp": cena.whatsapp,
        "freios": { "semana": cena.freios.semana, "dia": cena.freios.dia, "de": cena.freios.de, "ate": cena.freios.ate },
    })
}

/// Confere se a frase faz sentido inteira: limite dentro da faixa, ação e exceção da mesma área.
fn confere(quando: &str, limite: Option<i32>, acao: &str, exceto: Option<&str>) -> Resposta<&'static Quando> {
    let q = frases::quando(quando)
        .ok_or_else(|| Erro::invalido("regra_desconhecida", "Escolha o que acontece."))?;
    let a = acao_de(acao).filter(|a| a.areas.contains(&q.area));
    if a.is_none() {
        return Err(Erro::invalido("acao_nao_serve", "Escolha o que o sistema faz neste caso."));
    }
    if exceto.is_some_and(|e| exceto_de(e).is_none_or(|e| !e.areas.contains(&q.area))) {
        return Err(Erro::invalido("excecao_nao_serve", "Esta exceção não serve para este caso."));
    }
    let cabe = match (q.faixa, limite) {
        (Some(f), Some(n)) => (f.min..=f.max).contains(&n),
        (None, Some(_)) => false,
        (_, None) => true,
    };
    if !cabe {
        let recado = q.faixa.map_or_else(
            || "Este caso não tem limite.".into(),
            |f| format!("{}: use de {} a {}.", f.nome, f.min, f.max),
        );
        return Err(Erro::invalido("fora_do_limite", recado));
    }
    Ok(q)
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    nota: Option<String>,
    /// Só da rotina.
    passos: Option<Vec<Passo>>,
    nivel: Option<Nivel>,
}

fn dados(r: &Regra, nota: Option<&str>) -> Value {
    json!({ "quando": r.quando, "limite": r.limite, "acao": r.acao, "exceto": r.exceto,
        "profissional_id": r.profissional, "ligada": r.ligada, "nota": nota })
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Item>)> {
    s.exige(Permissao::ConfigurarModulos)?;
    if n.acao == gatilhos::ACAO {
        return cria_rotina(&app, &s, n).await;
    }
    let q = confere(&n.quando, n.limite, &n.acao, n.exceto.as_deref())?;
    let nota = texto(n.nota, 200, "Nota")?;
    let r = Regra {
        id: n.id.unwrap_or_else(novo_id),
        limite: n.limite.or(q.faixa.map(|f| f.inicial)),
        quando: n.quando,
        acao: n.acao,
        exceto: n.exceto,
        profissional: n.profissional_id,
        ligada: true,
    };
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "with r as (insert into regras (clinica_id, id, ordem, quando, limite, acao, exceto, profissional_id, criada_por) \
                    select $1, $2, coalesce((select max(ordem) from regras), 0) + 1, $3, $4, $5, $6, $7, $8 \
                    where (select count(*) from regras) < $10 \
                    on conflict (clinica_id, id) do nothing returning id), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, 1, $9, $8 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $8, 'criou', 'regra', id, $9 from r",
    )
    .bind(s.clinica.id)
    .bind(r.id)
    .bind(&r.quando)
    .bind(r.limite)
    .bind(&r.acao)
    .bind(&r.exceto)
    .bind(r.profissional)
    .bind(s.usuario)
    .bind(dados(&r, nota.as_deref()))
    .bind(MAXIMO as i64)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == r.id).ok_or_else(|| {
        Erro::conflito(
            "regras_demais",
            format!("Use até {MAXIMO} regras. Desligue ou mude uma que já existe."),
        )
    })?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

fn dados_da_rotina(quando: &str, x: &Desenho<'_>, ligada: bool, nota: Option<&str>) -> Value {
    json!({ "quando": quando, "acao": gatilhos::ACAO, "profissional_id": x.profissional, "ligada": ligada,
        "nivel": x.nivel, "passos": x.passos, "nota": nota })
}

/// A rotina já conferida, pronta para gravar.
struct Desenho<'a> {
    g: &'static Gatilho,
    passos: &'a [Passo],
    nivel: Nivel,
    profissional: Option<Uuid>,
}

/// O que é preciso para ligar: o módulo, ninguém fazendo a mesma coisa, e o normal dela medido no passado da clínica.
/// Liga quem viu a prova ou não, mas o número que freia nunca vem da tela.
async fn mede(app: &App, s: &Sessao, tx: &mut Tx, id: Uuid, x: &Desenho<'_>) -> Resposta<Value> {
    app.exige_modulo(s, rotinas::MODULO).await?;
    let ajustes = app.ajustes(s.clinica.id).await?;
    let cena = Cena::le(tx, &s.clinica.fuso, OffsetDateTime::now_utc()).await?.com(&ajustes);
    if !cena.serve(x.g, &ajustes) {
        return Err(Erro::ModuloDesligado);
    }
    let outra: bool = sqlx::query_scalar(
        "select exists (select 1 from regras where quando = $1 and passos is not null and ligada and id <> $2 \
           and (profissional_id is null or $3::uuid is null or profissional_id = $3))",
    )
    .bind(x.g.id)
    .bind(id)
    .bind(x.profissional)
    .fetch_one(&mut **tx)
    .await?;
    if outra {
        return Err(Erro::conflito(
            "ja_ha_uma",
            "Já há uma rotina ligada para isto, e a pessoa receberia em dobro. Mude aquela.",
        ));
    }
    let r = Rotina { g: x.g, passos: x.passos };
    Ok(no_passado(tx, &cena, &s.clinica.fuso, r, x.profissional, 30, Some(id)).await?.normal())
}

async fn cria_rotina(app: &App, s: &Sessao, n: Nova) -> Resposta<(StatusCode, Json<Item>)> {
    let g = gatilhos::acha(&n.quando)
        .ok_or_else(|| Erro::invalido("regra_desconhecida", "Escolha o que acontece."))?;
    let nivel = n.nivel.unwrap_or(Nivel::Mostra);
    let nota = texto(n.nota, 200, "Nota")?;
    let mut passos = g.confere(n.passos.unwrap_or_else(|| g.passos.to_vec()), nivel)?;
    // O número é da casa: quem cria não escolhe.
    passos.iter_mut().for_each(|p| p.n = None);
    numera(&mut passos, -1);
    let id = n.id.unwrap_or_else(novo_id);
    let x = Desenho { g, passos: &passos, nivel, profissional: n.profissional_id };
    let mut tx = app.tx(s).await?;
    let normal = mede(app, s, &mut tx, id, &x).await?;
    sqlx::query(
        "with r as (insert into regras (clinica_id, id, ordem, quando, acao, profissional_id, criada_por, nivel, passos, valendo_em, normal) \
                    select $1, $2, coalesce((select max(ordem) from regras), 0) + 1, $3, $4, $5, $6, $7, $8, now(), $9 \
                    where (select count(*) from regras) < $11 \
                    on conflict (clinica_id, id) do nothing returning id), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, 1, $10, $6 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $6, 'criou', 'regra', id, $10 from r",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(g.id)
    .bind(gatilhos::ACAO)
    .bind(x.profissional)
    .bind(s.usuario)
    .bind(nivel.nome())
    .bind(Jsonb(&passos))
    .bind(normal)
    .bind(dados_da_rotina(g.id, &x, true, nota.as_deref()))
    .bind(MAXIMO as i64)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == id).ok_or_else(|| {
        Erro::conflito(
            "regras_demais",
            format!("Use até {MAXIMO} regras. Desligue ou mude uma que já existe."),
        )
    })?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item)))
}

/// Muda o caminho, o nível, de quem é, liga, desliga ou solta a que parou sozinha.
async fn muda_rotina(app: &App, s: &Sessao, mut tx: Tx, antes: Item, m: Mudar) -> Resposta<Json<Item>> {
    let g = gatilhos::acha(&antes.quando).ok_or(Erro::NaoEncontrado)?;
    if m.quando.is_some() || m.acao.is_some() || m.limite.is_some() || m.exceto.is_some() {
        return Err(Erro::invalido("rotina", "Numa rotina, mude os passos. Para outro assunto, crie outra."));
    }
    let nota = texto(m.nota, 200, "Nota")?;
    let nivel = m.nivel.or(antes.nivel).unwrap_or(Nivel::Mostra);
    let mudou_passos = m.passos.is_some();
    let mut passos = g.confere(m.passos.or(antes.passos).unwrap_or_default(), nivel)?;
    if mudou_passos {
        let maior: i16 = sqlx::query_scalar(
            "select coalesce(max(passo), -1)::smallint from rotina_feitos where regra_id = $1",
        )
        .bind(antes.id)
        .fetch_one(&mut *tx)
        .await?;
        numera(&mut passos, maior);
    }
    let segue = m.segue && antes.parou.is_some();
    let ligada = m.ligada.unwrap_or(antes.ligada);
    let acorda = ligada && !antes.ligada;
    let x = Desenho {
        g,
        passos: &passos,
        nivel,
        profissional: m.profissional_id.unwrap_or(antes.profissional_id),
    };
    // Desligar é sempre permitido, mesmo com o módulo desligado.
    let normal = if ligada { Some(mede(app, s, &mut tx, antes.id, &x).await?) } else { None };
    // Quem viu o número libera até um pouco mais do que ele, e só hoje.
    let folga = antes.parou.as_ref().filter(|_| segue).and_then(|p| p["ia"].as_i64()).map(|ia| ia + ia / 5);
    let n = sqlx::query(
        "with r as (update regras set nivel = $4, passos = $5, profissional_id = $6, ligada = $7, versao = versao + 1, \
                      normal = coalesce($8, normal), \
                      valendo_em = case when $9 then now() when $10 then greatest(valendo_em, now() - interval '5 minutes') else valendo_em end, \
                      parou = case when $11 or $9 or not $7 then null else parou end, \
                      folga = case when $11 then jsonb_build_object('dia', (now() at time zone $12)::date, 'ate', $13::bigint) else folga end \
                    where id = $2 and versao = $3 returning id, versao), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, versao, $15, $14 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $14, 'mudou', 'regra', id, $15 from r",
    )
    .bind(s.clinica.id)
    .bind(antes.id)
    .bind(m.versao)
    .bind(nivel.nome())
    .bind(Jsonb(&passos))
    .bind(x.profissional)
    .bind(ligada)
    .bind(normal)
    .bind(acorda)
    .bind(mudou_passos)
    .bind(segue)
    .bind(&s.clinica.fuso)
    .bind(folga)
    .bind(s.usuario)
    .bind(dados_da_rotina(g.id, &x, ligada, nota.as_deref()))
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == antes.id).ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(item))
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    quando: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    limite: Option<Option<i32>>,
    acao: Option<String>,
    #[serde(default, deserialize_with = "veio")]
    exceto: Option<Option<String>>,
    #[serde(default, deserialize_with = "veio")]
    profissional_id: Option<Option<Uuid>>,
    ligada: Option<bool>,
    nota: Option<String>,
    passos: Option<Vec<Passo>>,
    nivel: Option<Nivel>,
    /// A rotina parou sozinha, alguém viu o número e deixou seguir por hoje.
    #[serde(default)]
    segue: bool,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Item>> {
    s.exige(Permissao::ConfigurarModulos)?;
    if FIXAS.iter().any(|f| f.id == id) {
        return Err(Erro::conflito("fixa", "Esta regra protege o paciente. Ela não muda nem desliga."));
    }
    let id: Uuid = id.parse().map_err(|_| Erro::NaoEncontrado)?;
    let nota = texto(m.nota.clone(), 200, "Nota")?;
    let mut tx = app.tx(&s).await?;
    let antes = todas(&mut tx).await?.into_iter().find(|i| i.id == id).ok_or(Erro::NaoEncontrado)?;
    if antes.versao != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    if antes.passos.is_some() {
        return muda_rotina(&app, &s, tx, antes, m).await;
    }
    if m.passos.is_some() || m.nivel.is_some() {
        return Err(Erro::invalido("rotina", "Esta regra não tem passos. Crie uma rotina."));
    }
    let trocou = m.quando.as_ref().is_some_and(|q| *q != antes.quando);
    let mut r = Regra {
        id,
        quando: m.quando.unwrap_or(antes.quando),
        // Trocou o assunto, o limite antigo não quer dizer mais nada.
        limite: m.limite.unwrap_or(if trocou { None } else { antes.limite }),
        acao: m.acao.unwrap_or(antes.acao),
        exceto: m.exceto.unwrap_or(antes.exceto),
        profissional: m.profissional_id.unwrap_or(antes.profissional_id),
        ligada: m.ligada.unwrap_or(antes.ligada),
    };
    let q = confere(&r.quando, r.limite, &r.acao, r.exceto.as_deref())?;
    r.limite = r.limite.or(q.faixa.map(|f| f.inicial));
    let n = sqlx::query(
        "with r as (update regras set quando = $4, limite = $5, acao = $6, exceto = $7, profissional_id = $8, \
                      ligada = $9, versao = versao + 1 where id = $2 and versao = $3 returning id, versao), \
              v as (insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id) \
                    select $1, id, versao, $11, $10 from r) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, id_em_ordem(), $10, 'mudou', 'regra', id, $11 from r",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(m.versao)
    .bind(&r.quando)
    .bind(r.limite)
    .bind(&r.acao)
    .bind(&r.exceto)
    .bind(r.profissional)
    .bind(r.ligada)
    .bind(s.usuario)
    .bind(dados(&r, nota.as_deref()))
    .execute(&mut *tx)
    .await
    .map_err(traduz)?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let item = todas(&mut tx).await?.into_iter().find(|i| i.id == id).ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(item))
}

#[derive(Deserialize)]
pub struct Ordem {
    ids: Vec<Uuid>,
}

pub async fn ordem(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(o): Corpo<Ordem>,
) -> Resposta<Json<Vec<Item>>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    // A lista precisa ser a mesma que está no banco: se alguém criou uma regra agora, a pessoa olha de novo.
    let n = sqlx::query(
        "with v as (select array_agg(id order by id) = (select array_agg(x order by x) from unnest($1::uuid[]) x) as bate \
                    from regras) \
         update regras r set ordem = o.n from unnest($1::uuid[]) with ordinality o(id, n), v \
         where v.bate and r.id = o.id",
    )
    .bind(&o.ids)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let m = Mudanca {
        acao: "mudou_a_ordem",
        alvo: "regra",
        id: s.clinica.id,
        versao: 0,
        detalhe: json!({ "ids": o.ids }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    let itens = todas(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(itens))
}

#[derive(Deserialize)]
pub struct Testar {
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    /// Caso inventado na tela. Sem ele, vale o dia de hoje.
    caso: Option<Inventado>,
}

#[derive(Deserialize)]
struct Inventado {
    /// Na unidade do limite. Para o que é sim ou não, 1 ou 0.
    valor: i32,
    #[serde(default)]
    excecao: bool,
}

#[derive(Serialize)]
struct Resultado {
    caso: String,
    acontece: bool,
    porque: String,
}

fn julga(q: &Quando, t: &Testar, limite: i32, valor: i32, excecao: bool) -> (bool, String) {
    let acao = acao_de(&t.acao).map_or("", |a| a.fez);
    if !q.vale(limite, valor) {
        return (false, "Não chega ao limite. A regra só olha.".into());
    }
    if excecao && let Some(e) = t.exceto.as_deref().and_then(exceto_de) {
        return (false, format!("{} A exceção vale, e nada acontece.", e.sim));
    }
    (true, acao.into())
}

/// Mostra o que a regra faria. Não grava, não avisa ninguém e não muda nada.
pub async fn testa(State(app): State<App>, Quem(s): Quem, Corpo(t): Corpo<Testar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let q = confere(&t.quando, t.limite, &t.acao, t.exceto.as_deref())?;
    let limite = t.limite.or(q.faixa.map(|f| f.inicial)).unwrap_or(0);
    let r = Regra {
        id: Uuid::nil(),
        quando: t.quando.clone(),
        limite: Some(limite),
        acao: t.acao.clone(),
        exceto: t.exceto.clone(),
        profissional: t.profissional_id,
        ligada: true,
    };
    let mut casos = vec![];
    let mut nome = None;
    let de_hoje = t.caso.is_none() && s.permissoes.tem(Permissao::VerAgenda);
    if let Some(c) = &t.caso {
        let (acontece, porque) = julga(q, &t, limite, c.valor, c.excecao);
        casos.push(Resultado { caso: "Caso simulado".into(), acontece, porque });
    }
    if de_hoje || t.profissional_id.is_some() {
        (nome, casos) = no_dia(&app, &s, &t, q, limite, casos, de_hoje).await?;
    }
    Ok(Json(json!({
        "frase": frase(&r, nome.as_deref()), "cumpre": q.cumpre, "de_hoje": de_hoje, "casos": casos, "fez_algo": false,
    })))
}

async fn no_dia(
    app: &App,
    s: &Sessao,
    t: &Testar,
    q: &Quando,
    limite: i32,
    mut casos: Vec<Resultado>,
    de_hoje: bool,
) -> Resposta<(Option<String>, Vec<Resultado>)> {
    let mut tx = app.tx(s).await?;
    let (agora, nome): (Hora, Option<String>) =
        sqlx::query_as("select now(), (select curto from profissionais where id = $1)")
            .bind(t.profissional_id)
            .fetch_one(&mut *tx)
            .await?;
    if t.profissional_id.is_some() && nome.is_none() {
        return Err(Erro::NaoEncontrado);
    }
    let dia = if de_hoje { dia::le(&mut tx, &s.clinica.fuso, t.profissional_id).await? } else { vec![] };
    tx.commit().await?;
    for c in &dia {
        if let Some(valor) = c.mede(&t.quando, agora) {
            let (acontece, porque) = julga(q, t, limite, valor, c.caso().escapa(t.exceto.as_deref()));
            casos.push(Resultado { caso: c.paciente.clone(), acontece, porque });
        }
    }
    casos.sort_by_key(|c| !c.acontece);
    casos.truncate(20);
    Ok((nome, casos))
}
