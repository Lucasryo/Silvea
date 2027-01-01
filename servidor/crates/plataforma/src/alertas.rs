//! Quando algo pede alguém. A cada minuto um servidor confere as regras: o que aparece abre um incidente, o que some
//! fecha sozinho, e quem ligou um canal recebe o aviso fora daqui. Silenciar cala o aviso, não o registro.

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    Casa, canais,
    clinicas::{historia, medido},
    quem::{Opera, Quem},
    sistema::{Foto, foto},
};

/// Some por este tempo antes de fechar: sinal que vai e volta é um incidente só.
const CALMA_MIN: i32 = 5;

#[derive(Serialize)]
pub struct Regra {
    pub id: &'static str,
    pub nome: &'static str,
    /// O que dispara, na ordem da frase: "3 minutos sem dar notícia".
    pub conta: &'static str,
    pub nivel: &'static str,
    /// O número que se pode mudar e a palavra dele.
    pub limite: Option<(i32, &'static str)>,
}

const fn regra(
    id: &'static str,
    nivel: &'static str,
    nome: &'static str,
    conta: &'static str,
    limite: Option<(i32, &'static str)>,
) -> Regra {
    Regra { id, nome, conta, nivel, limite }
}

pub const REGRAS: [Regra; 24] = [
    regra("servidor_calado", "mal", "Servidor sem dar notícia", "sem dar notícia", Some((3, "minutos"))),
    regra(
        "falhas",
        "mal",
        "Muitos pedidos falhando",
        "dos pedidos de 15 minutos, com pelo menos cinco falhas",
        Some((1, "%")),
    ),
    regra("lotacao", "mal", "Gente recusada por lotação", "recusados em 15 minutos", Some((1, "pedidos"))),
    regra(
        "lentidao",
        "olhar",
        "Sistema lento",
        "na resposta de um em cada vinte pedidos, por 15 minutos",
        Some((1600, "ms")),
    ),
    regra(
        "erro_disparou",
        "mal",
        "Erro que disparou",
        "na última hora, e cinco vezes mais que o normal dele",
        Some((50, "vezes")),
    ),
    regra("erro_novo", "olhar", "Erro que nunca tinha acontecido", "na primeira hora", Some((3, "vezes"))),
    regra("erro_voltou", "olhar", "Erro resolvido que voltou", "depois de marcado como resolvido", None),
    regra(
        "recurso_suspeito",
        "mal",
        "Falhas depois de liberar um recurso",
        "três vezes mais falhas do que no dia anterior",
        None,
    ),
    regra(
        "tarefa_parada",
        "olhar",
        "Tarefa de fundo parada",
        "três rodadas sem andar ou três falhas seguidas",
        None,
    ),
    regra(
        "entradas_recusadas",
        "olhar",
        "Muita senha errada",
        "entradas recusadas em 15 minutos",
        Some((100, "tentativas")),
    ),
    regra(
        "versoes_misturadas",
        "olhar",
        "Troca de versão parada no meio",
        "com os servidores em versões diferentes",
        Some((10, "minutos")),
    ),
    regra("meta", "olhar", "Folga do mês no fim", "da folga de 30 dias já gasta", Some((80, "%"))),
    regra("copia_atrasada", "mal", "Cópia atrasada", "sem cópia nova fora da máquina", Some((26, "horas"))),
    regra("copia_parada", "mal", "Cópia contínua travada", "o banco não consegue mandar para fora", None),
    regra("prova_falhou", "mal", "Cópia que não voltou", "a prova de restauração falhou", None),
    regra("prova_velha", "olhar", "Cópia sem prova", "sem provar que a cópia volta", Some((8, "dias"))),
    regra("vigia_achou", "mal", "Problema na máquina", "a vigia achou algo fora do lugar", None),
    regra("vigia_parada", "olhar", "Vigia parada", "uma hora sem olhar a máquina", None),
    regra("disco", "olhar", "Disco enchendo", "do disco em uso", Some((75, "%"))),
    regra(
        "clinica_parou",
        "olhar",
        "Clínica que parou na chegada",
        "sem ninguém mexer, antes do primeiro horário",
        Some((3, "dias")),
    ),
    regra("canal_mudo", "mal", "Canal que não recebe", "três avisos seguidos sem chegar", None),
    regra("conexoes", "olhar", "Banco sem conexão livre", "das conexões em uso", Some((90, "%"))),
    regra(
        "dinheiro_sem_par",
        "mal",
        "Cobrança que não combina com a clínica",
        "devolução com a cobrança andando, ou pagamento de clínica encerrada",
        None,
    ),
    regra(
        "porta_parada",
        "olhar",
        "Venda parada sozinha",
        "a porta está aberta e ninguém consegue abrir",
        None,
    ),
];
fn acha(id: &str) -> Option<&'static Regra> {
    REGRAS.iter().find(|r| r.id == id)
}

/// Quantas vezes passou do limite, em degraus: três, dez, trinta, cem. Entre um degrau e outro é o mesmo problema com outro
/// número; subir um degrau é piorar, e quem já tinha visto fica sabendo.
#[must_use]
pub fn grau(quanto: i64, limite: i64) -> i16 {
    let (mut g, mut degrau) = (0, 3);
    while g < 12 && quanto >= limite.max(1).saturating_mul(degrau) {
        g += 1;
        degrau = if g % 2 == 1 { degrau / 3 * 10 } else { degrau * 3 };
    }
    g
}

/// O que a equipe mudou nas regras.
#[derive(Default)]
pub struct Regras(HashMap<String, Mudou>);
#[derive(sqlx::FromRow)]
struct Mudou {
    id: String,
    ligada: bool,
    limite: Option<i32>,
    silencio_ate: Option<OffsetDateTime>,
    versao: i32,
}
impl Regras {
    pub async fn le(tx: &mut Tx) -> Resposta<Self> {
        let l: Vec<Mudou> =
            sqlx::query_as("select id, ligada, limite, silencio_ate, versao from plataforma_regras")
                .fetch_all(&mut **tx)
                .await?;
        Ok(Self(l.into_iter().map(|m| (m.id.clone(), m)).collect()))
    }
    pub fn limite(&self, id: &str) -> i64 {
        self.0
            .get(id)
            .and_then(|m| m.limite)
            .or_else(|| acha(id).and_then(|r| r.limite).map(|l| l.0))
            .unwrap_or(i32::MAX)
            .into()
    }
    fn ligada(&self, id: &str) -> bool {
        self.0.get(id).is_none_or(|m| m.ligada)
    }
    fn silenciada(&self, id: &str, agora: OffsetDateTime) -> bool {
        self.0.get(id).and_then(|m| m.silencio_ate).is_some_and(|t| t > agora)
    }
}

/// Uma regra que disparou agora. A gravidade vem da regra.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Sinal {
    pub regra: &'static str,
    /// De quem é, ou qual problema, quando a regra junta vários. Problema novo tem chave nova, e avisa por si.
    pub chave: String,
    /// O quanto passou do limite. Ver [`grau`].
    #[serde(skip)]
    pub grau: i16,
    pub nivel: &'static str,
    pub titulo: String,
    pub texto: String,
    /// O recurso que parece ter causado, quando é o caso: a tela oferece parar ali mesmo.
    pub recurso: Option<String>,
    pub erro_id: Option<Uuid>,
}
pub fn sinal(regra: &'static str, titulo: impl Into<String>, texto: impl Into<String>) -> Sinal {
    Sinal {
        regra,
        chave: String::new(),
        grau: 0,
        nivel: acha(regra).map_or("olhar", |r| r.nivel),
        titulo: titulo.into(),
        texto: texto.into(),
        recurso: None,
        erro_id: None,
    }
}

