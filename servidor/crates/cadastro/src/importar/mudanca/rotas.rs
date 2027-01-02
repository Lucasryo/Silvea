//! As rotas da mudança. Nada entra antes de a pessoa confirmar, e tudo que entrou sai num passo.

use std::collections::HashMap;

use axum::{Json, body::Body, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sqlx::types::Json as J;
use time::OffsetDateTime;
use tokio::sync::Semaphore;
use uuid::Uuid;

use super::{
    super::{
        aberto::{Assunto, Volta, fecha, tem_a_forma},
        acima, coluna_sem_resposta,
        entende::{Achada, e_recado, e_resposta, junta, limpo},
        resposta_serve,
    },
    amostra, anda, classifica, confere,
    pedacos::PEDACO,
    recebe::encurta,
    tipos,
};
use crate::comum::{Hora, Mudanca, motivo, registra};

/// Quatro pedaços por pedido: caiu a internet, só eles vão de novo.
pub const ENVIO_MAX: usize = PEDACO * 4;
static CHEGANDO: Semaphore = Semaphore::const_new(8);
const ARQUIVOS_MAX: i64 = 20_000;
const TOTAL_MAX: i64 = 10 << 30;
/// Arquivos que a tela mostra um a um.
const A_VISTA: i64 = 200;

pub fn pode(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::ConfigurarModulos)
}

#[derive(sqlx::FromRow)]
struct Uma {
    id: Uuid,
    fonte: String,
    situacao: String,
    nomes: Value,
    criada_por: String,
    criada_em: OffsetDateTime,
    confirmada_em: Option<OffsetDateTime>,
    pronta_em: Option<OffsetDateTime>,
    desfeita_em: Option<OffsetDateTime>,
    versao: i32,
}
const UMA: &str = "select m.id, m.fonte, m.situacao, m.nomes, u.nome as criada_por, m.criada_em, m.confirmada_em, m.pronta_em, m.desfeita_em, m.versao \
     from mudancas m join usuarios u on u.clinica_id = m.clinica_id and u.id = m.criada_por";
impl Uma {
    fn resumo(&self) -> Value {
        json!({
            "id": self.id, "fonte": self.fonte, "situacao": self.situacao, "criada_por": self.criada_por, "criada_em": Hora(self.criada_em),
            "confirmada_em": self.confirmada_em.map(Hora), "pronta_em": self.pronta_em.map(Hora), "desfeita_em": self.desfeita_em.map(Hora),
            "versao": self.versao,
        })
    }
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    // Quem começou e largou deixou dado de saúde parado aqui. Um mês é tempo de decidir.
    sqlx::query("delete from mudancas where situacao in ('chegando','conferida') and coalesce(vivo_em, criada_em) < now() - interval '30 days'")
        .execute(&mut *tx)
        .await?;
    // Texto fixo, montado só com a lista de colunas acima.
    let l: Vec<Uma> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{UMA} order by m.criada_em desc, m.id desc limit 30")))
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.iter().map(Uma::resumo).collect::<Vec<_>>() })))
}

