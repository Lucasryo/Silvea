//! O que o contador responde uma vez para as notas saírem, e o que ainda falta para a primeira.

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, banco::Tx, erro::Corpo, registros::cnpj_certo, registros::so_letras,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;

use crate::{
    Porta, dps,
    tipos::{de_quem, registra, texto},
};

/// Item 4 da lista nacional, do Anexo B publicado em 22/01/2026.
const SERVICOS: &[(&str, &str)] = &[
    ("040101", "Medicina"),
    ("040102", "Biomedicina"),
    ("040201", "Análises clínicas"),
    ("040202", "Patologia"),
    ("040203", "Eletricidade médica"),
    ("040204", "Radioterapia e quimioterapia"),
    ("040205", "Ultrassom, ressonância, radiologia e tomografia"),
    ("040301", "Hospitais"),
    ("040302", "Laboratórios"),
    ("040303", "Clínicas, ambulatórios e prontos-socorros"),
    ("040401", "Instrumentação cirúrgica"),
    ("040501", "Acupuntura"),
    ("040601", "Enfermagem"),
    ("040701", "Serviços farmacêuticos"),
    ("040801", "Terapia ocupacional"),
    ("040802", "Fisioterapia"),
    ("040803", "Fonoaudiologia"),
    ("040901", "Terapias para tratamento físico e mental"),
    ("041001", "Nutrição"),
    ("041101", "Obstetrícia"),
    ("041201", "Odontologia"),
    ("041301", "Ortóptica"),
    ("041401", "Próteses sob encomenda"),
    ("041501", "Psicanálise"),
    ("041601", "Psicologia"),
    ("041701", "Casas de repouso"),
    ("041702", "Casas de recuperação"),
    ("041703", "Creches"),
    ("041704", "Asilos"),
    ("041801", "Inseminação artificial e fertilização"),
    ("041901", "Bancos de sangue, leite, pele, óvulos e sêmen"),
    ("042001", "Coleta de sangue, tecidos e materiais biológicos"),
    ("042101", "Atendimento móvel"),
    ("042201", "Planos de saúde e convênios"),
    ("042301", "Outros planos de saúde"),
];

#[derive(Serialize, Deserialize, FromRow)]
pub struct Config {
    ambiente: i16,
    serie: i32,
    simples: String,
    #[serde(default)]
    simples_apuracao: Option<i16>,
    #[serde(default)]
    regime_especial: i16,
    servico: String,
    #[serde(default)]
    servico_municipal: Option<String>,
    #[serde(default)]
    aliquota: Option<i32>,
    #[serde(default)]
    tributos_federais: i32,
    #[serde(default)]
    tributos_estaduais: i32,
    #[serde(default)]
    tributos_municipais: i32,
    #[serde(default)]
    leva_inscricao: bool,
    #[serde(default)]
    pub descricao: Option<String>,
    versao: i32,
}

/// Da ficha da clínica.
#[derive(FromRow)]
struct Ficha {
    cnpj: Option<String>,
    ibge: Option<String>,
    inscricao: Option<String>,
    certificado: bool,
}

pub struct Tudo {
    pub config: Option<Config>,
    ficha: Ficha,
}

