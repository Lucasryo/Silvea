//! Documento: rascunho que se preenche sozinho no que dá, emissão com PIN e cancelamento com motivo.

use assinatura::{
    Caneta, Casa,
    dados::{self, Doente, Medico},
    papeis::{self, Papel, Rascunho},
    saude,
};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    correio::avisa_sobre,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use papel::{Assinatura, Peca};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    certo, de_que_area,
    modelos::{self, Campos, Modelo, clinico, modelo_json},
    resumo,
    texto::{self, aceita, le_cursor},
};

/// Colunas do documento `d`, que pode ser a tabela ou o que acabou de ser gravado.
macro_rules! colunas {
    () => {
        "d.id, d.tipo, d.titulo, d.assina, d.situacao, d.paciente_id, d.profissional_id, d.atendimento_id, d.modelo_id, \
         d.base, d.campos, d.texto, d.emitido_em, encode(d.resumo_hash, 'hex') as resumo_hash, d.visto_em, \
         d.paciente_assinou_em, d.paciente_assinatura - 'link' as paciente_assinatura, \
         encode(d.paciente_resumo, 'hex') as paciente_resumo, d.cancelado_em, d.cancelado_motivo, d.criado_em, d.versao, \
         (select jsonb_build_object('id', p.id, 'nome', p.nome, 'nome_social', p.nome_social) \
             from pacientes p where p.id = d.paciente_id) as paciente, \
         (select jsonb_build_object('id', f.id, 'nome', f.nome, 'conselho', f.conselho) \
             from profissionais f where f.id = d.profissional_id) as profissional, \
         (select u.nome from usuarios u where u.id = coalesce(d.emitido_por, d.criado_por)) as por, \
         exists (select from atendimentos t where t.id = d.atendimento_id and t.enganado_em is not null) as enganado, \
         (select jsonb_build_object('expira_em', l.expira_em, 'aberto_em', l.aberto_em) from links l \
             where l.assunto = 'documento' and l.assunto_id = d.id and l.encerrado_em is null \
             and not l.por_email and l.expira_em > now()) as link, \
         (select jsonb_build_object('id', k.id, 'tipo', k.tipo, 'titulo', k.titulo, 'ordem', k.ordem, \
             'digital', k.certificado_id is not null, 'codigo', k.codigo, 'emitido_em', k.emitido_em, \
             'cancelado_em', k.cancelado_em) \
             from papeis k where k.alvo = 'documento' and k.alvo_id = d.id order by k.emitido_em desc limit 1) as papel "
    };
}

#[derive(sqlx::FromRow)]
pub struct Linha {
    id: Uuid,
    tipo: String,
    titulo: String,
    assina: String,
    situacao: String,
    paciente_id: Uuid,
    profissional_id: Option<Uuid>,
    atendimento_id: Option<Uuid>,
    modelo_id: Option<Uuid>,
    base: String,
    campos: Jsonb<Guardados>,
    texto: String,
    emitido_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    visto_em: Option<OffsetDateTime>,
    paciente_assinou_em: Option<OffsetDateTime>,
    paciente_assinatura: Option<Value>,
    paciente_resumo: Option<String>,
    cancelado_em: Option<OffsetDateTime>,
    cancelado_motivo: Option<String>,
    criado_em: OffsetDateTime,
    versao: i32,
    paciente: Value,
    profissional: Option<Value>,
    por: Option<String>,
    /// O atendimento dele foi marcado como escrito no paciente errado.
    enganado: bool,
    link: Option<Value>,
    papel: Option<Jsonb<Papel>>,
}

/// O que preenche os colchetes. Os do sistema ficam congelados com o rascunho: o que a pessoa assina é o que
/// ela viu, mesmo que a meia-noite passe no meio.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Guardados {
    respostas: Campos,
    sozinhos: Campos,
}

