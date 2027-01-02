//! O que o paciente vê e faz pelo link. Cada assunto traz só o que a tela dele mostra: nada de prontuário, de
//! aviso da equipe nem de outro assunto.

use assinatura::papeis;
use axum::{
    Json,
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Resposta,
    banco::Tx,
    chave::Dita,
    erro::{Busca, Corpo},
    novo_id,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use crate::{
    chegada,
    links::Assunto,
    opiniao, para_casa,
    porta::{Aberto, Batida},
    preconsulta, resumo,
    texto::{aceita_opcional, nome_inteiro, traco},
};

pub async fn abre(State(app): State<App>, b: Batida, Corpo(e): Corpo<Dita>) -> Resposta<impl IntoResponse> {
    // A chave só vem na primeira vez em cada aparelho.
    let (mut tx, l, cookie) = if let Some(chave) = e.le()? {
        let (tx, l, c) = b.com_chave(&app, chave).await?;
        (tx, l, Some(c))
    } else {
        let (tx, l) = b.com_passe(&app).await?;
        (tx, l, None)
    };
    let (nome, mut conteudo) = match l.assunto {
        Assunto::Documento => documento(&mut tx, &l).await?,
        Assunto::Receita => receita(&mut tx, &l).await?,
        Assunto::Orcamento => orcamento(&mut tx, &l).await?,
        Assunto::Preconsulta => preconsulta::para_o_paciente(&mut tx, &app, &b, &l).await?,
        Assunto::Chegada => chegada::para_o_paciente(&mut tx, &app, &b.clinica, &l).await?,
        Assunto::Agendar => agendar(&mut tx, &app, &b, &l).await?,
        Assunto::Opiniao => opiniao::para_o_paciente(&mut tx, &l).await?,
        Assunto::PlanoAlimentar => plano_alimentar(&mut tx, &l).await?,
        Assunto::ParaCasa => para_casa::para_o_paciente(&mut tx, &app, &b.clinica, &l).await?,
    }
    // Cancelado ou trocado depois do envio: para quem está de fora, é um link que não abre.
    .ok_or_else(|| l.fechado())?;
    // Quem o paciente procura para falar dos dados dele. A lei pede que esteja à vista.
    let (encarregado, telefone): (Option<String>, Option<String>) = sqlx::query_as(
        "select (select nullif(btrim(valor #>> '{}'), '') from ajustes where chave = 'encarregado_dados'), \
             (select nullif(btrim(telefone), '') from clinica_ficha)",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    if matches!(l.assunto, Assunto::Orcamento) && conteudo["a_pagar"].is_object() {
        financeiro::completa_o_pix(&app, b.clinica.id, &mut conteudo["a_pagar"]).await?;
    }
    let corpo = json!({
        "encarregado_dados": encarregado,
        "telefone": telefone,
        "assunto": l.assunto,
        "expira_em": l.expira_em.format(&Rfc3339).ok(),
        // Só como a pessoa é chamada.
        "paciente": nome,
        (l.assunto.nome()): conteudo,
    });
    Ok((cookie.map(|c| [(header::SET_COOKIE, c)]), Json(corpo)))
}

/// Como a pessoa quer ser chamada, com `p` pacientes.
macro_rules! apelido {
    () => {
        "coalesce(p.nome_social, split_part(p.nome, ' ', 1))"
    };
}
pub(crate) use apelido;

/// Os arquivos com assinatura digital, com `alvo` e o id do assunto em `$1`. O que saiu para assinar à mão só vale no
/// papel, então não vem.
macro_rules! pdfs {
    ($alvo:literal) => {
        concat!(
            "'pdfs', (select coalesce(jsonb_agg(jsonb_build_object('folha', x.ordem, 'titulo', x.titulo) order by x.ordem), '[]') \
                 from papeis x where x.alvo = '",
            $alvo,
            "' and x.alvo_id = $1 and x.certificado_id is not null and x.cancelado_em is null), "
        )
    };
}

pub type Conteudo = Option<(String, Value)>;

/// O que dá para marcar sozinho e o que já está marcado. Os horários livres vêm à parte, por tipo.
async fn agendar(tx: &mut Tx, app: &App, b: &Batida, l: &Aberto) -> Resposta<Conteudo> {
    let ajustes = app.ajustes(b.clinica.id).await?;
    if nucleo::modulos::acha("agendamento_online")
        .is_none_or(|m| nucleo::modulos::estado(&ajustes, m) == "desligado")
    {
        return Ok(None);
    }
    Ok(sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", jsonb_build_object( \
             'tipos', (select coalesce(jsonb_agg(jsonb_build_object('id', t.id, 'nome', t.nome, 'duracao_min', t.duracao_min, \
                     'preparo', t.preparo, 'profissionais', t.quem) order by t.ordem, t.nome), '[]') \
                 from (select t.*, (select jsonb_agg(jsonb_build_object('id', d.id, 'nome', d.nome) order by d.nome) \
                         from profissional_tipos pt join profissionais d on d.id = pt.profissional_id and d.ativo \
                         where pt.tipo_id = t.id) as quem \
                     from tipos_atendimento t where t.ativo and t.online limit 60) t where t.quem is not null), \
             'marcados', (select coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'inicio', c.inicio, 'tipo', c.tipo, \
                     'profissional', c.profissional) order by c.inicio), '[]') \
                 from (select c.id, c.inicio, t.nome as tipo, d.nome as profissional from compromissos c \
                         join tipos_atendimento t on t.id = c.tipo_id join profissionais d on d.id = c.profissional_id \
                         where c.paciente_id = p.id and c.inicio > now() and c.situacao in ('marcado', 'confirmado') \
                         order by c.inicio limit 20) c)) \
         from pacientes p where p.id = $1"
    ))
    .bind(l.paciente_id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O texto pronto que `nutricao` guardou quando o plano passou a valer: comida, trocas e compras, sem caloria.
async fn plano_alimentar(tx: &mut Tx, l: &Aberto) -> Resposta<Conteudo> {
    Ok(sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", a.celular from planos_alimentares a join pacientes p on p.id = a.paciente_id \
         where a.id = $1 and a.situacao = 'valendo'"
    ))
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?)
}

async fn documento(tx: &mut Tx, l: &Aberto) -> Resposta<Conteudo> {
    Ok(sqlx::query_as(concat!(
        "with v as (update documentos set visto_em = now() \
             where id = $1 and visto_em is null and situacao in ('emitido', 'aguarda_paciente', 'assinado')) \
         select ",
        apelido!(),
        ", jsonb_build_object(",
        pdfs!("documento"),
        "'tipo', d.tipo, 'titulo', d.titulo, 'texto', d.texto, 'situacao', d.situacao, \
             'emitido_em', d.emitido_em, 'resumo_hash', encode(d.resumo_hash, 'hex'), \
             'assinado_em', d.paciente_assinou_em, 'assinado_por', d.paciente_assinatura ->> 'nome', \
             'profissional', (select jsonb_build_object('nome', f.nome, 'conselho', f.conselho) \
                 from profissionais f where f.id = d.profissional_id)) \
         from documentos d join pacientes p on p.id = d.paciente_id \
         where d.id = $1 and d.situacao in ('emitido', 'aguarda_paciente', 'assinado') \
             and not exists (select from atendimentos t where t.id = d.atendimento_id and t.enganado_em is not null)"
    ))
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Folha {
    #[serde(default)]
    folha: i16,
}

/// `GET /p/papel`: o arquivo exato que saiu, com a assinatura digital dentro. É ele que a farmácia confere.
pub async fn papel(State(app): State<App>, b: Batida, Busca(q): Busca<Folha>) -> Resposta<Response> {
    let (mut tx, l) = b.para(&app, &[Assunto::Documento, Assunto::Receita]).await?;
    let (titulo, bytes): (String, Vec<u8>) = sqlx::query_as(
        "select p.titulo, b.bytes from papeis p join papel_bytes b on b.papel_id = p.id \
         where p.alvo = $1 and p.alvo_id = $2 and p.ordem = $3 and p.certificado_id is not null and p.cancelado_em is null \
             and not exists (select from atendimentos t where t.enganado_em is not null and t.id = case p.alvo \
                 when 'receita' then (select r.atendimento_id from receitas r where r.id = p.alvo_id) \
                 when 'documento' then (select d.atendimento_id from documentos d where d.id = p.alvo_id) end)",
    )
    .bind(l.assunto.nome())
    .bind(l.assunto_id)
    .bind(q.folha)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(papeis::resposta(bytes, &titulo))
}

/// Os avisos que o médico viu e o que ele justificou ficam só com a equipe.
async fn receita(tx: &mut Tx, l: &Aberto) -> Resposta<Conteudo> {
    let c: Conteudo = sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", jsonb_build_object(",
        pdfs!("receita"),
        "'no_papel', exists (select from papeis x where x.alvo = 'receita' and x.alvo_id = r.id \
                 and x.certificado_id is null and x.cancelado_em is null), \
             'assinada_em', r.assinada_em, 'cuidado', r.cuidado, 'resumo_hash', encode(r.resumo_hash, 'hex'), \
             'itens', (select coalesce(jsonb_agg(i.v - 'medicamento_id' order by i.n), '[]') \
                 from jsonb_array_elements(r.itens) with ordinality i(v, n)), \
             'profissional', (select jsonb_build_object('nome', f.nome, 'conselho', f.conselho) \
                 from profissionais f where f.id = r.profissional_id)) \
         from receitas r join pacientes p on p.id = r.paciente_id where r.id = $1 and r.situacao = 'assinada' \
             and not exists (select from atendimentos t where t.id = r.atendimento_id and t.enganado_em is not null)"
    ))
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(c.map(|(nome, mut v)| {
        // O trecho é do prontuário, e não da receita.
        if v["cuidado"] != true {
            clinico::papel::frases_de(&mut v["itens"], true);
        }
        (nome, v)
    }))
}

/// Ver conta para a clínica saber que chegou, sem mexer na versão: a tela do financeiro não perde o que edita.
async fn orcamento(tx: &mut Tx, l: &Aberto) -> Resposta<Conteudo> {
    let c: Conteudo = sqlx::query_as(concat!(
        "with v as (update orcamentos set visto_em = now(), visto_vezes = visto_vezes + 1 \
             where id = $1 and situacao = 'enviado') \
         select ",
        apelido!(),
        ", jsonb_build_object('titulo', o.titulo, 'situacao', o.situacao, 'total', o.total, 'desconto', o.desconto, \
             'parcelas', o.parcelas, 'valido_ate', o.valido_ate, \
             'profissional', (select f.nome from profissionais f where f.id = o.profissional_id), \
             'itens', (select coalesce(jsonb_agg(jsonb_build_object('descricao', i.descricao, 'detalhe', i.detalhe, \
                     'quantidade', i.quantidade, 'preco', i.preco) order by i.ordem), '[]') \
                 from orcamento_itens i where i.orcamento_id = o.id), \
             'resposta', (select a.dados from avisos_paciente a \
                 where a.paciente_id = o.paciente_id and a.assunto_id = o.id and a.tipo = 'orcamento' \
                 order by a.criado_em desc limit 1)) \
         from orcamentos o join pacientes p on p.id = o.paciente_id \
         where o.id = $1 and o.situacao in ('enviado', 'fechado')"
    ))
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((nome, mut v)) = c else { return Ok(None) };
    // Só depois que a clínica fechou. Antes disso ninguém deve nada.
    if v["situacao"] == "fechado" {
        v["a_pagar"] = json!(financeiro::pix_da_vez(tx, l.assunto_id).await?);
    }
    Ok(Some((nome, v)))
}

/// Assinatura com o dedo ou com o nome escrito.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assinatura {
    pub nome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traco: Option<String>,
}