pub async fn busca(tx: &mut Tx) -> Resposta<Tudo> {
    let config = sqlx::query_as(
        "select ambiente, serie, simples, simples_apuracao, regime_especial, servico, servico_municipal, aliquota, \
             tributos_federais, tributos_estaduais, tributos_municipais, leva_inscricao, descricao, versao from nota_config",
    )
    .fetch_optional(&mut **tx)
    .await?;
    let ficha = sqlx::query_as(
        "select c.cnpj, f.ibge, f.inscricao_municipal as inscricao, \
             exists (select 1 from certificados k where k.finalidade = 'nota' and k.retirado_em is null \
                     and k.vale_ate > now()) as certificado \
         from clinicas c left join clinica_ficha f on f.clinica_id = c.id where c.id = clinica_atual()",
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(Tudo { config, ficha })
}

impl Tudo {
    fn cnpj(&self) -> Option<String> {
        self.ficha.cnpj.as_deref().map(so_letras).filter(|c| cnpj_certo(c))
    }

    /// O que falta, com o lugar onde se resolve. Vazio é pronto para emitir.
    fn falta(&self, ligado: bool) -> Vec<Value> {
        let f = |falta: bool, o_que: &str, texto: &str, acao: &str| {
            falta.then(|| json!({ "o_que": o_que, "texto": texto, "acao": acao }))
        };
        [
            f(self.config.is_none(), "respostas", "Responda as perguntas do contador.", "configurar_nota"),
            f(self.cnpj().is_none(), "cnpj", "Falta o CNPJ na ficha da clínica.", "ficha_da_clinica"),
            f(
                self.ficha.ibge.is_none(),
                "municipio",
                "Falta a cidade na ficha da clínica.",
                "ficha_da_clinica",
            ),
            f(
                !self.ficha.certificado,
                "certificado",
                "Falta o certificado A1 da empresa.",
                "certificado_da_empresa",
            ),
            f(
                !ligado,
                "emissor",
                "O envio ao governo ainda não está ligado neste servidor.",
                "falar_com_silvea",
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Tudo o que a DPS diz da clínica, ou o que falta para montar.
    pub fn para_a_dps(&self) -> Resposta<dps::Clinica> {
        let falta = |t: &str| Erro::conflito("falta_cadastro", t.to_owned());
        let c = self.config.as_ref().ok_or_else(|| {
            Erro::conflito("falta_configurar", "Responda as perguntas do contador antes da primeira nota.")
        })?;
        Ok(dps::Clinica {
            cnpj: self.cnpj().ok_or_else(|| falta("Falta o CNPJ na ficha da clínica."))?,
            ibge: self.ficha.ibge.clone().ok_or_else(|| falta("Falta a cidade na ficha da clínica."))?,
            inscricao: if c.leva_inscricao {
                let i = self.ficha.inscricao.as_deref().map(so_letras).filter(|i| !i.is_empty());
                Some(i.ok_or_else(|| falta("Falta a inscrição municipal na ficha da clínica."))?)
            } else {
                None
            },
            simples: c.simples.clone(),
            simples_apuracao: c.simples_apuracao,
            regime_especial: c.regime_especial,
            servico: c.servico.clone(),
            servico_municipal: c.servico_municipal.clone(),
            aliquota: c.aliquota,
            tributos: [c.tributos_federais, c.tributos_estaduais, c.tributos_municipais],
        })
    }
}

fn mostra(t: &Tudo, porta: &Porta) -> Value {
    json!({
        "config": t.config,
        "falta": t.falta(porta.ligado()),
        "servicos": SERVICOS.iter().map(|(c, n)| json!({ "codigo": c, "nome": n })).collect::<Vec<_>>(),
    })
}

pub async fn le(
    State(app): State<App>,
    Extension(porta): Extension<Porta>,
    Quem(s): Quem,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro).or_else(|_| s.exige(Permissao::ConfigurarFaturamento))?;
    let mut tx = app.tx(&s).await?;
    let t = busca(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(mostra(&t, &porta)))
}

fn confere(c: &mut Config) -> Resposta<()> {
    let ruim = |t: &str| Err(Erro::invalido("configuracao_invalida", t.to_owned()));
    c.descricao = texto(c.descricao.take(), 500, "Descrição")?;
    c.servico_municipal = c.servico_municipal.take().filter(|m| !m.is_empty());
    if !matches!(c.ambiente, 1 | 2) || !(1..=49_999).contains(&c.serie) {
        return ruim("Confira o ambiente e a série. A série vai de 1 a 49999.");
    }
    if !matches!(&*c.simples, "nao" | "mei" | "me_epp") {
        return ruim("Diga se a clínica está no Simples.");
    }
    if (c.simples == "me_epp") != matches!(c.simples_apuracao, Some(1..=3))
        || c.simples != "me_epp" && c.simples_apuracao.is_some()
    {
        return ruim("Só quem é do Simples, e não é MEI, diz como apura os impostos.");
    }
    if !SERVICOS.iter().any(|(s, _)| *s == c.servico) {
        return ruim("Escolha o serviço da lista.");
    }
    if !matches!(c.regime_especial, 0..=6 | 9)
        || c.regime_especial != 0 && (c.simples == "mei" || c.simples_apuracao == Some(1))
    {
        return ruim("Quem paga o ISS pelo Simples não tem regime especial.");
    }
    if c.servico_municipal.as_ref().is_some_and(|m| {
        m.len() != 3 || m == "000" || !m.bytes().all(|b| b.is_ascii_digit()) || c.simples == "mei"
    }) {
        return ruim("O código do município tem 3 números, e MEI não informa.");
    }
    if c.aliquota.is_some_and(|a| !(0..=500).contains(&a) || c.simples == "mei" || c.regime_especial != 0) {
        return ruim("A alíquota vai até 5%, e não vale para MEI nem para regime especial.");
    }
    let t = [c.tributos_federais, c.tributos_estaduais, c.tributos_municipais];
    if t.iter().any(|t| !(0..10_000).contains(t)) {
        return ruim("Confira a carga aproximada de impostos.");
    }
    Ok(())
}

pub async fn grava(
    State(app): State<App>,
    Extension(porta): Extension<Porta>,
    Quem(s): Quem,
    Corpo(mut c): Corpo<Config>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarFaturamento)?;
    app.exige_modulo(&s, "nota_fiscal").await?;
    confere(&mut c)?;
    let mut tx = app.tx(&s).await?;
    let versao: i32 = sqlx::query_scalar(
        "insert into nota_config as n (clinica_id, ambiente, serie, simples, simples_apuracao, regime_especial, servico, \
             servico_municipal, aliquota, tributos_federais, tributos_estaduais, tributos_municipais, leva_inscricao, descricao) \
         select $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14 where $15 = 0 or exists (select 1 from nota_config) \
         on conflict (clinica_id) do update set ambiente = excluded.ambiente, serie = excluded.serie, \
             simples = excluded.simples, simples_apuracao = excluded.simples_apuracao, \
             regime_especial = excluded.regime_especial, servico = excluded.servico, \
             servico_municipal = excluded.servico_municipal, aliquota = excluded.aliquota, \
             tributos_federais = excluded.tributos_federais, tributos_estaduais = excluded.tributos_estaduais, \
             tributos_municipais = excluded.tributos_municipais, leva_inscricao = excluded.leva_inscricao, \
             descricao = excluded.descricao, versao = n.versao + 1 where n.versao = $15 returning versao",
    )
    .bind(s.clinica.id)
    .bind(c.ambiente)
    .bind(c.serie)
    .bind(&c.simples)
    .bind(c.simples_apuracao)
    .bind(c.regime_especial)
    .bind(&c.servico)
    .bind(&c.servico_municipal)
    .bind(c.aliquota)
    .bind(c.tributos_federais)
    .bind(c.tributos_estaduais)
    .bind(c.tributos_municipais)
    .bind(c.leva_inscricao)
    .bind(&c.descricao)
    .bind(c.versao)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::VersaoAntiga)?;
    let detalhe = json!({ "ambiente": c.ambiente, "serie": c.serie });
    registra(&mut tx, de_quem(&s), "configurou", ("nota", s.clinica.id, versao), detalhe).await?;
    let t = busca(&mut tx).await?;
    tx.commit().await?;
    Ok(Json(mostra(&t, &porta)))
}
