//! Arquivos do paciente. Exame, laudo e foto são prontuário: só abre quem atende. Documento é papel de balcão.
//! Quem recebe o papel na recepção pode enviar um exame, mas não abrir depois.

use axum::{
    Json,
    body::Body,
    extract::{Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt as _, stream};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    areas::{self, DeOutra},
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{
    comum::{Dia, Hora, Mudanca, motivo, registra, traduz},
    guarda::{self, PEDACO},
};

const TAMANHO_MAX: usize = 15 << 20;
const PAGINA: i64 = 50;
const SERIES: &str = "fotos_comparadas";
/// Envios ao mesmo tempo em cada servidor. Cada um guarda no máximo um pedaço na memória.
static ENVIANDO: Semaphore = Semaphore::const_new(16);

fn do_prontuario(tipo: &str) -> bool {
    tipo != "documento"
}

fn abre(s: &Sessao, tipo: &str) -> bool {
    s.permissoes.tem(if do_prontuario(tipo) { Permissao::VerProntuario } else { Permissao::VerFichaPaciente })
}

fn envia_(s: &Sessao, tipo: &str) -> bool {
    use Permissao as P;
    let quem: &[P] = if do_prontuario(tipo) {
        &[P::EditarProntuario, P::VerProntuario, P::EditarPaciente]
    } else {
        &[P::EditarPaciente]
    };
    quem.iter().any(|p| s.permissoes.tem(*p))
}

/// Mudar, excluir e trazer de volta: quem escreve no prontuário, ou quem enviou e pode ver.
fn mexe(s: &Sessao, a: &Anexo) -> bool {
    if do_prontuario(&a.tipo) {
        s.permissoes.tem(Permissao::EditarProntuario)
            || (a.enviado_por == s.usuario && s.permissoes.tem(Permissao::VerProntuario))
    } else {
        s.permissoes.tem(Permissao::EditarPaciente)
    }
}

/// Excluir e trazer de volta: além de quem mexe, quem acabou de enviar. A recepção manda o exame no paciente errado,
/// não pode abrir, e mesmo assim precisa conseguir tirar na hora.
fn tira(s: &Sessao, a: &Anexo) -> bool {
    (abre(s, &a.tipo) && mexe(s, a)) || (a.recente && a.enviado_por == s.usuario && envia_(s, &a.tipo))
}

fn tipo_certo(t: &str) -> Resposta<()> {
    if ["exame", "laudo", "foto", "documento"].contains(&t) {
        Ok(())
    } else {
        Err(Erro::invalido("tipo_desconhecido", "Escolha exame, laudo, foto ou documento."))
    }
}

fn titulo_certo(t: &str) -> Resposta<String> {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().filter(|c| !c.is_control()).collect();
    if (1..=160).contains(&t.chars().count()) {
        Ok(t)
    } else {
        Err(Erro::invalido("falta_titulo", "Dê um nome para o arquivo, com até 160 letras."))
    }
}

/// "Rosto de frente", "Unha do hálux". Só foto.
fn serie_certa(serie: Option<&str>, tipo: &str) -> Resposta<Option<String>> {
    let t = serie.map(|t| t.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    let Some(t) = t else { return Ok(None) };
    if tipo != "foto" {
        return Err(Erro::invalido(
            "serie_so_de_foto",
            "Só foto entra em série. Mude o tipo do arquivo antes.",
        ));
    }
    if !(2..=60).contains(&t.chars().count()) || t.chars().any(char::is_control) {
        return Err(Erro::invalido("serie_invalida", "Dê um nome curto para a série, de 2 a 60 letras."));
    }
    Ok(Some(t))
}

/// Pelo começo do conteúdo. O nome e o tipo que o navegador diz não contam: qualquer um escreve o que quiser neles.
pub fn formato(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"%PDF-") {
        Some("pdf")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Anexo {
    id: Uuid,
    paciente_id: Uuid,
    tipo: String,
    titulo: String,
    feito_em: Option<Dia>,
    /// A foto que se compara com as outras do mesmo nome.
    serie: Option<String>,
    atendimento_id: Option<Uuid>,
    situacao: String,
    formato: Option<String>,
    tamanho: Option<i32>,
    #[serde(skip)]
    pedacos: Option<i32>,
    #[serde(skip)]
    onde: String,
    enviado_por: Uuid,
    enviado_por_nome: String,
    enviado_em: Hora,
    /// Ainda nos 15 minutos em que quem enviou errado pode tirar.
    #[serde(skip)]
    recente: bool,
    excluido_em: Option<Hora>,
    excluido_motivo: Option<String>,
    versao: i32,
}

macro_rules! colunas {
    () => {
        "select a.id, a.paciente_id, a.tipo, a.titulo, a.feito_em, a.serie, a.atendimento_id, a.situacao, a.formato, a.tamanho, a.pedacos, a.onde, a.enviado_por, \
         u.nome as enviado_por_nome, a.enviado_em, a.enviado_em > now() - interval '15 minutes' as recente, a.excluido_em, a.excluido_motivo, a.versao \
         from anexos a join usuarios u on u.clinica_id = a.clinica_id and u.id = a.enviado_por "
    };
}

/// Exame, laudo e foto de outra profissão não aparecem para quem atende na sua. Papel de balcão é de todos, e o arquivo que
/// veio de outro sistema também: quem trouxe só apertou o botão. Os parâmetros são as contas e os profissionais de outra.
macro_rules! da_profissao {
    ($contas:literal, $gente:literal) => {
        concat!(
            "(a.tipo = 'documento' or ((a.enviado_por = any(",
            $contas,
            ") or exists (select from atendimentos t where t.id = a.atendimento_id and t.profissional_id = any(",
            $gente,
            "))) is not true) or (a.atendimento_id is null and exists (select from importacoes m join importacao_linhas l \
                 on l.clinica_id = m.clinica_id and l.importacao_id = m.id where m.tipo = 'arquivos' and l.alvo_id = a.id)))"
        )
    };
}
pub(crate) use da_profissao;

async fn pega(tx: &mut Tx, id: Uuid, outra: &DeOutra) -> Resposta<Option<Anexo>> {
    Ok(sqlx::query_as(concat!(
        colunas!(),
        "where a.id = $1 and a.situacao <> 'subindo' and ",
        da_profissao!("$2", "$3")
    ))
    .bind(id)
    .bind(&outra.usuarios)
    .bind(&outra.profissionais)
    .fetch_optional(&mut **tx)
    .await?)
}

#[derive(Deserialize)]
pub struct Envio {
    id: Option<Uuid>,
    tipo: String,
    titulo: String,
    feito_em: Option<Dia>,
    serie: Option<String>,
    atendimento_id: Option<Uuid>,
}

pub async fn envia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Query(e): Query<Envio>,
    corpo: Body,
) -> Resposta<(StatusCode, Json<Anexo>)> {
    tipo_certo(&e.tipo)?;
    if !envia_(&s, &e.tipo) {
        return Err(Erro::SemAcesso);
    }
    let titulo = titulo_certo(&e.titulo)?;
    if e.serie.is_some() {
        app.exige_modulo(&s, SERIES).await?;
    }
    let serie = serie_certa(e.serie.as_deref(), &e.tipo)?;
    let id = e.id.unwrap_or_else(novo_id);
    let _vaga = ENVIANDO.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;

    let mut partes = Partes { de: corpo.into_data_stream(), sobra: vec![], total: 0 };
    let primeiro = partes.proxima().await?.unwrap_or_default();
    let formato = formato(&primeiro).ok_or_else(|| {
        Erro::invalido(
            "arquivo_nao_serve",
            "Este arquivo não é PDF, JPG, PNG nem WebP. Salve em um deles e envie de novo.",
        )
    })?;

    let mut tx = app.tx(&s).await?;
    sqlx::query("select tira_envios_pela_metade($1)").bind(id).execute(&mut *tx).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    if e.atendimento_id.is_some() {
        sqlx::query(
            "select 1 from atendimentos where id = $1 and paciente_id = $2 and (profissional_id = any($3)) is not true",
        )
            .bind(e.atendimento_id)
            .bind(paciente)
            .bind(&outra.profissionais)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    }
    let nova = sqlx::query(
        "insert into anexos (clinica_id, id, paciente_id, tipo, titulo, feito_em, enviado_por, serie, atendimento_id) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) on conflict (clinica_id, id) do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(&e.tipo)
    .bind(titulo)
    .bind(e.feito_em)
    .bind(s.usuario)
    .bind(serie)
    .bind(e.atendimento_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    if nova.rows_affected() == 0 {
        // Chegou inteiro da outra vez, e a resposta se perdeu.
        let a = pega(&mut tx, id, &outra).await?.filter(|a| a.paciente_id == paciente && a.tipo == e.tipo);
        return a
            .map(|a| (StatusCode::CREATED, Json(a)))
            .ok_or_else(|| Erro::conflito("id_repetido", "Este envio já foi usado para outro arquivo."));
    }
    tx.commit().await?;

    let (mut conta, mut n, mut parte) = (Sha256::new(), 0, Some(primeiro));
    while let Some(p) = parte {
        conta.update(&p);
        guarda::poe(&app, s.clinica.id, id, n, &p).await?;
        n += 1;
        parte = partes.proxima().await?;
    }
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "update anexos set situacao = 'pronto', formato = $2, tamanho = $3, pedacos = $4, sha256 = $5 where id = $1",
    )
    .bind(id)
    .bind(formato)
    .bind(i32::try_from(partes.total).unwrap_or(i32::MAX))
    .bind(n)
    .bind(conta.finalize().as_slice())
    .execute(&mut *tx)
    .await?;
    let a = pega(&mut tx, id, &outra).await?.ok_or(Erro::NaoEncontrado)?;
    let detalhe = json!({ "arquivo": id, "tipo": a.tipo, "tamanho": a.tamanho });
    let m = Mudanca {
        acao: "enviou_arquivo",
        alvo: "paciente",
        id: a.paciente_id,
        detalhe,
        avisa: Some(("anexo", a.versao)),
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(a)))
}

/// Junta o que chega da rede em pedaços do mesmo tamanho, e para no teto.
struct Partes {
    de: axum::body::BodyDataStream,
    sobra: Vec<u8>,
    total: usize,
}

impl Partes {
    async fn proxima(&mut self) -> Resposta<Option<Vec<u8>>> {
        while self.sobra.len() < PEDACO {
            let Some(b) = self.de.next().await else { break };
            let b =
                b.map_err(|_| Erro::invalido("envio_cortado", "O envio parou no meio. Tente de novo."))?;
            self.total += b.len();
            if self.total > TAMANHO_MAX {
                return Err(Erro::invalido("arquivo_grande", "O arquivo passa de 15 MB."));
            }
            self.sobra.extend_from_slice(&b);
        }
        if self.sobra.is_empty() {
            return Ok(None);
        }
        let resto = self.sobra.split_off(self.sobra.len().min(PEDACO));
        Ok(Some(std::mem::replace(&mut self.sobra, resto)))
    }
}

#[derive(Deserialize)]
pub struct Filtro {
    cursor: Option<Uuid>,
    /// Mostra também os excluídos, para trazer de volta.
    #[serde(default)]
    excluidos: bool,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let mut l: Vec<Anexo> = sqlx::query_as(concat!(
        colunas!(),
        "where a.paciente_id = $1 and (a.situacao = 'pronto' or (a.situacao = 'excluido' and $2)) and (a.tipo = 'documento' or $3) \
           and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) \
           and ($4::uuid is null or (a.enviado_em, a.id) < (select x.enviado_em, x.id from anexos x where x.id = $4)) and ",
        da_profissao!("$6", "$7"),
        " order by a.enviado_em desc, a.id desc limit $5"
    ))
    .bind(paciente)
    .bind(f.excluidos)
    .bind(s.permissoes.tem(Permissao::VerProntuario))
    .bind(f.cursor)
    .bind(PAGINA + 1)
    .bind(outra.usuarios)
    .bind(outra.profissionais)
    .fetch_all(&mut *tx)
    .await?;
    if l.is_empty() {
        let ha = sqlx::query("select 1 from pacientes where id = $1").bind(paciente).fetch_optional(&mut *tx);
        ha.await?.ok_or(Erro::NaoEncontrado)?;
    }
    tx.commit().await?;
    let mais = l.len() as i64 > PAGINA;
    if mais {
        l.pop();
    }
    let cursor = l.last().filter(|_| mais).map(|a| a.id);
    Ok(Json(json!({ "itens": l, "cursor": cursor })))
}

/// As fotos do mesmo lugar, da mais antiga para a mais nova. "Rosto de frente" e "rosto de frente" são a mesma série, e
/// o nome que vale é o da foto mais nova.
pub async fn series(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, SERIES).await?;
    let mut tx = app.tx(&s).await?;
    sqlx::query("select anota_leitura($2, p.id) from pacientes p where p.id = $1")
        .bind(paciente)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let itens: Vec<Value> = sqlx::query_scalar(concat!(
        "with f as (select a.id, a.serie, a.titulo, a.atendimento_id, a.enviado_em, \
                 coalesce(a.feito_em, (a.enviado_em at time zone $2)::date) as dia \
             from anexos a where a.paciente_id = $1 and a.serie is not null and a.situacao = 'pronto' \
                 and not exists (select from atendimentos t where t.clinica_id = a.clinica_id and t.id = a.atendimento_id and t.enganado_em is not null) and ",
        da_profissao!("$3", "$4"),
        " order by a.enviado_em desc, a.id desc limit 1000) \
         select jsonb_build_object('serie', (array_agg(serie order by enviado_em desc, id desc))[1], \
             'fotos', jsonb_agg(jsonb_build_object('anexo_id', id, 'feito_em', dia, 'titulo', titulo, \
                 'atendimento_id', atendimento_id) order by dia, enviado_em, id)) \
         from f group by sem_acento(serie) order by max(enviado_em) desc",
    ))
    .bind(paciente)
    .bind(&s.clinica.fuso)
    .bind(outra.usuarios)
    .bind(outra.profissionais)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

/// O nome no computador de quem baixa. Só o que cabe num cabeçalho sai cru.
fn nome_do_arquivo(titulo: &str, formato: &str) -> String {
    use std::fmt::Write as _;
    let mut s = String::from("attachment; filename=\"arquivo.");
    s.push_str(formato);
    s.push_str("\"; filename*=UTF-8''");
    for b in titulo.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') {
            s.push(char::from(b));
        } else {
            let _ = write!(s, "%{b:02X}");
        }
    }
    s.push('.');
    s.push_str(formato);
    s
}

