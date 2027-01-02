//! O dia de quem abriu. Cada decisão nasce de um dado de verdade e diz o porquê. Só entra o que a pessoa pode ver.

use axum::{Json, extract::State};
use nucleo::{App, Cargo, Permissao as P, Resposta, Sessao, prazos, sessao::Quem};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, types::Json as Jsonb};
use time::{Date, UtcOffset};
use uuid::Uuid;

use crate::{
    ajustes::{FALTA_MIN, FALTA_MIN_PADRAO},
    dia::{self, DoDia},
    estoque::{self, Item, itens},
    fim::{self, Aberta, Fim, SemCobranca},
    frases::{self, Regra},
    rotinas::{
        self,
        feitos::{self, NoDia, Parada},
    },
    tipos::Hora,
};

/// Mais do que isto na tela deixa de ser decisão e vira lista.
const DECISOES: usize = 12;
/// Lote que vence dentro disto e vai sobrar merece aviso hoje.
const VENCE_LOGO: i64 = 30;
/// Classificação depende do contador, e contador demora. Papel na impressora, não.
const NOTA_ANTES: i64 = 90;
const RECEITA_ANTES: i64 = 30;

/// Alguém assina papel com certificado, neste servidor ou na nuvem. O da nota é da empresa e não assina receita.
macro_rules! assina_papel {
    () => {
        "exists (select from certificados where finalidade in ('pessoa', 'nuvem') and retirado_em is null and vale_ate > now())"
    };
}
/// A guia se digita uma por uma: uma semana dá tempo.
const GUIA_ANTES: i32 = 7;