#[derive(sqlx::FromRow)]
struct DoErro {
    id: Uuid,
    titulo: String,
    onde: String,
    novo: bool,
    voltou: bool,
    vezes: i64,
    agora: i64,
    antes: i64,
}

fn do_erro(e: &DoErro, r: &Regras) -> Option<Sinal> {
    let em = format!("{} Em {}.", e.titulo.trim_end_matches('.').to_owned() + ".", e.onde);
    let (regra, titulo) = if e.agora >= r.limite("erro_disparou") && e.agora * 24 > e.antes * 5 {
        ("erro_disparou", format!("Um erro disparou: {} vezes na última hora", e.agora))
    } else if e.voltou {
        ("erro_voltou", "Um erro resolvido voltou".into())
    } else if e.novo && e.vezes >= r.limite("erro_novo") {
        ("erro_novo", format!("Erro novo, {} vezes até agora", e.vezes))
    } else {
        return None;
    };
    let grau = if regra == "erro_disparou" { grau(e.agora, r.limite(regra)) } else { 0 };
    Some(Sinal { chave: e.id.to_string(), erro_id: Some(e.id), grau, ..sinal(regra, titulo, em) })
}

/// Tudo o que dispara agora, já sem as regras desligadas, o mais grave primeiro.
async fn sinais(tx: &mut Tx, f: &Foto, r: &Regras) -> Resposta<Vec<Sinal>> {
    let mut v = f.sinais(r);
    let erros: Vec<DoErro> = sqlx::query_as(
        "select e.id, e.titulo, e.onde, e.primeira > now() - interval '1 hour' as novo, \
           coalesce(e.voltou_em > now() - interval '1 hour', false) as voltou, e.vezes, \
           coalesce(h.agora, 0)::bigint as agora, coalesce(h.antes, 0)::bigint as antes \
         from plataforma_erros e left join lateral (select sum(vezes) filter (where hora >= now() - interval '1 hour') as agora, \
             sum(vezes) filter (where hora < now() - interval '1 hour') as antes from plataforma_erros_horas h \
             where h.erro_id = e.id and h.hora > now() - interval '25 hours') h on true \
         where e.estado = 'aberto' and not erro_e_lentidao(e) and e.ultima > now() - interval '1 hour' order by h.agora desc nulls last limit 50",
    )
    .fetch_all(&mut **tx)
    .await?;
    v.extend(erros.iter().filter_map(|e| do_erro(e, r)));
    let paradas: Vec<(String, String, bool, i64)> = sqlx::query_as(
        "select t.nome, t.servidor, t.falhas >= 3, (extract(epoch from now() - t.ultima) / 60)::bigint from plataforma_tarefas t \
         where t.falhas >= 3 or (t.ultima < now() - make_interval(secs => t.cada_s * 3 + 180) \
           and exists (select 1 from plataforma_pulsos p where p.servidor = t.servidor and p.minuto > now() - interval '3 minutes')) \
         order by 1, 2",
    )
    .fetch_all(&mut **tx)
    .await?;
    v.extend(paradas.into_iter().map(|(nome, servidor, falhou, min)| Sinal {
        chave: format!("{servidor}/{nome}"),
        ..sinal(
            "tarefa_parada",
            format!("Uma tarefa de fundo {}", if falhou { "falha sem parar" } else { "não roda mais" }),
            format!(
                "{nome}, em {servidor}. A última vez foi há {min} {}.",
                crate::saude::plural(min, "minuto", "minutos")
            ),
        )
    }));
    let tentativas: i64 = sqlx::query_scalar(
        "select count(*) from plataforma_registros where em > now() - interval '15 minutes' and origem is not null",
    )
    .fetch_one(&mut **tx)
    .await?;
    if tentativas >= r.limite("entradas_recusadas") {
        v.push(Sinal {
            grau: grau(tentativas, r.limite("entradas_recusadas")),
            ..sinal(
                "entradas_recusadas",
                "Muita senha errada em pouco tempo",
                format!("{tentativas} entradas recusadas em 15 minutos. Em Segurança está de onde vieram."),
            )
        });
    }
    let mudos: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "select id, nome, ultimo_erro from plataforma_canais where ativo and falhas >= 3 order by nome",
    )
    .fetch_all(&mut **tx)
    .await?;
    v.extend(mudos.into_iter().map(|(id, nome, erro)| Sinal {
        chave: id.to_string(),
        ..sinal(
            "canal_mudo",
            format!("O canal {nome} não recebe os avisos"),
            format!(
                "{}. Continuo tentando. Confira o endereço em Para onde avisa.",
                erro.unwrap_or_default()
            ),
        )
    }));
    let gasto = crate::medidas::meta(tx).await?.gasto_por_cento();
    if gasto >= r.limite("meta") {
        v.push(Sinal {
            grau: i16::from(gasto >= 100),
            ..sinal(
                "meta",
                format!("{gasto}% da folga de 30 dias já foi gasta"),
                "Quando ela acaba, o melhor é segurar novidade e cuidar do que falha.",
            )
        });
    }
    v.extend(crate::chegada::paradas(tx, r.limite("clinica_parou")).await?);
    v.extend(crate::assinatura::sinais(tx).await?);
    v.retain(|s| r.ligada(s.regra));
    v.sort_by_key(|s| s.nivel != "mal");
    Ok(v)
}

