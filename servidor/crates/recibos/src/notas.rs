//! Nota de serviço: rascunho, fila, emitida ou recusada, cancelada ou trocada por outra. Quem emite e cancela é o governo;
//! aqui se monta, se guarda e se anota o que ele respondeu. Recusada volta para a mão com o motivo dele, e sai de novo
//! com o mesmo número.

use std::time::Duration;

use assinatura::{Casa, certificados::da_empresa};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    registros::{cnpj_certo, cpf_certo, so_letras},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, types::Json as NoBanco};
use uuid::Uuid;

use crate::{
    Porta, assina, config,
    dps::{self, Endereco, Tomador, latim},
    emissor::{Falha, Volta},
    fila, recebe,
    recibos::{gente, pagos, so_entrada},
    tipos::{Dia, Hora, Lista, com_pin, de_quem, exige, motivo, registra, texto, traduz},
};

const PAGINA: u8 = 50;
/// O governo costuma responder em um ou dois segundos. Passou disto, a tela segue e o aviso ao vivo conta o resto.
const ESPERA: Duration = Duration::from_secs(6);

#[derive(Serialize, FromRow)]
pub struct Nota {
    id: Uuid,
    situacao: String,
    ambiente: Option<i16>,
    serie: Option<i32>,
    numero: Option<i64>,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    tomador: NoBanco<Tomador>,
    valor: i64,
    competencia: Dia,
    descricao: String,
    substitui: Option<Uuid>,
    substitui_codigo: Option<String>,
    substituida_por: Option<Uuid>,
    chave: Option<String>,
    numero_nfse: Option<String>,
    emitida_em: Option<Hora>,
    recusa_codigo: Option<String>,
    recusa_texto: Option<String>,
    cancelada_em: Option<Hora>,
    cancelada_motivo: Option<String>,
    /// Já foi mandada, e a resposta ainda não veio: não dá para tirar da fila.
    saindo: bool,
    criada_em: Hora,
    lancamentos: Vec<Uuid>,
    /// `clinica`, `fora` (na casa da pessoa, na mesma cidade) ou `distancia`.
    onde: String,
    /// A empresa que paga retém o ISS.
    iss_retido: bool,
    /// O que o arquivo diz de imposto. Só na nota aberta, e só depois que ela saiu da mão.
    imposto: Option<NoBanco<serde_json::Value>>,
    versao: i32,
}

macro_rules! colunas {
    () => {
        colunas!("null::jsonb")
    };
    ($imposto:literal) => {
        concat!(
        "select n.id, n.situacao, n.ambiente, n.serie, n.numero, n.paciente_id, coalesce(p.nome_social, p.nome) as paciente, \
            n.tomador, n.valor, n.competencia, n.descricao, n.substitui, n.substitui_codigo, \
            (select x.id from notas x where x.substitui = n.id and x.situacao <> 'cancelada' limit 1) as substituida_por, \
            n.chave, n.numero_nfse, n.emitida_em, n.recusa_codigo, n.recusa_texto, n.cancelada_em, n.cancelada_motivo, \
            n.incerta as saindo, n.criada_em, \
            array(select l.lancamento_id from nota_lancamentos l where l.nota_id = n.id order by l.lancamento_id) as lancamentos, \
            n.onde, n.iss_retido, ",
            $imposto,
            " as imposto, n.versao from notas n left join pacientes p on p.id = n.paciente_id "
        )
    };
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    paciente_id: Option<Uuid>,
    lancamento_id: Option<Uuid>,
    cursor: Option<Uuid>,
}

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(f): Busca<Filtro>,
) -> Resposta<Json<Lista<Nota>>> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Nota> = sqlx::query_as(concat!(
        colunas!(),
        "where ($1::text is null or n.situacao = $1) and ($2::uuid is null or n.paciente_id = $2) \
           and ($3::uuid is null or n.id in (select x.nota_id from nota_lancamentos x where x.lancamento_id = $3)) \
           and ($4::uuid is null or n.id < $4) order by n.id desc limit $5"
    ))
    .bind(f.situacao)
    .bind(f.paciente_id)
    .bind(f.lancamento_id)
    .bind(f.cursor)
    .bind(i64::from(PAGINA) + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |i| i.id)))
}