#[derive(Debug, Serialize)]
struct Acao {
    texto: &'static str,
    /// Tela que resolve, e o que abrir nela.
    tela: &'static str,
    id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
struct Decisao {
    id: String,
    tipo: &'static str,
    titulo: String,
    /// O porquê.
    texto: String,
    hora: Option<Hora>,
    acao: Acao,
    /// Menor vem antes.
    #[serde(skip)]
    peso: u8,
    #[serde(skip)]
    quem: Option<String>,
}

#[derive(Debug, Serialize)]
struct NaClinica {
    compromisso_id: Uuid,
    paciente_id: Uuid,
    nome: String,
    profissional: String,
    sala: Option<String>,
    /// `chegou` espera, `atendimento` está com alguém.
    situacao: String,
    inicio: Hora,
    ha_min: Option<i32>,
    dura_min: i32,
}

#[derive(Debug, Default, Serialize)]
struct Resumo {
    em_atendimento: usize,
    esperando: usize,
    por_vir: usize,
    atendidos: usize,
    faltaram: usize,
    texto: String,
}

#[derive(Serialize)]
pub struct Painel {
    agora: Hora,
    frase: String,
    decisoes: Vec<Decisao>,
    na_clinica: Vec<NaClinica>,
    resumo: Resumo,
    /// O que as rotinas fizeram de ontem para cá, numa linha, para quem manda nelas.
    #[serde(skip_serializing_if = "Option::is_none")]
    rotinas: Option<NoDia>,
}

/// Tudo o que não é a agenda, numa ida só. O que a pessoa não pode ver nem é procurado.
#[derive(FromRow)]
struct Resto {
    agora: Hora,
    hora: i32,
    fuso_seg: i32,
    regras: Jsonb<Vec<RegraDoBanco>>,
    falta_min: Option<Jsonb<i64>>,
    contrato: Option<Jsonb<Contrato>>,
    estoque: Option<Jsonb<Vec<estoque::Linha>>>,
    orcamentos: Option<Jsonb<Vec<Parado>>>,
    avisos: Jsonb<Vec<Fila>>,
    tarefas: Jsonb<Vec<Vencendo>>,
    passagem: Option<Jsonb<Passou>>,
    receitas: Jsonb<Vec<Rascunho>>,
    devolver: Jsonb<Vec<Devolver>>,
    fechados: Jsonb<Vec<NoFechado>>,
    mensagens: i64,
    prazos: Option<Jsonb<Prazos>>,
    /// Clínica que só atende animal: quem espera e quem faltou são animais.
    so_animal: bool,
}

#[derive(Deserialize)]
struct RegraDoBanco {
    id: Uuid,
    quando: String,
    limite: Option<i32>,
    acao: String,
    exceto: Option<String>,
    profissional_id: Option<Uuid>,
    ligada: bool,
}
#[derive(Deserialize)]
struct Contrato {
    situacao: String,
    aviso: Option<String>,
}
#[derive(Deserialize)]
struct Parado {
    id: Uuid,
    titulo: String,
    paciente: String,
    dias: i64,
    visto: bool,
}
#[derive(Deserialize)]
struct Fila {
    tipo: String,
    quantos: i64,
}
#[derive(Deserialize)]
struct Vencendo {
    id: Uuid,
    texto: String,
    prazo: Hora,
    de: String,
}
#[derive(Deserialize)]
struct Passou {
    id: Uuid,
    de: String,
}
/// Marcado num horário que alguém fechou depois. A pessoa vem à toa se ninguém avisar.
#[derive(Deserialize)]
struct NoFechado {
    id: Uuid,
    inicio: Hora,
    quando: String,
    paciente: String,
    profissional: String,
    motivo: String,
}
#[derive(Deserialize)]
struct Devolver {
    id: Uuid,
    dia: String,
    paciente: String,
    tipo: String,
    valor: i64,
}
/// O que a clínica já deixou pronto para o que muda por lei.
#[derive(Deserialize)]
struct Prazos {
    /// `null` é nota que ninguém configurou: não há o que mudar nela.
    nota: Option<NotaDela>,
    /// Alguém assina receita com certificado, e por isso ela ainda sai pelo celular.
    receita: bool,
    /// Os que vencem em até 30 dias, ou já venceram.
    papeis: Vec<Papel>,
    /// O certificado da nota, quando está para vencer. O número são os dias que faltam.
    certificado: Option<i64>,
}
#[derive(Deserialize)]
struct Papel {
    id: Uuid,
    nome: String,
    faltam: i64,
}
#[derive(Deserialize)]
struct NotaDela {
    simples: String,
    regular: bool,
    pronta: bool,
}
#[derive(Deserialize)]
struct Rascunho {
    id: Uuid,
    /// Prescrição da psicologia, que mora na mesma tabela.
    cuidado: bool,
    paciente: String,
    minutos: i32,
}

/// O que esta pessoa vê, além da agenda.
struct Ve {
    estoque: bool,
    orcamentos: bool,
    recados: bool,
    rotinas: bool,
    nota: bool,
    papeis: bool,
    internacao: bool,
    guias: bool,
    avisos: Vec<&'static str>,
}

impl Ve {
    async fn de(app: &App, s: &Sessao) -> Resposta<Self> {
        let tem = |p| s.permissoes.tem(p);
        let cuida = s.cargo == Cargo::Enfermagem || tem(P::GerenciarEquipe);
        Ok(Self {
            estoque: cuida && app.modulo_ligado(s, "estoque").await?,
            orcamentos: tem(P::VenderPacote),
            recados: app.modulo_ligado(s, "recados").await?,
            rotinas: tem(P::ConfigurarModulos) && app.modulo_ligado(s, rotinas::MODULO).await?,
            nota: tem(P::ConfigurarFaturamento) && app.modulo_ligado(s, "nota_fiscal").await?,
            papeis: tem(P::ConfigurarModulos)
                && (app.modulo_ligado(s, "vigilancia").await?
                    || app.modulo_ligado(s, "papeis_em_dia").await?),
            internacao: tem(P::VerProntuario) && app.modulo_ligado(s, "internacao").await?,
            // Quem prepara a guia ou cuida do dinheiro, e o médico sozinho, que faz os dois.
            guias: tem(P::ReceberNoBalcao) || tem(P::GerenciarLotesTiss) || tem(P::EditarFinanceiro),
            avisos: [
                ("alergia", P::VerProntuario),
                ("cadastro", P::EditarPaciente),
                ("orcamento", P::VenderPacote),
            ]
            .into_iter()
            .filter(|(_, p)| tem(*p))
            .map(|(t, _)| t)
            .collect(),
        })
    }
}

pub async fn painel(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Painel>> {
    s.exige(P::VerAgenda)?;
    let ve = Ve::de(&app, &s).await?;
    let so_de = fim::so_de(&s);
    let mut tx = app.tx(&s).await?;
    let dia = dia::le(&mut tx, &s.clinica.fuso, so_de).await?;
    let resto: Resto = sqlx::query_as(concat!(
        "select now() as agora, extract(hour from now() at time zone $1)::int as hora, \
           extract(epoch from (now() at time zone $1) - (now() at time zone 'UTC'))::int as fuso_seg, \
           (select coalesce(json_agg(json_build_object('id', id, 'quando', quando, 'limite', limite, 'acao', acao, \
                   'exceto', exceto, 'profissional_id', profissional_id, 'ligada', ligada) order by ordem, id), '[]') \
              from regras) as regras, \
           (select valor from ajustes where chave = $2) as falta_min, \
           (select json_build_object('situacao', situacao, 'aviso', aviso) from contratos \
              where $3 and situacao in ('atencao','suspensa','encerrada')) as contrato, \
           case when $4 then (select coalesce(json_agg(x), '[]') from (",
        itens!("where i.ativo limit 500"),
        ") x) end as estoque, \
           case when $5 then (select coalesce(json_agg(o), '[]') from ( \
              select o.id, o.titulo, coalesce(p.nome_social, p.nome) as paciente, o.visto_em is not null as visto, \
                     coalesce(floor(extract(epoch from now() - o.enviado_em) / 86400), 0)::bigint as dias \
              from (select * from orcamentos q where situacao = 'enviado' and chamar_em <= (now() at time zone $1)::date \
                      and not exists (select 1 from pacientes_ficha f where f.clinica_id = q.clinica_id \
                                        and f.paciente_id = q.paciente_id and f.falecido_em is not null) \
                    order by chamar_em, id limit 3) o \
              join pacientes p on p.clinica_id = o.clinica_id and p.id = o.paciente_id) o) end as orcamentos, \
           (select coalesce(json_agg(a), '[]') from (select tipo, count(*) as quantos from avisos_paciente \
              where conferido_em is null and tipo = any ($6) group by tipo order by tipo) a) as avisos, \
           (select coalesce(json_agg(t), '[]') from (select t.id, t.texto, t.prazo, u.nome as de \
              from tarefas t join usuarios u on u.clinica_id = t.clinica_id and u.id = t.de \
              where $7 and t.feita_em is null and t.prazo < now() + interval '30 minutes' \
                and (t.para = $8 or t.para_cargo = $9) order by t.prazo limit 3) t) as tarefas, \
           (select json_build_object('id', g.id, 'de', u.nome) from passagens g \
              join usuarios u on u.clinica_id = g.clinica_id and u.id = g.usuario_id \
              where $7 and g.para = $8 and g.lida_em is null and g.dia >= (now() at time zone $1)::date - 3 \
              order by g.criada_em desc limit 1) as passagem, \
           (select coalesce(json_agg(r), '[]') from ( \
              select r.id, r.cuidado, coalesce(p.nome_social, p.nome) as paciente, \
                     floor(extract(epoch from now() - r.criada_em) / 60)::int as minutos \
              from (select * from receitas where situacao = 'rascunho' and profissional_id = $10 \
                      and criada_em > now() - interval '7 days' order by criada_em limit 5) r \
              join pacientes p on p.clinica_id = r.clinica_id and p.id = r.paciente_id) r) as receitas, \
           (select count(*) from (select 1 from mensagens where $11 and situacao = 'pronta' limit 100) m) as mensagens, \
           (select coalesce(json_agg(x order by x.inicio), '[]') from ( \
              select l.id, c.inicio, to_char(c.inicio at time zone $1, 'DD/MM') as dia, \
                     coalesce(p.nome_social, p.nome) as paciente, t.nome as tipo, l.valor - v.saiu as valor \
              from (select * from compromissos where $12 and situacao = 'cancelado' \
                      and inicio >= now() - interval '7 days') c \
              join lancamentos l on l.clinica_id = c.clinica_id and l.compromisso_id = c.id \
                and l.tipo = 'entrada' and l.situacao = 'confirmado' \
              cross join lateral (select coalesce(sum(d.valor), 0)::bigint as saiu from lancamentos d \
                where d.clinica_id = l.clinica_id and d.estorno_de = l.id and d.situacao <> 'cancelado') v \
              join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
              join tipos_atendimento t on t.clinica_id = c.clinica_id and t.id = c.tipo_id \
              where l.valor > v.saiu \
                and not exists (select 1 from compromissos o where o.clinica_id = c.clinica_id \
                  and o.paciente_id = c.paciente_id and o.tipo_id = c.tipo_id \
                  and o.situacao not in ('cancelado', 'faltou') \
                  and o.inicio >= least(c.inicio, date_trunc('day', now() at time zone $1) at time zone $1)) \
              order by c.inicio limit 10) x) as devolver, \
           (select coalesce(json_agg(x order by x.inicio), '[]') from ( \
              select distinct on (c.inicio, c.id) c.id, c.inicio, to_char(c.inicio at time zone $1, 'DD/MM \"às\" HH24:MI') as quando, \
                     coalesce(p.nome_social, p.nome) as paciente, d.curto as profissional, b.motivo \
              from bloqueios b join compromissos c on c.clinica_id = b.clinica_id and c.inicio > b.inicio - interval '12 hours' \
                and c.inicio < b.fim and c.fim > b.inicio and c.inicio > now() and c.situacao in ('marcado', 'confirmado') \
                and (b.profissional_id = c.profissional_id or b.sala_id = c.sala_id or (b.profissional_id is null and b.sala_id is null)) \
              join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
              join profissionais d on d.clinica_id = c.clinica_id and d.id = c.profissional_id \
              where $16 and b.fim > now() and ($17::uuid is null or c.profissional_id = $17) \
              order by c.inicio, c.id limit 30) x) as fechados, \
           case when $3 or $13 then json_build_object( \
              'nota', (select json_build_object('simples', simples, 'regular', ibscbs_regular, 'pronta', classe is not null) \
                 from nota_config where $13), \
              'receita', $3 and coalesce((select areas && $14 or areas = '{}' from clinica_areas), true) \
                 and ",
        assina_papel!(),
        ", \
              'papeis', (select coalesce(json_agg(x), '[]') from (select id, nome, \
                    vence_em - (now() at time zone $1)::date as faltam from vig_papeis \
                    where $15 and ativo and vence_em <= (now() at time zone $1)::date + 30 order by vence_em, id limit 3) x), \
              'certificado', (select (max(vale_ate) at time zone $1)::date - (now() at time zone $1)::date from certificados \
                 where $13 and finalidade = 'nota' and retirado_em is null having max(vale_ate) < now() + interval '30 days') \
              ) end as prazos, \
           coalesce((select areas = '{veterinaria}' from clinica_areas), false) as so_animal"
    ))
    .bind(&s.clinica.fuso)
    .bind(FALTA_MIN)
    .bind(s.permissoes.tem(P::ConfigurarModulos))
    .bind(ve.estoque)
    .bind(ve.orcamentos)
    .bind(&ve.avisos)
    .bind(ve.recados)
    .bind(s.usuario)
    .bind(s.cargo.nome())
    .bind(s.profissional.filter(|_| s.permissoes.tem(P::Prescrever)))
    .bind(s.permissoes.tem(P::GerenciarCampanhas))
    .bind(s.permissoes.tem(P::EditarFinanceiro))
    .bind(ve.nota)
    .bind(nucleo::areas::RECEITAM)
    .bind(ve.papeis)
    .bind(s.permissoes.tem(P::EditarAgenda))
    .bind(so_de)
    .fetch_one(&mut *tx)
    .await?;
    let (rotinas, paradas) =
        if ve.rotinas { feitos::no_dia(&mut tx, &s.clinica.fuso).await? } else { (None, vec![]) };
    let fim = fim::le(&mut tx, &s).await?;
    let mut prontas = vec![];
    if ve.internacao {
        prontas.extend(cuidados_atrasados(&mut tx).await?);
    }
    if s.permissoes.tem(P::GerenciarUsuarios) {
        prontas.extend(sem_registro(&mut tx, &s).await?);
    }
    if ve.guias {
        prontas.extend(guias_no_prazo(&mut tx, &s.clinica.fuso).await?);
    }
    tx.commit().await?;
    let mut p = monta(&s, &dia, resto, &fim, &paradas, prontas);
    p.rotinas = rotinas;
    Ok(Json(p))
}

/// Os cuidados de quem está internado que já passaram da hora, numa decisão só: a lista de cada um está na internação.
async fn cuidados_atrasados(tx: &mut nucleo::banco::Tx) -> Resposta<Option<Decisao>> {
    let (n, desde, bichos): (i64, Option<Hora>, Vec<String>) = sqlx::query_as(
        "select count(*), min(x.proximo), coalesce(array_agg(distinct x.nome), '{}') from ( \
             select p.nome, coalesce(u.quando + c.a_cada_h * interval '1 hour', c.desde) as proximo \
             from internacoes i join pacientes p on p.clinica_id = i.clinica_id and p.id = i.paciente_id \
             join internacao_cuidados c on c.clinica_id = i.clinica_id and c.internacao_id = i.id and c.ativo \
             left join lateral (select f.quando from internacao_feitos f where f.clinica_id = c.clinica_id \
                 and f.cuidado_id = c.id and f.desfeito_em is null order by f.quando desc, f.id desc limit 1) u on true \
             where i.alta_em is null) x where x.proximo < now()",
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok((n > 0).then(|| Decisao {
        id: "cuidado-atrasado".into(),
        tipo: "cuidado",
        titulo: format!("{} na internação", quantos(n, "cuidado atrasado", "cuidados atrasados")),
        texto: match &bichos[..] {
            [um] => format!("{um} está esperando."),
            [um, dois] => format!("{um} e {dois} estão esperando."),
            todos => format!("{}, {} e mais {} estão esperando.", todos[0], todos[1], todos.len() - 2),
        },
        hora: desde,
        acao: Acao { texto: "Abrir a internação", tela: "internacao", id: None },
        peso: 1,
        quem: None,
    }))
}

/// Quem foi convidado para atender e ainda não disse o registro no conselho: sem ele, nada sai assinado. Cada um na sua
/// linha até três; mais do que isso, uma só, e a equipe diz quem.
async fn sem_registro(tx: &mut nucleo::banco::Tx, s: &Sessao) -> Resposta<Vec<Decisao>> {
    let v: Vec<(Uuid, String, Option<String>)> = sqlx::query_as(
        "select u.id, u.nome, p.area from usuarios u left join profissionais p on p.clinica_id = u.clinica_id and p.usuario_id = u.id \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         where u.ativo and u.cargo = 'Profissional' and u.id <> $1 \
           and case when p.id is null then not exists (select from profissionais d where d.dona = u.id) \
                else p.ativo and nullif(trim(coalesce(f.conselho, p.conselho)), '') is null end \
         order by u.nome, u.id limit 50",
    )
    .bind(s.usuario)
    .fetch_all(&mut **tx)
    .await?;
    if v.is_empty() {
        return Ok(vec![]);
    }
    let casa = nucleo::areas::da_casa(tx).await?;
    let v: Vec<_> =
        v.into_iter().filter(|x| nucleo::areas::falta_registro(x.2.as_deref(), None, &casa)).collect();
    let uma = |id: String, titulo: String, quem: Option<Uuid>| Decisao {
        id,
        tipo: "registro",
        titulo,
        texto: "Sem ele, nada sai assinado. A própria pessoa preenche ao entrar, ou você põe agora.".into(),
        hora: None,
        acao: Acao { texto: "Pôr o registro", tela: "equipe", id: quem },
        peso: 2,
        quem: None,
    };
    Ok(if v.len() > 3 {
        vec![uma("registro-varios".into(), format!("Falta o registro de {} pessoas", v.len()), None)]
    } else {
        v.iter()
            .map(|(id, nome, _)| uma(format!("registro-{id}"), falta_o_registro(nome), Some(*id)))
            .collect()
    })
}

/// "Falta o registro da Dra. Sônia": o título diz se é da ou do, e sem título é só o nome.
fn falta_o_registro(nome: &str) -> String {
    use nucleo::registros::{nome_curto, titulo};
    let curto = nome_curto(nome);
    let puro = titulo(nome);
    let (um, resto) = {
        let so = curto[puro.len()..].trim();
        so.split_at(so.chars().next().map_or(0, char::len_utf8))
    };
    let so = um.to_uppercase() + resto;
    match puro.trim_end_matches('.').to_lowercase().as_str() {
        "dra" | "doutora" => format!("Falta o registro da Dra. {so}"),
        "dr" | "doutor" => format!("Falta o registro do Dr. {so}"),
        _ => format!("Falta o registro de {so}"),
    }
}

#[derive(FromRow)]
struct NoPrazo {
    passou: bool,
    n: i64,
    /// Quantos dias faltam para a primeira. Negativo, há quantos acabou.
    faltam: i32,
    vence_hoje: i64,
    convenios: Vec<String>,
    primeiro: Uuid,
}

/// As guias por enviar cujo prazo combinado está perto ou já passou: uma decisão para cada caso, com o convênio que abre.
async fn guias_no_prazo(tx: &mut nucleo::banco::Tx, fuso: &str) -> Resposta<Vec<Decisao>> {
    let v: Vec<NoPrazo> = sqlx::query_as(
        "with h as (select (now() at time zone $1)::date as hoje), \
           d as materialized (select p.clinica_id, p.convenio_id, p.dia, count(*) as n from producao p \
             where p.convenio_id is not null and p.situacao = 'aguarda' and p.entrega_id is null and p.lancamento_id is null \
               and p.parte_de is null group by 1, 2, 3), \
           x as (select v.id, v.nome, d.n, prazo_de(d.clinica_id, d.dia, v.enviar_em, v.dias_uteis, v.cai_no_util) - h.hoje as faltam \
             from d join convenios v on v.id = d.convenio_id cross join h where v.enviar_em is not null) \
         select faltam < 0 as passou, sum(n)::bigint as n, min(faltam) as faltam, \
           coalesce(sum(n) filter (where faltam = 0), 0)::bigint as vence_hoje, array_agg(distinct nome) as convenios, \
           (array_agg(id order by faltam, nome))[1] as primeiro \
         from x where faltam <= $2 group by 1 order by 1 desc",
    )
    .bind(fuso)
    .bind(GUIA_ANTES)
    .fetch_all(&mut **tx)
    .await?;
    Ok(v.iter().map(da_guia).collect())
}

fn da_guia(g: &NoPrazo) -> Decisao {
    let de = match &g.convenios[..] {
        [um] => um.clone(),
        [um, dois] => format!("{um} e {dois}"),
        todos => format!("{}, {} e mais {}", todos[0], todos[1], todos.len() - 2),
    };
    let dias = |n: i32| quantos(n.into(), "dia", "dias");
    let quando = match (g.passou, g.n, g.vence_hoje, g.faltam) {
        (true, 1, _, f) => {
            format!("o prazo acabou há {}. Veja com a operadora se ela ainda aceita.", dias(-f))
        }
        (true, _, _, f) => {
            format!("o prazo mais antigo acabou há {}. Veja com a operadora se ela ainda aceita.", dias(-f))
        }
        (_, 1, 1, _) => "vence hoje.".into(),
        (_, 1, _, f) => format!("vence em {}.", dias(f)),
        (_, _, 0, f) => format!("a primeira vence em {}.", dias(f)),
        (_, _, hoje, _) => format!("{} hoje.", quantos(hoje, "vence", "vencem")),
    };
    Decisao {
        id: format!("guia-{}", if g.passou { "vencida" } else { "perto" }),
        tipo: "guia",
        titulo: if g.passou {
            quantos(g.n, "guia passou do prazo do convênio", "guias passaram do prazo do convênio")
        } else {
            quantos(g.n, "guia para enviar ao convênio", "guias para enviar ao convênio")
        },
        texto: format!("{de}: {quando}"),
        hora: None,
        acao: Acao { texto: "Ver as guias", tela: "guias", id: Some(g.primeiro) },
        peso: if g.passou || g.vence_hoje > 0 { 1 } else { 3 },
        quem: None,
    }
}

fn monta(
    s: &Sessao,
    dia: &[DoDia],
    mut r: Resto,
    fim: &Fim,
    paradas: &[Parada],
    prontas: Vec<Decisao>,
) -> Painel {
    let itens: Vec<Item> =
        r.estoque.take().map(|e| e.0.into_iter().map(Item::from).collect()).unwrap_or_default();
    let regras: Vec<Regra> = std::mem::take(&mut r.regras.0)
        .into_iter()
        .map(|x| Regra {
            id: x.id,
            quando: x.quando,
            limite: x.limite,
            acao: x.acao,
            exceto: x.exceto,
            profissional: x.profissional_id,
            ligada: x.ligada,
        })
        .collect();
    let mut decisoes = da_agenda(s, dia, &regras, &r);
    decisoes.extend(fim.sem_cobranca.iter().map(sem_pagar));
    let abertas = abertas(s, fim, &decisoes, r.agora, r.fuso_seg);
    decisoes.extend(abertas);
    decisoes.extend(r.fechados.0.iter().map(no_fechado));
    let mut decisoes = junta(decisoes);
    decisoes.extend(r.devolver.0.iter().map(devolver));
    decisoes.extend(do_resto(&r, &regras));
    decisoes.extend(paradas.iter().map(|p| Decisao {
        id: format!("rotina-{}", p.id),
        tipo: "rotina",
        titulo: format!("{}: a rotina parou sozinha", p.nome()),
        texto: p.porque(),
        hora: None,
        acao: Acao { texto: "Ver e decidir", tela: "regras", id: Some(p.id) },
        peso: 1,
        quem: None,
    }));
    decisoes.extend(prontas);
    let hoje = r.agora.0.to_offset(fuso(r.fuso_seg)).date();
    decisoes.extend(do_estoque(&itens, hoje));
    decisoes.extend(r.prazos.iter().flat_map(|p| do_prazo(p, hoje)));
    decisoes.sort_by_key(|d| (d.peso, d.hora));
    let faltam = decisoes.len();
    decisoes.truncate(DECISOES);

    let na_clinica: Vec<NaClinica> = dia
        .iter()
        .filter(|c| matches!(c.situacao.as_str(), "chegou" | "atendimento"))
        .map(|c| NaClinica {
            compromisso_id: c.id,
            paciente_id: c.paciente_id,
            nome: c.paciente.clone(),
            profissional: c.profissional.clone(),
            sala: c.sala.clone(),
            situacao: c.situacao.clone(),
            inicio: c.inicio,
            ha_min: c.ha(r.agora),
            dura_min: c.dura(),
        })
        .collect();
    let conta = |s: &[&str]| dia.iter().filter(|c| s.contains(&c.situacao.as_str())).count();
    let mut resumo = Resumo {
        em_atendimento: conta(&["atendimento"]),
        esperando: conta(&["chegou"]),
        por_vir: conta(&["marcado", "confirmado"]),
        atendidos: conta(&["finalizado"]),
        faltaram: conta(&["faltou"]),
        texto: String::new(),
    };
    resumo.texto = resumo_escrito(&resumo, faltam, r.so_animal);
    Painel {
        frase: manchete(dia, fim, r.hora, r.agora, r.so_animal),
        agora: r.agora,
        decisoes,
        na_clinica,
        resumo,
        rotinas: None,
    }
}

fn fuso(segundos: i32) -> UtcOffset {
    UtcOffset::from_whole_seconds(segundos).unwrap_or(UtcOffset::UTC)
}

fn hora_local(h: Hora, fuso_seg: i32) -> String {
    let h = h.0.to_offset(fuso(fuso_seg));
    format!("{:02}:{:02}", h.hour(), h.minute())
}

/// "ontem" ou "sexta, 18/12", quando já passou o dia. De hoje, só a hora basta.
fn dia_passado(h: Hora, agora: Hora, fuso_seg: i32) -> Option<String> {
    let [h, agora] = [h, agora].map(|h| h.0.to_offset(fuso(fuso_seg)));
    match (agora.date() - h.date()).whole_days() {
        ..=0 => None,
        1 => Some("ontem".into()),
        _ => Some(crate::rotinas::dia_de_gente(h, agora)),
    }
}

/// "1 hora e 5 minutos", para gente ler.
fn tempo(min: i32) -> String {
    let n = |n: i32, um: &str, muitos: &str| format!("{n} {}", if n == 1 { um } else { muitos });
    match (min / 60, min % 60) {
        (0, m) => n(m, "minuto", "minutos"),
        (h, 0) => n(h, "hora", "horas"),
        (h, m) => format!("{} e {}", n(h, "hora", "horas"), n(m, "minuto", "minutos")),
    }
}

fn da_agenda(s: &Sessao, dia: &[DoDia], regras: &[Regra], r: &Resto) -> Vec<Decisao> {
    let (move_fila, marca) = (s.permissoes.tem(P::MovimentarFila), s.permissoes.tem(P::EditarAgenda));
    let tolera = r.falta_min.as_ref().map_or(FALTA_MIN_PADRAO, |v| v.0);
    // Quanto mediu, se passou do limite da regra que vale para este caso.
    let passou = |c: &DoDia, quando: &str| -> Option<i32> {
        let mede = c.mede(quando, r.agora)?;
        let limite = frases::limite(regras, quando, c.caso())?;
        frases::quando(quando)?.vale(limite, mede).then_some(mede)
    };
    let mut l = vec![];
    for c in dia {
        let hora = hora_local(c.inicio, r.fuso_seg);
        let nova = |tipo, peso, titulo, texto, acao| Decisao {
            id: format!("{tipo}-{}", c.id),
            tipo,
            titulo,
            texto,
            hora: Some(c.inicio),
            acao: Acao { texto: acao, tela: "agenda", id: Some(c.id) },
            peso,
            quem: Some(c.paciente.clone()),
        };
        if move_fila && let Some(n) = passou(c, "espera") {
            l.push(nova(
                "espera",
                0,
                format!("{} espera há {}", c.paciente, tempo(n)),
                format!("A consulta é às {hora}, com {}.", c.profissional),
                "Ver a fila",
            ));
        }
        if move_fila && let Some(n) = passou(c, "passa") {
            let depois = dia
                .iter()
                .filter(|o| o.profissional_id == c.profissional_id && o.inicio > c.inicio)
                .find(|o| matches!(o.situacao.as_str(), "marcado" | "confirmado" | "chegou"));
            // Horas depois do fim, não é atraso: alguém esqueceu de encerrar.
            let (titulo, texto) = if c.esquecido(r.agora) {
                (
                    format!("O atendimento de {} ficou aberto", c.paciente),
                    format!("É das {hora}, com {}. Se já acabou, falta encerrar.", c.profissional),
                )
            } else {
                (
                    format!("{} passou {} do horário", c.profissional, tempo(n)),
                    depois.map_or_else(
                        || format!("A consulta de {} ia até {}.", c.paciente, hora_local(c.fim, r.fuso_seg)),
                        |o| {
                            format!(
                                "{} é às {} e vai atrasar também.",
                                o.paciente,
                                hora_local(o.inicio, r.fuso_seg)
                            )
                        },
                    ),
                )
            };
            l.push(nova("atraso", 1, titulo, texto, "Ver a agenda"));
        }
        if marca && let Some(n) = passou(c, "conf") {
            l.push(nova(
                "confirmar",
                2,
                format!("{} ainda não confirmou", c.paciente),
                if n < 1 {
                    format!("A consulta é agora, às {hora}, com {}.", c.profissional)
                } else {
                    format!("A consulta é às {hora}, daqui a {}, com {}.", tempo(n), c.profissional)
                },
                "Ligar para confirmar",
            ));
        }
        if marca && let Some(n) = c.atrasado(r.agora).filter(|n| i64::from(*n) >= tolera) {
            l.push(nova(
                "nao_chegou",
                2,
                format!("{} não chegou", c.paciente),
                format!("Era às {hora}, há {}. Ligue ou marque a falta.", tempo(n)),
                "Ver a agenda",
            ));
        }
    }
    l
}

/// Foi atendido, é particular, e o caixa não tem nada dele hoje. Quem acabou de atender costuma esquecer.
fn sem_pagar(x: &SemCobranca) -> Decisao {
    let (tipo, id) = x.compromisso_id.map_or(("cobrar", x.paciente_id), |c| ("pagar", c));
    Decisao {
        id: format!("{tipo}-{id}"),
        tipo,
        titulo: format!("Falta receber de {}", x.paciente),
        texto: format!("{} particular. O atendimento acabou e nada entrou no caixa hoje.", x.tipo),
        hora: Some(x.quando),
        acao: Acao {
            texto: "Receber",
            tela: if x.compromisso_id.is_some() { "agenda" } else { "receber" },
            id: Some(id),
        },
        peso: 2,
        quem: Some(x.paciente.clone()),
    }
}

/// Consulta que ficou aberta, com horário ou sem. Enquanto não encerra, não está assinada e não vira cobrança.
fn abertas(s: &Sessao, fim: &Fim, ja: &[Decisao], agora: Hora, fuso_seg: i32) -> Vec<Decisao> {
    let da_casa = s.permissoes.tem(P::MovimentarFila) || fim::recebe(s);
    fim.abertas
        .iter()
        .filter(|a| a.esquecida(agora) && (da_casa || s.profissional == Some(a.profissional_id)))
        // O horário que ficou aberto já avisa pela agenda.
        .filter(|a| a.compromisso_id.is_none_or(|c| !ja.iter().any(|d| d.id == format!("atraso-{c}"))))
        .map(|a| da_aberta(a, s.profissional == Some(a.profissional_id), fuso_seg))
        .collect()
}
fn da_aberta(a: &Aberta, minha: bool, fuso_seg: i32) -> Decisao {
    let quando = a.dia.as_ref().map_or_else(String::new, |d| format!(" de {d}"));
    Decisao {
        id: format!("aberta-{}", a.id),
        tipo: "aberta",
        titulo: format!("A consulta de {} ficou aberta", a.paciente),
        texto: format!(
            "Começou às {}{quando}, com {}. Falta encerrar, que é o que assina.",
            hora_local(a.comecou_em, fuso_seg),
            a.profissional
        ),
        hora: Some(a.comecou_em),
        // Só quem abriu encerra. Os outros veem quais são e pedem a quem abriu.
        acao: if minha {
            Acao { texto: "Continuar", tela: "atendimento", id: Some(a.id) }
        } else {
            Acao { texto: "Ver quais", tela: "fechar", id: None }
        },
        peso: 2,
        quem: Some(a.paciente.clone()),
    }
}

/// Fecharam o horário e a pessoa continua marcada nele. Some quando ela muda de lugar, desmarca ou o horário reabre.
fn no_fechado(x: &NoFechado) -> Decisao {
    Decisao {
        id: format!("fechado-{}", x.id),
        tipo: "fechado",
        titulo: format!("{} está num horário fechado", x.paciente),
        texto: format!(
            "{}, com {}. Fechado por: {}. Avise e combine outra hora.",
            x.quando, x.profissional, x.motivo
        ),
        hora: Some(x.inicio),
        acao: Acao { texto: "Remarcar", tela: "agenda", id: Some(x.id) },
        peso: 2,
        quem: Some(x.paciente.clone()),
    }
}

/// Pagou antes, desmarcou e não remarcou. Pelo celular ninguém da equipe vê, e o dinheiro fica esquecido no caixa.
fn devolver(x: &Devolver) -> Decisao {
    let valor = nucleo::desfazer::brl(x.valor);
    Decisao {
        id: format!("devolver-{}", x.id),
        tipo: "devolver",
        titulo: format!("{} desmarcou e já tinha pago", x.paciente),
        texto: format!("{} de {}, {valor} no caixa. Devolva, ou combine outra data.", x.tipo, x.dia),
        hora: None,
        acao: Acao { texto: "Devolver", tela: "caixa", id: Some(x.id) },
        peso: 2,
        quem: Some(x.paciente.clone()),
    }
}

/// Dez pessoas atrasadas são um problema só: viram uma decisão, e as outras não somem da tela.
fn junta(mut l: Vec<Decisao>) -> Vec<Decisao> {
    let grupos = [
        ("espera", "pessoas esperam há tempo demais", "Ver a fila", "agenda"),
        ("nao_chegou", "pessoas não chegaram", "Ver a agenda", "agenda"),
        ("confirmar", "pessoas ainda não confirmaram", "Ver a agenda", "agenda"),
        ("pagar", "pessoas atendidas e nada no caixa", "Ver a agenda", "agenda"),
        ("cobrar", "pessoas atendidas sem horário e nada no caixa", "Ver quem", "fechar"),
        ("aberta", "consultas ficaram abertas", "Ver quais", "fechar"),
        ("fechado", "pessoas estão em horários fechados", "Ver a agenda", "agenda"),
    ];
    for (tipo, titulo, acao, tela) in grupos {
        let mut dele = l.iter().filter(|d| d.tipo == tipo);
        let quantas = dele.clone().count();
        let nomes: Vec<&str> = dele.by_ref().take(3).filter_map(|d| d.quem.as_deref()).collect();
        let (Some(primeira), true) = (l.iter().find(|d| d.tipo == tipo), quantas > 3) else { continue };
        let uma = Decisao {
            id: format!("{tipo}-varias"),
            tipo,
            titulo: format!("{quantas} {titulo}"),
            texto: format!("Entre elas, {}.", nomes.join(", ")),
            hora: primeira.hora,
            acao: Acao { texto: acao, tela, id: None },
            peso: primeira.peso,
            quem: None,
        };
        l.retain(|d| d.tipo != tipo);
        l.push(uma);
    }
    l
}

fn quantos(n: i64, um: &str, muitos: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { muitos })
}

fn do_resto(r: &Resto, regras: &[Regra]) -> Vec<Decisao> {
    let nova = |tipo: &'static str, chave: String, peso, titulo, texto, acao: Acao| Decisao {
        id: format!("{tipo}-{chave}"),
        tipo,
        titulo,
        texto,
        hora: None,
        acao,
        peso,
        quem: None,
    };
    let vai = |texto, tela, id| Acao { texto, tela, id };
    let mut l = vec![];
    if let Some(Jsonb(c)) = &r.contrato {
        let titulo = if c.situacao == "atencao" {
            "O contrato pede atenção"
        } else {
            "A clínica está só para leitura"
        };
        let texto = c.aviso.clone().unwrap_or_else(|| "Fale com a Silvea.".into());
        l.push(nova(
            "contrato",
            "clinica".into(),
            0,
            titulo.into(),
            texto,
            vai("Ver", "configuracoes", None),
        ));
    }
    if let Some(Jsonb(g)) = &r.passagem {
        l.push(nova(
            "passagem",
            g.id.to_string(),
            1,
            format!("{} passou o dia para você", g.de),
            "Leia e confirme com o PIN. As tarefas passam a ser suas.".into(),
            vai("Ler o que ficou", "interno", Some(g.id)),
        ));
    }
    for a in &r.avisos.0 {
        // Só a conta: de quem é, e o que disse, abre no prontuário, onde a leitura fica registrada.
        let (titulo, texto, acao, tela) = match a.tipo.as_str() {
            "alergia" => (
                quantos(a.quantos, "aviso de alergia para conferir", "avisos de alergia para conferir"),
                "Um paciente contou pelo celular. Confira antes da próxima receita.",
                "Conferir",
                "prontuario",
            ),
            "cadastro" => (
                quantos(a.quantos, "cadastro mudou pelo celular", "cadastros mudaram pelo celular"),
                "O paciente corrigiu um dado. Ele só vale depois que alguém conferir.",
                "Conferir",
                "pacientes",
            ),
            _ => (
                quantos(a.quantos, "paciente respondeu ao orçamento", "pacientes responderam ao orçamento"),
                "A resposta chegou pelo celular e espera alguém fechar.",
                "Ver a resposta",
                "orcamentos",
            ),
        };
        let peso = if a.tipo == "alergia" { 1 } else { 3 };
        l.push(nova("aviso", a.tipo.clone(), peso, titulo, texto.into(), vai(acao, tela, None)));
    }
    for t in &r.tarefas.0 {
        let quando = hora_local(t.prazo, r.fuso_seg);
        let texto = if let Some(dia) = dia_passado(t.prazo, r.agora, r.fuso_seg) {
            format!("Era para {dia}, às {quando}. Quem pediu foi {}.", t.de)
        } else if t.prazo < r.agora {
            format!("Era para as {quando}. Quem pediu foi {}.", t.de)
        } else {
            format!("É para as {quando}. Quem pediu foi {}.", t.de)
        };
        let mut d = nova(
            "tarefa",
            t.id.to_string(),
            3,
            t.texto.clone(),
            texto,
            vai("Ver a tarefa", "interno", Some(t.id)),
        );
        d.hora = Some(t.prazo);
        l.push(d);
    }
    if let Some(limite) = frases::limite(regras, "semass", frases::Caso::default()) {
        for x in r.receitas.0.iter().filter(|x| x.minutos > limite).take(3) {
            let (papel, abre, tela) = if x.cuidado {
                ("prescrição", "Abrir a prescrição", "prescricao")
            } else {
                ("receita", "Abrir a receita", "receita")
            };
            l.push(nova(
                "receita",
                x.id.to_string(),
                2,
                format!("Falta assinar a {papel} de {}", x.paciente),
                format!("Está em rascunho há {}. Sem assinatura ela não vale.", tempo(x.minutos)),
                vai(abre, tela, Some(x.id)),
            ));
        }
    }
    for o in r.orcamentos.iter().flat_map(|o| &o.0) {
        let visto = if o.visto { "O paciente já abriu" } else { "O paciente ainda não abriu" };
        l.push(nova(
            "orcamento",
            o.id.to_string(),
            4,
            format!("{} não respondeu ao orçamento", o.paciente),
            format!(
                "{}, enviado há {}. {visto}, e já é dia de chamar.",
                o.titulo,
                quantos(o.dias, "dia", "dias")
            ),
            vai("Chamar", "orcamentos", Some(o.id)),
        ));
    }
    if r.mensagens > 0 {
        let n = if r.mensagens >= 100 { "Mais de 99".into() } else { r.mensagens.to_string() };
        let titulo = if r.mensagens == 1 {
            "1 mensagem espera aprovação".into()
        } else {
            format!("{n} mensagens esperam aprovação")
        };
        let texto = "Nada sai sozinho: aprove, copie e mande pelo telefone da clínica.";
        l.push(nova(
            "mensagem",
            "prontas".into(),
            5,
            titulo,
            texto.into(),
            vai("Ver mensagens", "mensagens", None),
        ));
    }
    l
}