impl Assinatura {
    /// # Errors
    /// `falta_nome`, `falta_assinar` ou `desenho_invalido`.
    pub fn confere(self) -> Resposta<Self> {
        Ok(Self { nome: nome_inteiro(&self.nome)?, traco: self.traco.as_deref().map(traco).transpose()? })
    }

    fn modo(&self) -> &'static str {
        if self.traco.is_some() { "dedo" } else { "nome" }
    }
}

type ParaAssinar = (String, String, Vec<u8>, Option<Value>, Option<OffsetDateTime>, OffsetDateTime);

/// O paciente assina o texto que já foi emitido. É registro interno, com o resumo do texto dentro: não é
/// assinatura digital com certificado.
pub async fn assina(State(app): State<App>, b: Batida, Corpo(e): Corpo<Assinatura>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::Documento]).await?;
    let e = e.confere()?;
    let (situacao, texto, emitido, antes, assinou_em, agora): ParaAssinar = sqlx::query_as(
        "select situacao, texto, resumo_hash, paciente_assinatura, paciente_assinou_em, now() from documentos d \
         where id = $1 and situacao in ('emitido', 'aguarda_paciente', 'assinado') \
             and not exists (select from atendimentos t where t.id = d.atendimento_id and t.enganado_em is not null) \
         for update",
    )
    .bind(l.assunto_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| l.fechado())?;
    let devolve = |q: OffsetDateTime| {
        Json(
            json!({ "situacao": "assinado", "assinado_em": q.format(&Rfc3339).ok(), "assinado_por": e.nome }),
        )
    };
    match (situacao.as_str(), assinou_em) {
        // O mesmo pedido de novo, por queda de rede.
        ("assinado", Some(q))
            if antes
                .is_some_and(|a| a["nome"] == json!(e.nome) && a.get("traco") == json!(e).get("traco")) =>
        {
            return Ok(devolve(q));
        }
        ("assinado", _) => return Err(Erro::conflito("ja_assinado", "Este documento já foi assinado.")),
        ("aguarda_paciente", _) => {}
        _ => return Err(Erro::conflito("so_leitura", "Este documento não pede a sua assinatura.")),
    }
    let r = resumo::do_assinado(&emitido, &texto, agora, &e.nome, e.modo(), e.traco.as_deref());
    let assinatura = json!({ "nome": e.nome, "modo": e.modo(), "traco": e.traco, "link": b.link_hexa() });
    sqlx::query(
        "with d as ( \
             update documentos set situacao = 'assinado', paciente_assinou_em = $3, \
                 paciente_assinatura = jsonb_strip_nulls($4), paciente_resumo = $5, versao = versao + 1 \
             where id = $2 returning id, versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, acao, alvo, alvo_id) \
             select $1, $6, 'paciente_assinou', 'documento', d.id from d) \
         select avisa('documento', d.id, d.versao) from d",
    )
    .bind(b.clinica.id)
    .bind(l.assunto_id)
    .bind(agora)
    .bind(assinatura)
    .bind(r.as_slice())
    .bind(novo_id())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(devolve(agora))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vontade {
    Quero,
    Pensando,
    NaoQuero,
}