fn fonte_certa(t: &str) -> Resposta<String> {
    let t: String =
        t.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
    if (2..=60).contains(&t.chars().count()) {
        Ok(t)
    } else {
        Err(Erro::invalido("fonte_invalida", "Escreva o nome do sistema antigo, de 2 a 60 letras."))
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    fonte: Option<String>,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(n): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let fonte = n.fonte.as_deref().map(fonte_certa).transpose()?;
    let mut tx = app.tx(&s).await?;
    // Já há uma aberta: é nela que se continua. O nome do sistema é o da última vez, para o código antigo casar.
    sqlx::query(
        "insert into mudancas (clinica_id, id, fonte, criada_por) \
         select $1, $2, coalesce($3, (select fonte from mudancas where situacao = 'pronta' order by criada_em desc limit 1), 'Sistema antigo'), $4 \
         on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(n.id.unwrap_or_else(novo_id))
    .bind(&fonte)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let id: Uuid = sqlx::query_scalar("select id from mudancas where situacao not in ('pronta','desfeita')")
        .fetch_one(&mut *tx)
        .await?;
    // Depois de ler, o nome já casou os códigos: só muda antes.
    if let Some(f) = fonte {
        sqlx::query("update mudancas set fonte = $2 where id = $1 and situacao = 'chegando' and fonte <> $2")
            .bind(id)
            .bind(f)
            .execute(&mut *tx)
            .await?;
    }
    let r = detalhe(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(sqlx::FromRow)]
struct LinhaParte {
    id: Uuid,
    tipo: String,
    arquivo: String,
    folha: String,
    situacao: String,
    colunas: J<Vec<Achada>>,
    total: i32,
    andou: i32,
    certeza: i16,
    prova: Value,
    acima: J<Vec<String>>,
}
#[derive(sqlx::FromRow)]
struct LinhaArquivo {
    id: Uuid,
    caminho: String,
    tamanho: i64,
    situacao: String,
    porque: Option<String>,
    de_id: Option<Uuid>,
    recebido: i64,
}

async fn detalhe(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    // Texto fixo, montado só com a lista de colunas acima.
    let m: Uma = sqlx::query_as(sqlx::AssertSqlSafe(format!("{UMA} where m.id = $1")))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let ve = s.permissoes.tem(Permissao::VerProntuario);
    let contas: Value = sqlx::query_scalar(
        "select jsonb_build_object('total', count(*), 'chegando', count(*) filter (where situacao = 'chegando'), 'lidos', count(*) filter (where situacao = 'lido'), \
             'recusados', count(*) filter (where situacao = 'recusado'), 'tamanho', coalesce(sum(tamanho) filter (where de_id is null), 0)) from mudanca_arquivos where mudanca_id = $1",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    // Os recusados primeiro: são os que pedem alguma coisa de alguém.
    let arquivos: Vec<LinhaArquivo> = sqlx::query_as(
        "select a.id, a.caminho, a.tamanho, a.situacao, a.porque, a.de_id, \
             case when a.situacao = 'chegando' then (select count(*) from mudanca_pedacos p where p.arquivo_id = a.id) else 0 end as recebido \
         from mudanca_arquivos a where a.mudanca_id = $1 order by a.situacao = 'recusado' desc, a.ordem, a.id limit $2",
    )
    .bind(id)
    .bind(A_VISTA)
    .fetch_all(&mut **tx)
    .await?;
    let partes: Vec<LinhaParte> = sqlx::query_as(
        "select id, tipo, arquivo, folha, situacao, colunas, total, andou, certeza, prova, acima from importacoes \
         where mudanca_id = $1 and situacao <> 'recebendo' order by ordem, id limit 300",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let mut sem: HashMap<&str, Map<String, Value>> = HashMap::new();
    for p in &partes {
        for q in ["sem_profissional", "sem_tipo"] {
            for (k, n) in p.prova.get(q).and_then(Value::as_object).into_iter().flatten() {
                let soma = sem.entry(q).or_default().entry(k.clone()).or_insert(json!(0));
                *soma = json!(soma.as_i64().unwrap_or(0) + n.as_i64().unwrap_or(0));
            }
        }
    }
    // O nome de quem atendia e do serviço é escrito pela clínica. O que aparece pouco e não se prova nome pode ser texto de
    // alguém na coluna errada: quem não abre prontuário só sabe quantos são.
    let se_le = |q: &str, n: &str, k: i64| {
        let a = if q == "sem_tipo" { Assunto::Servico } else { Assunto::Gente };
        ve || k >= 3 && !fecha(n) || tem_a_forma(a, n, &Volta::default())
    };
    let ditos = |q: &str| -> Vec<(String, i64)> {
        sem.get(q).into_iter().flatten().map(|(n, k)| (n.clone(), k.as_i64().unwrap_or(0))).collect()
    };
    let fechados: usize = ["sem_profissional", "sem_tipo"]
        .iter()
        .map(|q| ditos(q).iter().filter(|(n, k)| !se_le(q, n, *k)).count())
        .sum();
    let nomes = |q: &str| -> Value {
        let mut l: Vec<_> = ditos(q).into_iter().filter(|(n, k)| se_le(q, n, *k)).collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.1));
        l.into_iter().map(|(n, k)| json!({ "nome": n, "quantas": k })).collect()
    };
    let mut r = m.resumo();
    r["sem_dono"] =
        json!({ "profissional": nomes("sem_profissional"), "tipo": nomes("sem_tipo"), "fechados": fechados });
    r["nomes"] = m.nomes;
    r["contas_arquivos"] = contas;
    r["arquivos"] = arquivos
        .iter()
        .map(|a| {
            json!({ "id": a.id, "caminho": a.caminho, "tamanho": a.tamanho, "situacao": a.situacao, "porque": a.porque, "de_id": a.de_id,
                "recebido": (a.recebido * PEDACO as i64).min(a.tamanho) })
        })
        .collect();
    r["partes"] = partes
        .iter()
        .map(|p| {
            let esconde = tipos::e_clinico(&p.tipo) && !ve;
            let colunas: Vec<Value> = p
                .colunas
                .iter()
                .map(|c| {
                    let mut v = c.na_tela(&p.tipo, ve);
                    if esconde {
                        (v["exemplos"], v["fechada"]) = (json!([]), json!(c.exemplos.iter().any(|e| !e.is_empty())));
                    }
                    v
                })
                .collect();
            json!({
                "id": p.id, "tipo": p.tipo, "nome": tipos::nome(&p.tipo), "arquivo": p.arquivo, "folha": p.folha, "situacao": p.situacao,
                "total": p.total, "andou": p.andou, "certeza": p.certeza, "colunas": colunas, "faltam": confere::faltam(&p.tipo, &p.colunas),
                "contas": p.prova.get("contas"), "sistema": p.prova.get("sistema"), "escondida": esconde, "acima": acima(&p.acima, ve),
            })
        })
        .collect();
    let equipe: Vec<(Uuid, String)> =
        sqlx::query_as("select id, nome from profissionais where ativo order by ordem, id limit 500")
            .fetch_all(&mut **tx)
            .await?;
    let atende: Vec<(Uuid, String)> =
        sqlx::query_as("select id, nome from tipos_atendimento where ativo order by ordem, id limit 500")
            .fetch_all(&mut **tx)
            .await?;
    let par = |l: Vec<(Uuid, String)>| -> Value {
        l.into_iter().map(|(i, n)| json!({ "id": i, "nome": n })).collect()
    };
    r["equipe"] = par(equipe);
    r["tipos_atendimento"] = par(atende);
    r["vista"] = vista(tx, id).await?;
    r["parecidas"] = if r["situacao"] == "conferida" {
        parecidas(tx, id).await?
    } else {
        json!({ "quantas": 0, "itens": [] })
    };
    r["tipos"] = tipos::ORDEM
        .iter()
        .filter(|t| t.0 != "arquivos")
        .map(|t| {
            let campos: Vec<Value> = tipos::campos(t.0)
                .iter()
                .map(|c| json!({ "id": c.campo.id, "nome": c.campo.nome, "obrigatorio": tipos::obrigatorio(t.0, c) }))
                .collect();
            json!({ "id": t.0, "nome": t.2, "campos": campos })
        })
        .collect();
    Ok(r)
}

/// Quem pode ser a mesma pessoa de outra linha ou de uma ficha daqui. A resposta vem no `confirmar`.
async fn parecidas(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    Ok(sqlx::query_scalar(
        "select jsonb_build_object('quantas', count(*), 'itens', coalesce(jsonb_agg(jsonb_build_object('parte', x.importacao_id, 'linha', x.n, \
             'nome', x.nome, 'porque', x.porque) order by x.nome, x.n) filter (where x.k <= 200), '[]')) \
         from (select l.importacao_id, l.n, l.dados->>'nome' as nome, l.porque, row_number() over (order by l.dados->>'nome', l.n) as k \
               from importacoes i join importacao_linhas l on l.clinica_id = i.clinica_id and l.importacao_id = i.id \
               where i.mudanca_id = $1 and i.tipo = 'pacientes' and l.situacao = 'nova' and l.dados ? 'parece') x",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?)
}

/// A clínica da pessoa se montando: os nomes dela e a primeira semana da agenda dela, do jeito que vão ficar.
async fn vista(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    let gente: Vec<(String, bool)> = sqlx::query_as(
        "select coalesce(p.nome, l.dados->>'nome'), p.id is not null from importacoes i \
         cross join lateral (select * from importacao_linhas l where l.clinica_id = i.clinica_id and l.importacao_id = i.id \
              and l.situacao in ('nova','entrou') order by l.n limit 40) l \
         left join pacientes p on p.clinica_id = l.clinica_id and p.id = l.alvo_id \
         where i.mudanca_id = $1 and i.tipo = 'pacientes' order by i.ordem, i.id, l.n limit 40",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    type Horario =
        (Option<OffsetDateTime>, Option<OffsetDateTime>, Option<String>, Option<Uuid>, Option<String>, bool);
    let agenda: Vec<Horario> = sqlx::query_as(
        "select x.inicio, x.fim, x.paciente, x.prof, x.tipo, x.dentro from importacoes i cross join lateral ( \
             select coalesce(c.inicio, (l.dados->>'inicio')::timestamptz) as inicio, coalesce(c.fim, (l.dados->>'fim')::timestamptz) as fim, \
                 coalesce(p.nome, l.dados->>'paciente') as paciente, coalesce(c.profissional_id, (l.dados->>'profissional_id')::uuid) as prof, \
                 t.nome as tipo, c.id is not null as dentro \
             from importacao_linhas l left join compromissos c on c.clinica_id = l.clinica_id and c.id = l.alvo_id \
             left join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
             left join tipos_atendimento t on t.clinica_id = l.clinica_id and t.id = coalesce(c.tipo_id, (l.dados->>'tipo_id')::uuid) \
             where l.clinica_id = i.clinica_id and l.importacao_id = i.id and l.marca is null and l.situacao in ('nova','entrou')) x \
         where i.mudanca_id = $1 and i.tipo = 'agenda' and x.inicio is not null order by x.inicio limit 120",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    let ate = agenda.first().and_then(|a| a.0).map(|d| d + time::Duration::days(7));
    Ok(json!({
        "pacientes": gente.into_iter().map(|(n, d)| json!({ "nome": n, "entrou": d })).collect::<Vec<_>>(),
        "horarios": agenda.into_iter().filter(|a| a.0 < ate).map(|(i, f, p, q, t, d)| json!({
            "inicio": i.map(Hora), "fim": f.map(Hora), "paciente": p, "profissional_id": q, "tipo": t, "entrou": d })).collect::<Vec<_>>(),
    }))
}

/// O que muda a cada lote, e só isso: a tela pergunta de segundo em segundo, e montar tudo relê a agenda inteira que veio.
async fn andamento(tx: &mut Tx, id: Uuid) -> Resposta<Value> {
    sqlx::query_scalar(
        "select jsonb_build_object('id', m.id, 'situacao', m.situacao, 'versao', m.versao, 'partes', coalesce(( \
             select jsonb_agg(jsonb_build_object('id', x.id, 'situacao', x.situacao, 'total', x.total, 'andou', x.andou) order by x.ordem, x.id) \
             from (select i.id, i.situacao, i.total, i.andou, i.ordem from importacoes i \
                   where i.mudanca_id = m.id and i.situacao <> 'recebendo' order by i.ordem, i.id limit 300) x), '[]')) \
         from mudancas m where m.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Quanto {
    #[serde(default)]
    andamento: bool,
}

pub async fn uma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Quanto>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = if q.andamento { andamento(&mut tx, id).await? } else { detalhe(&mut tx, &s, id).await? };
    let parada: bool = sqlx::query_scalar(
        "select situacao in ('lendo','conferindo','entrando','provando','desfazendo') and coalesce(vivo_em, criada_em) < now() - interval '20 seconds' \
         from mudancas where id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if parada {
        // O servidor que fazia caiu. Continua daqui, de onde parou.
        anda::comeca(app, s.clinica.clone(), id);
    }
    Ok(Json(r))
}

#[derive(Deserialize)]
pub struct Chegam {
    arquivos: Vec<UmArquivo>,
}
#[derive(Deserialize)]
pub struct UmArquivo {
    id: Uuid,
    caminho: String,
    tamanho: i64,
}

/// O que vai chegar, antes de chegar. Mandar de novo a mesma lista diz quanto de cada um já está aqui.
pub async fn arquivos(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Chegam>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    if c.arquivos.is_empty() || c.arquivos.len() > 1000 {
        return Err(Erro::invalido("arquivos_demais", "Mande de 1 a 1000 arquivos por vez."));
    }
    let mut v = (vec![], vec![], vec![]);
    for a in &c.arquivos {
        let nome: String = a.caminho.replace('\\', "/").chars().filter(|c| !c.is_control()).collect();
        let nome = nome.trim().trim_start_matches('/').to_owned();
        if nome.is_empty() {
            return Err(Erro::invalido("sem_nome", "Há um arquivo sem nome."));
        }
        if !(1..=2 << 30).contains(&a.tamanho) {
            return Err(Erro::invalido(
                "arquivo_grande",
                format!("{} está vazio ou passa de 2 GB.", nome.rsplit('/').next().unwrap_or("")),
            ));
        }
        v.0.push(a.id);
        v.1.push(encurta(&nome, 400));
        v.2.push(a.tamanho);
    }
    let mut tx = app.tx(&s).await?;
    // Com a mudança já conferida, arquivo novo volta ao começo da fila. O que já foi lido não se lê de novo.
    let r = sqlx::query(
        "update mudancas set situacao = 'chegando', vivo_em = now(), versao = versao + case when situacao = 'chegando' then 0 else 1 end \
         where id = $1 and situacao in ('chegando','conferida')",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(existe(&mut tx, id).await?);
    }
    // O mesmo arquivo solto outra vez, com o mesmo nome e tamanho, continua de onde o envio parou.
    sqlx::query(
        "insert into mudanca_arquivos (clinica_id, mudanca_id, id, caminho, tamanho, ordem) \
         select $1, $2, x.id, x.c, x.t, x.i from unnest($3::uuid[], $4::text[], $5::bigint[]) with ordinality x(id, c, t, i) \
         where not exists (select 1 from mudanca_arquivos a where a.mudanca_id = $2 and a.de_id is null and a.caminho = x.c and a.tamanho = x.t) \
         on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&v.0)
    .bind(&v.1)
    .bind(&v.2)
    .execute(&mut *tx)
    .await?;
    let (quantos, soma): (i64, i64) = sqlx::query_as(
        "select count(*), coalesce(sum(tamanho), 0)::bigint from mudanca_arquivos where mudanca_id = $1 and de_id is null",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if quantos > ARQUIVOS_MAX || soma > TOTAL_MAX {
        return Err(Erro::invalido(
            "mudanca_grande",
            "Passa de 10 GB ou de 20 mil arquivos. Faça em duas mudanças, uma depois da outra.",
        ));
    }
    let tem: Vec<(Uuid, Uuid, i32, bool)> = sqlx::query_as(
        "select distinct on (x.id) x.id, a.id, (select count(*)::int from mudanca_pedacos p where p.arquivo_id = a.id), a.situacao <> 'chegando' \
         from unnest($2::uuid[], $3::text[], $4::bigint[]) x(id, c, t) \
         join mudanca_arquivos a on a.mudanca_id = $1 and a.de_id is null and a.caminho = x.c and a.tamanho = x.t order by x.id",
    )
    .bind(id)
    .bind(&v.0)
    .bind(&v.1)
    .bind(&v.2)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let r = json!({ "pedaco": PEDACO, "por_envio": ENVIO_MAX,
        "arquivos": tem.into_iter().map(|(x, i, n, l)| json!({ "pedido": x, "id": i, "pedacos": n, "lido": l })).collect::<Vec<_>>() });
    Ok((StatusCode::CREATED, Json(r)))
}

/// A mudança existe mas não está neste passo, ou não existe.
async fn existe(tx: &mut Tx, id: Uuid) -> Resposta<Erro> {
    let ha = sqlx::query("select 1 from mudancas where id = $1").bind(id).fetch_optional(&mut **tx).await?;
    Ok(if ha.is_some() {
        Erro::conflito("passo_errado", "A mudança não está neste passo.")
    } else {
        Erro::NaoEncontrado
    })
}

#[derive(Deserialize)]
pub struct Envio {
    arquivo: Uuid,
    /// O primeiro pedaço deste envio.
    n: i32,
}

pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(e): Busca<Envio>,
    corpo: Body,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let _vaga = CHEGANDO.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;
    let b = axum::body::to_bytes(corpo, ENVIO_MAX).await.map_err(|_| {
        Erro::invalido("envio_pela_metade", "Este pedaço não chegou inteiro. A tela manda de novo.")
    })?;
    let mut tx = app.tx(&s).await?;
    let tamanho: i64 = sqlx::query_scalar(
        "select a.tamanho from mudanca_arquivos a join mudancas m on m.clinica_id = a.clinica_id and m.id = a.mudanca_id \
         where a.id = $1 and a.mudanca_id = $2 and a.situacao = 'chegando' and m.situacao = 'chegando'",
    )
    .bind(e.arquivo)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let comeca = i64::from(e.n) * PEDACO as i64;
    let vai_ate = comeca + b.len() as i64;
    let inteiro = b.len() % PEDACO == 0 || vai_ate == tamanho;
    if e.n < 0 || b.is_empty() || vai_ate > tamanho || !inteiro {
        return Err(Erro::invalido(
            "envio_pela_metade",
            "Este pedaço não chegou inteiro. A tela manda de novo.",
        ));
    }
    let n: Vec<i32> = (e.n..).take(b.len().div_ceil(PEDACO)).collect();
    let p: Vec<&[u8]> = b.chunks(PEDACO).collect();
    sqlx::query(
        "insert into mudanca_pedacos (clinica_id, arquivo_id, n, bytes) select $1, $2, * from unnest($3::int[], $4::bytea[]) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(e.arquivo)
    .bind(n)
    .bind(p)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "recebido": vai_ate })))
}

pub async fn tira(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, arquivo)): Caminho<(Uuid, Uuid)>,
) -> Resposta<StatusCode> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = sqlx::query(
        "delete from mudanca_arquivos a using mudancas m where a.id = $2 and a.mudanca_id = $1 and a.situacao = 'chegando' \
           and m.clinica_id = a.clinica_id and m.id = a.mudanca_id and m.situacao = 'chegando'",
    )
    .bind(id)
    .bind(arquivo)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(Erro::NaoEncontrado);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Muda a situação e põe o trabalho para andar. Só passa quem viu a versão de agora.
/// Só uma anda por vez, e a trava é do banco. A que está aberta sem nenhum arquivo, que "Trazer mais" deixa para trás, não
/// é de ninguém e a tela dela não tem como desistir: sai aqui. Com arquivo, quem decide é a pessoa.
async fn abre_caminho(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    let outra: Option<(Uuid, String)> = sqlx::query_as(
        "select id, situacao from mudancas where situacao not in ('pronta','desfeita') and id <> $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((outra, situacao)) = outra else { return Ok(()) };
    let saiu = sqlx::query(
        "delete from mudancas m where id = $1 and situacao = 'chegando' \
         and not exists (select 1 from mudanca_arquivos a where a.clinica_id = m.clinica_id and a.mudanca_id = m.id)",
    )
    .bind(outra)
    .execute(&mut **tx)
    .await?;
    if saiu.rows_affected() > 0 {
        return Ok(());
    }
    Err(outra_aberta(matches!(situacao.as_str(), "chegando" | "conferida")))
}

fn outra_aberta(espera_gente: bool) -> Erro {
    Erro::conflito(
        "outra_aberta",
        if espera_gente {
            "Há outra mudança aberta. Termine ou desista dela antes de desfazer esta."
        } else {
            "Outra mudança está andando agora. Espere ela terminar para desfazer esta."
        },
    )
}

async fn vira(tx: &mut Tx, id: Uuid, versao: i32, de: &[&str], para: &str) -> Resposta<()> {
    let (agora, v): (String, i32) =
        sqlx::query_as("select situacao, versao from mudancas where id = $1 for update")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if v != versao {
        return Err(Erro::VersaoAntiga);
    }
    if !de.contains(&agora.as_str()) {
        return Err(Erro::conflito("passo_errado", "A mudança não está neste passo."));
    }
    if agora == "pronta" {
        abre_caminho(tx, id).await?;
    }
    sqlx::query("update mudancas set situacao = $2, vivo_em = now(), versao = versao + 1 where id = $1")
        .bind(id)
        .bind(para)
        .execute(&mut **tx)
        .await
        .map_err(|e| match &e {
            // Alguém abriu outra neste instante.
            sqlx::Error::Database(d) if d.constraint() == Some("mudanca_aberta") => outra_aberta(true),
            _ => e.into(),
        })?;
    Ok(())
}

async fn segue(app: App, s: &Sessao, mut tx: Tx, id: Uuid) -> Resposta<(StatusCode, Json<Value>)> {
    let r = detalhe(&mut tx, s, id).await?;
    tx.commit().await?;
    anda::comeca(app, s.clinica.clone(), id);
    Ok((StatusCode::ACCEPTED, Json(r)))
}

#[derive(Deserialize)]
pub struct Versao {
    versao: i32,
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Versao>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["chegando"], "lendo").await?;
    let falta: Option<String> = sqlx::query_scalar(
        "select a.caminho from mudanca_arquivos a where a.mudanca_id = $1 and a.situacao = 'chegando' and a.de_id is null and a.tamanho <> \
           coalesce((select sum(octet_length(p.bytes)) from mudanca_pedacos p where p.arquivo_id = a.id), 0) limit 1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(f) = falta {
        return Err(Erro::conflito(
            "falta_arquivo",
            format!("{} ainda não chegou inteiro.", f.rsplit('/').next().unwrap_or(&f)),
        ));
    }
    let ha = sqlx::query("select 1 from mudanca_arquivos where mudanca_id = $1 limit 1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    if ha.is_none() {
        return Err(Erro::conflito("sem_arquivo", "Solte pelo menos um arquivo."));
    }
    // O que já estava conferido se confere de novo com o que chegou agora: a evolução de ontem pode ser do paciente de hoje.
    anda::confere_de_novo(&mut tx, id, None, None).await?;
    segue(app, &s, tx, id).await
}

#[derive(Deserialize)]
pub struct MudaParte {
    versao: i32,
    tipo: Option<String>,
    /// Um campo por coluna, na ordem. Nulo vai para a anotação do paciente.
    colunas: Option<Vec<Option<String>>>,
}

pub async fn parte(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((id, parte)): Caminho<(Uuid, Uuid)>,
    Corpo(c): Corpo<MudaParte>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["conferida"], "conferindo").await?;
    let (era, J(mut colunas)): (String, J<Vec<Achada>>) = sqlx::query_as(
        "select tipo, colunas from importacoes where id = $1 and mudanca_id = $2 and tipo <> 'arquivos' and folha <> 'agenda' for update",
    )
    .bind(parte)
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let tipo = match c.tipo.as_deref() {
        None => era.as_str(),
        Some(t) => tipos::ORDEM
            .iter()
            .map(|o| o.0)
            .find(|o| *o == t && *o != "arquivos")
            .ok_or_else(|| Erro::invalido("tipo_desconhecido", "Escolha uma das listas."))?,
    };
    if tipo != era && c.colunas.is_none() {
        let amostra: Vec<(i32, J<Vec<String>>)> =
            sqlx::query_as("select n, celulas from importacao_linhas where importacao_id = $1 and celulas is not null order by n limit 200")
                .bind(parte)
                .fetch_all(&mut *tx)
                .await?;
        let amostra: Vec<(i32, Vec<String>)> = amostra.into_iter().map(|(n, J(c))| (n, c)).collect();
        // A amostra diz o que é cada coluna; quantas linhas ela tem, só a leitura inteira sabe.
        let cheias: Vec<u32> = colunas.iter().map(|c| c.cheias).collect();
        colunas = classifica::colunas_de(tipo, colunas.into_iter().map(|c| c.nome).collect(), &amostra);
        for (c, n) in colunas.iter_mut().zip(cheias) {
            c.cheias = n;
        }
    }
    if let Some(novas) = c.colunas {
        if novas.len() != colunas.len() {
            return Err(Erro::invalido("colunas_erradas", "Diga o que é cada coluna do arquivo."));
        }
        for (a, n) in colunas.iter_mut().zip(novas) {
            if a.campo != n || n.as_deref().is_some_and(e_recado) {
                a.como = Some("pessoa".into());
            }
            a.campo = n;
        }
    }
    let ha = tipos::campos(tipo);
    let mut ditos: Vec<&str> =
        colunas.iter().filter_map(|a| a.campo.as_deref()).filter(|c| !e_resposta(c)).collect();
    resposta_serve(tipo, &colunas)?;
    if ditos.iter().any(|d| !ha.iter().any(|c| c.campo.id == *d)) {
        return Err(Erro::invalido("colunas_erradas", "Há uma coluna com um campo que não existe."));
    }
    ditos.sort_unstable();
    if ditos.windows(2).any(|d| d[0] == d[1] && !junta(d[0])) {
        return Err(Erro::invalido("coluna_repetida", "Duas colunas estão com o mesmo campo. Deixe só uma."));
    }
    sqlx::query("update importacoes set tipo = $2, ordem = $3, colunas = $4, certeza = 100 where id = $1")
        .bind(parte)
        .bind(tipo)
        .bind(tipos::ordem(tipo))
        .bind(J(&colunas))
        .execute(&mut *tx)
        .await?;
    if tipo == "fora" {
        // Ninguém confere lista que não entra: o que se achava dela sai agora.
        sqlx::raw_sql("set local statement_timeout = '60s'").execute(&mut *tx).await?;
        sqlx::query("update importacao_linhas set situacao = 'lida', porque = null, dados = '{}', de_quem = null, marca = null where importacao_id = $1")
            .bind(parte)
            .execute(&mut *tx)
            .await?;
    }
    let tudo = anda::mexe_em_quem(&era) || anda::mexe_em_quem(tipo);
    anda::confere_de_novo(&mut tx, id, None, (!tudo).then_some(parte)).await?;
    segue(app, &s, tx, id).await
}