/// O que muda por lei e em que dia, para quem ainda tem algo a fazer. A nota some quando a gerência confirma; a receita,
/// quando o dia chega, porque dali em diante a própria tela da receita diz.
fn do_prazo(p: &Prazos, hoje: Date) -> Vec<Decisao> {
    let nova = |chave: &str, titulo: String, texto: &str, acao, tela, peso| Decisao {
        id: format!("prazo-{chave}"),
        tipo: "prazo",
        titulo,
        texto: texto.into(),
        hora: None,
        acao: Acao { texto: acao, tela, id: None },
        peso,
        quem: None,
    };
    let dia = |d: Date| format!("{:02}/{:02}/{}", d.day(), u8::from(d.month()), d.year());
    let faltam = |d: Date| (d - hoje).whole_days();
    let mut l = vec![];
    if let Some(n) = p.nota.as_ref().filter(|n| !n.pronta) {
        let desde = prazos::ibscbs_desde(&n.simples, n.regular);
        if faltam(desde) <= 0 {
            let titulo = "A nota não sai sem a classificação de IBS e CBS".into();
            let texto =
                "O governo passou a recusar a nota sem ela. A Silvea propõe, e você confirma com o contador.";
            l.push(nova("nota", titulo, texto, "Conferir", "notas", 1));
        } else if faltam(desde) <= NOTA_ANTES {
            let titulo = format!("Em {} a nota passa a levar IBS e CBS", dia(desde));
            let texto = "Falta confirmar a classificação com o contador. Sem ela, a nota é recusada a partir desse dia.";
            l.push(nova("nota", titulo, texto, "Conferir", "notas", 3));
        }
    }
    if p.receita && (0..=RECEITA_ANTES).contains(&faltam(prazos::RECEITA_SEM_NUMERO)) {
        let titulo =
            format!("Depois de {}, receita com retenção sai em papel", dia(prazos::RECEITA_SEM_NUMERO));
        let texto = "Antibiótico, controlado e o que mais fica na farmácia vão em duas vias, assinadas à mão. A farmácia deixa de aceitar pelo celular sem o número da Anvisa. As já assinadas continuam valendo.";
        l.push(nova("receita", titulo, texto, "Ver a receita no papel", "configuracoes", 3));
    }
    let vence = |n: i64| match n {
        i64::MIN..0 => "venceu".to_owned(),
        0 => "vence hoje".to_owned(),
        n => format!("vence em {}", quantos(n, "dia", "dias")),
    };
    if let Some(n) = p.certificado {
        let titulo = format!("O certificado da empresa {}", vence(n));
        let peso = if n < 0 { 1 } else { 4 };
        l.push(nova(
            "certificado",
            titulo,
            "Sem ele, nenhuma nota sai. Ponha o arquivo do novo.",
            "Trocar",
            "certificado",
            peso,
        ));
    }
    for x in &p.papeis {
        let mut d = nova(
            &x.id.to_string(),
            format!("{}: {}", x.nome, vence(x.faltam)),
            "Renove e guarde a data nova. O aviso some sozinho.",
            "Renovar",
            "validades",
            4,
        );
        d.acao.id = Some(x.id);
        l.push(d);
    }
    l
}

