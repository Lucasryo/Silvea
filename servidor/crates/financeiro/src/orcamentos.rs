//! Orçamento: montar, enviar e anotar a resposta. O servidor soma, e o preço vem da tabela.

use std::collections::HashMap;

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    permissao::Permissoes,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as Jsonb};
use time::Duration;
use uuid::Uuid;

use crate::{
    chance::{Motivo, Sinais, chance},
    dinheiro::{CEM, TETO, desconto_pede_aprovacao, divide, id_da_parcela, reais, soma_meses},
    tipos::{Dia, Hora, Lista, Nome, com_historico, confere_dia, escrita, texto, texto_certo, traduz},
};

const PAGINA: u8 = 50;
/// Desconto que qualquer pessoa pode dar, quando a clínica não mudou o ajuste `desconto_livre`: 10%.
const DESCONTO_LIVRE: i64 = 1000;
/// Sem data combinada, quando chamar depois de enviar.
const CHAMAR_EM_DIAS: i64 = 3;
const VALE_POR_DIAS: i64 = 30;

/// O orçamento curto, com `o` orçamentos. `$1` é o fuso da clínica. Traz também os sinais da chance.
macro_rules! curto {
    () => {
        "select o.id, jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) as paciente, \
            o.profissional_id, o.titulo, o.origem, o.situacao, o.total, o.desconto, o.parcelas, o.valido_ate, \
            o.chamar_em, o.motivo, o.enviado_em, o.visto_em, o.visto_vezes, o.respondido_em, o.criado_em, o.versao, \
            now() as agora, h.hoje, (o.enviado_em at time zone $1)::date as enviado_dia, \
            c.ultima, coalesce(c.sem_resposta, 0) as sem_resposta, coalesce(c.ja_recusou, false) as ja_recusou, \
            coalesce(v.ja_atendido, false) as ja_atendido, v.vem_dia, v.vem_hora, \
            (select l.pacote_id from lancamentos l where l.orcamento_id = o.id and l.pacote_id is not null and l.situacao <> 'cancelado' limit 1) as pacote_id"
    };
}
macro_rules! de_onde {
    () => {
        de_onde!("orcamentos")
    };
    // Lista cortada antes de juntar: sem isto o banco junta a clínica inteira para devolver uma página.
    ($de:expr) => {
        concat!(" from ", $de, " o join pacientes p on p.id = o.paciente_id \
          cross join (select (now() at time zone $1)::date as hoje) h \
          left join lateral ( \
            select (array_agg(x.resposta order by x.quando desc, x.id desc))[1] as ultima, \
                   count(*) filter (where x.resposta = 'sem_resposta') as sem_resposta, \
                   bool_or(x.resposta = 'recusou') as ja_recusou \
            from orcamento_contatos x where x.orcamento_id = o.id and x.desfeito_em is null) c on o.situacao = 'enviado' \
          left join lateral ( \
            select (a.inicio at time zone $1)::date as vem_dia, to_char(a.inicio at time zone $1, 'HH24:MI') as vem_hora, \
                   exists (select 1 from compromissos f where f.paciente_id = o.paciente_id and f.situacao = 'finalizado') \
                     as ja_atendido \
            from (select 1) um left join lateral ( \
              select k.inicio from compromissos k where k.paciente_id = o.paciente_id and k.inicio > now() \
                and k.situacao in ('marcado','confirmado') order by k.inicio limit 1) a on true) v on o.situacao = 'enviado' ")
    };
}