#[derive(Serialize)]
pub struct Documento {
    id: Uuid,
    tipo: String,
    titulo: String,
    assina: String,
    situacao: String,
    paciente: Value,
    profissional: Option<Value>,
    por: Option<String>,
    atendimento_id: Option<Uuid>,
    modelo_id: Option<Uuid>,
    base: String,
    campos: Campos,
    faltam: Vec<String>,
    texto: String,
    #[serde(with = "rfc3339::option")]
    emitido_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    #[serde(with = "rfc3339::option")]
    visto_em: Option<OffsetDateTime>,
    #[serde(with = "rfc3339::option")]
    paciente_assinou_em: Option<OffsetDateTime>,
    paciente_assinatura: Option<Value>,
    paciente_resumo: Option<String>,
    #[serde(with = "rfc3339::option")]
    cancelado_em: Option<OffsetDateTime>,
    cancelado_motivo: Option<String>,
    link: Option<Value>,
    /// O arquivo que saiu, com o código de conferência. Vazio no rascunho.
    papel: Option<Papel>,
    /// Só na resposta de emitir: por que saiu para assinar à mão mesmo havendo certificado.
    #[serde(skip_serializing_if = "Option::is_none")]
    aviso_certificado: Option<&'static str>,
    #[serde(with = "rfc3339")]
    criado_em: OffsetDateTime,
    versao: i32,
}

impl From<Linha> for Documento {
    fn from(l: Linha) -> Self {
        let g = l.campos.0;
        let faltam = if l.situacao == "rascunho" {
            modelos::preenche(&l.base, &g.sozinhos, &g.respostas).1
        } else {
            Vec::new()
        };
        Self {
            id: l.id,
            tipo: l.tipo,
            titulo: l.titulo,
            assina: l.assina,
            situacao: l.situacao,
            paciente: l.paciente,
            profissional: l.profissional,
            por: l.por,
            atendimento_id: l.atendimento_id,
            modelo_id: l.modelo_id,
            base: l.base,
            campos: g.respostas,
            faltam,
            texto: l.texto,
            emitido_em: l.emitido_em,
            resumo_hash: l.resumo_hash,
            visto_em: l.visto_em,
            paciente_assinou_em: l.paciente_assinou_em,
            paciente_assinatura: l.paciente_assinatura,
            paciente_resumo: l.paciente_resumo,
            cancelado_em: l.cancelado_em,
            cancelado_motivo: l.cancelado_motivo,
            link: l.link,
            papel: l.papel.map(|p| p.0),
            aviso_certificado: None,
            criado_em: l.criado_em,
            versao: l.versao,
        }
    }
}

/// # Errors
/// `SemAcesso` quando o documento leva a palavra de um profissional e a pessoa não vê prontuário.
pub fn pode_ler(s: &Sessao, assina: &str) -> Resposta<()> {
    s.exige(Permissao::VerDocumentos)?;
    if clinico(assina) { s.exige(Permissao::VerProntuario) } else { Ok(()) }
}

/// Devolve em nome de quem o documento sai: o profissional, ou ninguém quando é da recepção.
fn em_nome_de(s: &Sessao, assina: &str) -> Resposta<Option<Uuid>> {
    s.exige(Permissao::VerDocumentos)?;
    if clinico(assina) {
        s.exige(Permissao::Prescrever)?;
        s.exige_profissional().map(Some)
    } else {
        s.exige(Permissao::ColherAssinaturaPaciente)?;
        Ok(None)
    }
}

/// O do profissional só ele muda. O da recepção, qualquer pessoa que emita esse tipo.
fn pode_mudar(s: &Sessao, l: &Linha) -> Resposta<()> {
    if em_nome_de(s, &l.assina)? == l.profissional_id { Ok(()) } else { Err(Erro::SemAcesso) }
}

fn ja_emitido() -> Erro {
    Erro::conflito("emitido", "Este documento já foi emitido. Para mudar, cancele e faça outro.")
}