fn do_estoque(itens: &[Item], hoje: Date) -> Vec<Decisao> {
    let nova = |tipo: &'static str, chave: String, titulo, texto, id| Decisao {
        id: format!("{tipo}-{chave}"),
        tipo,
        titulo,
        texto,
        hora: None,
        acao: Acao { texto: "Ver o estoque", tela: "estoque", id },
        peso: 4,
        quem: None,
    };
    let unidade = |i: &Item, n: i64| format!("{n} {}", if n == 1 { &i.unidade } else { &i.unidades });
    let mut l = vec![];
    let acabam: Vec<&Item> = itens.iter().filter(|i| i.previsao.pedir).collect();
    if acabam.len() > 2 {
        let nomes: Vec<&str> = acabam.iter().take(3).map(|i| i.nome.as_str()).collect();
        l.push(nova(
            "estoque",
            "acabam".into(),
            format!("{} itens acabam antes da próxima entrega", acabam.len()),
            format!("Entre eles, {}.", nomes.join(", ")),
            None,
        ));
    } else {
        for i in acabam {
            let p = &i.previsao;
            let titulo = match p.falta_dias {
                _ if p.saldo == 0 => format!("{}: acabou", i.nome),
                Some(0) => format!("{}: acaba hoje", i.nome),
                d => format!("{}: acaba em {}", i.nome, quantos(d.unwrap_or(0), "dia", "dias")),
            };
            let texto = format!(
                "No armário, {}. Uma entrega leva {}.",
                unidade(i, p.saldo),
                quantos(i.entrega_dias.into(), "dia", "dias")
            );
            l.push(nova("estoque", i.id.to_string(), titulo, texto, Some(i.id)));
        }
    }
    let sobras = itens.iter().filter_map(|i| {
        let v = i.previsao.vence_antes.first()?;
        // Com lote já vencido, o recado de baixo é o que importa.
        (i.previsao.vencido == 0).then_some((i, v))
    });
    for (i, v) in sobras.filter(|(_, v)| (v.vence_em.0 - hoje).whole_days() <= VENCE_LOGO).take(2) {
        let dias = (v.vence_em.0 - hoje).whole_days().max(0);
        l.push(nova(
            "validade",
            i.id.to_string(),
            format!(
                "{}: {} {} vencer",
                i.nome,
                unidade(i, v.quantidade),
                if v.quantidade == 1 { "vai" } else { "vão" }
            ),
            format!(
                "O lote vence em {}. No ritmo de hoje, não dá tempo de usar tudo.",
                quantos(dias, "dia", "dias")
            ),
            Some(i.id),
        ));
    }
    let vencidos: Vec<&str> =
        itens.iter().filter(|i| i.previsao.vencido > 0).map(|i| i.nome.as_str()).collect();
    if let Some(primeiro) = vencidos.first() {
        let titulo = if vencidos.len() == 1 {
            format!("{primeiro}: lote vencido no armário")
        } else {
            format!("{} itens com lote vencido no armário", vencidos.len())
        };
        let texto = "O sistema já não deixa usar. Descarte e registre a perda.";
        l.push(nova("vencido", "lotes".into(), titulo, texto.into(), None));
    }
    l
}