#[derive(FromRow)]
pub struct Linha {
    id: Uuid,
    pub paciente: Jsonb<Nome>,
    pub profissional_id: Option<Uuid>,
    pub titulo: String,
    origem: String,
    pub situacao: String,
    pub total: i64,
    pub desconto: i64,
    pub parcelas: i16,
    pub valido_ate: Option<Dia>,
    chamar_em: Option<Dia>,
    motivo: Option<String>,
    pub enviado_em: Option<Hora>,
    visto_em: Option<Hora>,
    visto_vezes: i32,
    pub respondido_em: Option<Hora>,
    criado_em: Hora,
    versao: i32,
    /// O instante da transação: o mesmo que o banco grava nesta ida.
    agora: Hora,
    hoje: Dia,
    enviado_dia: Option<Dia>,
    ultima: Option<String>,
    sem_resposta: i64,
    ja_recusou: bool,
    ja_atendido: bool,
    vem_dia: Option<Dia>,
    vem_hora: Option<String>,
    pacote_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct Curto {
    id: Uuid,
    paciente: Nome,
    profissional_id: Option<Uuid>,
    titulo: String,
    origem: String,
    situacao: String,
    total: i64,
    desconto: i64,
    a_pagar: i64,
    parcelas: i16,
    /// O pacote que conta as sessões deste orçamento.
    pacote_id: Option<Uuid>,
    valido_ate: Option<Dia>,
    chamar_em: Option<Dia>,
    motivo: Option<String>,
    /// Só enquanto espera resposta.
    chance: Option<i32>,
    chance_motivos: Vec<Motivo>,
    enviado_em: Option<Hora>,
    visto_em: Option<Hora>,
    visto_vezes: i32,
    respondido_em: Option<Hora>,
    criado_em: Hora,
    versao: i32,
}

impl From<Linha> for Curto {
    fn from(l: Linha) -> Self {
        let (chance, chance_motivos) = if l.situacao == "enviado" {
            let dias = |de: Dia, ate: Dia| (ate.0 - de.0).whole_days();
            let (n, m) = chance(&Sinais {
                visto_vezes: l.visto_vezes,
                dias: l.enviado_dia.map_or(0, |d| dias(d, l.hoje)),
                falta: l.chamar_em.map(|d| dias(l.hoje, d)),
                ultima: l.ultima,
                sem_resposta: l.sem_resposta,
                ja_recusou: l.ja_recusou,
                ja_atendido: l.ja_atendido,
                vem: l.vem_dia.zip(l.vem_hora).map(|(d, h)| (dias(l.hoje, d), d.0, h)),
            });
            (Some(n), m)
        } else {
            (None, vec![])
        };
        Self {
            id: l.id,
            paciente: l.paciente.0,
            profissional_id: l.profissional_id,
            titulo: l.titulo,
            origem: l.origem,
            situacao: l.situacao,
            total: l.total,
            desconto: l.desconto,
            a_pagar: l.total - l.desconto,
            parcelas: l.parcelas,
            pacote_id: l.pacote_id,
            valido_ate: l.valido_ate,
            chamar_em: l.chamar_em,
            motivo: l.motivo,
            chance,
            chance_motivos,
            enviado_em: l.enviado_em,
            visto_em: l.visto_em,
            visto_vezes: l.visto_vezes,
            respondido_em: l.respondido_em,
            criado_em: l.criado_em,
            versao: l.versao,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Item {
    ordem: i16,
    procedimento_id: Option<Uuid>,
    pub descricao: String,
    pub detalhe: Option<Value>,
    pub quantidade: i16,
    pub preco: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Contato {
    id: Uuid,
    quando: Hora,
    usuario: Option<Nome>,
    resposta: String,
    texto: Option<String>,
    chamar_em: Option<Dia>,
}

/// Quem pode aprovar desconto. O cálculo é o mesmo da sessão: cargo, mais o que ganhou, menos o que perdeu.
#[derive(Deserialize)]
pub struct Usuario {
    id: Uuid,
    nome: String,
    cargo: Cargo,
    mais: i64,
    menos: i64,
}

impl Usuario {
    fn aprova(&self) -> bool {
        Permissoes((self.cargo.padrao().0 | self.mais) & !self.menos).tem(Permissao::EditarFinanceiro)
    }
}

#[derive(FromRow)]
pub struct Lido {
    #[sqlx(flatten)]
    pub linha: Linha,
    pub itens: Jsonb<Vec<Item>>,
    contatos: Jsonb<Vec<Contato>>,
    livre: Option<i64>,
    /// Quem já aprovou este desconto. Mudou a conta, cai.
    aprovou: Option<Uuid>,
    /// Quem montou ou mudou a conta. Só no rascunho com desconto, como `usuarios`.
    montaram: Option<Vec<Uuid>>,
    usuarios: Option<Jsonb<Vec<Usuario>>>,
}

impl Lido {
    /// Quem aprova. Havendo outra pessoa, quem montou não aprova o próprio desconto. Sem ela, aprova, e fica escrito.
    fn quem_aprova(&mut self) -> (Vec<Usuario>, bool) {
        let podem: Vec<Usuario> = self
            .usuarios
            .take()
            .map(|u| u.0)
            .unwrap_or_default()
            .into_iter()
            .filter(Usuario::aprova)
            .collect();
        let montaram = self.montaram.as_deref().unwrap_or_default();
        if podem.iter().all(|u| montaram.contains(&u.id)) {
            let ha = !podem.is_empty();
            return (podem, ha);
        }
        (podem.into_iter().filter(|u| !montaram.contains(&u.id)).collect(), false)
    }

    /// O desconto passa do livre e ninguém aprovou. É o quanto se pode dar sem pedir.
    pub fn pede_aprovacao(&self) -> Option<i64> {
        let livre = self.livre.unwrap_or(DESCONTO_LIVRE).clamp(0, CEM);
        (self.linha.situacao == "rascunho"
            && self.aprovou.is_none()
            && desconto_pede_aprovacao(self.linha.total, self.linha.desconto, livre))
        .then_some(livre)
    }
}

#[derive(Serialize)]
struct Aprovacao {
    desconto_livre: i64,
    quem: Vec<Nome>,
    /// Só quem montou pode aprovar: não há outra pessoa na clínica.
    so_quem_montou: bool,
}

#[derive(Serialize)]
pub struct Orcamento {
    #[serde(flatten)]
    curto: Curto,
    itens: Vec<Item>,
    valor_das_parcelas: Vec<i64>,
    contatos: Vec<Contato>,
    /// Preenchido quando o desconto passa do livre e alguém precisa aprovar com o PIN.
    aprovacao: Option<Aprovacao>,
    /// Pronta para a pessoa copiar. Só com o desconto aprovado, e nada sai daqui sozinho.
    mensagem: Option<String>,
}

impl From<Lido> for Orcamento {
    fn from(mut l: Lido) -> Self {
        let aprovacao = l.pede_aprovacao().map(|desconto_livre| {
            let (quem, so_quem_montou) = l.quem_aprova();
            let quem = quem.into_iter().map(|u| Nome { id: u.id, nome: u.nome }).collect();
            Aprovacao { desconto_livre, quem, so_quem_montou }
        });
        let vai = aprovacao.is_none() && matches!(&*l.linha.situacao, "rascunho" | "enviado");
        Self {
            mensagem: vai.then(|| mensagem(&l.linha)),
            valor_das_parcelas: divide(l.linha.total - l.linha.desconto, l.linha.parcelas),
            curto: l.linha.into(),
            itens: l.itens.0,
            contatos: l.contatos.0,
            aprovacao,
        }
    }
}

pub async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Lido>> {
    Ok(sqlx::query_as(concat!(
        curto!(),
        ", (select coalesce(jsonb_agg(jsonb_build_object('ordem', i.ordem, 'procedimento_id', i.procedimento_id, \
               'descricao', i.descricao, 'detalhe', i.detalhe, 'quantidade', i.quantidade, 'preco', i.preco) \
               order by i.ordem), '[]') from orcamento_itens i where i.orcamento_id = o.id) as itens, \
           (select coalesce(jsonb_agg(jsonb_build_object('id', x.id, 'quando', x.quando, 'resposta', x.resposta, \
               'texto', x.texto, 'chamar_em', x.chamar_em, \
               'usuario', jsonb_build_object('id', u.id, 'nome', u.nome)) order by x.quando, x.id), '[]') \
              from (select * from orcamento_contatos y where y.orcamento_id = o.id and y.desfeito_em is null \
                    order by y.quando desc, y.id desc limit 50) x \
              join usuarios u on u.id = x.usuario_id) as contatos, \
           (select case when jsonb_typeof(a.valor) = 'number' then a.valor::bigint end from ajustes a \
              where a.chave = 'desconto_livre') as livre, o.desconto_aprovado_por as aprovou, \
           case when o.situacao = 'rascunho' and o.desconto > 0 then array_append(array(select distinct h.usuario_id from auditoria h \
             where h.alvo_id = o.id and h.alvo = 'orcamento' and h.acao in ('montou','mudou','orcou_arcada') and h.usuario_id is not null), o.criado_por) end as montaram, \
           case when o.situacao = 'rascunho' and o.desconto > 0 then ( \
             select jsonb_agg(jsonb_build_object('id', u.id, 'nome', u.nome, 'cargo', u.cargo, \
                'mais', u.permissoes_mais, 'menos', u.permissoes_menos) order by u.nome) \
             from usuarios u where u.ativo and u.pin_hash is not null) end as usuarios",
        de_onde!(),
        "where o.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    paciente_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Filtro>,
) -> Resposta<Json<Lista<Curto>>> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let linhas = sqlx::query_as::<_, Linha>(concat!(
        curto!(),
        de_onde!(
            "(select x.* from orcamentos x \
              where ($2::text is null or x.situacao = $2) and ($3::uuid is null or x.paciente_id = $3) \
                and ($4::uuid is null \
                     or (x.criado_em, x.id) < (select y.criado_em, y.id from orcamentos y where y.id = $4)) \
              order by x.criado_em desc, x.id desc limit $5)"
        ),
        "order by o.criado_em desc, o.id desc"
    ))
    .bind(&s.clinica.fuso)
    .bind(q.situacao)
    .bind(q.paciente_id)
    .bind(q.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(linhas.into_iter().map(Curto::from).collect(), PAGINA.into(), |c| c.id)))
}

#[derive(Serialize, Default)]
pub struct Soma {
    n: i64,
    valor: i64,
    /// Valor de cada um vezes a chance: uma conta, não uma promessa. Só no que espera resposta.
    #[serde(skip_serializing_if = "Option::is_none")]
    esperado: Option<i64>,
}

#[derive(Serialize)]
pub struct Quadro {
    hoje: Vec<Curto>,
    adiante: Vec<Curto>,
    fecharam: Vec<Curto>,
    recusaram: Vec<Curto>,
    somas: HashMap<&'static str, Soma>,
}

/// As quatro colunas. Cada uma traz até 100 cartões, e `somas` conta todos. Quem respondeu fica 30 dias.
pub async fn quadro(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Quadro>> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let linhas = sqlx::query_as::<_, Linha>(concat!(
        "with d as (select (now() at time zone $1)::date as hoje), \
         e as materialized ( \
           (select id from orcamentos, d where situacao = 'enviado' and coalesce(chamar_em <= d.hoje, true) \
              order by chamar_em, id limit 100) \
           union all (select id from orcamentos, d where situacao = 'enviado' and chamar_em > d.hoje \
              order by chamar_em, id limit 100) \
           union all (select id from orcamentos where situacao = 'fechado' and respondido_em > now() - interval '30 days' \
              order by respondido_em desc limit 100) \
           union all (select id from orcamentos where situacao = 'recusado' and respondido_em > now() - interval '30 days' \
              order by respondido_em desc limit 100)) ",
        curto!(),
        de_onde!(),
        "join e on e.id = o.id order by o.chamar_em nulls first, o.respondido_em desc, o.id"
    ))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let contas = sqlx::query_as::<_, (String, i64, i64)>(
        "select case when situacao = 'fechado' then 'fecharam' when situacao = 'recusado' then 'recusaram' \
                     when chamar_em > (now() at time zone $1)::date then 'adiante' else 'hoje' end, \
                count(*), sum(total - desconto)::bigint \
         from orcamentos where situacao = 'enviado' \
            or (situacao in ('fechado','recusado') and respondido_em > now() - interval '30 days') group by 1",
    )
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut q =
        Quadro { hoje: vec![], adiante: vec![], fecharam: vec![], recusaram: vec![], somas: HashMap::new() };
    let mut esperado = [0, 0];
    for l in linhas {
        let depois = l.chamar_em.is_some_and(|d| d > l.hoje);
        let c = Curto::from(l);
        if let Some(n) = c.chance {
            esperado[usize::from(depois)] += c.a_pagar * i64::from(n) / 100;
        }
        match c.situacao.as_str() {
            "fechado" => q.fecharam.push(c),
            "recusado" => q.recusaram.push(c),
            _ if depois => q.adiante.push(c),
            _ => q.hoje.push(c),
        }
    }
    for (nome, esperado) in
        [("hoje", Some(esperado[0])), ("adiante", Some(esperado[1])), ("fecharam", None), ("recusaram", None)]
    {
        let (n, valor) = contas.iter().find(|c| c.0 == nome).map_or((0, 0), |c| (c.1, c.2));
        q.somas.insert(nome, Soma { n, valor, esperado });
    }
    q.fecharam.sort_by_key(|c| std::cmp::Reverse(c.respondido_em));
    Ok(Json(q))
}

pub async fn um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Orcamento>> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(o.into()))
}

fn uma() -> i16 {
    1
}

#[derive(Deserialize)]
pub struct ItemNovo {
    procedimento_id: Option<Uuid>,
    descricao: Option<String>,
    detalhe: Option<Value>,
    #[serde(default = "uma")]
    quantidade: i16,
    /// Só vale para item escrito à mão. Com `procedimento_id`, o preço é o da tabela.
    preco: Option<i64>,
}

fn balcao() -> String {
    "balcao".into()
}

#[derive(Deserialize)]
pub struct Montar {
    #[serde(default)]
    versao: i32,
    id: Option<Uuid>,
    /// Quem é o paciente não muda depois de criado: no `PUT` este campo é ignorado.
    paciente_id: Option<Uuid>,
    profissional_id: Option<Uuid>,
    titulo: String,
    #[serde(default = "balcao")]
    origem: String,
    itens: Vec<ItemNovo>,
    #[serde(default)]
    desconto: i64,
    #[serde(default = "uma")]
    parcelas: i16,
    valido_ate: Option<Dia>,
}

/// Orçamento que nasce vencido não serve: a pessoa abriria um link morto.
async fn ainda_vale(tx: &mut Tx, s: &Sessao, ate: Option<Dia>) -> Resposta<()> {
    let passou: bool = sqlx::query_scalar("select coalesce($1 < (now() at time zone $2)::date, false)")
        .bind(ate)
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?;
    if passou {
        return Err(Erro::invalido(
            "validade_vencida",
            "A validade já passou. Escolha um dia de hoje em diante.",
        ));
    }
    Ok(())
}

fn confere_itens(itens: Vec<ItemNovo>) -> Resposta<Value> {
    if itens.is_empty() || itens.len() > 100 {
        return Err(Erro::invalido("itens_invalidos", "O orçamento leva de 1 a 100 itens."));
    }
    let mut prontos = Vec::with_capacity(itens.len());
    for (ordem, i) in itens.into_iter().enumerate() {
        let descricao = texto(i.descricao, 200, "Item")?;
        let sozinho = descricao.is_some() && i.preco.is_some_and(|p| (0..=TETO).contains(&p));
        if !(1..=999).contains(&i.quantidade) || (i.procedimento_id.is_none() && !sozinho) {
            return Err(Erro::invalido(
                "itens_invalidos",
                "Confira o nome, a quantidade e o preço de cada item.",
            ));
        }
        if i.detalhe.as_ref().is_some_and(|d| d.to_string().len() > 4096) {
            return Err(Erro::invalido("itens_invalidos", "O detalhe de um item ficou grande demais."));
        }
        prontos
            .push(json!({ "ordem": ordem + 1, "procedimento_id": i.procedimento_id, "descricao": descricao,
            "detalhe": i.detalhe, "quantidade": i.quantidade, "preco": i.preco }));
    }
    Ok(prontos.into())
}

fn confere_conta(desconto: i64, parcelas: i16) -> Resposta<()> {
    if !(0..=TETO).contains(&desconto) {
        return Err(Erro::invalido("desconto_maior", "Confira o desconto."));
    }
    if !(1..=24).contains(&parcelas) {
        return Err(Erro::invalido("parcelas_demais", "São de 1 a 24 parcelas."));
    }
    Ok(())
}

/// Os itens que vieram em `$4`, com nome e preço da tabela, ou o preço de quem vai fazer (`$6`), se ele tem o dele. `t` só tem linha quando todos valem.
macro_rules! soma_itens {
    () => {
        "with i as (select x.ordem, x.procedimento_id, coalesce(x.descricao, p.nome) as descricao, \
             nullif(x.detalhe, 'null') as detalhe, x.quantidade, \
             case when x.procedimento_id is null then x.preco else coalesce((select min(k.preco) from tipos_atendimento t \
               join profissional_tipos k on k.tipo_id = t.id and k.profissional_id = $6 where t.procedimento_id = p.id and t.ativo), p.preco) end as preco \
           from jsonb_to_recordset($4) x(ordem smallint, procedimento_id uuid, descricao text, detalhe jsonb, \
                                         quantidade smallint, preco bigint) \
           left join procedimentos p on p.id = x.procedimento_id and p.ativo), \
         t as (select sum(quantidade * preco)::bigint as total from i having count(*) = count(preco)), "
    };
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(m): Corpo<Montar>,
) -> Resposta<(StatusCode, Json<Orcamento>)> {
    s.exige(Permissao::VenderPacote)?;
    let id = m.id.unwrap_or_else(novo_id);
    let paciente = m.paciente_id.ok_or_else(|| Erro::invalido("falta_paciente", "Diga para quem é."))?;
    let titulo = texto_certo(m.titulo, 2, 160, "Título")?;
    confere_conta(m.desconto, m.parcelas)?;
    confere_dia(m.valido_ate)?;
    if !matches!(m.origem.as_str(), "balcao" | "arcada") {
        return Err(Erro::invalido("origem_invalida", "Confira de onde veio o orçamento."));
    }
    let itens = confere_itens(m.itens)?;
    let mut tx = app.tx(&s).await?;
    ainda_vale(&mut tx, &s, m.valido_ate).await?;
    escrita(
        concat!(
            soma_itens!(),
            "o as (insert into orcamentos (clinica_id, id, paciente_id, profissional_id, titulo, origem, total, \
                     desconto, parcelas, valido_ate, criado_por) \
                   select $1, $3, $5, $6, $7, $8, t.total, $9, $10, \
                     coalesce($11, (now() at time zone $12)::date + $13::int), $2 from t \
                   on conflict (clinica_id, id) do nothing returning id, versao, total, desconto), \
             n as (insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, detalhe, \
                     quantidade, preco) \
                   select $1, o.id, i.ordem, i.procedimento_id, i.descricao, i.detalhe, i.quantidade, i.preco from i, o), \
             m as (select id, versao, jsonb_build_object('total', total, 'desconto', desconto) as detalhe from o)",
            com_historico!("montou", "orcamento")
        ),
        &s,
    )
    .bind(id)
    .bind(itens)
    .bind(paciente)
    .bind(m.profissional_id)
    .bind(titulo)
    .bind(m.origem)
    .bind(m.desconto)
    .bind(m.parcelas)
    .bind(m.valido_ate)
    .bind(&s.clinica.fuso)
    .bind(i32::try_from(VALE_POR_DIAS).unwrap_or(30))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    // Nada entrou: ou é o mesmo pedido de novo, ou um procedimento não existe mais.
    let o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(o.into())))
}

/// Por que o orçamento não mudou.
fn barra(l: &Linha, versao: i32) -> Erro {
    if l.versao != versao {
        return Erro::VersaoAntiga;
    }
    let texto = match l.situacao.as_str() {
        "rascunho" => "Este orçamento ainda não foi enviado.",
        "enviado" => "Este orçamento já foi enviado. Para mudar, monte outro.",
        "fechado" => "Este orçamento já foi fechado.",
        _ => "Este orçamento não está mais aberto.",
    };
    Erro::conflito("passo_invalido", texto)
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Montar>,
) -> Resposta<Json<Orcamento>> {
    s.exige(Permissao::VenderPacote)?;
    let titulo = texto_certo(m.titulo, 2, 160, "Título")?;
    confere_conta(m.desconto, m.parcelas)?;
    confere_dia(m.valido_ate)?;
    let quantos = i16::try_from(m.itens.len()).unwrap_or(i16::MAX);
    let itens = confere_itens(m.itens)?;
    let mut tx = app.tx(&s).await?;
    ainda_vale(&mut tx, &s, m.valido_ate).await?;
    let nova = escrita(
        concat!(
            soma_itens!(),
            "o as (update orcamentos o set profissional_id = $6, titulo = $7, desconto = $8, parcelas = $9, \
                     valido_ate = coalesce($10, o.valido_ate), total = t.total, versao = o.versao + 1, \
                     desconto_aprovado_por = case when o.total = t.total and o.desconto = $8 then o.desconto_aprovado_por end \
                   from t where o.id = $3 and o.versao = $5 and o.situacao = 'rascunho' \
                   returning o.id, o.versao, o.total, o.desconto), \
             n as (insert into orcamento_itens (clinica_id, orcamento_id, ordem, procedimento_id, descricao, detalhe, \
                     quantidade, preco) \
                   select $1, o.id, i.ordem, i.procedimento_id, i.descricao, i.detalhe, i.quantidade, i.preco from i, o \
                   on conflict (clinica_id, orcamento_id, ordem) do update set \
                     procedimento_id = excluded.procedimento_id, descricao = excluded.descricao, \
                     detalhe = excluded.detalhe, quantidade = excluded.quantidade, preco = excluded.preco), \
             d as (delete from orcamento_itens x using o where x.orcamento_id = o.id and x.ordem > $11), \
             m as (select id, versao, jsonb_build_object('total', total, 'desconto', desconto) as detalhe from o)",
            com_historico!("mudou", "orcamento")
        ),
        &s,
    )
    .bind(id)
    .bind(itens)
    .bind(m.versao)
    .bind(m.profissional_id)
    .bind(titulo)
    .bind(m.desconto)
    .bind(m.parcelas)
    .bind(m.valido_ate)
    .bind(quantos)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if nova.is_none() {
        // Versão certa e ainda rascunho: foi um procedimento que não existe mais.
        let certo = o.linha.versao == m.versao && o.linha.situacao == "rascunho";
        return Err(if certo { Erro::NaoEncontrado } else { barra(&o.linha, m.versao) });
    }
    tx.commit().await?;
    Ok(Json(o.into()))
}

#[derive(Deserialize)]
pub struct Enviar {
    versao: i32,
    /// PIN de quem aprova o desconto acima do livre.
    aprovado_por_pin: Option<String>,
    /// De quem é o PIN. Sem isto, é de quem está na tela.
    aprovado_por: Option<Uuid>,
    /// Como a pessoa da equipe levou o orçamento. Sem dizer, a mensagem espera em Mensagens.
    como: Option<Levou>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Levou {
    /// Já mandou a mensagem por fora.
    Mandei,
    /// Vai abrir no celular de quem pediu: não há mensagem.
    Celular,
}

fn mensagem(l: &Linha) -> String {
    let nome = l.paciente.nome.split(' ').next().unwrap_or_default();
    let valor = l.total - l.desconto;
    let parcelas = match divide(valor, l.parcelas).first() {
        Some(p) if l.parcelas > 1 => format!(", ou {}x de {}", l.parcelas, reais(*p)),
        _ => String::new(),
    };
    let vale = l.valido_ate.map_or(String::new(), |d| {
        format!(" Vale até {:02}/{:02}/{}.", d.0.day(), u8::from(d.0.month()), d.0.year())
    });
    format!(
        "Oi, {nome}. Segue o orçamento: {}. Fica {}{parcelas}.{vale} Qualquer dúvida, é só responder aqui.",
        l.titulo,
        reais(valor)
    )
}

/// Confere o PIN de quem aprova. A pessoa precisa ser desta clínica e poder mexer no financeiro.
async fn aprova(app: &App, s: &Sessao, quem: Usuario, pin: &str) -> Resposta<Uuid> {
    let id = quem.id;
    // As tentativas contam no PIN de quem aprova: errar cinco vezes prende o dela, não o de quem está na tela.
    let dela = Sessao {
        clinica: s.clinica.clone(),
        usuario: id,
        nome: quem.nome,
        email: String::new(),
        cargo: quem.cargo,
        profissional: None,
        area: s.area,
        permissoes: s.permissoes,
        presas: s.presas,
        resumo_token: s.resumo_token,
        senha_provisoria: false,
    };
    app.exige_pin(&dela, pin).await?;
    Ok(id)
}

/// Quem aprovou este desconto agora, já com o PIN conferido, e se foi quem montou. Sem transação aberta.
async fn decide(
    app: &App,
    s: &Sessao,
    o: &mut Lido,
    por: Option<Uuid>,
    pin: Option<String>,
) -> Resposta<(Uuid, bool)> {
    let pin = pin.ok_or_else(|| {
        Erro::invalido(
            "falta_aprovacao",
            "Este desconto passa do livre. Alguém do financeiro precisa aprovar.",
        )
    })?;
    let quem = por.unwrap_or(s.usuario);
    let pode = o.usuarios.as_ref().is_some_and(|u| u.0.iter().any(|u| u.id == quem && u.aprova()));
    let (podem, so_quem_montou) = o.quem_aprova();
    let Some(quem) = podem.into_iter().find(|u| u.id == quem) else {
        return Err(if pode {
            Erro::conflito(
                "quem_montou_nao_aprova",
                "Quem montou não aprova o próprio desconto. Peça a outra pessoa.",
            )
        } else {
            Erro::SemAcesso
        });
    };
    Ok((aprova(app, s, quem, &pin).await?, so_quem_montou))
}

#[derive(Deserialize)]
pub struct Aprovar {
    versao: i32,
    aprovado_por: Option<Uuid>,
    aprovado_por_pin: Option<String>,
}

/// `POST /orcamentos/{id}/aprovar`: o desconto acima do livre passa a valer. O orçamento continua rascunho, e só então o
/// papel e a mensagem saem.
pub async fn aprova_desconto(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Aprovar>,
) -> Resposta<Json<Orcamento>> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let mut o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    if o.linha.situacao != "rascunho" || o.linha.versao != e.versao {
        return Err(barra(&o.linha, e.versao));
    }
    if o.pede_aprovacao().is_none() {
        return Ok(Json(o.into()));
    }
    let (quem, so_quem_montou) = decide(&app, &s, &mut o, e.aprovado_por, e.aprovado_por_pin).await?;
    let mut tx = app.tx(&s).await?;
    escrita(
        concat!(
            "with m as (update orcamentos set desconto_aprovado_por = $5, versao = versao + 1 \
               where id = $3 and versao = $4 and situacao = 'rascunho' \
               returning id, versao, jsonb_strip_nulls(jsonb_build_object('total', total, 'desconto', desconto, \
                 'aprovado_por', $5::uuid, 'quem_montou', nullif($6::bool, false))) as detalhe)",
            com_historico!("aprovou", "orcamento")
        ),
        &s,
    )
    .bind(id)
    .bind(e.versao)
    .bind(quem)
    .bind(so_quem_montou)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(o.into()))
}

/// `POST /orcamentos/{id}/enviar`: a pessoa da equipe disse que mandou, ou vai abrir no celular de quem pediu.
pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Enviar>,
) -> Resposta<Json<Orcamento>> {
    s.exige(Permissao::VenderPacote)?;
    let mut tx = app.tx(&s).await?;
    let mut o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if o.linha.situacao == "enviado" && o.linha.versao == e.versao + 1 && o.linha.ultima.is_none() {
        // Dois cliques: já foi, com esta mesma versão.
        tx.commit().await?;
        return Ok(Json(o.into()));
    }
    if o.linha.situacao != "rascunho" || o.linha.versao != e.versao {
        return Err(barra(&o.linha, e.versao));
    }
    let (mut aprovado, mut so_quem_montou) = (o.aprovou, false);
    if o.pede_aprovacao().is_some() {
        // Conferir PIN é conta pesada: nunca com a transação aberta.
        tx.commit().await?;
        let (quem, so) = decide(&app, &s, &mut o, e.aprovado_por, e.aprovado_por_pin).await?;
        (aprovado, so_quem_montou) = (Some(quem), so);
        tx = app.tx(&s).await?;
    }
    o.aprovou = aprovado;
    let l = &mut o.linha;
    let chamar_em =
        l.chamar_em.filter(|d| *d >= l.hoje).unwrap_or(Dia(l.hoje.0 + Duration::days(CHAMAR_EM_DIAS)));
    let mensagem = mensagem(l);
    let (versao, agora) = sqlx::query_as::<_, (i32, Hora)>(concat!(
        "with o as (update orcamentos set situacao = 'enviado', enviado_em = now(), chamar_em = $5, \
               desconto_aprovado_por = $6, versao = versao + 1 \
             where id = $3 and versao = $4 and situacao = 'rascunho' returning *), \
           g as (insert into mensagens (clinica_id, id, paciente_id, texto, assunto, assunto_id, situacao, enviada_em, aprovada_por) \
             select $1, $7, o.paciente_id, $8, 'orcamento', o.id, case when $9 then 'enviada' else 'pronta' end, \
               case when $9 then now() end, case when $9 then $2 end from o where not $11 on conflict do nothing), \
           m as (select id, versao, jsonb_strip_nulls(jsonb_build_object('total', total, 'desconto', desconto, 'aprovado_por', $6::uuid, \
                   'quem_montou', nullif($10::bool, false))) as detalhe from o)",
        ", h as (insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             select $1, id_em_ordem(), $2, 'enviou', 'orcamento', m.id, m.detalhe from m) \
           select avisa('orcamento', m.id, m.versao), now() from m"
    ))
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(id)
    .bind(e.versao)
    .bind(chamar_em)
    .bind(aprovado)
    .bind(id_da_parcela(id, 0))
    .bind(&mensagem)
    .bind(e.como == Some(Levou::Mandei))
    .bind(so_quem_montou)
    .bind(e.como == Some(Levou::Celular))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;
    l.situacao = "enviado".into();
    (l.versao, l.chamar_em, l.enviado_em, l.enviado_dia) =
        (versao, Some(chamar_em), Some(agora), Some(l.hoje));
    Ok(Json(o.into()))
}