#[derive(Deserialize)]
pub struct Nomes {
    versao: i32,
    #[serde(default)]
    profissional: HashMap<String, Option<Uuid>>,
    #[serde(default)]
    tipo: HashMap<String, Option<Uuid>>,
}

/// `Dr. João` do sistema antigo é quem, aqui.
pub async fn nomes(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Nomes>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    if c.profissional.len() + c.tipo.len() > 500 {
        return Err(Erro::invalido("nomes_demais", "São nomes demais de uma vez."));
    }
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["conferida"], "conferindo").await?;
    let mut nomes: Value =
        sqlx::query_scalar("select nomes from mudancas where id = $1").bind(id).fetch_one(&mut *tx).await?;
    for (o_que, tabela, ditos) in
        [("profissional", "profissionais", c.profissional), ("tipo", "tipos_atendimento", c.tipo)]
    {
        let ids: Vec<Uuid> = ditos.values().flatten().copied().collect();
        // Texto fixo: o nome da tabela é um dos dois acima.
        let ha: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "select count(distinct x) from unnest($1::uuid[]) x join {tabela} t on t.id = x and t.ativo"
        )))
        .bind(&ids)
        .fetch_one(&mut *tx)
        .await?;
        if ha != ids.iter().collect::<std::collections::HashSet<_>>().len() as i64 {
            return Err(Erro::NaoEncontrado);
        }
        if !nomes[o_que].is_object() {
            nomes[o_que] = json!({});
        }
        if let Some(m) = nomes[o_que].as_object_mut() {
            for (nome, quem) in ditos {
                let nome = limpo(&nome).chars().take(160).collect::<String>();
                match quem {
                    Some(q) => m.insert(nome, json!(q)),
                    None => m.remove(&nome),
                };
            }
        }
    }
    sqlx::query("update mudancas set nomes = $2 where id = $1")
        .bind(id)
        .bind(nomes)
        .execute(&mut *tx)
        .await?;
    anda::confere_de_novo(&mut tx, id, Some(&["agenda"]), None).await?;
    segue(app, &s, tx, id).await
}