fn extenso(n: usize, um: &str, dois: &str) -> String {
    let nomes = ["Três", "Quatro", "Cinco", "Seis", "Sete", "Oito", "Nove", "Dez"];
    match n {
        1 => um.into(),
        2 => dois.into(),
        3..=10 => nomes[n - 3].into(),
        _ => n.to_string(),
    }
}

fn resumo_escrito(r: &Resumo, faltam: usize, animal: bool) -> String {
    let (um, uns) = if animal { ("animal", "animais") } else { ("paciente", "pacientes") };
    let em = match r.em_atendimento {
        0 => "Ninguém em atendimento agora.".into(),
        1 => format!("Um {um} em atendimento."),
        n => format!("{} {uns} em atendimento.", extenso(n, "", "Dois")),
    };
    let espera = match faltam {
        0 => "Nada mais espera por você.".into(),
        1 => "Uma coisa espera por você.".into(),
        n => format!("{} coisas esperam por você.", extenso(n, "", "Duas")),
    };
    format!("{em} {espera}")
}

/// "Uma consulta ainda está aberta." Vazio quando não há nenhuma.
fn ainda_abertas(n: usize) -> Option<String> {
    match n {
        0 => None,
        1 => Some("Uma consulta ainda está aberta.".into()),
        n => Some(format!("{} consultas ainda estão abertas.", extenso(n, "", "Duas"))),
    }
}