#[derive(Deserialize)]
pub struct Periodo {
    de: Dia,
    ate: Dia,
}

/// Nota é só do dinheiro que entrou na empresa que emite. O do CPF se declara no Receita Saúde, com recibo.
async fn entrou_na_empresa(tx: &mut Tx, pagos: &[(Uuid, i64)]) -> Resposta<()> {
    let cnpj: Option<String> = sqlx::query_scalar("select cnpj from clinicas where id = clinica_atual()")
        .fetch_one(&mut **tx)
        .await?;
    let partes = recebe::de(tx, pagos).await?;
    if partes.iter().any(|p| p.cnpj.is_none()) {
        return Err(Erro::conflito(
            "entrou_no_cpf",
            "Este dinheiro entrou no CPF de quem atendeu, e nota fiscal é só do que entrou no CNPJ. Faça o recibo.",
        ));
    }
    if partes.iter().any(|p| p.cnpj != cnpj) {
        return Err(Erro::conflito(
            "entrou_em_outro_cnpj",
            "Este dinheiro entrou num CNPJ que a clínica não usa mais. A nota dele sai por aquela empresa.",
        ));
    }
    Ok(())
}

/// Pagamento que entrou na empresa e ainda não tem nota. As partes de um mesmo pagamento vêm somadas.
#[derive(Serialize, FromRow)]
pub struct PorFazer {
    id: Uuid,
    dia: Dia,
    descricao: String,
    valor: i64,
    paciente_id: Option<Uuid>,
    paciente: Option<String>,
    /// Quem paga, pelo cadastro: o paciente, o responsável quando ele é menor, ou o tutor do animal.
    pagador: Option<String>,
    falta_cpf: bool,
}

/// O que falta fazer, e quantos pagamentos do período são do CPF de quem atendeu: nesses, o papel é o recibo.
#[derive(Serialize)]
pub struct Faltam {
    itens: Vec<PorFazer>,
    no_cpf: i64,
}

/// `GET /notas/por-fazer?de=2026-12-01&ate=2026-12-31`: até 500, do mais novo ao mais antigo.
pub async fn por_fazer(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(p): Busca<Periodo>,
) -> Resposta<Json<Faltam>> {
    s.exige(Permissao::VerFinanceiro)?;
    if p.ate < p.de || (p.ate.0 - p.de.0).whole_days() > 366 {
        return Err(Erro::invalido("periodo_invalido", "Escolha até um ano."));
    }
    let mut tx = app.tx(&s).await?;
    let itens = sqlx::query_as(
        "with pagos as materialized (select l.id, coalesce(l.parte_de, l.id) as raiz, l.dia, l.descricao, l.paciente_id, \
                 (l.valor - (select coalesce(sum(d.valor), 0)::bigint from lancamentos d where d.estorno_de = l.id \
                             and d.situacao <> 'cancelado')) as valor \
             from lancamentos l \
             where l.dia between $1 and $2 and l.tipo = 'entrada' and l.situacao = 'confirmado' \
               and l.convenio_id is null and l.forma <> 'convenio' and not ja_veio_pago(l) \
               and not exists (select 1 from nota_lancamentos n where n.lancamento_id = l.id and n.vale)), \
         l as (select l.raiz as id, max(l.dia) as dia, min(l.descricao) as descricao, sum(l.valor)::bigint as valor, \
                 (array_agg(l.paciente_id))[1] as paciente_id \
             from (select array_agg(id) as ids, array_agg(valor) as valores from pagos) x \
             cross join lateral quem_recebeu(x.ids, x.valores) q join pagos l on l.id = q.lancamento_id \
             where q.cnpj = (select k.cnpj from clinicas k where k.id = clinica_atual()) group by 1) \
         select l.id, l.dia, l.descricao, l.valor, l.paciente_id, coalesce(p.nome_social, p.nome) as paciente, \
             case when t.id is not null then t.nome when m.sim then f.responsavel_nome else p.nome end as pagador, \
             case when t.id is not null then t.cpf when m.sim then f.responsavel_cpf else p.cpf end is null as falta_cpf \
         from l left join pacientes p on p.id = l.paciente_id left join pacientes_ficha f on f.paciente_id = p.id \
         left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id \
         cross join lateral (select coalesce(p.nascimento > (now() at time zone $3)::date - interval '18 years', false) \
                                    and f.responsavel_nome is not null as sim) m \
         where l.valor > 0 order by l.dia desc, l.id desc limit 500",
    )
    .bind(p.de)
    .bind(p.ate)
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    let no_cpf = sqlx::query_scalar(
        "select count(distinct coalesce(l.parte_de, l.id)) from ( \
             select array_agg(l.id) as ids, array_agg(l.valor) as valores from lancamentos l \
             where l.dia between $1 and $2 and l.tipo = 'entrada' and l.situacao = 'confirmado' and l.paciente_id is not null \
               and l.convenio_id is null and l.forma <> 'convenio' and not ja_veio_pago(l)) x \
           cross join lateral quem_recebeu(x.ids, x.valores) q join lancamentos l on l.id = q.lancamento_id where q.cnpj is null",
    )
    .bind(p.de)
    .bind(p.ate)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(Faltam { itens, no_cpf }))
}