#[derive(Deserialize)]
pub struct Escolha {
    resposta: Vontade,
    texto: Option<String>,
}

/// Vira aviso para a equipe. Quem fecha o orçamento é uma pessoa da clínica.
pub async fn responde(State(app): State<App>, b: Batida, Corpo(e): Corpo<Escolha>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::Orcamento]).await?;
    let texto = aceita_opcional(e.texto.as_deref(), 500)?;
    let dados = json!({ "resposta": e.resposta, "texto": texto });
    // Mudou de ideia antes de alguém conferir: o aviso é o mesmo, com a última resposta.
    let foi: Option<Option<i32>> = sqlx::query_scalar(
        "with a as ( \
             insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, dados) \
             select $1, $2, o.paciente_id, 'orcamento', o.id, $4 from orcamentos o \
             where o.id = $3 and o.situacao = 'enviado' \
             on conflict (clinica_id, assunto_id, tipo, chave) where conferido_em is null \
                 do update set dados = $4, criado_em = now() returning id), \
         hist as ( \
             insert into auditoria (clinica_id, id, acao, alvo, alvo_id) \
             select $1, $5, 'paciente_respondeu', 'orcamento', $3 from a) \
         select avisa('aviso', a.id, 0) from a",
    )
    .bind(b.clinica.id)
    .bind(novo_id())
    .bind(l.assunto_id)
    .bind(&dados)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    if foi.is_none() {
        return Err(Erro::conflito(
            "orcamento_fechado",
            "Este orçamento já foi resolvido. Fale com a clínica.",
        ));
    }
    tx.commit().await?;
    Ok(Json(dados))
}
