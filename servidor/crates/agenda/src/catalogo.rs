//! O que a clínica configura para marcar: salas, equipamentos, tipos de atendimento e motivos.
//! Guardar é sempre a ficha inteira, com `versao` 0 para a que nasce.

use std::sync::Arc;

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    grade::Memoria,
    tipos::{Mudanca, registra_e_avisa, texto, traduz, veio},
};

fn sim() -> bool {
    true
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sala {
    #[serde(skip_serializing)]
    versao: i32,
    nome: String,
    #[serde(default)]
    ordem: i16,
    #[serde(default = "sim", rename = "ativo", alias = "ativa")]
    ativa: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Motivo {
    #[serde(skip_serializing)]
    versao: i32,
    uso: Uso,
    nome: String,
    #[serde(default)]
    ordem: i16,
    #[serde(default = "sim")]
    ativo: bool,
}

#[derive(Deserialize, Serialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Uso {
    Cancelamento,
    Falta,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Tipo {
    #[serde(skip_serializing)]
    versao: i32,
    nome: String,
    duracao_min: i16,
    cor: Option<String>,
    preparo: Option<String>,
    preco: Option<i64>,
    retorno_dias: Option<i16>,
    #[serde(default)]
    online: bool,
    /// Ninguém precisa ir à clínica. Sem o campo, fica como está, e o tipo que nasce não é por vídeo.
    #[serde(skip_serializing_if = "Option::is_none")]
    por_video: Option<bool>,
    /// A mesma palavra da ficha de quem atende: agrupa e acha. Sem o campo, fica como está; vazio, sai.
    #[serde(default, deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    #[allow(clippy::option_option)]
    especialidade: Option<Option<String>>,
    #[serde(default)]
    ordem: i16,
    #[serde(default = "sim")]
    ativo: bool,
    /// Quem atende este tipo. Sem o campo, fica como está.
    #[serde(skip_serializing)]
    profissionais: Option<Vec<DeQuem>>,
    /// Serviço com preço e sem par entra na tabela com o mesmo nome e preço: é dela que saem repasse, orçamento e convênio.
    #[serde(default, skip_serializing)]
    na_tabela: bool,
}

#[derive(Deserialize, Serialize)]
struct DeQuem {
    id: Uuid,
    duracao_min: Option<i16>,
    preco: Option<i64>,
}

struct Tabela {
    alvo: &'static str,
    insere: &'static str,
    muda: &'static str,
}

/// Os dois comandos saem do mesmo desenho: a ficha vem inteira, e o banco confere tipo e tamanho.
macro_rules! tabela {
    ($alvo:literal, $nome:literal, $colunas:literal, $do_registro:literal) => {
        Tabela {
            alvo: $alvo,
            insere: concat!(
                "insert into ", $nome, " as x (clinica_id, id, ", $colunas, ") select $1, $2, ", $do_registro,
                " from jsonb_populate_record(null::", $nome, ", $3) r on conflict (clinica_id, id) do nothing \
                 returning to_jsonb(x) - 'clinica_id', true"
            ),
            muda: concat!(
                "update ", $nome, " x set (", $colunas, ", versao) = (select ", $do_registro, ", x.versao + 1 \
                 from jsonb_populate_record(x, $3) r) where x.clinica_id = $1 and x.id = $2 and x.versao = $4 \
                 returning to_jsonb(x) - 'clinica_id', false"
            ),
        }
    };
}

const SALA: Tabela = tabela!("sala", "salas", "nome, ordem, ativa", "r.nome, r.ordem, r.ativa");
const EQUIPAMENTO: Tabela =
    tabela!("equipamento", "equipamentos", "nome, ordem, ativo", "r.nome, r.ordem, r.ativo");
const MOTIVO: Tabela =
    tabela!("motivo", "motivos", "uso, nome, ordem, ativo", "r.uso, r.nome, r.ordem, r.ativo");
const TIPO: Tabela = tabela!(
    "tipo",
    "tipos_atendimento",
    "nome, duracao_min, cor, preparo, preco, retorno_dias, online, por_video, especialidade, ordem, ativo",
    "r.nome, r.duracao_min, r.cor, r.preparo, r.preco, r.retorno_dias, r.online, coalesce(r.por_video, false), r.especialidade, r.ordem, r.ativo"
);

fn exige_nome(nome: String) -> Resposta<String> {
    texto(Some(nome), 80, "Nome")?
        .filter(|n| n.chars().count() > 1)
        .ok_or_else(|| Erro::invalido("nome_invalido", "Escreva o nome."))
}

#[allow(clippy::too_many_arguments)]
async fn guarda(
    app: &App,
    memoria: &Memoria,
    s: &nucleo::Sessao,
    t: &Tabela,
    id: Uuid,
    versao: i32,
    ficha: Value,
    de_quem: Option<Vec<DeQuem>>,
    na_tabela: bool,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(s).await?;
    let q = sqlx::query_as::<_, (Value, bool)>(if versao == 0 { t.insere } else { t.muda })
        .bind(s.clinica.id)
        .bind(id)
        .bind(ficha);
    let q = if versao == 0 { q } else { q.bind(versao) };
    let Some((mut v, nova)) = q.fetch_optional(&mut *tx).await.map_err(|e| traduz(e.into()))? else {
        return Err(Erro::VersaoAntiga);
    };
    let m = Mudanca {
        acao: if nova { "criou" } else { "mudou" },
        alvo: t.alvo,
        id,
        versao: 0,
        detalhe: json!({}),
        avisa: false,
    };
    registra_e_avisa(&mut tx, s, m).await?;
    if let Some(l) = de_quem {
        // Só mexe em quem mudou: assim o desfazer volta só o que foi tocado.
        sqlx::query(
            "with n as (select * from jsonb_to_recordset($3) x(id uuid, duracao_min smallint, preco bigint)), \
                  t as (delete from profissional_tipos where tipo_id = $2 and profissional_id not in (select id from n)) \
             insert into profissional_tipos as p (clinica_id, profissional_id, tipo_id, duracao_min, preco) \
             select $1, n.id, $2, n.duracao_min, n.preco from n \
             on conflict (clinica_id, profissional_id, tipo_id) do update \
               set duracao_min = excluded.duracao_min, preco = excluded.preco \
               where (p.duracao_min, p.preco) is distinct from (excluded.duracao_min, excluded.preco)",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(json!(l))
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
        v["profissionais"] = json!(l);
    }
    if na_tabela {
        // Com serviço de mesmo nome na tabela, os dois já andam juntos. O tipo que já vem pronto na clínica nova passa por
        // aqui quando ganha preço. O que está desligado e sem preço nasceu de um atendimento pago: agora tem quanto custa.
        let feito: Option<Uuid> = sqlx::query_scalar(
            "with n as (insert into procedimentos (clinica_id, id, nome, preco) \
               select $1, $3, t.nome, t.preco from tipos_atendimento t \
                 where t.id = $2 and t.preco is not null and servico_do_tipo($1, $2) is null \
               on conflict (clinica_id, nome) do update set preco = excluded.preco, ativo = true, versao = procedimentos.versao + 1 \
                 where not procedimentos.ativo and procedimentos.preco = 0 returning id) \
             update tipos_atendimento t set procedimento_id = n.id from n where t.id = $2 returning n.id",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(novo_id())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
        if let Some(p) = feito {
            v["procedimento_id"] = json!(p);
            sqlx::query("select avisa('procedimento', $1, 1)").bind(p).execute(&mut *tx).await?;
        }
    }
    // Todas as agendas abertas mostram nome, cor e sala: buscam o dia de novo.
    sqlx::query("select avisa('bloqueio', $1, 0)").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    memoria.esquece(s.clinica.id).await;
    Ok(Json(v))
}

pub async fn sala(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(f): Corpo<Sala>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarEquipe)?;
    let ficha = json!({ "nome": exige_nome(f.nome)?, "ordem": f.ordem, "ativa": f.ativa });
    guarda(&app, &memoria, &s, &SALA, id, f.versao, ficha, None, false).await
}

pub async fn equipamento(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(f): Corpo<Sala>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarEquipe)?;
    let ficha = json!({ "nome": exige_nome(f.nome)?, "ordem": f.ordem, "ativo": f.ativa });
    guarda(&app, &memoria, &s, &EQUIPAMENTO, id, f.versao, ficha, None, false).await
}

pub async fn motivo(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut f): Corpo<Motivo>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarEquipe)?;
    f.nome = exige_nome(f.nome)?;
    guarda(&app, &memoria, &s, &MOTIVO, id, f.versao, json!(f), None, false).await
}