#[derive(Deserialize)]
pub struct Confirmar {
    versao: i32,
    /// Uma resposta só para todas as colunas que ninguém reconheceu: ficam guardadas, e a recepção não lê.
    #[serde(default)]
    guardar: bool,
    outras: Option<Outras>,
}
/// Das parecidas, quais são outra pessoa.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Outras {
    Linhas(Vec<LinhaDita>),
    /// `true`: todas são outra pessoa. `false`: nenhuma.
    Todas(bool),
}
#[derive(Deserialize)]
pub struct LinhaDita {
    parte: Uuid,
    linha: i32,
}

/// A mesma pessoa completa a ficha da primeira, com tudo que outras listas já tinham ligado a ela. A outra ganha a própria.
async fn responde(tx: &mut Tx, id: Uuid, outras: Option<Outras>) -> Resposta<()> {
    let l: Vec<(Uuid, i32, Uuid, Uuid)> = sqlx::query_as(
        "select l.importacao_id, l.n, l.de_quem, (l.dados->>'parece')::uuid from importacoes i \
         join importacao_linhas l on l.clinica_id = i.clinica_id and l.importacao_id = i.id \
         where i.mudanca_id = $1 and i.tipo = 'pacientes' and l.situacao = 'nova' and l.dados ? 'parece' order by i.ordem, i.id, l.n",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(());
    }
    let outra: Box<dyn Fn(Uuid, i32) -> bool + Send> = match outras {
        Some(Outras::Todas(t)) => Box::new(move |_, _| t),
        Some(Outras::Linhas(v)) => {
            let v: std::collections::HashSet<(Uuid, i32)> =
                v.into_iter().map(|x| (x.parte, x.linha)).collect();
            Box::new(move |p, n| v.contains(&(p, n)))
        }
        None => {
            return Err(Erro::conflito(
                "parecidas",
                "Há linhas que podem ser a mesma pessoa. Diga quem é outra pessoa.",
            ));
        }
    };
    // Quem parece com quem parece com a primeira é a primeira.
    let mut foi: HashMap<Uuid, Uuid> = HashMap::new();
    for (parte, n, eu, parece) in &l {
        if !outra(*parte, *n) {
            foi.insert(*eu, foi.get(parece).copied().unwrap_or(*parece));
        }
    }
    drop(outra);
    let (de, para): (Vec<Uuid>, Vec<Uuid>) = foi.into_iter().unzip();
    sqlx::query(
        "update importacao_linhas l set dados = l.dados - 'parece', porque = case when l.de_quem = any($2) then 'Você disse que é a mesma pessoa.' end, \
             situacao = case when l.de_quem = any($2) then 'completa' else l.situacao end \
         from importacoes i where i.mudanca_id = $1 and i.tipo = 'pacientes' and l.clinica_id = i.clinica_id and l.importacao_id = i.id \
           and l.situacao = 'nova' and l.dados ? 'parece'",
    )
    .bind(id)
    .bind(&de)
    .execute(&mut **tx)
    .await?;
    if de.is_empty() {
        return Ok(());
    }
    for sql in [
        "update importacao_linhas l set de_quem = x.para from importacoes i, unnest($2::uuid[], $3::uuid[]) x(de, para) \
         where i.mudanca_id = $1 and l.clinica_id = i.clinica_id and l.importacao_id = i.id and l.de_quem = x.de",
        "update mudanca_pessoas p set pessoa_id = x.para from unnest($2::uuid[], $3::uuid[]) x(de, para) \
         where p.mudanca_id = $1 and p.pessoa_id = x.de \
           and not exists (select 1 from mudanca_pessoas q where q.mudanca_id = $1 and q.chave = p.chave and q.pessoa_id = x.para)",
    ] {
        sqlx::query(sql).bind(id).bind(&de).bind(&para).execute(&mut **tx).await?;
    }
    Ok(())
}

pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Confirmar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, c.versao, &["conferida"], "entrando").await?;
    let listas: Vec<(String, J<Vec<Achada>>)> =
        sqlx::query_as("select tipo, colunas from importacoes where mudanca_id = $1")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    if !c.guardar && listas.iter().any(|(t, c)| c.iter().any(|a| a.pergunta(t))) {
        return Err(coluna_sem_resposta());
    }
    responde(&mut tx, id, c.outras).await?;
    let contas: Vec<(String, i64)> = sqlx::query_as(
        "select tipo, sum(coalesce((prova#>>'{contas,nova}')::bigint, 0) + coalesce((prova#>>'{contas,completa}')::bigint, 0))::bigint \
         from importacoes where mudanca_id = $1 group by tipo",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    if contas.iter().all(|c| c.1 == 0) {
        return Err(Erro::conflito("nada_para_entrar", "Não há nada novo nestes arquivos."));
    }
    // Quem confirma é quem responde: é o nome dela que fica no histórico, em cada horário e em cada conta.
    sqlx::query("update mudancas set confirmada_em = now(), criada_por = $2 where id = $1")
        .bind(id)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
    sqlx::query("update importacoes set confirmada_em = now(), criada_por = $2 where mudanca_id = $1")
        .bind(id)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?;
    amostra::sorteia(&mut tx, &s, id).await?;
    let detalhe: Map<String, Value> =
        contas.into_iter().filter(|c| c.1 > 0).map(|(t, n)| (t, json!(n))).collect();
    let m =
        Mudanca { acao: "trouxe_mudanca", alvo: "mudanca", id, detalhe: Value::Object(detalhe), avisa: None };
    registra(&mut tx, &s, m).await?;
    segue(app, &s, tx, id).await
}

