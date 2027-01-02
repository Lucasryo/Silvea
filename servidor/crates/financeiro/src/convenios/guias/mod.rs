//! A guia do convênio, preenchida com o que a clínica já tem. Serve à tela de digitar no portal da operadora e ao papel.
//! Não é arquivo eletrônico nem troca com a operadora: quem envia é a pessoa, no portal.

pub mod modelo;
pub mod tabelas;

use std::collections::{BTreeMap, btree_map::Entry};

use assinatura::{Casa, dados, papeis};
use axum::{Json, extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao as P, Resposta, Sessao, auditoria,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use papel::{Formato, Guias, LinhaDoRosto, Peca, Rosto, escrita::em_data, escrita::em_reais};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use uuid::Uuid;

use super::{exige, existe};
use crate::tipos::{Dia, Hora, texto};
use modelo::{Onde, Sabe, Secao};

/// Quem prepara a guia: a recepção, na chegada, e quem cuida do faturamento. O caminho do dinheiro continua em `VE`.
const GUIA: &[P] = &[P::ReceberNoBalcao, P::GerenciarLotesTiss, P::EditarFinanceiro];
/// Mais que isto, a tela pede um dia. No papel, são tantas folhas quantas guias.
const MUITAS: usize = 200;
const NO_PAPEL: usize = 100;

#[derive(Deserialize, Default)]
pub struct Quais {
    /// As que ainda vão para este convênio. Com `dia`, as daquele dia, enviadas ou não.
    convenio_id: Option<Uuid>,
    dia: Option<Dia>,
    entrega: Option<Uuid>,
    /// Linhas da conta, separadas por vírgula.
    producao: Option<String>,
    /// O horário da agenda: serve antes e depois da consulta.
    visita: Option<Uuid>,
}
impl Quais {
    fn linhas(&self) -> Resposta<Option<Vec<Uuid>>> {
        let Some(t) = &self.producao else { return Ok(None) };
        t.split(',').map(str::parse).collect::<Result<Vec<_>, _>>().map(Some).map_err(|_| Erro::NaoEncontrado)
    }
}

/// As coisas que viram guia. `$1` a `$5` são o pedido; `$6`, só o que falta enviar; `$7`, o fuso.
macro_rules! alvo {
    () => {
        "with alvo as materialized ( \
           select case when p.automatica then p.compromisso_id end as da_visita, \
               case when p.automatica and p.compromisso_id is not null then null else p.id end as da_linha, \
               p.id as producao_id, p.compromisso_id, p.paciente_id, p.profissional_id, p.procedimento_id, p.convenio_id, p.dia, \
               p.valor, p.senha, a.vence_em as senha_vale, p.entrega_id, p.clinica_id \
             from producao p left join autorizacoes a on a.id = p.autorizacao_id \
             where p.convenio_id is not null and p.situacao <> 'cancelado' and p.parte_de is null \
               and ($1::uuid is null or p.convenio_id = $1) and ($2::date is null or p.dia = $2) \
               and ($3::uuid is null or p.entrega_id = $3) and ($4::uuid[] is null or p.id = any($4)) \
               and ($5::uuid is null or p.compromisso_id = $5) \
               and (not $6 or p.situacao = 'aguarda' and p.entrega_id is null and p.lancamento_id is null) \
           union all \
           select c.id, null, null, c.id, c.paciente_id, c.profissional_id, r.id, v.quem, v.dia, \
               coalesce(preco_do_convenio(c.clinica_id, v.quem, r.id, v.dia), r.preco), a.senha, a.vence_em, null, c.clinica_id \
             from compromissos c join pacientes p on p.id = c.paciente_id \
             cross join lateral (select convenio_da_visita(c.clinica_id, c.convenio_id, nullif(p.convenio, 'Particular'), p.convenio_id) as quem, \
               (c.inicio at time zone $7)::date as dia) v \
             join procedimentos r on r.id = servico_do_tipo(c.clinica_id, c.tipo_id) \
             left join lateral (select x.senha, x.vence_em from autorizacoes x where x.paciente_id = c.paciente_id and x.convenio_id = v.quem \
                 and x.situacao = 'autorizada' and (x.vence_em is null or x.vence_em >= v.dia) and (x.sessoes is null or x.usadas < x.sessoes) \
                 and (x.procedimento_id = r.id or x.procedimento_id is null and position(sem_acento(r.nome) in sem_acento(x.descricao)) > 0) \
               order by x.procedimento_id is null, x.vence_em nulls last, x.pedida_em, x.id limit 1) a on true \
             where c.id = $5 and not c.particular and c.situacao <> 'cancelado' and v.quem is not null \
               and not exists (select 1 from producao o where o.compromisso_id = c.id and o.convenio_id is not null and o.situacao <> 'cancelado')) "
    };
}

#[derive(FromRow)]
struct Linha {
    id: Uuid,
    numero: i64,
    versao: i32,
    campos: J<BTreeMap<String, String>>,
    digitada_em: Option<Hora>,
    digitada_por: Option<String>,
    producao_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    convenio_id: Uuid,
    convenio: String,
    entregue: bool,
    dia: Dia,
    valor: i64,
    senha: Option<String>,
    senha_vale: Option<Dia>,
    registro_ans: Option<String>,
    codigo_na_operadora: Option<String>,
    tipo_consulta: Option<String>,
    pede_senha: bool,
    codigo: Option<String>,
    tabela: Option<String>,
    guia: Option<String>,
    procedimento_id: Uuid,
    servico: String,
    paciente_id: Uuid,
    nome: String,
    nome_social: Option<String>,
    recem_nascido: bool,
    carteira: Option<String>,
    carteira_vale: Option<Dia>,
    profissional_id: Uuid,
    cbo: Option<String>,
    cpf: Option<String>,
    especialidades: Option<J<Vec<Value>>>,
    por_video: bool,
    retorno: bool,
    primeira: bool,
    clinica: String,
    razao_social: Option<String>,
    cnpj: Option<String>,
    cnes: Option<String>,
}

/// Uma guia pronta: os campos, na ordem do papel, e o que falta.
#[derive(Serialize)]
pub struct Pronta {
    id: Uuid,
    numero: String,
    versao: i32,
    consulta: bool,
    convenio_id: Uuid,
    convenio: String,
    producao_id: Option<Uuid>,
    compromisso_id: Option<Uuid>,
    paciente_id: Uuid,
    /// Como a pessoa quer ser chamada. O nome do documento está no campo dele.
    paciente: String,
    profissional_id: Uuid,
    profissional: String,
    #[serde(skip)]
    procedimento_id: Uuid,
    servico: String,
    dia: Dia,
    valor: i64,
    entregue: bool,
    digitada_em: Option<Hora>,
    digitada_por: Option<String>,
    faltam: Vec<Falta>,
    secoes: Vec<Secao>,
}
#[derive(Serialize)]
struct Falta {
    nome: &'static str,
    onde: Onde,
}

/// "Dra." e "Enf." não fazem parte do nome.
fn sem_titulo(nome: &str) -> String {
    nome.split_whitespace().filter(|p| !p.ends_with('.')).collect::<Vec<_>>().join(" ")
}

async fn busca(tx: &mut Tx, s: &Sessao, q: &Quais) -> Resposta<Vec<Pronta>> {
    let linhas = q.linhas()?;
    if q.convenio_id.is_none() && q.entrega.is_none() && linhas.is_none() && q.visita.is_none() {
        return Err(Erro::invalido("falta_escolher", "Diga de que convênio são as guias."));
    }
    let a_enviar = q.convenio_id.is_some()
        && q.dia.is_none()
        && q.entrega.is_none()
        && linhas.is_none()
        && q.visita.is_none();
    // Ver a guia já dá o número dela. Quem tem número não ganha outro.
    sqlx::query(concat!(
        alvo!(),
        "insert into guias (clinica_id, id, numero, compromisso_id, producao_id) \
         select clinica_id, id_em_ordem(), 0, da_visita, da_linha from (select * from alvo order by dia, producao_id limit 1000) a \
         where not exists (select 1 from guias g where g.compromisso_id = a.da_visita or g.producao_id = a.da_linha) \
         on conflict do nothing"
    ))
    .bind(q.convenio_id)
    .bind(q.dia)
    .bind(q.entrega)
    .bind(&linhas)
    .bind(q.visita)
    .bind(a_enviar)
    .bind(&s.clinica.fuso)
    .execute(&mut **tx)
    .await?;
    let achadas: Vec<Linha> = sqlx::query_as(concat!(
        alvo!(),
        "select g.id, g.numero, g.versao, g.campos, g.digitada_em, u.nome as digitada_por, a.producao_id, a.compromisso_id, \
             a.convenio_id, v.nome as convenio, a.entrega_id is not null as entregue, a.dia, a.valor, a.senha, a.senha_vale, \
             v.registro_ans, v.codigo_na_operadora, v.tipo_consulta, coalesce(s.pede_senha, false) as pede_senha, s.codigo, s.tabela, \
             s.guia, r.id as procedimento_id, r.nome as servico, p.id as paciente_id, p.nome, nullif(trim(p.nome_social), '') as nome_social, \
             coalesce(a.dia - p.nascimento between 0 and 30, false) as recem_nascido, pf.carteirinha as carteira, \
             p.convenio_validade as carteira_vale, a.profissional_id, gp.cbo, d.cpf, d.especialidades, \
             coalesce(c.por_video or t.por_video, false) as por_video, \
             coalesce(sem_acento(t.nome) like '%retorno%', false) or sem_acento(r.nome) like '%retorno%' as retorno, \
             not exists (select 1 from compromissos x where x.paciente_id = a.paciente_id and x.situacao = 'finalizado' \
               and x.id is distinct from a.compromisso_id and (x.inicio at time zone $7)::date < a.dia) as primeira, \
             k.nome as clinica, f.razao_social, k.cnpj, k.cnes \
         from alvo a join guias g on g.compromisso_id = a.da_visita or g.producao_id = a.da_linha \
           join convenios v on v.id = a.convenio_id join procedimentos r on r.id = a.procedimento_id \
           join pacientes p on p.id = a.paciente_id join clinicas k on k.id = a.clinica_id \
           left join clinica_ficha f on f.clinica_id = a.clinica_id \
           left join pacientes_ficha pf on pf.paciente_id = a.paciente_id \
           left join profissionais_ficha d on d.profissional_id = a.profissional_id \
           left join guia_profissionais gp on gp.profissional_id = a.profissional_id \
           left join convenio_servicos s on s.convenio_id = a.convenio_id and s.procedimento_id = a.procedimento_id \
           left join compromissos c on c.id = a.compromisso_id left join tipos_atendimento t on t.id = c.tipo_id \
           left join usuarios u on u.id = g.digitada_por \
         order by a.dia, g.numero limit $8"
    ))
    .bind(q.convenio_id)
    .bind(q.dia)
    .bind(q.entrega)
    .bind(&linhas)
    .bind(q.visita)
    .bind(a_enviar)
    .bind(&s.clinica.fuso)
    .bind(i64::try_from(MUITAS + 1).unwrap_or(i64::MAX))
    .fetch_all(&mut **tx)
    .await?;
    let mut medicos: BTreeMap<Uuid, dados::Medico> = BTreeMap::new();
    for l in &achadas {
        if let Entry::Vacant(v) = medicos.entry(l.profissional_id) {
            v.insert(dados::profissional(tx, l.profissional_id).await?);
        }
    }
    Ok(achadas.into_iter().filter_map(|l| medicos.get(&l.profissional_id).map(|m| monta(l, m))).collect())
}

fn monta(l: Linha, m: &dados::Medico) -> Pronta {
    let quem = sem_titulo(&m.papel.nome);
    let empresa = l.cnpj.is_some();
    let sugere = l
        .especialidades
        .as_ref()
        .and_then(|J(v)| v.iter().filter_map(|e| e["nome"].as_str()).find_map(tabelas::cbo_da_especialidade));
    let social = l.nome_social.filter(|n| *n != l.nome);
    let mut sabe = Sabe {
        numero: l.numero.to_string(),
        registro_ans: l.registro_ans,
        codigo_na_operadora: l.codigo_na_operadora,
        tipo_consulta: l.tipo_consulta,
        carteira: l.carteira,
        carteira_vale: l.carteira_vale.map(|d| d.0),
        recem_nascido: l.recem_nascido,
        nome: l.nome.clone(),
        nome_social: social.clone(),
        contratado: if empresa { l.razao_social.unwrap_or(l.clinica) } else { quem.clone() },
        empresa,
        cnes: l.cnes,
        quem,
        quem_cpf: l.cpf,
        conselho: m.conselho.clone(),
        registro: m.numero.clone(),
        uf: m.uf.clone(),
        cbo: l.cbo,
        cbo_sugere: sugere,
        dia: Some(l.dia.0),
        por_video: l.por_video,
        retorno: l.retorno,
        primeira: l.primeira,
        servico: l.servico.clone(),
        tabela: l.tabela,
        codigo: l.codigo,
        guia: l.guia,
        valor: l.valor,
        senha: l.senha,
        senha_vale: l.senha_vale.map(|d| d.0),
        pede_senha: l.pede_senha,
        campos: BTreeMap::new(),
    };
    let consulta = sabe.de_consulta();
    // O número do campo muda de uma guia para a outra: cada uma guarda o que é dela.
    sabe.campos = l
        .campos
        .0
        .into_iter()
        .filter_map(|(k, v)| Some((k.strip_prefix(letra(consulta))?.to_owned(), v)))
        .collect();
    let secoes = sabe.monta();
    Pronta {
        id: l.id,
        numero: sabe.numero,
        versao: l.versao,
        consulta,
        convenio_id: l.convenio_id,
        convenio: l.convenio,
        producao_id: l.producao_id,
        compromisso_id: l.compromisso_id,
        paciente_id: l.paciente_id,
        paciente: social.unwrap_or(l.nome),
        profissional_id: l.profissional_id,
        profissional: m.papel.nome.clone(),
        procedimento_id: l.procedimento_id,
        servico: l.servico,
        dia: l.dia,
        valor: l.valor,
        entregue: l.entregue,
        digitada_em: l.digitada_em,
        digitada_por: l.digitada_por,
        faltam: modelo::faltas(&secoes).into_iter().map(|(nome, onde)| Falta { nome, onde }).collect(),
        secoes,
    }
}
const fn letra(consulta: bool) -> &'static str {
    if consulta { "c" } else { "s" }
}