pub async fn tipo(
    State(app): State<App>,
    Extension(memoria): Extension<Arc<Memoria>>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut f): Corpo<Tipo>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarEquipe)?;
    f.nome = exige_nome(f.nome)?;
    f.preparo = texto(f.preparo, 1000, "Preparo")?;
    let dura = |d: Option<i16>| d.is_none_or(|d| (5..=720).contains(&d));
    let custa = |p: Option<i64>| p.is_none_or(|p| (0..=10_000_000_000).contains(&p));
    let donos = f.profissionais.take();
    f.especialidade = match f.especialidade.take() {
        Some(e) => Some(texto(e, 80, "Especialidade")?.filter(|e| e.chars().count() > 1)),
        None => None,
    };
    if f.na_tabela {
        s.exige(Permissao::ConfigurarFaturamento)?;
    }
    if !dura(Some(f.duracao_min)) || donos.iter().flatten().any(|p| !dura(p.duracao_min)) {
        return Err(Erro::invalido("duracao_invalida", "A duração vai de 5 minutos a 12 horas."));
    }
    if !custa(f.preco) || donos.iter().flatten().any(|p| !custa(p.preco)) {
        return Err(Erro::invalido("preco_invalido", "Confira o preço."));
    }
    if f.retorno_dias.is_some_and(|d| !(1..=730).contains(&d)) {
        return Err(Erro::invalido("retorno_invalido", "O retorno vai de 1 a 730 dias."));
    }
    let cor_certa =
        |c: &String| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if !f.cor.as_ref().is_none_or(cor_certa) {
        return Err(Erro::invalido("cor_invalida", "Escolha uma cor."));
    }
    guarda(&app, &memoria, &s, &TIPO, id, f.versao, json!(f), donos, f.na_tabela).await
}

/// Tudo de uma vez: cabe numa tela e muda pouco.
pub async fn tudo(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let v: Value = sqlx::query_scalar(
        "select jsonb_build_object( \
           'salas', (select coalesce(jsonb_agg(to_jsonb(x) - 'clinica_id' order by x.ordem, x.nome), '[]') from salas x), \
           'equipamentos', (select coalesce(jsonb_agg(to_jsonb(x) - 'clinica_id' order by x.ordem, x.nome), '[]') \
                            from equipamentos x), \
           'motivos', (select coalesce(jsonb_agg(to_jsonb(x) - 'clinica_id' order by x.uso, x.ordem, x.nome), '[]') \
                       from motivos x), \
           'tipos', (select coalesce(jsonb_agg(to_jsonb(x) - 'clinica_id' || jsonb_build_object('profissionais', \
                       (select coalesce(jsonb_agg(jsonb_build_object('id', p.profissional_id, 'duracao_min', p.duracao_min, \
                                                                     'preco', p.preco)), '[]') \
                        from profissional_tipos p where p.tipo_id = x.id)) order by x.ordem, x.nome), '[]') \
                     from tipos_atendimento x))",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(v))
}
