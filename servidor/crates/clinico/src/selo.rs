//! O selo da evolução: o resumo que a tranca, refeito com o que está no banco. Confere na hora, por rota, e toda noite,
//! por amostra, com aviso no painel que diz só quantos e de qual clínica.

use std::{collections::HashMap, time::Duration};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, areas, banco::Tx, erro::Caminho, sessao::Quem};
use papel::Profissional;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::resumo::{self, Dono};

/// Quem assinou, como era no dia. Vai gravado no registro e entra no resumo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assinou {
    pub nome: String,
    pub conselho: Option<String>,
    pub especialidade: Option<String>,
}

impl Assinou {
    #[must_use]
    pub fn de(p: &Profissional) -> Self {
        Self { nome: p.nome.clone(), conselho: p.conselho.clone(), especialidade: p.especialidade.clone() }
    }
    /// Põe no papel o nome e o registro daquele dia. Telefone e endereço são os de agora: servem para achar a pessoa.
    pub fn no_papel(self, p: &mut Profissional) {
        (p.nome, p.conselho, p.especialidade) = (self.nome, self.conselho, self.especialidade);
    }
}

#[derive(sqlx::FromRow)]
struct Trancado {
    clinica_id: Uuid,
    id: Uuid,
    profissional_id: Uuid,
    encerrado_em: OffsetDateTime,
    texto: String,
    marcas: Value,
    exame: Value,
    ajuda_ia: Value,
    ajuda_ia_contada_em: Option<OffsetDateTime>,
    assinou: Option<Value>,
    resumo_hash: Vec<u8>,
    /// O de agora e os de antes de cada junção.
    pacientes: Vec<Uuid>,
}

macro_rules! trancado {
    ($resto:literal) => {
        concat!(
            "select a.clinica_id, a.id, a.profissional_id, a.encerrado_em, a.texto, a.marcas, a.exame, a.ajuda_ia, \
                 a.ajuda_ia_contada_em, a.assinou, a.resumo_hash, pacientes_do_registro(a.id) as pacientes \
             from atendimentos a where a.situacao = 'encerrado' and ",
            $resto
        )
    };
}

impl Trancado {
    fn confere(&self) -> bool {
        self.pacientes.iter().any(|&paciente| {
            let d = Dono {
                clinica: self.clinica_id,
                id: self.id,
                paciente,
                profissional: self.profissional_id,
                quando: self.encerrado_em,
            };
            let r = resumo::de_atendimento(
                &d,
                &self.texto,
                &self.marcas,
                &self.exame,
                (&self.ajuda_ia, self.ajuda_ia_contada_em),
                self.assinou.as_ref(),
            );
            r.as_slice() == self.resumo_hash
        })
    }
}

/// `GET /atendimentos/{id}/selo`: o que está guardado é o que foi assinado?
pub async fn ve(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let situacao: Option<String> = sqlx::query_scalar(
        "select situacao from atendimentos where id = $1 and (profissional_id = any($2)) is not true",
    )
    .bind(id)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?;
    if situacao.ok_or(Erro::NaoEncontrado)? == "aberto" {
        return Err(Erro::conflito(
            "aberto",
            "Este atendimento ainda está aberto: não há selo para conferir.",
        ));
    }
    let t: Trancado = sqlx::query_as(trancado!("a.id = $1")).bind(id).fetch_one(&mut *tx).await?;
    let papel = digital(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "confere": t.confere(),
        "resumo_hash": resumo::hexa(&t.resumo_hash),
        "assinou": t.assinou,
        "certificado": papel.map(|p| json!({ "codigo": p.codigo, "papel_id": p.id })),
    })))
}

/// O papel com a assinatura digital que ainda vale.
#[derive(sqlx::FromRow)]
pub struct Digital {
    pub id: Uuid,
    pub ordem: i16,
    pub codigo: String,
    pub quando: String,
}

pub async fn digital(tx: &mut Tx, id: Uuid) -> Resposta<Option<Digital>> {
    Ok(sqlx::query_as(
        "select p.id, p.ordem, p.codigo, \
             to_char(p.emitido_em at time zone (select fuso from clinicas where id = p.clinica_id), 'DD/MM/YYYY \"às\" HH24:MI') as quando \
         from papeis p where p.alvo = 'atendimento' and p.alvo_id = $1 and p.certificado_id is not null \
             and p.cancelado_em is null order by p.ordem desc limit 1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Quantos registros a volta lê de cada vez.
const PAGINA: i64 = 100;

/// Os que fecharam nos últimos três dias e um trinta avos dos outros, pelo dia do mês: em um mês passam todos. Devolve
/// quantos leu e quantos não conferem. Registro de exemplo, que tem o resumo só do texto, não entra.
async fn confere_a_clinica(app: &App, clinica: Uuid, dia: i32) -> Resposta<(usize, usize)> {
    let (mut lidos, mut ruins, mut depois) = (0, 0, Uuid::nil());
    loop {
        let mut tx = app.tx_da_clinica(clinica).await?;
        let l: Vec<Trancado> = sqlx::query_as(trancado!(
            "a.id > $1 and (a.encerrado_em > now() - interval '3 days' or get_byte(uuid_send(a.id), 15) % 30 = $2 % 30) \
             and (a.assinou is not null or a.resumo_hash <> sha256(convert_to(a.texto, 'UTF8'))) order by a.id limit $3"
        ))
        .bind(depois)
        .bind(dia)
        .bind(PAGINA)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        lidos += l.len();
        ruins += l.iter().filter(|t| !t.confere()).count();
        match l.last() {
            Some(u) if l.len() as i64 == PAGINA => depois = u.id,
            _ => return Ok((lidos, ruins)),
        }
    }
}

/// Uma volta por todas as clínicas, cada uma uma vez por dia. Devolve quantos registros não conferem.
///
/// # Errors
/// Quando o banco não diz quais são as clínicas.
pub async fn confere_os_selos(app: &App, feitas: &mut HashMap<Uuid, i32>) -> Resposta<usize> {
    let clinicas: Vec<(Uuid, i32)> =
        sqlx::query_as("select id, extract(day from ontem)::int from clinicas_para_fechar()")
            .fetch_all(&app.banco)
            .await?;
    let mut ruins = 0;
    for (id, dia) in clinicas {
        if feitas.get(&id) == Some(&dia) {
            continue;
        }
        match confere_a_clinica(app, id, dia).await {
            Ok((_, n)) => {
                feitas.insert(id, dia);
                ruins += n;
                if n > 0 {
                    tracing::error!(clinica = %id, registros = n, "registro de prontuário não confere com o selo");
                }
            }
            Err(e) => tracing::error!(clinica = %id, erro = %e, "a conferência dos prontuários parou"),
        }
    }
    Ok(ruins)
}

/// Roda junto com o servidor. Com vários no ar, cada um confere: é leitura, e o aviso do painel se junta num só.
pub async fn confere_sempre(app: App) {
    let mut feitas = HashMap::new();
    loop {
        let t = std::time::Instant::now();
        let r = confere_os_selos(&app, &mut feitas).await;
        nucleo::diario::rodou("Conferir os prontuários encerrados", 3600, r.is_ok(), t.elapsed());
        if let Err(e) = r {
            tracing::error!(erro = %e, "a conferência dos prontuários parou");
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