/// Um horário, uma entrega ou uma linha que não é daqui não existe. Horário sem convênio tem resposta própria.
async fn confere(tx: &mut Tx, q: &Quais, achou: bool) -> Resposta<()> {
    if let Some(v) = q.convenio_id {
        existe(tx, v).await?;
    }
    if achou || q.convenio_id.is_some() && q.producao.is_none() && q.visita.is_none() && q.entrega.is_none() {
        return Ok(());
    }
    if let Some(v) = q.visita {
        let ha: bool = sqlx::query_scalar(
            "select exists (select 1 from compromissos where id = $1 and situacao <> 'cancelado')",
        )
        .bind(v)
        .fetch_one(&mut **tx)
        .await?;
        if ha {
            return Err(Erro::conflito(
                "sem_convenio",
                "Este horário não tem guia: é particular, ou o convênio dele ainda não está cadastrado.",
            ));
        }
    }
    Err(Erro::NaoEncontrado)
}

fn tabelas_em_json() -> Value {
    tabelas::TODAS
        .iter()
        .map(|(nome, t)| ((*nome).to_owned(), json!(t)))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// `GET /guias`: as guias preenchidas, com o que falta em cada uma.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    exige(&s, GUIA)?;
    let mut tx = app.tx(&s).await?;
    let mut guias = busca(&mut tx, &s, &q).await?;
    confere(&mut tx, &q, !guias.is_empty()).await?;
    tx.commit().await?;
    let mais = guias.len() > MUITAS;
    guias.truncate(MUITAS);
    for g in &mut guias {
        g.secoes = modelo::para_a_tela(std::mem::take(&mut g.secoes));
    }
    Ok(Json(json!({ "guias": guias, "mais": mais, "tabelas": tabelas_em_json() })))
}