#[derive(Deserialize)]
pub struct Responder {
    versao: i32,
    resposta: String,
    texto: Option<String>,
    /// Sem data em `recusou`, ninguém chama mais.
    chamar_em: Option<Dia>,
    /// Quando vence a primeira parcela. Sem isto, hoje.
    primeira_em: Option<Dia>,
}

pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Responder>,
) -> Resposta<Json<Orcamento>> {
    s.exige(Permissao::VenderPacote)?;
    let escrito = texto(r.texto, 500, "Resposta")?;
    let dias = match r.resposta.as_str() {
        "fechou" => 0,
        "pensando" => CHAMAR_EM_DIAS,
        "sem_resposta" => 1,
        "recusou" if escrito.is_some() => 0,
        "recusou" => return Err(Erro::invalido("falta_motivo", "Diga por que a pessoa não quis.")),
        _ => return Err(Erro::invalido("resposta_invalida", "Escolha uma das respostas.")),
    };
    confere_dia(r.primeira_em)?;
    let mut tx = app.tx(&s).await?;
    let mut o = le(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    let l = &mut o.linha;
    let repetido = l.versao == r.versao + 1
        && o.contatos.last().is_some_and(|c| {
            c.resposta == r.resposta
                && c.texto == escrito
                && c.usuario.as_ref().is_some_and(|u| u.id == s.usuario)
        });
    if repetido {
        tx.commit().await?;
        return Ok(Json(o.into()));
    }
    if l.versao != r.versao || !matches!(l.situacao.as_str(), "enviado" | "recusado") {
        return Err(barra(l, r.versao));
    }
    confere_dia(r.chamar_em)?;
    if r.chamar_em.is_some_and(|d| d < l.hoje) {
        return Err(Erro::invalido("dia_invalido", "O próximo contato precisa ser de hoje em diante."));
    }
    let depois = || Some(r.chamar_em.unwrap_or(Dia(l.hoje.0 + Duration::days(dias))));
    let (situacao, motivo, chamar_em) = match r.resposta.as_str() {
        "fechou" => ("fechado", None, None),
        "recusou" => ("recusado", escrito.clone(), r.chamar_em),
        // Quem já tinha recusado e não atendeu continua como recusado, com o motivo de antes.
        "sem_resposta" if l.situacao == "recusado" => ("recusado", l.motivo.clone(), depois()),
        _ => ("enviado", None, depois()),
    };
    let respondeu = matches!(r.resposta.as_str(), "fechou" | "recusou");
    let parcelas = if situacao == "fechado" { parcelas_do(l, r.primeira_em) } else { vec![] };
    let contato = novo_id();
    let versao = escrita(
        concat!(
            "with o as (update orcamentos set situacao = $5, motivo = $6, chamar_em = $7, versao = versao + 1, \
                   respondido_em = case when $8 then now() when $5 = 'enviado' then null else respondido_em end \
                 where id = $3 and versao = $4 and situacao in ('enviado','recusado') returning *), \
               c as (insert into orcamento_contatos (clinica_id, id, orcamento_id, usuario_id, resposta, texto, chamar_em) \
                 select $1, $9, o.id, $2, $10, $11, $7 from o), \
               l as (insert into lancamentos (clinica_id, id, tipo, descricao, categoria, valor, vence_em, dia, \
                       paciente_id, orcamento_id, parcela, parcelas, criado_por) \
                 select $1, x.id, 'entrada', x.descricao, 'orcamentos', x.valor, x.vence_em, x.vence_em, \
                   o.paciente_id, o.id, x.parcela, x.parcelas, $2 \
                 from o, jsonb_to_recordset($12) x(id uuid, descricao text, valor bigint, vence_em date, \
                                                   parcela smallint, parcelas smallint)), \
               m as (select id, versao, jsonb_build_object('resposta', $10::text, 'chamar_em', chamar_em, \
                       'parcelas', jsonb_array_length($12)) as detalhe from o)",
            com_historico!("respondeu", "orcamento")
        ),
        &s,
    )
    .bind(id)
    .bind(r.versao)
    .bind(situacao)
    .bind(&motivo)
    .bind(chamar_em)
    .bind(respondeu)
    .bind(contato)
    .bind(&r.resposta)
    .bind(&escrito)
    .bind(Value::from(parcelas))
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?
    .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;

    // O que mudou já se sabe: poupa ler tudo de novo.
    if respondeu {
        l.respondido_em = Some(l.agora);
    } else if situacao == "enviado" {
        l.respondido_em = None;
    }
    l.sem_resposta += i64::from(r.resposta == "sem_resposta");
    l.ja_recusou |= l.situacao == "recusado" || r.resposta == "recusou";
    (l.versao, l.motivo, l.chamar_em) = (versao, motivo, chamar_em);
    l.situacao = situacao.into();
    l.ultima = Some(r.resposta.clone());
    let quando = l.agora;
    o.contatos.push(Contato {
        id: contato,
        quando,
        usuario: Some(Nome { id: s.usuario, nome: s.nome.clone() }),
        resposta: r.resposta,
        texto: escrito,
        chamar_em,
    });
    Ok(Json(o.into()))
}

/// As parcelas que entram no caixa quando a pessoa fecha. O id sai do orçamento e da versão dele: nunca nascem
/// duas vezes, e fechar de novo depois de desfazer não esbarra nas que ficaram canceladas.
fn parcelas_do(l: &Linha, primeira: Option<Dia>) -> Vec<Value> {
    let primeira = primeira.unwrap_or(l.hoje).0;
    divide(l.total - l.desconto, l.parcelas)
        .into_iter()
        .zip(1..)
        .filter(|(valor, _)| *valor > 0)
        .map(|(valor, n)| {
            json!({ "id": id_da_parcela(l.id, n + usize::try_from(l.versao).unwrap_or(0) * 100), "descricao": l.titulo, "valor": valor, "parcela": n,
                "parcelas": l.parcelas,
                "vence_em": Dia(soma_meses(primeira, i32::try_from(n - 1).unwrap_or(0))) })
        })
        .collect()
}