/// O que dispara neste instante, com o incidente que já está aberto para cada um.
pub async fn agora(tx: &mut Tx, f: &Foto) -> Resposta<Vec<Value>> {
    let r = Regras::le(tx).await?;
    let l = sinais(tx, f, &r).await?;
    let abertos: Vec<(String, String, Uuid)> =
        sqlx::query_as("select regra, chave, id from plataforma_incidentes where fechou_em is null")
            .fetch_all(&mut **tx)
            .await?;
    Ok(l.iter()
        .map(|s| {
            let mut v = json!(s);
            v["incidente"] = json!(abertos.iter().find(|a| a.0 == s.regra && a.1 == s.chave).map(|a| a.2));
            v
        })
        .collect())
}

/// Uma vez por minuto, em um servidor só.
pub async fn confere(casa: &Casa) -> Resposta<()> {
    let mut tx = casa.tx().await?;
    let minha: bool =
        sqlx::query_scalar("select pg_try_advisory_xact_lock(7083, 2)").fetch_one(&mut *tx).await?;
    if !minha {
        return Ok(());
    }
    let r = Regras::le(&mut tx).await?;
    let f = foto(&mut tx).await?;
    for s in sinais(&mut tx, &f, &r).await? {
        // Fechou há pouco e voltou: é o mesmo, não outro.
        let reabriu = sqlx::query(
            "update plataforma_incidentes set fechou_em = null, avisou_fechou = null, visto_em = now(), texto = $3, \
               grau = greatest(grau, $4), viu_em = null, viu_por = null, lembrou_em = null, lembrou_vezes = 0, versao = versao + 1 \
             where id = (select id from plataforma_incidentes where regra = $1 and chave = $2 and fechou_em > now() - interval '30 minutes' \
                order by abriu_em desc limit 1) \
               and not exists (select 1 from plataforma_incidentes where regra = $1 and chave = $2 and fechou_em is null)",
        )
        .bind(s.regra)
        .bind(&s.chave)
        .bind(&s.texto)
        .bind(s.grau)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if reabriu > 0 {
            continue;
        }
        sqlx::query(
            "insert into plataforma_incidentes as i (id, regra, chave, nivel, titulo, texto, recurso, erro_id, grau) \
             values ($1, $2, $3, $4, left($5, 200), left($6, 1000), $7, $8, $9) \
             on conflict (regra, chave) where fechou_em is null do update set visto_em = now(), texto = excluded.texto, \
               titulo = excluded.titulo, grau = greatest(i.grau, excluded.grau)",
        )
        .bind(novo_id())
        .bind(s.regra)
        .bind(&s.chave)
        .bind(s.nivel)
        .bind(&s.titulo)
        .bind(&s.texto)
        .bind(&s.recurso)
        .bind(s.erro_id)
        .bind(s.grau)
        .execute(&mut *tx)
        .await?;
    }
    // O que uma pessoa abriu, uma pessoa fecha.
    sqlx::query(
        "update plataforma_incidentes set fechou_em = now(), versao = versao + 1 \
         where fechou_em is null and regra <> 'manual' and visto_em < now() - make_interval(mins => $1)",
    )
    .bind(CALMA_MIN)
    .execute(&mut *tx)
    .await?;
    // Quem está calado não fala, nem gasta o lembrete: ele sai quando o silêncio acabar.
    let calados: Vec<&str> = REGRAS.iter().map(|x| x.id).filter(|id| r.silenciada(id, f.agora)).collect();
    // Piorou depois do que se avisou ou do que alguém disse que viu: é notícia de novo. Quem ainda não viu e acabou de ser
    // avisado não recebe um aviso por minuto enquanto o número sobe.
    sqlx::query(
        "update plataforma_incidentes set avisou_abriu = null, viu_em = null, viu_por = null, lembrou_em = null, \
           lembrou_vezes = 0, versao = versao + 1 \
         where fechou_em is null and regra <> 'manual' and regra <> all($1) and grau > grau_avisado \
           and (viu_em is not null or greatest(avisou_abriu, lembrou_em) < now() - interval '30 minutes')",
    )
    .bind(&calados)
    .execute(&mut *tx)
    .await?;
    let novos: Vec<(Uuid, bool, bool)> = sqlx::query_as(
        "update plataforma_incidentes set avisou_abriu = case when fechou_em is null then now() else avisou_abriu end, \
           grau_avisado = grau, \
           avisou_fechou = case when fechou_em is not null then now() end \
         where regra <> 'manual' and ((fechou_em is null and avisou_abriu is null) \
           or (fechou_em is not null and avisou_fechou is null and avisou_abriu is not null)) \
         returning id, fechou_em is not null, regra = any($1)",
    )
    .bind(&calados)
    .fetch_all(&mut *tx)
    .await?;
    let quais = |fechou| novos.iter().filter(|n| n.1 == fechou && !n.2).map(|n| n.0).collect::<Vec<_>>();
    canais::enfileira(&mut tx, "abriu", &quais(false)).await?;
    canais::enfileira(&mut tx, "fechou", &quais(true)).await?;
    // O grave que ninguém viu insiste, e a cada vez espera mais. Visto, só lembra de meio em meio dia que continua.
    let lembra: Vec<Uuid> = sqlx::query_scalar(
        "update plataforma_incidentes set lembrou_em = now(), lembrou_vezes = lembrou_vezes + 1, grau_avisado = grau \
         where fechou_em is null and nivel = 'mal' and regra <> 'manual' and regra <> all($1) \
           and greatest(avisou_abriu, lembrou_em, viu_em) < now() - case when viu_em is not null then interval '12 hours' \
             else least(interval '30 minutes' * 2 ^ least(lembrou_vezes, 3), interval '4 hours') end returning id",
    )
    .bind(&calados)
    .fetch_all(&mut *tx)
    .await?;
    canais::enfileira(&mut tx, "lembra", &lembra).await?;
    tx.commit().await?;
    canais::entrega(casa).await
}