async fn busca(tx: &mut Tx, id: Uuid) -> Resposta<Nota> {
    sqlx::query_as(concat!(
        colunas!(
            "case when n.situacao not in ('rascunho','recusada') then (select imposto_da_nota(a.xml) from nota_arquivos a \
                where a.nota_id = n.id and a.tipo in ('nfse','dps') order by a.tipo = 'dps' limit 1) end"
        ),
        "where n.id = $1"
    ))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Erro::NaoEncontrado)
}

async fn olha(app: &App, s: &Sessao, id: Uuid) -> Resposta<Nota> {
    let mut tx = app.tx(s).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok(n)
}

pub async fn um(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Nota>> {
    s.exige(Permissao::VerFinanceiro)?;
    olha(&app, &s, id).await.map(Json)
}

/// Quem mexe em nota. O módulo desligado não esconde as que já saíram, só não deixa fazer outra.
async fn entra(app: &App, s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(s, "nota_fiscal").await
}

fn confere_tomador(t: Tomador) -> Resposta<Tomador> {
    let documento = so_letras(&t.documento).to_uppercase();
    if !cpf_certo(&documento) && !cnpj_certo(&documento) {
        return Err(Erro::invalido("documento_invalido", "Confira o CPF ou o CNPJ de quem recebe a nota."));
    }
    let nome = exige(Some(latim(&t.nome)), 3, 160, "Quem recebe a nota")?;
    let endereco = match t.endereco {
        Some(e) => {
            let e = Endereco {
                ibge: so_letras(&e.ibge),
                cep: so_letras(&e.cep),
                rua: exige(Some(latim(&e.rua)), 2, 160, "Rua")?,
                numero: exige(Some(latim(&e.numero)), 1, 20, "Número")?,
                complemento: texto(e.complemento.as_deref().map(latim), 80, "Complemento")?,
                bairro: exige(Some(latim(&e.bairro)), 2, 60, "Bairro")?,
            };
            let numeros = |t: &str, n: usize| t.len() == n && t.bytes().all(|b| b.is_ascii_digit());
            if !numeros(&e.ibge, 7) || !numeros(&e.cep, 8) {
                return Err(Erro::invalido("endereco_invalido", "Confira a cidade e o CEP."));
            }
            Some(e)
        }
        None if documento.len() == 14 => {
            return Err(Erro::invalido("falta_endereco", "Nota para empresa pede o endereço dela."));
        }
        None => None,
    };
    let telefone = t.telefone.map(|t| so_letras(&t)).filter(|t| !t.is_empty());
    if telefone
        .as_ref()
        .is_some_and(|t| !(8..=20).contains(&t.len()) || !t.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(Erro::invalido("telefone_invalido", "Confira o telefone, com DDD."));
    }
    let email = texto(t.email, 80, "E-mail")?;
    if email.as_ref().is_some_and(|e| !e.is_ascii() || !e.contains('@') || e.contains(char::is_whitespace)) {
        return Err(Erro::invalido("email_invalido", "Confira o e-mail."));
    }
    Ok(Tomador { nome, documento, email, telefone, endereco })
}

/// Quem pagou, pelo cadastro. O endereço só vai inteiro: pela metade, o governo recusa.
async fn tomador_do_cadastro(tx: &mut Tx, s: &Sessao, paciente: Option<Uuid>) -> Resposta<Tomador> {
    let p = paciente.ok_or_else(|| Erro::invalido("falta_tomador", "Diga para quem é a nota."))?;
    let g = gente(tx, s, p).await?;
    let (nome, cpf) = g.paga();
    let documento = cpf.ok_or_else(|| {
        Erro::invalido(
            "falta_cpf",
            "Falta o CPF de quem pagou. Complete o cadastro, ou diga para quem é a nota.",
        )
    })?;
    let endereco: Option<NoBanco<Endereco>> = if nome == g.nome {
        sqlx::query_scalar(
            "select jsonb_build_object('ibge', ibge, 'cep', cep, 'rua', rua, 'numero', numero, 'complemento', complemento, \
                 'bairro', bairro) from pacientes_ficha \
             where paciente_id = $1 and num_nulls(ibge, cep, rua, numero, bairro) = 0",
        )
        .bind(p)
        .fetch_optional(&mut **tx)
        .await?
    } else {
        None
    };
    confere_tomador(Tomador { nome, documento, endereco: endereco.map(|e| e.0), ..Default::default() })
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    lancamentos: Vec<Uuid>,
    /// Sem isto, é quem pagou, pelo cadastro.
    tomador: Option<Tomador>,
    descricao: Option<String>,
    competencia: Option<Dia>,
    onde: Option<String>,
    /// Sem isto, empresa segue o que a configuração diz.
    iss_retido: Option<bool>,
}

fn confere_onde(o: Option<&str>) -> Resposta<()> {
    if o.is_none_or(|o| matches!(o, "clinica" | "fora" | "distancia")) {
        Ok(())
    } else {
        Err(Erro::invalido("pedido_invalido", "Escolha na clínica, fora dela ou à distância."))
    }
}

fn descreve(d: Option<String>) -> Resposta<Option<String>> {
    match texto(d.map(|d| latim(&d)), 2000, "Descrição")? {
        Some(d) if d.chars().count() < 3 => Err(Erro::invalido("falta_texto", "Descreva o serviço.")),
        d => Ok(d),
    }
}

pub async fn cria(State(app): State<App>, Quem(s): Quem, Corpo(n): Corpo<Nova>) -> Resposta<Response> {
    entra(&app, &s).await?;
    let descricao = descreve(n.descricao)?;
    confere_onde(n.onde.as_deref())?;
    let tomador = n.tomador.map(confere_tomador).transpose()?;
    let id = n.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    if n.id.is_some() {
        match busca(&mut tx, id).await {
            Ok(n) => {
                tx.commit().await?;
                return Ok(Json(n).into_response());
            }
            Err(Erro::NaoEncontrado) => {}
            Err(e) => return Err(e),
        }
    }
    let l = pagos(&mut tx, &n.lancamentos).await?;
    if !so_entrada(&l) {
        return Err(Erro::invalido("nao_e_recebimento", "Nota é do que a clínica recebeu."));
    }
    entrou_na_empresa(&mut tx, &l.iter().map(|x| (x.id, x.valor)).collect::<Vec<_>>()).await?;
    let tomador = match tomador {
        Some(t) => t,
        None => tomador_do_cadastro(&mut tx, &s, l[0].paciente_id).await?,
    };
    let dia = l.iter().map(|x| x.dia).max().unwrap_or(l[0].dia);
    let config = config::busca(&mut tx).await?.config;
    let empresa = tomador.documento.len() == 14;
    let retido = n.iss_retido.unwrap_or(empresa && config.as_ref().is_some_and(|c| c.iss_retido_empresa));
    let descricao = match descricao {
        Some(d) => d,
        // Diz que foi serviço de saúde, sem dizer qual: a nota corre por fora da clínica.
        None => config
            .and_then(|c| c.descricao)
            .map(|d| latim(&d))
            .filter(|d| d.len() > 2)
            .unwrap_or_else(|| "Serviços de saúde".into()),
    };
    sqlx::query(
        "insert into notas (clinica_id, id, paciente_id, tomador, valor, competencia, descricao, criada_por, onde, iss_retido) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, coalesce($9, 'clinica'), $10)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(l[0].paciente_id)
    .bind(NoBanco(&tomador))
    .bind(l.iter().map(|x| x.valor).sum::<i64>())
    .bind(n.competencia.unwrap_or(dia))
    .bind(descricao)
    .bind(s.usuario)
    .bind(n.onde)
    .bind(retido)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    sqlx::query(
        "insert into nota_lancamentos (clinica_id, nota_id, lancamento_id, valor) \
         select $1, $2, x.id, x.valor from unnest($3::uuid[], $4::bigint[]) x(id, valor)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(l.iter().map(|x| x.id).collect::<Vec<_>>())
    .bind(l.iter().map(|x| x.valor).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    registra(&mut tx, de_quem(&s), "criou", ("nota", id, 1), json!({})).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(n)).into_response())
}

#[derive(Deserialize)]
pub struct Muda {
    versao: i32,
    tomador: Option<Tomador>,
    descricao: Option<String>,
    competencia: Option<Dia>,
    onde: Option<String>,
    iss_retido: Option<bool>,
}

/// Rascunho ou recusada. O valor não muda aqui: ele é a soma dos pagamentos.
pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Muda>,
) -> Resposta<Json<Nota>> {
    entra(&app, &s).await?;
    let descricao = descreve(m.descricao)?;
    confere_onde(m.onde.as_deref())?;
    let tomador = m.tomador.map(confere_tomador).transpose()?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update notas set tomador = coalesce($3, tomador), descricao = coalesce($4, descricao), \
             competencia = coalesce($5, competencia), onde = coalesce($6, onde), \
             iss_retido = coalesce($7, iss_retido and length(coalesce($3, tomador) ->> 'documento') = 14), versao = versao + 1 \
         where id = $1 and versao = $2 and situacao in ('rascunho','recusada') returning versao",
    )
    .bind(id)
    .bind(m.versao)
    .bind(tomador.map(NoBanco))
    .bind(descricao)
    .bind(m.competencia)
    .bind(m.onde)
    .bind(m.iss_retido)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let Some(versao) = versao else { return Err(por_que(&mut tx, id, m.versao).await) };
    registra(&mut tx, de_quem(&s), "mudou", ("nota", id, versao), json!({})).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(n))
}