pub async fn baixa(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    let mut tx = app.tx(&s).await?;
    // Quem não pode ver recebe a mesma resposta de arquivo que não existe.
    let outra = areas::de_outra(&mut tx, &s).await?;
    let a = pega(&mut tx, id, &outra).await?.filter(|a| abre(&s, &a.tipo)).ok_or(Erro::NaoEncontrado)?;
    if a.situacao != "pronto" {
        return Err(Erro::NaoEncontrado);
    }
    if do_prontuario(&a.tipo) {
        sqlx::query("select anota_leitura($1, $2)")
            .bind(s.usuario)
            .bind(a.paciente_id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let formato = a.formato.as_deref().unwrap_or("");
    let tipo = match formato {
        "pdf" => "application/pdf",
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        _ => return Err(Erro::Interno("formato".into())),
    };
    let nome = HeaderValue::from_str(&nome_do_arquivo(&a.titulo, formato))
        .map_err(|_| Erro::Interno("nome do arquivo".into()))?;
    let (clinica, quantos, onde) = (s.clinica.id, a.pedacos.unwrap_or(0), a.onde);
    // Um pedaço por vez: quem baixa devagar não segura conexão nem memória. O `fuse` é porque a compressão lê de novo
    // depois do fim.
    let pedacos = stream::unfold(0, move |n| {
        let (app, onde) = (app.clone(), onde.clone());
        async move {
            (n < quantos).then_some(())?;
            let r = guarda::le(&app, clinica, id, &onde, n).await;
            // No erro a conexão cai, e o navegador sabe que o arquivo veio pela metade.
            let fim = if r.is_ok() { n + 1 } else { quantos };
            Some((r.map_err(|_| std::io::Error::other("arquivo")), fim))
        }
    });
    let corpo = Body::from_stream(pedacos.fuse());
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(tipo)),
            (header::CONTENT_LENGTH, HeaderValue::from(a.tamanho.unwrap_or(0))),
            // Nunca abre como página: baixa. Se alguém abrir assim mesmo, nada dentro dele roda.
            (header::CONTENT_DISPOSITION, nome),
            (header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; sandbox")),
            (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        ],
        corpo,
    )
        .into_response())
}