const LISTA: &str = "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from ( \
    select i.id, i.regra, i.nivel, i.titulo, i.titulo_publico, i.texto, i.recurso, i.erro_id, i.abriu_em, i.visto_em, i.fechou_em, i.assumido_em, \
      u.nome as assumido_por, i.viu_em, w.nome as viu_por, i.publico, i.versao, \
      (select jsonb_build_object('titulo', e.titulo, 'onde', e.onde, 'origem', e.origem) from plataforma_erros e where e.id = i.erro_id) as erro, \
      (select coalesce(jsonb_agg(jsonb_build_object('id', n.id, 'quando', n.quando, 'quem', q.nome, 'situacao', n.situacao, \
         'texto', n.texto, 'publico', n.publico) order by n.quando desc, n.id desc), '[]') from plataforma_incidentes_notas n \
         left join plataforma_usuarios q on q.id = n.usuario_id where n.incidente_id = i.id) as notas \
    from plataforma_incidentes i left join plataforma_usuarios u on u.id = i.assumido_por \
      left join plataforma_usuarios w on w.id = i.viu_por \
    where ($1::uuid is null or i.id = $1) order by i.fechou_em is not null, i.nivel, i.abriu_em desc limit 100) x";

pub async fn incidentes(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let l: J<Value> = sqlx::query_scalar(LISTA).bind(None::<Uuid>).fetch_one(&mut *tx).await?;
    // Quantos por dia e quanto se leva para fechar, para saber se está melhorando.
    let contas: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object('trinta', count(*), 'graves', count(*) filter (where nivel = 'mal'), \
           'minutos', coalesce(percentile_disc(0.5) within group (order by extract(epoch from fechou_em - abriu_em) / 60) \
             filter (where fechou_em is not null), 0)::int) \
         from plataforma_incidentes where abriu_em > now() - interval '30 days'",
    )
    .fetch_one(&mut *tx)
    .await?;
    let r = Regras::le(&mut tx).await?;
    tx.commit().await?;
    let quando = |t: OffsetDateTime| t.format(&time::format_description::well_known::Rfc3339).ok();
    let regras: Vec<Value> = REGRAS
        .iter()
        .map(|x| {
            let m = r.0.get(x.id);
            json!({ "id": x.id, "nome": x.nome, "conta": x.conta, "nivel": x.nivel,
                "padrao": x.limite.map(|l| l.0), "unidade": x.limite.map(|l| l.1), "limite": x.limite.map(|_| r.limite(x.id)),
                "ligada": r.ligada(x.id), "silencio_ate": m.and_then(|m| m.silencio_ate).and_then(quando),
                "versao": m.map_or(0, |m| m.versao) })
        })
        .collect();
    Ok(Json(json!({ "itens": l, "contas": contas, "regras": regras })))
}