/// A mudança não pegou nenhuma linha: não existe, mudou antes, ou já saiu do lugar.
async fn por_que(tx: &mut Tx, id: Uuid, versao: i32) -> Erro {
    match busca(tx, id).await {
        Err(e) => e,
        Ok(n) if n.versao != versao => Erro::VersaoAntiga,
        Ok(_) => Erro::conflito("passo_invalido", "A nota já mudou de situação. Veja como ela está agora."),
    }
}

#[derive(Deserialize)]
pub struct Emitir {
    versao: i32,
    pin: Option<String>,
}

/// Dá o número, monta, assina e põe na fila. Com emissor ligado, já manda e espera um pouco pela resposta.
pub async fn emite(
    State(app): State<App>,
    Extension(porta): Extension<Porta>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Emitir>,
) -> Resposta<Json<Nota>> {
    entra(&app, &s).await?;
    let antes = olha(&app, &s, id).await?;
    if antes.versao == e.versao + 1 && matches!(&*antes.situacao, "na_fila" | "emitida") {
        return Ok(Json(antes));
    }
    com_pin(&app, &s, e.pin).await?;
    let certificado = da_empresa(&app, s.clinica.id).await?;
    if certificado.is_none() && porta.ligado() {
        return Err(Erro::conflito(
            "falta_certificado",
            "Ponha o certificado A1 da empresa antes de emitir.",
        ));
    }
    let mut tx = app.tx(&s).await?;
    let config = config::busca(&mut tx).await?;
    let clinica = config.para_a_dps()?;
    let deste: Vec<(Uuid, i64)> =
        sqlx::query_as("select lancamento_id, valor from nota_lancamentos where nota_id = $1 and vale")
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    entrou_na_empresa(&mut tx, &deste).await?;
    let declara = config.declara(antes.competencia.0, &antes.onde)?;
    if declara.as_ref().is_some_and(|d| d.indicador == "100301") && antes.tomador.endereco.is_none() {
        return Err(Erro::invalido(
            "falta_endereco",
            "Neste atendimento o imposto é da cidade de quem recebe a nota. Ponha o endereço da pessoa.",
        ));
    }
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    // Troca só o que ainda vale: a outra pode ter sido cancelada enquanto esta era rascunho.
    let troca: Option<(String, String)> = match antes.substitui {
        Some(velha) => Some(
            sqlx::query_as(
                "select chave, situacao from notas where id = $1 and situacao = 'emitida' for share",
            )
            .bind(velha)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| {
                Erro::conflito(
                    "ja_nao_vale",
                    "A nota que esta trocaria não vale mais. Descarte este rascunho.",
                )
            })?,
        ),
        None => None,
    };
    let voltou: bool = sqlx::query_scalar(
        "select count(*) > 0 and bool_and(l.valor <= (select coalesce(sum(d.valor), 0) from lancamentos d \
             where d.estorno_de = l.id and d.situacao = 'confirmado')) \
         from nota_lancamentos n join lancamentos l on l.id = n.lancamento_id where n.nota_id in ($1, $2)",
    )
    .bind(id)
    // A que entra no lugar de outra ainda usa os pagamentos da velha.
    .bind(antes.substitui.unwrap_or(id))
    .fetch_one(&mut *tx)
    .await?;
    if voltou {
        return Err(Erro::conflito(
            "ja_devolvido",
            "Este dinheiro já foi devolvido inteiro. Descarte a nota.",
        ));
    }
    let linha: Option<(i16, i32, i64, i32)> = sqlx::query_as(
        "update notas set situacao = 'na_fila', tentar_em = now(), enviando_em = null, recusa_codigo = null, recusa_texto = null, versao = versao + 1 \
         where id = $1 and versao = $2 and situacao in ('rascunho','recusada') returning ambiente, serie, numero, versao",
    )
    .bind(id)
    .bind(e.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let Some((ambiente, serie, numero, versao)) = linha else {
        return Err(por_que(&mut tx, id, e.versao).await);
    };
    if antes.competencia.0 > casa.hoje() {
        return Err(Erro::invalido("dia_invalido", "O dia do serviço não pode ser depois de hoje."));
    }
    if antes.tomador.documento == clinica.cnpj {
        return Err(Erro::invalido("nota_para_si", "A clínica não emite nota para ela mesma."));
    }
    let motivo = antes.substitui_codigo.as_deref();
    let (corpo, id_dps) = dps::monta(
        &clinica,
        &dps::Nota {
            ambiente,
            serie,
            numero,
            agora: casa.agora,
            competencia: antes.competencia.0,
            tomador: &antes.tomador,
            descricao: &antes.descricao,
            valor: antes.valor,
            iss_retido: antes.iss_retido,
            declara: declara.as_ref(),
            troca: troca.as_ref().zip(motivo).map(|((chave, _), codigo)| {
                (chave.as_str(), codigo, (codigo == "99").then_some("Correção de dados da nota"))
            }),
        },
    )?;
    let xml = dps::fecha("DPS", &corpo, assinada(&corpo, &id_dps, certificado.as_ref())?.as_deref());
    fila::guarda(&mut tx, s.clinica.id, id, "dps", &xml).await?;
    let detalhe = json!({ "serie": serie, "numero": numero, "ambiente": ambiente });
    registra(&mut tx, de_quem(&s), "enfileirou", ("nota", id, versao), detalhe).await?;
    tx.commit().await?;
    if porta.ligado() {
        let (app, clinica) = (app.clone(), s.clinica.id);
        // Solta do pedido: se a pessoa fechar a tela, a resposta do governo é anotada do mesmo jeito.
        let vai = tokio::spawn(async move { fila::manda(&app, &porta, clinica, id).await });
        if let Ok(Ok(Err(e))) = tokio::time::timeout(ESPERA, vai).await {
            tracing::warn!(erro = %e, "a nota não andou");
        }
    }
    olha(&app, &s, id).await.map(Json)
}