/// Confere, com a linha presa, quem pode mexer e a versão.
async fn para_mexer(
    tx: &mut Tx,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    pode: fn(&Sessao, &Anexo) -> bool,
) -> Resposta<Anexo> {
    sqlx::query("select 1 from anexos where id = $1 for update").bind(id).execute(&mut **tx).await?;
    let outra = areas::de_outra(tx, s).await?;
    let a = pega(tx, id, &outra).await?.ok_or(Erro::NaoEncontrado)?;
    if !pode(s, &a) {
        // Quem não pode abrir recebe a mesma resposta de arquivo que não existe.
        return Err(if abre(s, &a.tipo) { Erro::SemAcesso } else { Erro::NaoEncontrado });
    }
    if a.versao == versao { Ok(a) } else { Err(Erro::VersaoAntiga) }
}

/// `null` tira da série, e não vir deixa como está.
#[allow(clippy::option_option)]
fn veio<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(d).map(Some)
}

#[derive(Deserialize)]
#[allow(clippy::option_option)]
pub struct Mudar {
    versao: i32,
    tipo: Option<String>,
    titulo: Option<String>,
    feito_em: Option<Dia>,
    #[serde(default, deserialize_with = "veio")]
    serie: Option<Option<String>>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Anexo>> {
    let titulo = m.titulo.as_deref().map(titulo_certo).transpose()?;
    if m.serie.as_ref().is_some_and(Option::is_some) {
        app.exige_modulo(&s, SERIES).await?;
    }
    let mut tx = app.tx(&s).await?;
    let a = para_mexer(&mut tx, &s, id, m.versao, |s, a| abre(s, &a.tipo) && mexe(s, a)).await?;
    if a.situacao != "pronto" {
        return Err(Erro::conflito("arquivo_excluido", "Traga o arquivo de volta antes de mudar."));
    }
    if let Some(t) = &m.tipo {
        tipo_certo(t)?;
        // Tirar do prontuário deixa a recepção ver: só quem escreve no prontuário decide isso.
        if do_prontuario(t) != do_prontuario(&a.tipo) {
            s.exige(Permissao::EditarProntuario)?;
        }
    }
    // A foto que vira exame ou papel sai da série dela.
    let tipo = m.tipo.as_deref().unwrap_or(&a.tipo);
    let serie = match &m.serie {
        Some(t) => serie_certa(t.as_deref(), tipo)?,
        None => a.serie.clone().filter(|_| tipo == "foto"),
    };
    sqlx::query(
        "update anexos set tipo = coalesce($2, tipo), titulo = coalesce($3, titulo), feito_em = coalesce($4, feito_em), \
           serie = $5, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(&m.tipo)
    .bind(titulo)
    .bind(m.feito_em)
    .bind(serie)
    .execute(&mut *tx)
    .await?;
    let novo = pega(&mut tx, id, &DeOutra::default()).await?.ok_or(Erro::NaoEncontrado)?;
    let detalhe = json!({ "arquivo": id, "tipo": { "de": a.tipo, "para": novo.tipo } });
    fecha(tx, &s, "mudou_arquivo", detalhe, novo).await
}

async fn fecha(
    mut tx: Tx,
    s: &Sessao,
    acao: &'static str,
    detalhe: Value,
    a: Anexo,
) -> Resposta<Json<Anexo>> {
    let avisa = Some(("anexo", a.versao));
    registra(&mut tx, s, Mudanca { acao, alvo: "paciente", id: a.paciente_id, detalhe, avisa }).await?;
    tx.commit().await?;
    Ok(Json(a))
}

#[derive(Deserialize)]
pub struct Excluir {
    versao: i32,
    motivo: String,
}

/// Prontuário não se apaga: some da lista, com quem, quando e por quê, e volta com um toque.
pub async fn exclui(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Excluir>,
) -> Resposta<Json<Anexo>> {
    let motivo = motivo(&e.motivo)?;
    let mut tx = app.tx(&s).await?;
    let a = para_mexer(&mut tx, &s, id, e.versao, tira).await?;
    if a.situacao != "pronto" {
        return Err(Erro::conflito("arquivo_excluido", "Este arquivo já foi excluído."));
    }
    sqlx::query(
        "update anexos set situacao = 'excluido', excluido_em = now(), excluido_por = $2, excluido_motivo = $3, \
           versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(s.usuario)
    .bind(&motivo)
    .execute(&mut *tx)
    .await?;
    let a = pega(&mut tx, id, &DeOutra::default()).await?.ok_or(Erro::NaoEncontrado)?;
    fecha(tx, &s, "excluiu_arquivo", json!({ "arquivo": id, "motivo": motivo }), a).await
}

#[derive(Deserialize)]
pub struct Voltar {
    versao: i32,
}

pub async fn volta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Voltar>,
) -> Resposta<Json<Anexo>> {
    let mut tx = app.tx(&s).await?;
    let a = para_mexer(&mut tx, &s, id, v.versao, tira).await?;
    if a.situacao != "excluido" {
        return Err(Erro::conflito("arquivo_no_lugar", "Este arquivo não está excluído."));
    }
    sqlx::query(
        "update anexos set situacao = 'pronto', excluido_em = null, excluido_por = null, excluido_motivo = null, \
           versao = versao + 1 where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let a = pega(&mut tx, id, &DeOutra::default()).await?.ok_or(Erro::NaoEncontrado)?;
    fecha(tx, &s, "trouxe_arquivo", json!({ "arquivo": id }), a).await
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formato_pelo_conteudo() {
        assert_eq!(formato(b"%PDF-1.7\n"), Some("pdf"));
        assert_eq!(formato(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(formato(b"\x89PNG\r\n\x1a\n.."), Some("png"));
        assert_eq!(formato(b"RIFF\x10\0\0\0WEBPVP8 "), Some("webp"));
        for ruim in [&b"<html>"[..], b"", b"GIF89a", b"RIFF\x10\0\0\0WAVE", b"MZ", b"<svg", b" %PDF-"] {
            assert_eq!(formato(ruim), None);
        }
    }

    #[test]
    fn nome_nao_escapa_do_cabecalho() {
        let n = nome_do_arquivo("Raio X \"mão\"\r\nx: y", "pdf");
        assert_eq!(
            n,
            "attachment; filename=\"arquivo.pdf\"; filename*=UTF-8''Raio%20X%20%22m%C3%A3o%22%0D%0Ax%3A%20y.pdf"
        );
    }
}