async fn busca(tx: &mut Tx, id: Uuid) -> Resposta<Option<Linha>> {
    Ok(sqlx::query_as::<_, Linha>(concat!("select ", colunas!(), "from documentos d where d.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

#[derive(Deserialize)]
pub struct Filtro {
    #[serde(default, with = "texto::dia::option")]
    dia: Option<Date>,
    situacao: Option<String>,
    paciente_id: Option<Uuid>,
    cursor: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Curto {
    id: Uuid,
    tipo: String,
    titulo: String,
    assina: String,
    situacao: String,
    paciente: Value,
    por: Option<String>,
    #[serde(with = "rfc3339")]
    quando: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    visto_em: Option<OffsetDateTime>,
    #[serde(with = "rfc3339::option")]
    paciente_assinou_em: Option<OffsetDateTime>,
}

const PAGINA: usize = 50;

/// Uma consulta por caminho, para cada filtro cair no seu índice. $1 e $2 são o cursor, $3 diz se vê o que é
/// clínico, $4 a situação, $5 o dia no fuso $6, $7 o paciente e $8 quem é de outra profissão.
macro_rules! pagina {
    ($onde:literal) => {
        concat!(
            "select d.id, d.tipo, d.titulo, d.assina, d.situacao, d.quando, d.visto_em, d.paciente_assinou_em, \
                 (select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) \
                     from pacientes p where p.id = d.paciente_id) as paciente, \
                 (select u.nome from usuarios u where u.id = coalesce(d.emitido_por, d.criado_por)) as por \
             from documentos d where (d.quando, d.id) < ($1, $2) and ($3 or d.assina in ('recepcao', 'paciente')) \
                 and ($4::text is null or d.situacao = $4) \
                 and ($5::date is null or (d.quando >= $5::date::timestamp at time zone $6 \
                     and d.quando < ($5::date + 1)::timestamp at time zone $6)) \
                 and ($7::uuid is null or d.paciente_id = $7) \
                 and (d.assina in ('recepcao', 'paciente') or (d.profissional_id = any($8)) is not true) and ",
            $onde,
            " order by d.quando desc, d.id desc limit 51"
        )
    };
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerDocumentos)?;
    let situacoes = ["rascunho", "emitido", "aguarda_paciente", "assinado", "cancelado"];
    if f.situacao.as_deref().is_some_and(|x| !situacoes.contains(&x)) {
        return Err(Erro::invalido("pedido_invalido", "Esta situação não existe."));
    }
    let (quando, ultimo) = le_cursor(f.cursor.as_deref())?.unwrap_or((texto::FIM, Uuid::max()));
    let clinico = s.exige(Permissao::VerProntuario).is_ok();
    let sql = match (f.paciente_id.is_some(), clinico, f.situacao.is_some()) {
        (true, ..) => pagina!("d.paciente_id = $7"),
        (_, true, true) => pagina!("d.situacao = $4"),
        (_, true, false) => pagina!("true"),
        (_, false, true) => pagina!("d.assina in ('recepcao', 'paciente') and d.situacao = $4"),
        (_, false, false) => pagina!("d.assina in ('recepcao', 'paciente')"),
    };
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let mut itens = sqlx::query_as::<_, Curto>(sql)
        .bind(quando)
        .bind(ultimo)
        .bind(clinico)
        .bind(f.situacao)
        .bind(f.dia)
        .bind(&s.clinica.fuso)
        .bind(f.paciente_id)
        .bind(outra.profissionais)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| tem_mais).map(|u| texto::cursor(u.quando, u.id));
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Documento>> {
    s.exige(Permissao::VerDocumentos)?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    // Documento com a palavra de um profissional é prontuário, e o de outra profissão não existe para quem pede. A leitura entra no histórico no mesmo comando.
    let l = sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        ", case when d.assina in ('profissional', 'os_dois') and $3 then anota_leitura($2, d.paciente_id) end as anotou \
         from documentos d where d.id = $1 and (d.assina in ('recepcao', 'paciente') or (d.profissional_id = any($4)) is not true)"
    ))
    .bind(id)
    .bind(s.usuario)
    .bind(s.exige(Permissao::VerProntuario).is_ok())
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    pode_ler(&s, &l.assina)?;
    tx.commit().await?;
    Ok(Json(l.into()))
}

/// O que o sistema sabe para preencher. $1 paciente, $2 profissional ou nulo, $3 fuso, $4 clínica.
macro_rules! sozinhos {
    () => {
        "(select jsonb_strip_nulls(jsonb_build_object('nome do paciente', p.nome, 'nome social', p.nome_social, \
                 'nascimento', to_char(p.nascimento, 'DD/MM/YYYY'), 'clinica', $4::text, \
                 'cpf', regexp_replace(p.cpf, '(\\d{3})(\\d{3})(\\d{3})(\\d{2})', '\\1.\\2.\\3-\\4'), \
                 'data', to_char(now() at time zone $3, 'DD/MM/YYYY'), \
                 'endereco do paciente', (select nullif(concat_ws(', ', g.rua, g.numero, g.complemento, g.bairro, \
                     nullif(concat_ws(' ', g.cidade, g.uf), ''), 'CEP ' || regexp_replace(g.cep, '(\\d{5})(\\d{3})', '\\1-\\2')), '') \
                     from pacientes_ficha g where g.paciente_id = p.id), \
                 'hora de chegada', to_char(c.chegou_em at time zone $3, 'HH24:MI'), \
                 'hora de saida', to_char(c.terminou_em at time zone $3, 'HH24:MI'), \
                 'profissional', f.nome, 'registro', f.conselho) || coalesce(b.v, '{}')) \
             from pacientes p left join lateral ( \
                 select jsonb_build_object('nome do animal', p.nome, \
                     'especie', case a.especie when 'cao' then 'cão' when 'reptil' then 'réptil' when 'outro' then null else a.especie end, \
                     'raca', coalesce(a.raca, 'não informada'), 'pelagem', coalesce(a.pelagem, 'não informada'), \
                     'microchip', coalesce(a.microchip, 'não informado'), \
                     'sexo do animal', case a.sexo when 'macho' then 'macho' when 'femea' then 'fêmea' end \
                         || case when a.castrado then case a.sexo when 'femea' then ', castrada' else ', castrado' end else '' end, \
                     'idade do animal', case when a.nascimento_estimado then 'cerca de ' else '' end \
                         || idade_escrita(p.nascimento, (now() at time zone $3)::date), \
                     'peso do animal', replace(peso_do_animal(p.id) ->> 'kg', '.', ',') || ' kg', \
                     'dia do obito', (select to_char(o.quando, 'DD/MM/YYYY') from obitos o where o.paciente_id = p.id), \
                     'nome do tutor', t.nome, 'endereco do tutor', t.endereco, 'telefone do tutor', t.telefone, \
                     'cpf do tutor', regexp_replace(t.cpf, '(\\d{3})(\\d{3})(\\d{3})(\\d{2})', '\\1.\\2.\\3-\\4')) as v \
                 from animais a join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id where a.paciente_id = p.id) b on true \
             left join lateral ( \
                 select k.chegou_em, k.terminou_em, k.profissional_id from compromissos k \
                 where k.paciente_id = p.id and k.situacao in ('chegou', 'atendimento', 'finalizado') \
                     and k.inicio >= date_trunc('day', now() at time zone $3) at time zone $3 \
                     and k.inicio < (date_trunc('day', now() at time zone $3) + interval '1 day') at time zone $3 \
                 order by coalesce(k.profissional_id = $2, false) desc, k.inicio desc limit 1) c on true \
             left join profissionais f on f.id = coalesce($2, c.profissional_id) \
             where p.id = $1)"
    };
}

/// Nome de campo e resposta vêm da tela: confere tamanho e guarda pela chave limpa.
fn respostas(e: &Campos) -> Resposta<Campos> {
    if e.len() > 60 {
        return Err(Erro::invalido("pedido_invalido", "Campos demais neste documento."));
    }
    e.iter().map(|(k, v)| Ok((modelos::chave(&aceita(k, 80)?), aceita(v, 5000)?))).collect()
}

/// Monta o texto e confere que cabe.
fn monta(base: &str, g: &Guardados) -> Resposta<String> {
    aceita(&modelos::preenche(base, &g.sozinhos, &g.respostas).0, 20_000)
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    paciente_id: Uuid,
    modelo_id: Uuid,
    atendimento_id: Option<Uuid>,
    #[serde(default)]
    campos: Campos,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Documento>)> {
    s.exige(Permissao::VerDocumentos)?;
    let id = e.id.unwrap_or_else(novo_id);
    let respostas = respostas(&e.campos)?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    type Achado = (Option<Jsonb<Modelo>>, Option<Jsonb<Campos>>, bool);
    let (modelo, sozinhos, atendimento_serve): Achado = sqlx::query_as(concat!(
        "select (select ",
        modelo_json!(),
        " from modelos_documento m where m.id = $5), ",
        sozinhos!(),
        ", $6::uuid is null or exists (select from atendimentos a where a.id = $6 and a.paciente_id = $1 \
             and (a.profissional_id = any($7)) is not true)"
    ))
    .bind(e.paciente_id)
    .bind(s.profissional)
    .bind(&s.clinica.fuso)
    .bind(&s.clinica.nome)
    .bind(e.modelo_id)
    .bind(e.atendimento_id)
    .bind(outra.profissionais)
    .fetch_one(&mut *tx)
    .await?;
    let m = modelo.map(|m| m.0).or_else(|| modelos::acha_pronto(e.modelo_id)).ok_or(Erro::NaoEncontrado)?;
    // Paciente de outra clínica não aparece aqui: a segurança por linha já o escondeu.
    let sozinhos = sozinhos.filter(|_| atendimento_serve).ok_or(Erro::NaoEncontrado)?.0;
    let profissional = em_nome_de(&s, &m.assina)?;
    if !m.ativo {
        return Err(Erro::conflito("modelo_desligado", "A clínica não usa mais este modelo."));
    }
    // Atestado psicológico sai de psicóloga, e termo de eutanásia de veterinário: a folha é da profissão.
    let delas = de_que_area::da_sessao(&mut tx, &s).await?;
    if !m.areas.is_empty() && !delas.iter().any(|a| m.areas.iter().any(|x| x == a.id)) {
        return Err(Erro::invalido("outra_area", "Este modelo é de outra profissão."));
    }
    let g = Guardados { respostas, sozinhos };
    let texto = monta(&m.texto, &g)?;
    let nova = sqlx::query_as::<_, Linha>(concat!(
        "with d as ( \
             insert into documentos (clinica_id, id, paciente_id, profissional_id, atendimento_id, modelo_id, tipo, \
                 assina, titulo, base, campos, texto, criado_por) \
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13) on conflict do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $14, $13, 'criou_documento', 'documento', d.id from d) \
         select ",
        colunas!(),
        "from d"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.paciente_id)
    .bind(profissional)
    .bind(e.atendimento_id)
    .bind(m.id)
    .bind(&m.tipo)
    .bind(&m.assina)
    .bind(&m.nome)
    .bind(&m.texto)
    .bind(Jsonb(&g))
    .bind(&texto)
    .bind(s.usuario)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    let l = match nova {
        Some(l) => l,
        // O mesmo pedido de novo, ou um id que já é de outro documento.
        None => busca(&mut tx, id)
            .await?
            .filter(|l| {
                l.paciente_id == e.paciente_id
                    && l.modelo_id == Some(e.modelo_id)
                    && l.profissional_id == profissional
            })
            .ok_or_else(|| {
                Erro::conflito("id_repetido", "Este registro já existe em outro lugar. Tente de novo.")
            })?,
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(l.into())))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    titulo: Option<String>,
    /// O texto com os campos entre colchetes.
    base: Option<String>,
    /// Todas as respostas, e não só a que mudou.
    campos: Option<Campos>,
}

/// Rascunho: sem histórico a cada salvamento, como na evolução.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Documento>> {
    s.exige(Permissao::VerDocumentos)?;
    let mut tx = app.tx(&s).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    pode_mudar(&s, &l)?;
    if l.situacao != "rascunho" {
        return Err(ja_emitido());
    }
    let titulo = e.titulo.map_or_else(|| Ok(l.titulo.clone()), |t| aceita(&t, 160))?;
    let base = e.base.map_or_else(|| Ok(l.base.clone()), |t| aceita(&t, 20_000))?;
    if titulo.chars().count() < 2 || base.is_empty() {
        return Err(Erro::invalido("pedido_invalido", "O documento precisa de título e texto."));
    }
    let mut g = l.campos.0.clone();
    if let Some(c) = &e.campos {
        g.respostas = respostas(c)?;
    }
    if l.versao - 1 == e.versao && (&titulo, &base, &g) == (&l.titulo, &l.base, &l.campos.0) {
        // Uma versão à frente com o mesmo conteúdo é o mesmo envio, repetido por queda de rede.
        return Ok(Json(l.into()));
    }
    if l.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let texto = monta(&base, &g)?;
    // A versão confere de novo na gravação: outra pessoa pode ter salvado depois da leitura.
    let l = sqlx::query_as::<_, Linha>(concat!(
        "with d as ( \
             update documentos set titulo = $3, base = $4, campos = $5, texto = $6, versao = versao + 1 \
             where id = $1 and versao = $2 and situacao = 'rascunho' returning *) \
         select ",
        colunas!(),
        "from d"
    ))
    .bind(id)
    .bind(e.versao)
    .bind(titulo)
    .bind(base)
    .bind(Jsonb(&g))
    .bind(texto)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    tx.commit().await?;
    Ok(Json(l.into()))
}

/// Só rascunho. O que foi emitido se cancela, com motivo, e fica.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::VerDocumentos)?;
    let mut tx = app.tx(&s).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    pode_mudar(&s, &l)?;
    let apagou = sqlx::query(
        "with tira as (delete from documentos where id = $2 and situacao = 'rascunho' returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
         select $1, $3, $4, 'apagou_rascunho', 'documento', tira.id from tira",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(novo_id())
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    if apagou.rows_affected() == 0 {
        return Err(ja_emitido());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Emissao {
    versao: i32,
    pin: String,
    /// O paciente autorizou pôr o CID no papel.
    #[serde(default)]
    cid_autorizado: bool,
}

pub async fn emite(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Emissao>,
) -> Resposta<Json<Documento>> {
    s.exige(Permissao::VerDocumentos)?;
    app.exige_pin(&s, &e.pin).await?;
    // Quem não assina em nome próprio não tem certificado para abrir.
    let caneta = match s.profissional {
        Some(_) => Caneta::da_pessoa(&app, &s, &e.pin).await?,
        None => Caneta::de_tinta(),
    };
    Box::pin(emite_com(&app, &s, id, e.versao, e.cid_autorizado, &caneta)).await.map(Json)
}

/// O que impede de emitir agora, ou o texto que vai para o papel.
fn confere(s: &Sessao, l: &Linha, versao: i32, cid_autorizado: bool) -> Resposta<String> {
    pode_mudar(s, l)?;
    if l.situacao != "rascunho" {
        return Err(ja_emitido());
    }
    if l.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    if l.enganado {
        return Err(Erro::conflito(
            "paciente_errado",
            "O atendimento deste documento foi marcado como paciente errado. Apague este rascunho e faça outro na ficha certa.",
        ));
    }
    let g = &l.campos.0;
    let (texto, faltam) = modelos::preenche(&l.base, &g.sozinhos, &g.respostas);
    if !faltam.is_empty() {
        let m = format!("Falta preencher: {}.", faltam.join(", "));
        return Err(Erro::invalido("falta_preencher", m));
    }
    let errados = certo::errados(&l.base, &g.sozinhos, &g.respostas);
    if !errados.is_empty() {
        let m: Vec<_> = errados.iter().map(|(campo, porque)| format!("{campo}: {porque}")).collect();
        return Err(Erro::invalido("resposta_invalida", m.join(" ")));
    }
    if !cid_autorizado && modelos::cita_cid(&l.base, &g.respostas) {
        return Err(Erro::invalido(
            "falta_autorizacao_cid",
            "O CID só entra se o paciente autorizar. Pergunte e confirme.",
        ));
    }
    aceita(&texto, 20_000)
}

/// Quem está no papel.
struct Partes {
    casa: Casa,
    doente: Doente,
    medico: Option<Medico>,
    /// Animal não assina: quem assina é o tutor.
    tutor: Option<String>,
}

impl Partes {
    async fn busca(tx: &mut Tx, app: &App, s: &Sessao, l: &Linha) -> Resposta<Self> {
        let casa = Casa::busca(tx, app, s).await?;
        Ok(Self {
            doente: dados::paciente(tx, l.paciente_id, casa.hoje()).await?,
            medico: match l.profissional_id {
                Some(p) => Some(dados::profissional(tx, p).await?),
                None => None,
            },
            tutor: sqlx::query_scalar(
                "select t.nome from animais a join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id \
                 where a.paciente_id = $1",
            )
            .bind(l.paciente_id)
            .fetch_optional(&mut **tx)
            .await?,
            casa,
        })
    }

    /// O papel leva o texto que a pessoa leu e emitiu, letra por letra.
    fn peca(&self, l: &Linha, texto: String, tinta: Assinatura, por: &str) -> Peca {
        let clinico = clinico(&l.assina);
        let linha =
            |nome: &str, papel: &str| papel::Linha { nome: Some(nome.to_owned()), papel: papel.into() };
        let assinam = match l.assina.as_str() {
            "paciente" | "os_dois" => vec![match &self.tutor {
                Some(t) => linha(t, "Responsável pelo animal"),
                None => linha(&self.doente.papel.nome, "Paciente"),
            }],
            "recepcao" => vec![linha(por, "Pela clínica")],
            _ => vec![],
        };
        Peca::Texto(papel::Texto {
            titulo: l.titulo.clone(),
            resumo: None,
            paciente: Some(self.doente.papel.clone()),
            profissional: self.medico.as_ref().map(|m| m.papel.clone()),
            texto,
            secoes: vec![],
            assinatura: if clinico { tinta } else { Assinatura::Nenhuma },
            assinam,
        })
    }

    fn rascunho(&self, l: &Linha, texto: String, caneta: &Caneta, por: &str) -> Rascunho {
        let tipo = modelos::TIPOS.iter().find(|t| **t == l.tipo).copied().unwrap_or("outro");
        let marca = match tipo {
            // As marcas do ITI são de papel de gente.
            _ if self.tutor.is_some() => None,
            "atestado" => Some(saude::Documento::Atestado),
            "exame" => Some(saude::Documento::PedidoExame),
            // O ITI não tem número para termo, declaração nem encaminhamento: assina igual, sem a marca.
            _ => None,
        };
        let marcas = self.medico.as_ref().zip(marca);
        Rascunho {
            tipo,
            titulo: l.titulo.clone(),
            alvo: ("documento", l.id),
            ordem: 0,
            clinico: clinico(&l.assina),
            paciente: Some(self.doente.papel.nome.clone()),
            emissor: self.medico.as_ref().map_or_else(|| por.to_owned(), Medico::por_escrito),
            marcas: marcas
                .map_or_else(Vec::new, |(m, d)| saude::marcas(d, &m.conselho, &m.numero, &m.uf, "")),
            peca: self.peca(l, texto, caneta.assinatura(self.casa.agora), por),
        }
    }
}

/// O PIN já passou. Desenha e assina sem transação aberta, e confere de novo na hora de gravar.
///
/// # Errors
/// Os mesmos de `POST /documentos/{id}/emitir`.
pub async fn emite_com(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    cid_autorizado: bool,
    caneta: &Caneta,
) -> Resposta<Documento> {
    s.exige(Permissao::VerDocumentos)?;
    let mut tx = app.tx(s).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    let texto = confere(s, &l, versao, cid_autorizado)?;
    if let Some(p) = l.profissional_id.filter(|_| clinico(&l.assina)) {
        areas::exige_registro(&mut tx, p).await?;
    }
    let partes = Partes::busca(&mut tx, app, s, &l).await?;
    tx.commit().await?;
    let tinta = Caneta::de_tinta();
    let caneta = if clinico(&l.assina) { caneta } else { &tinta };
    let quando = partes.casa.agora;
    let prontos =
        papeis::prepara(&partes.casa, caneta, vec![partes.rascunho(&l, texto, caneta, &s.nome)]).await?;

    let mut tx = app.tx(s).await?;
    sqlx::query("select from documentos where id = $1 for update").bind(id).execute(&mut *tx).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    let texto = confere(s, &l, versao, cid_autorizado)?;
    let r = resumo::do_emitido(&resumo::Emitido {
        clinica: s.clinica.id,
        id,
        paciente: l.paciente_id,
        profissional: l.profissional_id,
        emitido_em: quando,
        tipo: &l.tipo,
        titulo: &l.titulo,
        texto: &texto,
    });
    let com_paciente = matches!(l.assina.as_str(), "paciente" | "os_dois");
    sqlx::query(
        "with d as ( \
             update documentos set situacao = $5, texto = $6, emitido_em = $7, emitido_por = $4, resumo_hash = $8, \
                 versao = versao + 1 where id = $2 returning id) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         select $1, $3, $4, 'emitiu_documento', 'documento', d.id, \
             jsonb_strip_nulls(jsonb_build_object('cid_autorizado', nullif($9, false), 'certificado', nullif($10, false))) \
         from d",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(if com_paciente { "aguarda_paciente" } else { "emitido" })
    .bind(&texto)
    .bind(quando)
    .bind(r.as_slice())
    .bind(cid_autorizado)
    .bind(caneta.digital())
    .execute(&mut *tx)
    .await?;
    papeis::grava(&mut tx, s, &prontos).await?;
    avisa_sobre(&mut tx, "documento", id).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Documento { aviso_certificado: caneta.aviso, ..l.into() })
}

/// `GET /documentos/{id}/papel`: o que saiu, ou como sairia, com "rascunho" atravessado. Assinado pelo paciente no
/// celular, sai com o registro dessa assinatura; o original continua em `GET /papeis/{id}`.
pub async fn papel(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerDocumentos)?;
    let mut tx = app.tx(&s).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    pode_ler(&s, &l.assina)?;
    if clinico(&l.assina) {
        areas::de_outra(&mut tx, &s).await?.exige(l.profissional_id)?;
        sqlx::query("select anota_leitura($1, $2)")
            .bind(s.usuario)
            .bind(l.paciente_id)
            .execute(&mut *tx)
            .await?;
    }
    // O guardado de quando valia sai em `GET /papeis/{id}`: por aqui, cancelado não volta como se valesse.
    if l.situacao == "cancelado" {
        return Err(Erro::conflito("cancelado", "Este documento foi cancelado."));
    }
    let pronto = if l.paciente_assinou_em.is_some() {
        None
    } else {
        papeis::bytes(&mut tx, "documento", id, 0).await?
    };
    let partes = Partes::busca(&mut tx, &app, &s, &l).await?;
    tx.commit().await?;
    if let Some(b) = pronto {
        return Ok(papeis::resposta(b, &l.titulo));
    }
    let por = l.por.clone().unwrap_or_default();
    let mut peca = partes.peca(&l, l.texto.clone(), Assinatura::AMao, &por);
    if let (Peca::Texto(t), Some(em), Some(a)) = (&mut peca, l.paciente_assinou_em, &l.paciente_assinatura) {
        let dono = partes.tutor.as_ref().unwrap_or(&partes.doente.papel.nome);
        let nome = a["nome"].as_str().unwrap_or(dono);
        let em = papel::escrita::em_momento(em.to_offset(partes.casa.agora.offset()));
        t.assinam.clear();
        t.secoes.push(papel::Secao {
            titulo: if partes.tutor.is_some() {
                "Assinatura do responsável pelo animal"
            } else {
                "Assinatura do paciente"
            }
            .into(),
            texto: format!(
                "Assinado por {nome} no celular, em {em}.\nRegistro: {}",
                l.paciente_resumo.as_deref().unwrap_or_default()
            ),
        });
    }
    let b = if l.situacao == "rascunho" {
        partes.casa.rascunho(peca).await?
    } else {
        partes.casa.imprime(peca).await?
    };
    Ok(papeis::resposta(b, &l.titulo))
}

#[derive(Deserialize)]
pub struct Cancelamento {
    versao: i32,
    pin: String,
    motivo: String,
}

/// Vale também para o que o paciente já assinou: o texto e a assinatura ficam, e o motivo aparece junto.
pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Cancelamento>,
) -> Resposta<Json<Documento>> {
    s.exige(Permissao::VerDocumentos)?;
    let motivo = texto::motivo(&e.motivo)?;
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    let l = busca(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    pode_mudar(&s, &l)?;
    match l.situacao.as_str() {
        "rascunho" => return Err(Erro::conflito("rascunho", "Este ainda é rascunho. Pode apagar.")),
        "cancelado" => return Err(Erro::conflito("cancelado", "Este documento já foi cancelado.")),
        _ => {}
    }
    // O motivo fica no documento, não no histórico geral: pode ter dado de saúde. O link para de abrir.
    let l = sqlx::query_as::<_, Linha>(concat!(
        "with d as ( \
             update documentos set situacao = 'cancelado', cancelado_em = now(), cancelado_por = $4, \
                 cancelado_motivo = $5, versao = versao + 1 \
             where id = $2 and versao = $6 and situacao not in ('rascunho', 'cancelado') returning *), \
         fecha as ( \
             update links l set encerrado_em = now() from d \
             where l.assunto = 'documento' and l.assunto_id = d.id and l.encerrado_em is null), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $3, $4, 'cancelou_documento', 'documento', d.id from d) \
         select ",
        colunas!(),
        "from d"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(novo_id())
    .bind(s.usuario)
    .bind(motivo)
    .bind(e.versao)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    papeis::cancela(&mut tx, "documento", id).await?;
    tx.commit().await?;
    Ok(Json(l.into()))
}