type Certificado = (zeroize::Zeroizing<Vec<u8>>, Vec<Vec<u8>>);

pub fn assinada(corpo: &str, id: &str, c: Option<&Certificado>) -> Resposta<Option<String>> {
    c.map(|(chave, cadeia)| {
        let folha = cadeia.first().ok_or_else(|| Erro::Interno("cadeia vazia".into()))?;
        assina::assina(corpo, id, chave, folha).map_err(|e| Erro::Interno(format!("assinatura: {e}")))
    })
    .transpose()
}

#[derive(Deserialize)]
pub struct Recolher {
    versao: i32,
}

/// Tira da fila antes de sair, e volta a ser rascunho.
pub async fn recolhe(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Recolher>,
) -> Resposta<Json<Nota>> {
    entra(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let versao: Option<i32> = sqlx::query_scalar(
        "update notas set situacao = 'rascunho', versao = versao + 1 \
         where id = $1 and versao = $2 and situacao = 'na_fila' returning versao",
    )
    .bind(id)
    .bind(r.versao)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let Some(versao) = versao else { return Err(por_que(&mut tx, id, r.versao).await) };
    registra(&mut tx, de_quem(&s), "recolheu", ("nota", id, versao), json!({})).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(n))
}

#[derive(Deserialize)]
pub struct Cancelar {
    versao: i32,
    /// 1 erro na emissão, 2 serviço não prestado, 9 outros. Só para a emitida.
    codigo: Option<u8>,
    motivo: Option<String>,
    pin: Option<String>,
}