#[derive(Deserialize)]
pub struct Desfazer {
    versao: i32,
    pin: String,
    motivo: String,
}

pub async fn desfaz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(d): Corpo<Desfazer>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let motivo = motivo(&d.motivo)?;
    app.exige_pin(&s, &d.pin).await?;
    let mut tx = app.tx(&s).await?;
    vira(&mut tx, id, d.versao, &["pronta"], "desfazendo").await?;
    sqlx::query("update mudancas set desfeita_por = $2, desfeita_motivo = $3 where id = $1")
        .bind(id)
        .bind(s.usuario)
        .bind(&motivo)
        .execute(&mut *tx)
        .await?;
    let m = Mudanca {
        acao: "desfez_mudanca",
        alvo: "mudanca",
        id,
        detalhe: json!({ "motivo": motivo }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    segue(app, &s, tx, id).await
}

/// Antes de entrar: apaga os arquivos e o que foi lido deles.
pub async fn larga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    sqlx::raw_sql("set local statement_timeout = '60s'").execute(&mut *tx).await?;
    let r = sqlx::query(
        "delete from mudancas where id = $1 and situacao in ('chegando','lendo','conferindo','conferida')",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if r.rows_affected() == 0 {
        return Err(existe(&mut tx, id).await?);
    }
    let m = Mudanca { acao: "largou_mudanca", alvo: "mudanca", id, detalhe: json!({}), avisa: None };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