#[derive(Deserialize)]
pub struct MudaRegra {
    versao: i32,
    ligada: Option<bool>,
    /// Negativo volta ao padrão.
    limite: Option<i32>,
    /// Zero acaba com o silêncio.
    silencio_min: Option<i32>,
}

pub async fn muda_regra(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<String>,
    Corpo(m): Corpo<MudaRegra>,
) -> Resposta<StatusCode> {
    let regra = acha(&id).ok_or(Erro::NaoEncontrado)?;
    if m.limite.is_some_and(|l| l == 0 || l > 1_000_000) || (m.limite.is_some() && regra.limite.is_none()) {
        return Err(Erro::invalido("limite_invalido", "Este número não serve para esta regra."));
    }
    if m.silencio_min.is_some_and(|s| !(0..=10_080).contains(&s)) {
        return Err(Erro::invalido("prazo_invalido", "Silencie por no máximo sete dias."));
    }
    let mut tx = casa.tx().await?;
    sqlx::query("insert into plataforma_regras (id, versao) values ($1, 0) on conflict do nothing")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    let fez = sqlx::query(
        "update plataforma_regras set ligada = coalesce($3, ligada), versao = versao + 1, \
           limite = case when $4::int is null then limite when $4 < 0 then null else $4 end, \
           silencio_ate = case when $5::int is null then silencio_ate when $5 = 0 then null else now() + make_interval(mins => $5) end \
         where id = $1 and versao = $2",
    )
    .bind(&id)
    .bind(m.versao)
    .bind(m.ligada)
    .bind(m.limite)
    .bind(m.silencio_min)
    .execute(&mut *tx)
    .await?;
    if fez.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let d = json!({ "nome": regra.nome, "ligada": m.ligada, "limite": m.limite, "unidade": regra.limite.map(|l| l.1), "silencio_min": m.silencio_min });
    historia(&mut tx, &q, "mudou_regra", None, d).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct NovoIncidente {
    id: Option<Uuid>,
    titulo: String,
    texto: String,
    nivel: String,
    #[serde(default)]
    publico: bool,
}

const SITUACOES: [&str; 4] = ["investigando", "identificado", "acompanhando", "resolvido"];

/// O que as regras não veem, como a internet de uma operadora fora do ar, ou uma parada marcada.
pub async fn abre(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Corpo(n): Corpo<NovoIncidente>,
) -> Resposta<(StatusCode, Json<Value>)> {
    let titulo = medido(&n.titulo, 5, 160, "Título")?;
    let texto = medido(&n.texto, 5, 600, "Texto")?;
    if !matches!(n.nivel.as_str(), "mal" | "olhar") {
        return Err(Erro::invalido("nivel_desconhecido", "Diga se é grave ou não."));
    }
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = casa.tx().await?;
    let fez = sqlx::query(
        "insert into plataforma_incidentes (id, regra, chave, nivel, titulo, texto, publico, assumido_em, assumido_por, viu_em, viu_por) \
         values ($1, 'manual', $1::text, $2, $3, $4, $5, now(), $6, now(), $6) on conflict (id) do nothing",
    )
    .bind(id)
    .bind(&n.nivel)
    .bind(&titulo)
    .bind(&texto)
    .bind(n.publico)
    .bind(q.id)
    .execute(&mut *tx)
    .await?;
    if fez.rows_affected() > 0 {
        poe_nota(&mut tx, id, q.id, "investigando", &texto, n.publico).await?;
        historia(
            &mut tx,
            &q,
            "abriu_incidente",
            None,
            json!({ "titulo": titulo, "publico": n.publico, "incidente": id }),
        )
        .await?;
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

async fn poe_nota(
    tx: &mut Tx,
    incidente: Uuid,
    quem: Uuid,
    situacao: &str,
    texto: &str,
    publico: bool,
) -> Resposta<()> {
    sqlx::query(
        "insert into plataforma_incidentes_notas (id, incidente_id, usuario_id, situacao, texto, publico) values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(novo_id())
    .bind(incidente)
    .bind(quem)
    .bind(situacao)
    .bind(texto)
    .bind(publico)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct MudaIncidente {
    versao: i32,
    assumir: Option<bool>,
    /// A pessoa soube. Não é cuidar dele: só faz o aviso parar de insistir.
    #[serde(default)]
    vi: bool,
    publico: Option<bool>,
    /// O que as clínicas leem na página de situação.
    titulo: Option<String>,
}

pub async fn muda(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<MudaIncidente>,
) -> Resposta<StatusCode> {
    let para_fora = m.titulo.as_deref().map(|t| medido(t, 3, 120, "Título")).transpose()?;
    let mut tx = casa.tx().await?;
    if m.publico == Some(true) && para_fora.is_none() {
        // O título das regras é interno, com nome de caminho e número: não sai sem alguém escrever o de fora.
        let interno: bool = sqlx::query_scalar(
            "select exists (select from plataforma_incidentes where id = $1 and regra <> 'manual' and titulo_publico is null)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if interno {
            return Err(Erro::invalido("falta_titulo", "Escreva o que as clínicas vão ler."));
        }
    }
    let titulo: Option<String> = sqlx::query_scalar(
        "update plataforma_incidentes set versao = versao + 1, publico = coalesce($3, publico), titulo_publico = coalesce($6, titulo_publico), \
           assumido_em = case $4 when true then now() when false then null else assumido_em end, \
           assumido_por = case $4 when true then $5 when false then null else assumido_por end, \
           viu_em = case when $7 or $4 then coalesce(viu_em, now()) else viu_em end, \
           grau_avisado = case when $7 or $4 then grau else grau_avisado end, \
           viu_por = case when $7 or $4 then coalesce(viu_por, $5) else viu_por end \
         where id = $1 and versao = $2 returning titulo",
    )
    .bind(id)
    .bind(m.versao)
    .bind(m.publico)
    .bind(m.assumir)
    .bind(q.id)
    .bind(para_fora)
    .bind(m.vi)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(titulo) = titulo else {
        let existe: Option<i32> =
            sqlx::query_scalar("select versao from plataforma_incidentes where id = $1")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
        return Err(if existe.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let acao = match (m.publico, m.assumir) {
        (Some(true), _) => "publicou_incidente",
        (Some(false), _) => "recolheu_incidente",
        (_, Some(false)) => "largou_incidente",
        (None, None) if m.vi => "viu_incidente",
        _ => "assumiu_incidente",
    };
    historia(&mut tx, &q, acao, None, json!({ "titulo": titulo, "incidente": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Nota {
    situacao: String,
    texto: String,
    #[serde(default)]
    publico: bool,
}

/// O que se descobriu, passo a passo. No que uma pessoa abriu, dizer resolvido fecha.
pub async fn anota(
    State(casa): State<Casa>,
    Opera(q): Opera,
    Caminho(id): Caminho<Uuid>,
    Corpo(n): Corpo<Nota>,
) -> Resposta<StatusCode> {
    let texto = medido(&n.texto, 3, 600, "Anotação")?;
    if !SITUACOES.contains(&n.situacao.as_str()) {
        return Err(Erro::invalido("situacao_desconhecida", "Escolha uma situação da lista."));
    }
    let mut tx = casa.tx().await?;
    let (regra, titulo, aberto): (String, String, bool) = sqlx::query_as(
        "select regra, titulo, fechou_em is null from plataforma_incidentes where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if n.situacao == "resolvido" && aberto {
        if regra != "manual" {
            return Err(Erro::conflito(
                "fecha_sozinho",
                "Este fecha sozinho, cinco minutos depois de o sinal parar.",
            ));
        }
        sqlx::query("update plataforma_incidentes set fechou_em = now(), versao = versao + 1 where id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    poe_nota(&mut tx, id, q.id, &n.situacao, &texto, n.publico).await?;
    let d = json!({ "titulo": titulo, "situacao": n.situacao, "texto": texto, "publico": n.publico, "incidente": id });
    historia(&mut tx, &q, "anotou_incidente", None, d).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn erro_so_chama_quando_e_novo_volta_ou_dispara() {
        let r = Regras::default();
        let e = |novo, voltou, vezes, agora, antes| DoErro {
            id: novo_id(),
            titulo: "x".into(),
            onde: "GET /y".into(),
            novo,
            voltou,
            vezes,
            agora,
            antes,
        };
        let regra = |e: DoErro| do_erro(&e, &r).map(|s| s.regra);
        assert_eq!(regra(e(true, false, 2, 2, 0)), None, "duas vezes ainda pode ser acaso");
        assert_eq!(regra(e(true, false, 3, 3, 0)), Some("erro_novo"));
        assert_eq!(regra(e(false, true, 900, 1, 30)), Some("erro_voltou"));
        assert_eq!(regra(e(false, false, 9000, 60, 1200)), None, "é o normal dele");
        assert_eq!(regra(e(false, false, 9000, 60, 40)), Some("erro_disparou"));
    }

    #[test]
    fn regra_mudada_vale_e_nome_nao_repete() {
        let mut r = Regras::default();
        assert_eq!((r.limite("disco"), r.limite("copia_parada")), (75, i64::from(i32::MAX)));
        r.0.insert(
            "disco".into(),
            Mudou { id: "disco".into(), ligada: false, limite: Some(60), silencio_ate: None, versao: 1 },
        );
        assert!(r.limite("disco") == 60 && !r.ligada("disco") && r.ligada("falhas"));
        for (i, x) in REGRAS.iter().enumerate() {
            assert!(REGRAS[i + 1..].iter().all(|y| y.id != x.id), "{}", x.id);
        }
    }
}