/// Rascunho, fila ou recusada: descarta aqui mesmo. Emitida: quem cancela é o governo, e só o sim dele muda a nota.
pub async fn cancela(
    State(app): State<App>,
    Extension(porta): Extension<Porta>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Cancelar>,
) -> Resposta<Json<Nota>> {
    // Sem o módulo, ainda dá para cancelar o que saiu.
    s.exige(Permissao::EditarFinanceiro)?;
    let n = olha(&app, &s, id).await?;
    if n.situacao == "cancelada" && n.versao == c.versao + 1 {
        return Ok(Json(n));
    }
    if n.versao != c.versao {
        return Err(Erro::VersaoAntiga);
    }
    let emitida = n.situacao == "emitida";
    // O governo pede ao menos 15 letras.
    let porque = motivo(c.motivo, if emitida { 15 } else { 5 })?;
    let mut arquivos: Vec<(&'static str, String)> = vec![];
    if emitida {
        let codigo = match c.codigo {
            Some(1) => "1",
            Some(2) => "2",
            Some(9) => "9",
            _ => return Err(Erro::invalido("falta_codigo", "Escolha por que a nota será cancelada.")),
        };
        com_pin(&app, &s, c.pin).await?;
        if !porta.ligado() {
            return Err(Erro::conflito(
                "emissor_desligado",
                "O envio ao governo não está ligado neste servidor.",
            ));
        }
        let certificado = da_empresa(&app, s.clinica.id).await?.ok_or_else(|| {
            Erro::conflito("falta_certificado", "Ponha o certificado A1 da empresa antes de cancelar.")
        })?;
        let mut tx = app.tx(&s).await?;
        let clinica = config::busca(&mut tx).await?.para_a_dps()?;
        let casa = Casa::busca(&mut tx, &app, &s).await?;
        tx.commit().await?;
        let (Some(chave), Some(ambiente)) = (n.chave.clone(), n.ambiente) else {
            return Err(Erro::Interno("nota emitida sem chave".into()));
        };
        let limpo = latim(&porque);
        let (corpo, id_pedido) = dps::cancela(&clinica.cnpj, ambiente, casa.agora, &chave, codigo, &limpo)?;
        let assinatura = assinada(&corpo, &id_pedido, Some(&certificado))?;
        let xml = dps::fecha("pedRegEvento", &corpo, assinatura.as_deref());
        let volta = Volta { clinica: s.clinica.id, ambiente, chave, xml: xml.clone() };
        let aceito = porta.cancela(&volta).await.map_err(|f| match f {
            Falha::Recusada { codigo, texto } => {
                Erro::conflito("governo_recusou", format!("O governo não cancelou ({codigo}): {texto}"))
            }
            Falha::NaoSaiu(_) | Falha::SemResposta(_) => Erro::conflito(
                "governo_fora_do_ar",
                "O governo não respondeu, e a nota continua valendo. Tente de novo em alguns minutos.",
            ),
        })?;
        arquivos = vec![("pedido_cancelamento", xml), ("cancelamento", aceito)];
    }
    let mut tx = app.tx(&s).await?;
    // O governo já cancelou: aqui a versão não conta mais, só a situação.
    let versao: Option<i32> = sqlx::query_scalar(
        "update notas set situacao = 'cancelada', cancelada_em = now(), cancelada_motivo = $4, versao = versao + 1 \
         where id = $1 and (versao = $2 or $3) and situacao not in ('cancelada','substituida') returning versao",
    )
    .bind(id)
    .bind(c.versao)
    .bind(emitida)
    .bind(&porque)
    .fetch_optional(&mut *tx)
    .await
    .map_err(traduz)?;
    let Some(versao) = versao else { return Err(por_que(&mut tx, id, c.versao).await) };
    for (tipo, xml) in &arquivos {
        fila::guarda(&mut tx, s.clinica.id, id, tipo, xml).await?;
    }
    let acao = if emitida { "cancelou" } else { "descartou" };
    registra(&mut tx, de_quem(&s), acao, ("nota", id, versao), json!({ "motivo": porque })).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(n))
}