fn manchete(dia: &[DoDia], fim: &Fim, hora: i32, agora: Hora, animal: bool) -> String {
    let turno = match hora {
        5..12 => "Manhã",
        12..18 => "Tarde",
        _ => "Noite",
    };
    if dia.is_empty() {
        let abertas = ainda_abertas(fim.abertas.len());
        return ["Ninguém marcado para hoje.".into()]
            .into_iter()
            .chain(abertas)
            .collect::<Vec<_>>()
            .join(" ");
    }
    if dia.iter().all(|c| matches!(c.situacao.as_str(), "finalizado" | "faltou")) {
        let faltaram = dia.iter().filter(|c| c.situacao == "faltou").count();
        let como = if hora >= 17 { "O dia terminou." } else { "Ninguém mais marcado por enquanto." };
        // "Todos foram atendidos" só depois que a última consulta encerrou e foi cobrada, com horário marcado ou sem.
        if let Some(abertas) = ainda_abertas(fim.abertas.len()) {
            return format!("{como} {abertas}");
        }
        match fim.sem_cobranca.len() {
            0 => {}
            1 => return format!("{como} Falta cobrar um atendimento."),
            n => return format!("{como} Falta cobrar {n} atendimentos."),
        }
        return match faltaram {
            0 => format!("{como} Todos foram atendidos."),
            1 if animal => format!("{como} Um animal faltou."),
            1 => format!("{como} Uma pessoa faltou."),
            n if animal => format!("{como} {n} animais faltaram."),
            n => format!("{como} {n} pessoas faltaram."),
        };
    }
    let atraso = dia
        .iter()
        .filter(|c| !c.esquecido(agora))
        .filter_map(|c| c.mede("passa", agora).map(|n| (n, c)))
        .max_by_key(|(n, _)| *n)
        .filter(|(n, _)| *n >= 10);
    let aberto = dia.iter().find(|c| c.esquecido(agora));
    let esquecidas = fim.abertas.iter().filter(|a| a.esquecida(agora)).count();
    // De madrugada ninguém chegou ainda: não há manhã para estar no horário.
    let vazia = hora < 5 && dia.iter().all(|c| !matches!(c.situacao.as_str(), "chegou" | "atendimento"));
    let ritmo = match (atraso, aberto) {
        _ if vazia => "O dia ainda não começou.".into(),
        (Some((n, c)), _) => format!("{} passou {} do horário.", c.profissional, tempo(n)),
        (_, Some(c)) => format!("O atendimento de {} ficou aberto.", c.primeiro()),
        _ => ainda_abertas(esquecidas).unwrap_or_else(|| format!("{turno} sem atraso.")),
    };
    let esperam: Vec<&DoDia> = dia.iter().filter(|c| c.situacao == "chegou").collect();
    match esperam[..] {
        [] => ritmo,
        [c] => format!("{ritmo} {} já chegou.", c.primeiro()),
        _ if animal => format!("{ritmo} {} animais esperam.", extenso(esperam.len(), "", "Dois")),
        _ => format!("{ritmo} {} pessoas esperam.", extenso(esperam.len(), "", "Duas")),
    }
}