#[derive(Serialize, FromRow)]
pub struct Espera {
    id: Uuid,
    nome: String,
    /// Atendimentos que ainda vão para ele.
    n: i64,
    /// Destes, os que já foram digitados no portal.
    digitadas: i64,
}
/// `GET /guias/quais`: cada convênio em uso e quantas guias esperam ir para ele. Sem dinheiro: a recepção também vê.
pub async fn quais(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    exige(&s, GUIA)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Espera> = sqlx::query_as(
        "select v.id, v.nome, count(p.id) as n, count(p.id) filter (where g.digitada_em is not null) as digitadas \
         from convenios v \
           left join producao p on p.convenio_id = v.id and p.situacao = 'aguarda' and p.entrega_id is null \
             and p.lancamento_id is null and p.parte_de is null \
           left join guias g on g.producao_id = p.id or p.automatica and g.compromisso_id = p.compromisso_id \
         where v.ativo or p.id is not null group by v.id, v.nome order by v.nome, v.id",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// `GET /guias/papel`: as mesmas guias, uma por folha. Mais de uma leva a folha de rosto com a soma.
pub async fn papel(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Response> {
    exige(&s, GUIA)?;
    let mut tx = app.tx(&s).await?;
    let guias = busca(&mut tx, &s, &q).await?;
    confere(&mut tx, &q, !guias.is_empty()).await?;
    let Some(primeira) = guias.first() else {
        return Err(Erro::conflito("sem_guia", "Não há guia para imprimir aqui."));
    };
    if guias.len() > NO_PAPEL {
        return Err(Erro::invalido("guias_demais", "São até 100 guias por vez. Escolha um dia."));
    }
    if guias.iter().any(|g| g.convenio_id != primeira.convenio_id) {
        return Err(Erro::invalido("convenios_juntos", "Imprima as guias de um convênio por vez."));
    }
    let entrega: Option<(Dia, Option<String>)> =
        sqlx::query_as("select enviada_em, protocolo from convenio_entregas where id = $1")
            .bind(q.entrega)
            .fetch_optional(&mut *tx)
            .await?;
    let operadora = primeira.convenio.clone();
    let registro = Some(json!({ "quantos": guias.len() }));
    auditoria::registra(&mut tx, &s, "imprimiu", "guia", Some(primeira.convenio_id), registro).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4Deitado);
    tx.commit().await?;
    let nome = if guias.len() == 1 {
        format!("guia {} {operadora}", primeira.numero)
    } else {
        format!("guias {operadora}")
    };
    let peca = Guias {
        rosto: (guias.len() > 1).then(|| do_rosto(&guias, q.dia, entrega)),
        guias: guias.iter().map(|g| modelo::no_papel(g.consulta, &g.numero, &g.secoes)).collect(),
        operadora,
    };
    let pdf = casa.imprime(Peca::Guias(peca)).await?;
    Ok(papeis::resposta(pdf, &nome))
}

fn do_rosto(guias: &[Pronta], dia: Option<Dia>, entrega: Option<(Dia, Option<String>)>) -> Rosto {
    let (de, ate) = (guias.iter().map(|g| g.dia.0).min(), guias.iter().map(|g| g.dia.0).max());
    let resumo = match (entrega, dia, de, ate) {
        (Some((em, Some(p))), ..) => format!("Entregues em {}, protocolo {p}.", em_data(em.0)),
        (Some((em, None)), ..) => format!("Entregues em {}.", em_data(em.0)),
        (_, Some(d), ..) => format!("Atendimentos de {}.", em_data(d.0)),
        (_, _, Some(de), Some(ate)) if de != ate => {
            format!("Atendimentos de {} a {}.", em_data(de), em_data(ate))
        }
        (_, _, Some(de), _) => format!("Atendimentos de {}.", em_data(de)),
        _ => String::new(),
    };
    Rosto {
        resumo,
        total: em_reais(guias.iter().map(|g| g.valor).sum()),
        linhas: guias
            .iter()
            .map(|g| LinhaDoRosto {
                numero: g.numero.clone(),
                paciente: g.paciente.clone(),
                carteira: g.valor_de("Número da carteira"),
                dia: em_data(g.dia.0),
                servico: g.servico.clone(),
                // Zero é que falta o valor: no total só entra o que se sabe.
                valor: if g.valor == 0 { "Falta".into() } else { em_reais(g.valor) },
            })
            .collect(),
    }
}
impl Pronta {
    fn campos(&self) -> impl Iterator<Item = &modelo::Campo> {
        self.secoes.iter().flat_map(|s| &s.linhas).flatten()
    }
    fn valor_de(&self, nome: &str) -> String {
        self.campos().find(|c| c.nome == nome).map(|c| c.valor.clone()).unwrap_or_default()
    }
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    /// O que vale só nesta guia, pelo número do campo. Vazio volta a valer o da ficha.
    #[serde(default)]
    campos: BTreeMap<String, Option<String>>,
    /// Já foi digitada no portal da operadora.
    digitada: Option<bool>,
}

/// Versão, visita, atendimento e o que foi escrito por cima.
type Guardada = (i32, Option<Uuid>, Option<Uuid>, J<BTreeMap<String, String>>);

/// `PUT /guias/{id}`: escrever por cima de um campo, ou marcar que já foi digitada no portal.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(n): Corpo<Muda>,
) -> Resposta<Json<Value>> {
    exige(&s, GUIA)?;
    let mut tx = app.tx(&s).await?;
    let guardada: Option<Guardada> = sqlx::query_as(
        "select versao, compromisso_id, producao_id, campos from guias where id = $1 for update",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (versao, visita, linha, J(mut campos)) = guardada.ok_or(Erro::NaoEncontrado)?;
    if versao != n.versao {
        return Err(Erro::VersaoAntiga);
    }
    let q = Quais { visita, producao: linha.map(|l| l.to_string()), ..Quais::default() };
    let desta = async |tx: &mut Tx| {
        busca(tx, &s, &q).await?.into_iter().find(|g| g.id == id).ok_or(Erro::NaoEncontrado)
    };
    let antes = desta(&mut tx).await?;
    for (k, v) in n.campos {
        let campo = antes.campos().find(|c| c.n == k).filter(|c| c.muda);
        let campo = campo.ok_or_else(|| {
            Erro::invalido("campo_preso", "Este campo não se escreve na guia. Mude onde ele nasce.")
        })?;
        let chave = format!("{}{k}", letra(antes.consulta));
        match texto(v, campo.tam, campo.nome)? {
            Some(v) => {
                // A lista da CBO que se oferece é curta: vale qualquer ocupação que exista.
                let bom = match campo.tabela {
                    Some("cbo") => tabelas::ocupacao_existe(&v),
                    Some(t) => tabelas::diz(t, &v).is_some(),
                    None => true,
                };
                if !bom {
                    return Err(Erro::invalido("fora_da_lista", "Escolha uma opção da lista."));
                }
                campos.insert(chave, v);
            }
            None => {
                campos.remove(&chave);
            }
        }
    }
    let acao = match n.digitada {
        Some(true) => "digitou",
        Some(false) => "nao_digitou",
        None => "preencheu",
    };
    let detalhe = json!({ "numero": antes.numero, "convenio": antes.convenio });
    auditoria::registra(&mut tx, &s, acao, "guia", Some(id), Some(detalhe)).await?;
    sqlx::query(
        "update guias set campos = $2, versao = versao + 1, \
             digitada_em = case when $3 then coalesce(digitada_em, now()) when not $3 then null else digitada_em end, \
             digitada_por = case when $3 then coalesce(digitada_por, $4) when not $3 then null else digitada_por end \
         where id = $1",
    )
    .bind(id)
    .bind(J(campos))
    .bind(n.digitada)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    sqlx::query("select avisa('convenio', $1, 0)").bind(antes.convenio_id).execute(&mut *tx).await?;
    let mut depois = desta(&mut tx).await?;
    tx.commit().await?;
    depois.secoes = modelo::para_a_tela(depois.secoes);
    Ok(Json(json!(depois)))
}

fn cbo_certo(c: Option<String>) -> Resposta<Option<String>> {
    let cbo = texto(c, 6, "Código CBO")?;
    if let Some(c) = cbo.as_ref().filter(|c| !tabelas::ocupacao_existe(c)) {
        let porque = if c.len() == 6 && c.chars().all(|c| c.is_ascii_digit()) {
            format!("O código {c} não existe na CBO. Confira os 6 números, ou escolha na lista.")
        } else {
            "O código CBO tem 6 números.".into()
        };
        return Err(Erro::invalido("cbo_invalido", porque));
    }
    Ok(cbo)
}

/// O que a guia pede e mora fora dela. Só entra onde o cadastro está em branco.
#[derive(Deserialize)]
pub struct Cadastro {
    registro_ans: Option<String>,
    codigo_na_operadora: Option<String>,
    /// De quem atende nesta guia.
    cbo: Option<String>,
    /// Do serviço desta guia, neste convênio.
    tabela: Option<String>,
    codigo: Option<String>,
}

/// O que falta gravar: nada, se já é isto. Trocar o que alguém combinou é de quem configura o convênio.
fn falta(tem: Option<String>, quer: Option<String>) -> Resposta<Option<String>> {
    match (tem, quer) {
        (Some(t), Some(q)) if t != q => Err(Erro::conflito(
            "ja_preenchido",
            "Alguém já preencheu isto com outro valor. Confira a guia de novo.",
        )),
        (None, quer) => Ok(quer),
        _ => Ok(None),
    }
}

/// `PUT /guias/{id}/cadastro`: o que falta no convênio, no serviço e em quem atende, dito uma vez para todas as guias.
pub async fn completa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(n): Corpo<Cadastro>,
) -> Resposta<Json<Value>> {
    exige(&s, GUIA)?;
    let registro = texto(n.registro_ans, 20, "Registro ANS")?
        .map(|t| t.chars().filter(char::is_ascii_digit).collect::<String>());
    if registro.as_ref().is_some_and(|r| r.len() != 6) {
        return Err(Erro::invalido("registro_invalido", "O registro na ANS tem 6 números."));
    }
    let operadora = texto(n.codigo_na_operadora, 14, "Código na operadora")?;
    let cbo = cbo_certo(n.cbo)?;
    let codigo = texto(n.codigo, 10, "Código do procedimento")?;
    let tabela = texto(n.tabela, 2, "Tabela")?;
    if tabela.as_deref().is_some_and(|t| tabelas::diz("procedimento", t).is_none()) {
        return Err(Erro::invalido("fora_da_lista", "Escolha uma opção da lista."));
    }
    if [&registro, &operadora, &cbo, &codigo, &tabela].iter().all(|x| x.is_none()) {
        return Err(Erro::invalido("nada_escolhido", "Preencha ao menos um campo."));
    }
    let mut tx = app.tx(&s).await?;
    let guia: Option<(Option<Uuid>, Option<Uuid>)> =
        sqlx::query_as("select compromisso_id, producao_id from guias where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (visita, linha) = guia.ok_or(Erro::NaoEncontrado)?;
    let q = Quais { visita, producao: linha.map(|l| l.to_string()), ..Quais::default() };
    let desta = async |tx: &mut Tx| {
        busca(tx, &s, &q).await?.into_iter().find(|g| g.id == id).ok_or(Erro::NaoEncontrado)
    };
    let g = desta(&mut tx).await?;
    // O convênio é a tranca: dois preenchendo juntos, o segundo já vê o que o primeiro disse.
    let (r, o): (Option<String>, Option<String>) =
        sqlx::query_as("select registro_ans, codigo_na_operadora from convenios where id = $1 for update")
            .bind(g.convenio_id)
            .fetch_one(&mut *tx)
            .await?;
    let (c, t, b): (Option<String>, Option<String>, Option<String>) = sqlx::query_as(
        "select s.codigo, s.tabela, p.cbo from (select 1) x \
           left join convenio_servicos s on s.convenio_id = $1 and s.procedimento_id = $2 \
           left join guia_profissionais p on p.profissional_id = $3",
    )
    .bind(g.convenio_id)
    .bind(g.procedimento_id)
    .bind(g.profissional_id)
    .fetch_one(&mut *tx)
    .await?;
    let (registro, operadora, cbo) = (falta(r, registro)?, falta(o, operadora)?, falta(b, cbo)?);
    let (codigo, tabela) = (falta(c, codigo)?, falta(t, tabela)?);
    if [&registro, &operadora, &cbo, &codigo, &tabela].iter().any(|x| x.is_some()) {
        let detalhe = json!({ "convenio": g.convenio, "servico": g.servico });
        auditoria::registra(&mut tx, &s, "completou", "guia", Some(id), Some(detalhe)).await?;
    }
    if registro.is_some() || operadora.is_some() {
        sqlx::query(
            "update convenios set registro_ans = coalesce(registro_ans, $2), \
               codigo_na_operadora = coalesce(codigo_na_operadora, $3), versao = versao + 1 where id = $1",
        )
        .bind(g.convenio_id)
        .bind(registro)
        .bind(operadora)
        .execute(&mut *tx)
        .await?;
    }
    if codigo.is_some() || tabela.is_some() {
        sqlx::query(
            "insert into convenio_servicos as s (clinica_id, convenio_id, procedimento_id, codigo, tabela) values ($1, $2, $3, $4, $5) \
             on conflict (clinica_id, convenio_id, procedimento_id) do update set codigo = coalesce(s.codigo, excluded.codigo), \
               tabela = coalesce(s.tabela, excluded.tabela), versao = s.versao + 1",
        )
        .bind(s.clinica.id)
        .bind(g.convenio_id)
        .bind(g.procedimento_id)
        .bind(codigo)
        .bind(tabela)
        .execute(&mut *tx)
        .await?;
    }
    if cbo.is_some() {
        sqlx::query(
            "insert into guia_profissionais as p (clinica_id, profissional_id, cbo) values ($1, $2, $3) \
             on conflict (clinica_id, profissional_id) do update set cbo = coalesce(p.cbo, excluded.cbo), versao = p.versao + 1",
        )
        .bind(s.clinica.id)
        .bind(g.profissional_id)
        .bind(cbo)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("select avisa('convenio', $1, 0)").bind(g.convenio_id).execute(&mut *tx).await?;
    let mut depois = desta(&mut tx).await?;
    tx.commit().await?;
    depois.secoes = modelo::para_a_tela(depois.secoes);
    Ok(Json(json!(depois)))
}

#[derive(Deserialize)]
pub struct Ocupacao {
    /// Seis números da CBO. Vazio tira.
    cbo: Option<String>,
}

/// `PUT /guias/ocupacao/{profissional_id}`: a ocupação de quem atende, uma vez para todas as guias.
pub async fn ocupacao(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(quem): Caminho<Uuid>,
    Corpo(n): Corpo<Ocupacao>,
) -> Resposta<Json<Value>> {
    exige(&s, GUIA)?;
    let cbo = cbo_certo(n.cbo)?;
    let mut tx = app.tx(&s).await?;
    let nome: Option<String> = sqlx::query_scalar("select nome from profissionais where id = $1")
        .bind(quem)
        .fetch_optional(&mut *tx)
        .await?;
    let nome = nome.ok_or(Erro::NaoEncontrado)?;
    auditoria::registra(&mut tx, &s, "disse_ocupacao", "guia", Some(quem), Some(json!({ "quem": nome })))
        .await?;
    sqlx::query(
        "insert into guia_profissionais (clinica_id, profissional_id, cbo) values ($1, $2, $3) \
         on conflict (clinica_id, profissional_id) do update set cbo = excluded.cbo, versao = guia_profissionais.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(quem)
    .bind(&cbo)
    .execute(&mut *tx)
    .await?;
    sqlx::query("select avisa('convenio', $1, 0)").bind(quem).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "profissional_id": quem, "cbo": cbo })))
}