#[derive(Deserialize)]
pub struct Substituir {
    id: Option<Uuid>,
    /// 01 saiu do Simples, 02 entrou, 03 imunidade a mais, 04 a menos, 05 quem recebeu recusou, 99 outros.
    codigo: String,
}

/// Começa o rascunho que troca uma nota emitida. A velha vale até a nova sair; aí o governo cancela uma e emite a outra
/// de uma vez.
pub async fn substitui(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(velha): Caminho<Uuid>,
    Corpo(p): Corpo<Substituir>,
) -> Resposta<Response> {
    entra(&app, &s).await?;
    if !matches!(&*p.codigo, "01" | "02" | "03" | "04" | "05" | "99") {
        return Err(Erro::invalido("falta_codigo", "Escolha por que a nota será trocada."));
    }
    let id = p.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    if p.id.is_some()
        && let Ok(n) = busca(&mut tx, id).await
    {
        tx.commit().await?;
        return Ok(Json(n).into_response());
    }
    if busca(&mut tx, velha).await?.situacao != "emitida" {
        return Err(Erro::conflito("passo_invalido", "Só se troca nota emitida que ainda vale."));
    }
    sqlx::query(
        "insert into notas (clinica_id, id, paciente_id, tomador, valor, competencia, descricao, onde, iss_retido, \
             substitui, substitui_codigo, criada_por) \
         select clinica_id, $2, paciente_id, tomador, valor, competencia, descricao, onde, iss_retido, id, $3, $4 \
         from notas where id = $1",
    )
    .bind(velha)
    .bind(id)
    .bind(&p.codigo)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await
    .map_err(traduz)?;
    registra(&mut tx, de_quem(&s), "criou", ("nota", id, 1), json!({ "substitui": velha })).await?;
    let n = busca(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(n)).into_response())
}

#[derive(Deserialize)]
pub struct Qual {
    qual: Option<String>,
}

/// `GET /notas/{id}/xml?qual=nfse`: o arquivo que o contador pede. Sem `qual`, a nota do governo; antes dela, a declaração.
pub async fn xml(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerFinanceiro)?;
    let mut tx = app.tx(&s).await?;
    let (tipo, xml): (String, String) = sqlx::query_as(
        "select tipo, xml from nota_arquivos where nota_id = $1 and tipo = coalesce($2, tipo) \
         order by tipo <> 'nfse', tipo <> 'dps' limit 1",
    )
    .bind(id)
    .bind(q.qual)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    let mut r = xml.into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/xml; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    if let Ok(v) =
        HeaderValue::from_str(&format!("attachment; filename=\"{}-{id}.xml\"", tipo.replace('_', "-")))
    {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(r)
}