#[cfg(test)]
mod testes {
    use time::macros::{date, datetime};

    use super::*;

    const AGORA: Hora = Hora(datetime!(2026-12-21 13:20 UTC));

    fn c(nome: &str, situacao: &str, inicio: i64) -> DoDia {
        let h = |m| Hora(AGORA.0 + time::Duration::minutes(m));
        DoDia {
            id: Uuid::now_v7(),
            paciente_id: Uuid::now_v7(),
            paciente: nome.into(),
            particular: true,
            profissional_id: Uuid::nil(),
            profissional: "Dra. Marina".into(),
            sala: None,
            inicio: h(inicio),
            fim: h(inicio + 45),
            situacao: situacao.into(),
            encaixe: false,
            chegou_em: Some(h(-8)),
            comecou_em: (situacao == "atendimento").then(|| h(inicio)),
        }
    }

    /// O certificado em nuvem também assina receita: quem só tem ele é avisado do que muda por lei.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn quem_so_tem_o_certificado_em_nuvem_assina_receita(dono: sqlx::PgPool) {
        let b = apoio::Banca::com_motor(dono, crate::rotas(), crate::area()).await;
        let c = &b.casas[0];
        let assina = async || -> bool {
            sqlx::query_scalar(concat!("select ", assina_papel!())).fetch_one(&b.dono).await.unwrap()
        };
        assert!(!assina().await, "ninguém pôs certificado");
        let id = Uuid::now_v7();
        sqlx::query(
            "insert into certificados (clinica_id, id, finalidade, usuario_id, prestador, titular, documento, emissor, serie, \
               vale_de, vale_ate, cadeia, posto_por) \
             values ($1, $2, 'nuvem', $3, 'exemplo', 'Pessoa Exemplo', '***', 'AC Exemplo', '1', now(), now() + interval '1 year', \
               '{}', $3)",
        )
        .bind(c.id)
        .bind(id)
        .bind(c.pessoas[&Cargo::Profissional].id)
        .execute(&b.dono)
        .await
        .unwrap();
        assert!(assina().await, "só o de nuvem já basta");
        sqlx::query("update certificados set vale_ate = now() - interval '1 day' where id = $1")
            .bind(id)
            .execute(&b.dono)
            .await
            .unwrap();
        assert!(!assina().await, "venceu, não assina mais");
    }

    #[test]
    fn manchete_como_na_tela() {
        let dia = [c("Nair Coelho", "atendimento", -5), c("Bruno Lacerda", "chegou", 40)];
        assert_eq!(manchete(&dia, &Fim::default(), 10, AGORA, false), "Manhã sem atraso. Bruno já chegou.");
        let dia = [c("Nair Coelho", "atendimento", -65)];
        assert_eq!(
            manchete(&dia, &Fim::default(), 14, AGORA, false),
            "Dra. Marina passou 20 minutos do horário."
        );
        let esquecida = [c("Nair Coelho", "atendimento", -300), c("Bruno Lacerda", "chegou", 40)];
        assert_eq!(
            manchete(&esquecida, &Fim::default(), 18, AGORA, false),
            "O atendimento de Nair ficou aberto. Bruno já chegou."
        );
        // Quem começou agora um horário antigo está atendendo: não é esquecimento.
        let mut tarde = c("Bruno Lacerda", "atendimento", -300);
        tarde.comecou_em = Some(Hora(AGORA.0));
        assert_eq!(
            manchete(&[tarde], &Fim::default(), 18, AGORA, false),
            "Dra. Marina passou 4 horas e 15 minutos do horário."
        );
        assert_eq!(manchete(&[], &Fim::default(), 10, AGORA, false), "Ninguém marcado para hoje.");
        let todos = [c("A", "finalizado", 0)];
        assert_eq!(
            manchete(&todos, &Fim::default(), 18, AGORA, false),
            "O dia terminou. Todos foram atendidos."
        );
        assert_eq!(
            manchete(&todos, &Fim::default(), 8, AGORA, false),
            "Ninguém mais marcado por enquanto. Todos foram atendidos."
        );
        let um = [c("A", "finalizado", 0), c("B", "faltou", 0)];
        assert_eq!(manchete(&um, &Fim::default(), 18, AGORA, false), "O dia terminou. Uma pessoa faltou.");
        assert_eq!(manchete(&um, &Fim::default(), 18, AGORA, true), "O dia terminou. Um animal faltou.");
        let sala = [c("Nina", "chegou", 5), c("Pipoca", "chegou", 40)];
        assert_eq!(
            manchete(&sala, &Fim::default(), 10, AGORA, true),
            "Manhã sem atraso. Dois animais esperam."
        );
        assert_eq!(
            manchete(&sala, &Fim::default(), 10, AGORA, false),
            "Manhã sem atraso. Duas pessoas esperam."
        );
    }

    fn aberta(ha_min: i64, profissional: &str) -> Aberta {
        Aberta {
            id: Uuid::now_v7(),
            compromisso_id: None,
            paciente: "Rosa Antunes".into(),
            profissional: profissional.into(),
            profissional_id: Uuid::nil(),
            usuario_id: None,
            comecou_em: Hora(AGORA.0 - time::Duration::minutes(ha_min)),
            dia: None,
        }
    }

    #[test]
    fn nao_diz_que_acabou_com_consulta_aberta_nem_sem_cobranca() {
        let todos = [c("A", "finalizado", 0)];
        let cobrar = |n| {
            let uma = SemCobranca {
                compromisso_id: None,
                paciente_id: Uuid::nil(),
                paciente: "Rosa".into(),
                tipo: "Atendimento sem horário".into(),
                quando: AGORA,
            };
            vec![uma; n]
        };
        let diz = |dia: &[DoDia], abertas, n| {
            manchete(dia, &Fim { abertas, sem_cobranca: cobrar(n) }, 18, AGORA, false)
        };
        let onze = || (0..11).map(|i| aberta(30 * i, "Dra. Marina")).collect::<Vec<_>>();
        assert_eq!(diz(&todos, onze(), 3), "O dia terminou. 11 consultas ainda estão abertas.");
        assert_eq!(diz(&todos, vec![aberta(5, "x")], 0), "O dia terminou. Uma consulta ainda está aberta.");
        assert_eq!(diz(&todos, vec![], 1), "O dia terminou. Falta cobrar um atendimento.");
        assert_eq!(diz(&todos, vec![], 0), "O dia terminou. Todos foram atendidos.");
        assert_eq!(diz(&[], onze(), 0), "Ninguém marcado para hoje. 11 consultas ainda estão abertas.");
        // No meio do dia, só o que ficou para trás: a de agora está acontecendo.
        let meio = [c("Bruno", "confirmado", 40)];
        assert_eq!(diz(&meio, vec![aberta(20, "x")], 0), "Noite sem atraso.");
        assert_eq!(diz(&meio, vec![aberta(200, "x")], 0), "Uma consulta ainda está aberta.");
    }

    #[test]
    fn de_madrugada_o_dia_ainda_nao_comecou() {
        let dia = [c("Pipoca", "confirmado", 480)];
        assert_eq!(manchete(&dia, &Fim::default(), 1, AGORA, true), "O dia ainda não começou.");
        assert_eq!(manchete(&dia, &Fim::default(), 5, AGORA, true), "Manhã sem atraso.");
        let plantao = [c("Pipoca", "atendimento", 0), c("Nina", "confirmado", 480)];
        assert_eq!(manchete(&plantao, &Fim::default(), 1, AGORA, true), "Noite sem atraso.");
    }

    #[test]
    fn o_que_muda_por_lei_avisa_antes_e_some_quando_resolvido() {
        let diz = |simples: &str, regular, pronta, receita, d: Date| -> Vec<(String, u8)> {
            let nota = Some(NotaDela { simples: simples.into(), regular, pronta });
            do_prazo(&Prazos { nota, receita, papeis: vec![], certificado: None }, d)
                .into_iter()
                .map(|d| (d.titulo, d.peso))
                .collect()
        };
        let nota = ("Em 01/03/2027 a nota passa a levar IBS e CBS".to_owned(), 3);
        let parou = ("A nota não sai sem a classificação de IBS e CBS".to_owned(), 1);
        assert!(diz("me_epp", false, false, true, date!(2026 - 11 - 30)).is_empty(), "cedo demais");
        assert_eq!(diz("me_epp", false, false, true, date!(2026 - 12 - 21)), std::slice::from_ref(&nota));
        assert_eq!(diz("me_epp", false, false, false, date!(2027 - 02 - 28)), [nota]);
        assert_eq!(diz("me_epp", false, false, false, date!(2027 - 03 - 01)), std::slice::from_ref(&parou));
        assert_eq!(diz("nao", false, false, false, date!(2026 - 12 - 21)), std::slice::from_ref(&parou));
        assert_eq!(diz("me_epp", true, false, false, date!(2026 - 12 - 21)), [parou]);
        assert!(diz("me_epp", false, true, false, date!(2027 - 03 - 01)).is_empty(), "confirmou, sumiu");
        let receita = |d| diz("mei", false, true, true, d).len();
        let dias =
            [date!(2027 - 01 - 31), date!(2027 - 02 - 01), date!(2027 - 03 - 03), date!(2027 - 03 - 04)];
        assert_eq!(dias.map(receita), [0, 1, 1, 0]);

        let papel = |nome: &str, faltam| Papel { id: Uuid::nil(), nome: nome.into(), faltam };
        let papeis = vec![papel("CREFITO", -3), papel("CNES", 0), papel("Alvará", 1), papel("Seguro", 12)];
        let p = Prazos { nota: None, receita: false, papeis, certificado: Some(9) };
        let l: Vec<String> = do_prazo(&p, date!(2026 - 12 - 21)).into_iter().map(|d| d.titulo).collect();
        let certo = [
            "O certificado da empresa vence em 9 dias",
            "CREFITO: venceu",
            "CNES: vence hoje",
            "Alvará: vence em 1 dia",
            "Seguro: vence em 12 dias",
        ];
        assert_eq!(l, certo);
    }

    #[test]
    fn muita_gente_igual_vira_uma_decisao() {
        let l = |n: usize| {
            let uma = |i| Decisao {
                id: format!("nao_chegou-{i}"),
                tipo: "nao_chegou",
                titulo: String::new(),
                texto: String::new(),
                hora: None,
                acao: Acao { texto: "", tela: "agenda", id: None },
                peso: 2,
                quem: Some(format!("Pessoa {i}")),
            };
            junta((0..n).map(uma).collect())
        };
        assert_eq!(l(3).len(), 3);
        let juntas = l(5);
        assert_eq!((juntas.len(), juntas[0].titulo.as_str()), (1, "5 pessoas não chegaram"));
        assert_eq!(juntas[0].texto, "Entre elas, Pessoa 0, Pessoa 1, Pessoa 2.");
    }

    #[test]
    fn resumo_por_extenso() {
        let r = Resumo { em_atendimento: 2, ..Resumo::default() };
        assert_eq!(
            resumo_escrito(&r, 3, false),
            "Dois pacientes em atendimento. Três coisas esperam por você."
        );
        assert_eq!(
            resumo_escrito(&Resumo::default(), 1, false),
            "Ninguém em atendimento agora. Uma coisa espera por você."
        );
    }

    #[test]
    fn hora_no_fuso_da_clinica() {
        assert_eq!(hora_local(AGORA, -3 * 3600), "10:20");
        let antes = |h: i64| dia_passado(Hora(AGORA.0 - time::Duration::hours(h)), AGORA, -3 * 3600);
        assert_eq!((antes(0), antes(10), antes(11).as_deref()), (None, None, Some("ontem")));
        assert_eq!(antes(72).as_deref(), Some("sexta, 18/12"));
        assert_eq!(tempo(61), "1 hora e 1 minuto");
    }
}
