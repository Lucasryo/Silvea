//! Fichas: a do paciente, a de quem assina e a da clínica. Nada aqui é prontuário.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    registros::{TELEFONE_PEDE, telefone_certo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as J;
use time::{Date, macros::format_description};
use uuid::Uuid;

use crate::{
    campos::{Campo, Tipo, arruma, c, confere_lugar, mudaram, vazios},
    comum::{Dia, Mudanca, registra, traduz},
    fuso,
    profissionais::{antes_do_registro, com_motivo, conta_a_quem_atende, exige_conselho, numero_do_registro},
};

pub const DO_PACIENTE: &[Campo] = &[
    c("cep", "CEP", Tipo::Cep),
    c("rua", "Rua", Tipo::Texto(160)),
    c("numero", "Número", Tipo::Texto(20)),
    c("complemento", "Complemento", Tipo::Texto(80)),
    c("bairro", "Bairro", Tipo::Texto(80)),
    c("cidade", "Cidade", Tipo::Texto(80)),
    c("uf", "Estado", Tipo::Uf),
    c("ibge", "Município", Tipo::Municipio),
    c("mae", "Nome da mãe", Tipo::Nome),
    c("sexo", "Sexo de registro", Tipo::Opcao(&["feminino", "masculino", "intersexo"])),
    c("tratamento", "Como quer ser tratado", Tipo::Texto(60)),
    c("responsavel_nome", "Nome do responsável", Tipo::Nome),
    c("responsavel_cpf", "CPF do responsável", Tipo::Cpf),
    c("responsavel_parentesco", "Parentesco do responsável", Tipo::Texto(40)),
    c("responsavel_telefone", "Telefone do responsável", Tipo::Telefone),
    c("emergencia_nome", "Contato de emergência", Tipo::Nome),
    c("emergencia_parentesco", "Parentesco do contato", Tipo::Texto(40)),
    c("emergencia_telefone", "Telefone de emergência", Tipo::Telefone),
    c("carteirinha", "Carteirinha do convênio", Tipo::Texto(40)),
    c("conheceu", "Como conheceu a clínica", Tipo::Texto(80)),
    c("observacao", "Observação da recepção", Tipo::Texto(500)),
    c("ativo", "Ativo", Tipo::Sim),
    c("falecido_em", "Falecimento", Tipo::Passado),
];

pub const DO_PROFISSIONAL: &[Campo] = &[
    c(
        "conselho",
        "Conselho",
        Tipo::Opcao(&[
            "CRM", "CRO", "COREN", "CREFITO", "CRP", "CRN", "CRF", "CREFONO", "CRBM", "CREF", "CRESS",
            "CRTR", "CRMV",
        ]),
    ),
    c("numero", "Número no conselho", Tipo::Texto(20)),
    c("uf", "Estado do conselho", Tipo::Uf),
    c("cpf", "CPF", Tipo::Cpf),
    c("telefone", "Telefone", Tipo::Telefone),
    c("endereco", "Endereço", Tipo::Texto(200)),
];

const DA_CLINICA: &[Campo] = &[
    c("razao_social", "Razão social", Tipo::Texto(160)),
    c("inscricao_municipal", "Inscrição municipal", Tipo::Texto(30)),
    c("telefone", "Telefone", Tipo::Telefone),
    c("email", "E-mail", Tipo::Email),
    c("cep", "CEP", Tipo::Cep),
    c("rua", "Rua", Tipo::Texto(160)),
    c("numero", "Número", Tipo::Texto(20)),
    c("complemento", "Complemento", Tipo::Texto(80)),
    c("bairro", "Bairro", Tipo::Texto(80)),
    c("cidade", "Cidade", Tipo::Texto(80)),
    c("uf", "Estado", Tipo::Uf),
    c("ibge", "Município", Tipo::Municipio),
    c("responsavel_nome", "Responsável técnico", Tipo::Nome),
    c("responsavel_registro", "Registro do responsável", Tipo::Texto(40)),
    // De quem atende sem CNPJ. Só fica guardado: não entra em `DO_PAPEL`, e o timbre não o lê.
    c("cpf", "CPF", Tipo::Cpf),
    // Estes dois moram em `clinicas`, porque o papel já os lê de lá.
    c("cnpj", "CNPJ", Tipo::Cnpj),
    c("cnes", "CNES", Tipo::Cnes),
];
/// O que sai no papel. Os três primeiros só mudam por aqui: o endereço numa linha também é montado das partes.
const DO_PAPEL: &[Campo] = &[
    c("nome", "Nome da clínica", Tipo::Texto(80)),
    c("subtitulo", "Linha de baixo", Tipo::Texto(80)),
    c("endereco", "Endereço", Tipo::Texto(200)),
    c("cnpj", "CNPJ", Tipo::Cnpj),
    c("cnes", "CNES", Tipo::Cnes),
    c("telefone", "Telefone", Tipo::Telefone),
];

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    #[serde(flatten)]
    campos: Map<String, Value>,
}

/// Telefone novo precisa de DDD. O que já estava escrito na ficha fica: ninguém é travado por um número antigo ao
/// corrigir outra coisa.
pub fn confere_fones(
    campos: &[Campo],
    antes: &Value,
    novos: &Map<String, Value>,
    da_empresa: bool,
) -> Resposta<()> {
    for c in campos.iter().filter(|c| c.tipo == Tipo::Telefone) {
        let Some(t) = novos.get(c.id).and_then(Value::as_str) else { continue };
        // 0800 e 4004 são de empresa, e não têm DDD.
        let n: String = t.chars().filter(char::is_ascii_digit).collect();
        let empresa = da_empresa && (n.starts_with("0800") || (n.len() == 8 && n.starts_with("400")));
        if antes[c.id] != *t && !empresa && !telefone_certo(t) {
            return Err(Erro::invalido("campo_invalido", format!("{}: {TELEFONE_PEDE}", c.nome)));
        }
    }
    Ok(())
}

fn sem_nada(c: &Map<String, Value>) -> Resposta<()> {
    if c.is_empty() { Err(Erro::invalido("pedido_invalido", "Nada mudou.")) } else { Ok(()) }
}

/// A ficha com o que o resto precisa saber dela. Quem nunca foi preenchida vem inteira vazia, com versão 0.
const FICHA: &str = "select coalesce(to_jsonb(f), to_jsonb(jsonb_populate_record(null::pacientes_ficha, '{\"versao\":0,\"ativo\":true}'))) \
       - '{clinica_id,paciente_id}'::text[] \
     || jsonb_build_object('cpf', p.cpf, 'idade', extract(year from age((now() at time zone $2)::date, p.nascimento)), \
          'junto_de', (select jsonb_build_object('id', q.id, 'nome', coalesce(q.nome_social, q.nome)) from pacientes q \
                       where q.clinica_id = p.clinica_id and q.id = p.junto_de)) \
     from pacientes p left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.id where p.id = $1";

/// Diz o que falta para cada coisa, para a tela pedir uma vez só e antes da hora.
fn pronta(mut f: Value) -> Value {
    let menor = f["idade"].as_i64().is_some_and(|i| i < 18);
    let mut faltam = json!({
        "documento": vazios(&f, &["cpf"]),
        "nota": vazios(&f, &["cpf", "cep", "rua", "numero", "bairro", "cidade", "uf", "ibge"]),
        "menor": if menor { vazios(&f, &["responsavel_nome", "responsavel_cpf", "responsavel_parentesco"]) } else { vec![] },
    });
    // Criança sem CPF próprio sai na nota e no documento pelo do responsável.
    if menor && !f["responsavel_cpf"].is_null() {
        for k in ["documento", "nota"] {
            if let Some(l) = faltam[k].as_array_mut() {
                l.retain(|c| c != "cpf");
            }
        }
    }
    if let Some(o) = f.as_object_mut() {
        o.insert("menor".into(), json!(menor));
        o.insert("faltam".into(), faltam);
        o.remove("cpf");
    }
    f
}

pub async fn paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    let f: Option<Value> =
        sqlx::query_scalar(FICHA).bind(id).bind(&s.clinica.fuso).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    f.map(|f| Json(pronta(f))).ok_or(Erro::NaoEncontrado)
}

pub async fn muda_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarPaciente)?;
    sem_nada(&m.campos)?;
    let novos = arruma(DO_PACIENTE, &m.campos)?;
    let mut tx = app.tx(&s).await?;
    if m.versao == 0 {
        sqlx::query(
            "insert into pacientes_ficha (clinica_id, paciente_id, versao) values ($1, $2, 0) on conflict do nothing",
        )
        .bind(s.clinica.id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|e| traduz(e.into()))?;
    }
    let antes: Option<(Value, bool)> = sqlx::query_as(
        "select to_jsonb(f), p.junto_de is not null from pacientes_ficha f \
         join pacientes p on p.clinica_id = f.clinica_id and p.id = f.paciente_id where f.paciente_id = $1 for update of f",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((antes, juntado)) = antes else {
        // Mandou versão de ficha que ninguém preencheu, ou o paciente não é daqui.
        let ha =
            sqlx::query("select 1 from pacientes where id = $1").bind(id).fetch_optional(&mut *tx).await?;
        return Err(if ha.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    if juntado {
        return Err(Erro::conflito(
            "cadastro_juntado",
            "Este cadastro foi juntado a outro. Mude a ficha de quem ficou.",
        ));
    }
    if antes["versao"] != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    confere_fones(DO_PACIENTE, &antes, &novos, false)?;
    sqlx::query("select troca_ficha($1, $2)").bind(id).bind(J(&novos)).execute(&mut *tx).await?;
    let f: Value = sqlx::query_scalar(FICHA).bind(id).bind(&s.clinica.fuso).fetch_one(&mut *tx).await?;
    confere_lugar(&f)?;
    let campos = mudaram(&antes, &f, DO_PACIENTE);
    let m = Mudanca {
        acao: "mudou",
        alvo: "paciente",
        id,
        detalhe: json!({ "ficha": true, "campos": campos }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(pronta(f)))
}

/// Cada um cuida da própria ficha. A dos outros é de quem cuida da equipe.
fn cuida(s: &Sessao, profissional: Uuid) -> Resposta<()> {
    if s.profissional == Some(profissional) { Ok(()) } else { s.exige(Permissao::GerenciarEquipe) }
}

const FICHA_DE_QUEM_ASSINA: &str = "select coalesce(to_jsonb(f), jsonb_build_object('versao', 0, 'especialidades', '[]'::jsonb, 'cpf', null, \
         'telefone', null, 'endereco', null, 'conselho', x.p[1], 'numero', x.p[2], 'uf', x.p[3])) - '{clinica_id,profissional_id}'::text[] \
       || jsonb_build_object('id', p.id, 'nome', p.nome) \
     from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
     left join lateral (select regexp_match(p.conselho, '^([A-Z]{2,10}) ([0-9A-Z./-]{1,20}) ([A-Z]{2})$') as p) x on true \
     where p.id = $1";

fn de_quem_assina(mut f: Value) -> Value {
    let faltam = vazios(&f, &["conselho", "numero", "uf", "cpf", "telefone", "endereco"]);
    f["faltam"] = json!({ "documento": faltam });
    f
}

pub async fn profissional(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    cuida(&s, id)?;
    let mut tx = app.tx(&s).await?;
    let f: Option<Value> = sqlx::query_scalar(FICHA_DE_QUEM_ASSINA).bind(id).fetch_optional(&mut *tx).await?;
    tx.commit().await?;
    f.map(|f| Json(de_quem_assina(f))).ok_or(Erro::NaoEncontrado)
}

/// Até seis, cada uma com o número de registro quando houver. Especialista sem RQE não pode se dizer especialista
/// no papel: o nome fica, e quem monta o papel vê que falta o número.
pub fn especialidades(v: &Value) -> Resposta<Value> {
    let ruim =
        || Erro::invalido("especialidade_invalida", "Confira as especialidades: nome e o número do RQE.");
    let l = v.as_array().filter(|l| l.len() <= 6).ok_or_else(ruim)?;
    let nome = c("nome", "Especialidade", Tipo::Texto(80));
    let rqe = c("rqe", "RQE", Tipo::Texto(10));
    l.iter()
        .map(|e| {
            let n = nome.arruma(&e["nome"])?;
            let r = rqe.arruma(&e["rqe"])?;
            let numero = r.as_str().is_none_or(|r| r.bytes().all(|b| b.is_ascii_digit()));
            if n.is_null() || !numero { Err(ruim()) } else { Ok(json!({ "nome": n, "rqe": r })) }
        })
        .collect::<Resposta<Vec<_>>>()
        .map(Value::Array)
}

pub async fn muda_profissional(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    cuida(&s, id)?;
    // Pedidos só quando muda o registro de quem assina.
    let mut tira = |c: &str| m.campos.remove(c).and_then(|v| v.as_str().map(str::to_owned));
    let (pin, motivo) = (tira("pin"), tira("motivo"));
    sem_nada(&m.campos)?;
    let lista = m.campos.remove("especialidades").map(|v| especialidades(&v)).transpose()?;
    let mut novos = arruma(DO_PROFISSIONAL, &m.campos)?;
    numero_do_registro(&mut novos)?;
    let motivo = antes_do_registro(&app, &s, id, &novos, (pin.as_deref(), motivo.as_deref())).await?;
    novos.extend(lista.map(|l| ("especialidades".to_owned(), l)));
    let mut tx = app.tx(&s).await?;
    // A primeira gravação parte do que já estava escrito em `conselho`.
    let antes: Value = sqlx::query_scalar(FICHA_DE_QUEM_ASSINA)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    confere_fones(DO_PROFISSIONAL, &antes, &novos, false)?;
    let Value::Object(mut toda) = antes.clone() else { return Err(Erro::Interno("ficha".into())) };
    toda.extend(novos);
    let gravou = sqlx::query(
        "with g as (insert into profissionais_ficha as f (clinica_id, profissional_id, conselho, numero, uf, especialidades, cpf, telefone, endereco) \
           select $1, $2, r.conselho, r.numero, r.uf, r.especialidades, r.cpf, r.telefone, r.endereco \
           from jsonb_populate_record(null::profissionais_ficha, $3) r \
           on conflict (clinica_id, profissional_id) do update set conselho = excluded.conselho, numero = excluded.numero, \
             uf = excluded.uf, especialidades = excluded.especialidades, cpf = excluded.cpf, telefone = excluded.telefone, \
             endereco = excluded.endereco, versao = f.versao + 1 where f.versao = $4 \
           returning conselho, numero, uf) \
         update profissionais p set conselho = coalesce(g.conselho || ' ' || g.numero || ' ' || g.uf, p.conselho) \
         from g where p.clinica_id = $1 and p.id = $2 and ($4 > 0 or $5)",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(J(&toda))
    .bind(m.versao)
    .bind(antes["versao"] == 0)
    .execute(&mut *tx)
    .await?;
    if gravou.rows_affected() == 0 || antes["versao"] != m.versao {
        return Err(Erro::VersaoAntiga);
    }
    let f: Value = sqlx::query_scalar(FICHA_DE_QUEM_ASSINA).bind(id).fetch_one(&mut *tx).await?;
    if ["conselho", "numero", "uf"].iter().any(|c| m.campos.contains_key(*c)) {
        exige_conselho(&mut tx, id).await?;
    }
    let mut campos = mudaram(&antes, &f, DO_PROFISSIONAL);
    if antes["especialidades"] != f["especialidades"] {
        campos.push("especialidades");
    }
    let m = Mudanca {
        acao: "mudou",
        alvo: "profissional",
        id,
        detalhe: com_motivo(json!({ "campos": campos }), motivo.as_deref()),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    if motivo.is_some() {
        conta_a_quem_atende(&mut tx, &s, id).await?;
    }
    // O conselho diz a profissão, e ela vai na sessão: sem isto, a pessoa continuaria na de antes.
    let pessoa: Option<Uuid> = if antes["conselho"] == f["conselho"] {
        None
    } else {
        sqlx::query_scalar("select usuario_id from profissionais where id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?
    };
    if let Some(p) = pessoa {
        publica(&mut tx, s.clinica.id, "sessao", p, 0).await?;
    }
    tx.commit().await?;
    if let Some(p) = pessoa {
        app.esquece_pessoa(s.clinica.id, p).await;
    }
    Ok(Json(de_quem_assina(f)))
}

const DADOS: &str = "select coalesce(to_jsonb(f), to_jsonb(jsonb_populate_record(null::clinica_ficha, '{}'))) - 'clinica_id' \
       || jsonb_build_object('versao', c.versao, 'nome', c.nome, 'subtitulo', c.subtitulo, 'cnpj', c.cnpj, 'cnes', c.cnes, 'endereco', c.endereco, \
         'ja_recebeu', exists (select 1 from lancamentos l where l.tipo = 'entrada' and l.situacao = 'confirmado' \
           and l.paciente_id is not null and l.convenio_id is null)) \
     from clinicas c left join clinica_ficha f on f.clinica_id = c.id where c.id = $1";

fn da_clinica(mut f: Value) -> Value {
    let mut documento =
        vazios(&f, &["cnpj", "endereco", "telefone", "responsavel_nome", "responsavel_registro"]);
    // Quem atende com CPF não tem CNPJ a preencher. A nota continua pedindo.
    if !f["cpf"].is_null() {
        documento.retain(|c| *c != "cnpj");
    }
    f["faltam"] = json!({
        "documento": documento,
        "nota": vazios(&f, &["cnpj", "razao_social", "inscricao_municipal", "cep", "rua", "numero", "bairro", "cidade", "uf", "ibge"]),
    });
    // A tela lê só o dia do último. Quem tem os dois documentos e nunca disse o dia é perguntado.
    let recebe = f["recebe"].take();
    let ultimo = recebe.as_array().and_then(|v| v.last());
    let dia = ultimo
        .map_or(Value::Null, |u| if u["desde"].is_null() { json!("sempre") } else { u["desde"].clone() });
    f["cnpj_sem_dia"] =
        json!(ultimo.is_none() && f["ja_recebeu"] == true && !f["cnpj"].is_null() && !f["cpf"].is_null());
    f["cnpj_desde"] = dia;
    if let Some(m) = f.as_object_mut() {
        m.remove("recebe");
    }
    f
}

pub async fn clinica(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let mut tx = app.tx(&s).await?;
    let f: Value = sqlx::query_scalar(DADOS).bind(s.clinica.id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(da_clinica(f)))
}

/// O endereço numa linha, como sai no timbre.
fn numa_linha(f: &Value) -> Option<String> {
    let t = |c: &str| f[c].as_str();
    let (rua, cidade, uf) = (t("rua")?, t("cidade")?, t("uf")?);
    let mut s = rua.to_owned();
    for p in [t("numero"), t("complemento"), t("bairro")].into_iter().flatten() {
        s.push_str(", ");
        s.push_str(p);
    }
    s.push_str(&format!(", {cidade} {uf}"));
    if let Some(c) = t("cep").filter(|c| c.len() == 8) {
        s.push_str(&format!(", CEP {}-{}", &c[..5], &c[5..]));
    }
    Some(s.chars().take(200).collect())
}

/// Desde quando o CNPJ escrito vale para o dinheiro que entrou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Desde {
    /// O número de antes estava errado: o de agora entra no lugar dele.
    Sempre,
    Dia(Date),
}

fn vale_desde(campos: &mut Map<String, Value>) -> Resposta<Option<Desde>> {
    let v = match campos.remove("cnpj_desde") {
        None | Some(Value::Null) => return Ok(None),
        Some(v) => v,
    };
    match v.as_str() {
        Some("sempre") => Ok(Some(Desde::Sempre)),
        t => t
            .and_then(|t| Date::parse(t, format_description!("[year]-[month]-[day]")).ok())
            .map(|d| Some(Desde::Dia(d)))
            .ok_or_else(|| Erro::invalido("dia_invalido", "Escreva o dia em que o CNPJ passou a valer.")),
    }
}

/// Um período em que a clínica recebeu no mesmo documento. Sem dia, desde sempre; sem CNPJ, no CPF de quem atende.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Periodo {
    desde: Option<Dia>,
    cnpj: Option<String>,
}

/// Os períodos depois da mudança. O dia novo abre um período e o que vinha depois dele deixa de valer; a correção troca
/// só o número do último. Vizinhos iguais são um só.
fn periodos(antes: Vec<Periodo>, era: Option<&str>, fica: Option<&str>, desde: Desde) -> Vec<Periodo> {
    let p = |desde: Option<Date>, cnpj: Option<&str>| Periodo {
        desde: desde.map(Dia),
        cnpj: cnpj.map(str::to_owned),
    };
    let mut v = antes;
    match desde {
        Desde::Sempre if era == fica => v = vec![p(None, fica)],
        Desde::Sempre => match v.last_mut() {
            Some(u) => u.cnpj = fica.map(str::to_owned),
            None => v.push(p(None, fica)),
        },
        Desde::Dia(d) => {
            if v.is_empty() {
                v.push(p(None, era));
            }
            v.retain(|x| x.desde.as_ref().is_none_or(|x| x.0 < d));
            // Só o dia do mesmo número mudou: o período dele recomeça no dia certo, e antes era o CPF.
            if era == fica && v.last().is_some_and(|x| x.cnpj.as_deref() == fica) {
                v.pop();
                if v.is_empty() {
                    v.push(p(None, None));
                }
            }
            v.push(p(Some(d), fica));
        }
    }
    v.dedup_by(|b, a| a.cnpj == b.cnpj);
    v
}

/// Só o que veio muda. Vazio limpa.
pub async fn muda_clinica(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    sem_nada(&m.campos)?;
    let desde = vale_desde(&mut m.campos)?;
    grava_clinica(&app, &s, m.versao, arruma(DA_CLINICA, &m.campos)?, desde).await
}

/// O que sai no alto e no pé do papel, sempre inteiro: o que não veio fica vazio.
pub async fn troca_clinica(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let desde = vale_desde(&mut m.campos)?;
    let mut novos = arruma(DO_PAPEL, &m.campos)?;
    for c in DO_PAPEL {
        novos.entry(c.id).or_insert(Value::Null);
    }
    if !novos["nome"].as_str().is_some_and(|n| n.chars().count() >= 2) {
        return Err(Erro::invalido("nome_invalido", "Escreva o nome da clínica."));
    }
    grava_clinica(&app, &s, m.versao, novos, desde).await
}

/// Quem recebeu é fato do dia do pagamento. Trocou o CNPJ com dinheiro de paciente já recebido, a pessoa diz o dia.
async fn grava_periodos(
    tx: &mut Tx,
    s: &Sessao,
    antes: &Value,
    f: &mut Value,
    desde: Option<Desde>,
) -> Resposta<()> {
    let mudou = antes["cnpj"] != f["cnpj"];
    if !mudou && desde.is_none() {
        return Ok(());
    }
    let recebeu = f["ja_recebeu"] == true;
    if mudou && desde.is_none() && recebeu {
        return Err(Erro::conflito(
            "falta_cnpj_desde",
            "Diga desde quando vale, para o que já entrou ficar no documento certo.",
        ));
    }
    let velhos: Vec<Periodo> = serde_json::from_value(antes["recebe"].clone()).unwrap_or_default();
    let novos = match desde {
        Some(d) if recebeu => {
            if let Desde::Dia(d) = d {
                let hoje: Date = sqlx::query_scalar("select (now() at time zone $1)::date")
                    .bind(&s.clinica.fuso)
                    .fetch_one(&mut **tx)
                    .await?;
                if d > hoje {
                    return Err(Erro::invalido("dia_invalido", "O dia não pode ser depois de hoje."));
                }
            }
            periodos(velhos.clone(), antes["cnpj"].as_str(), f["cnpj"].as_str(), d)
        }
        // Ninguém pagou ainda: vale o que está escrito.
        _ => vec![],
    };
    if novos != velhos {
        sqlx::query("update clinica_ficha set recebe = $2 where clinica_id = $1")
            .bind(s.clinica.id)
            .bind(J(&novos))
            .execute(&mut **tx)
            .await?;
        f["recebe"] = json!(novos);
    }
    Ok(())
}

async fn grava_clinica(
    app: &App,
    s: &Sessao,
    versao: i32,
    novos: Map<String, Value>,
    desde: Option<Desde>,
) -> Resposta<Json<Value>> {
    let mudou_lugar = novos
        .keys()
        .any(|k| matches!(k.as_str(), "cep" | "rua" | "numero" | "complemento" | "bairro" | "cidade" | "uf"));
    let mut tx = app.tx(s).await?;
    let antes: Value = sqlx::query_scalar(DADOS).bind(s.clinica.id).fetch_one(&mut *tx).await?;
    confere_fones(DA_CLINICA, &antes, &novos, true)?;
    // `?` pergunta se o campo veio: nulo que veio limpa, campo que não veio fica.
    let mudou = sqlx::query(
        "update clinicas set nome = coalesce($2->>'nome', nome), \
           subtitulo = case when $2 ? 'subtitulo' then $2->>'subtitulo' else subtitulo end, \
           endereco = case when $2 ? 'endereco' then $2->>'endereco' else endereco end, \
           cnpj = case when $2 ? 'cnpj' then $2->>'cnpj' else cnpj end, \
           cnes = case when $2 ? 'cnes' then $2->>'cnes' else cnes end, versao = versao + 1 where id = $1 and versao = $3",
    )
    .bind(s.clinica.id)
    .bind(J(&novos))
    .bind(versao)
    .execute(&mut *tx)
    .await?;
    if mudou.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    sqlx::query("insert into clinica_ficha (clinica_id) values ($1) on conflict do nothing")
        .bind(s.clinica.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "update clinica_ficha f set (razao_social, inscricao_municipal, telefone, email, cep, rua, numero, complemento, bairro, \
             cidade, uf, ibge, responsavel_nome, responsavel_registro, cpf) = \
           (select r.razao_social, r.inscricao_municipal, r.telefone, r.email, r.cep, r.rua, r.numero, r.complemento, r.bairro, \
              r.cidade, r.uf, r.ibge, r.responsavel_nome, r.responsavel_registro, r.cpf from jsonb_populate_record(f, $2) r) \
         where f.clinica_id = $1",
    )
    .bind(s.clinica.id)
    .bind(J(&novos))
    .execute(&mut *tx)
    .await?;
    let mut f: Value = sqlx::query_scalar(DADOS).bind(s.clinica.id).fetch_one(&mut *tx).await?;
    confere_lugar(&f)?;
    grava_periodos(&mut tx, s, &antes, &mut f, desde).await?;
    if let Some(e) = numa_linha(&f).filter(|_| mudou_lugar) {
        sqlx::query("update clinicas set endereco = $2 where id = $1")
            .bind(s.clinica.id)
            .bind(&e)
            .execute(&mut *tx)
            .await?;
        f["endereco"] = json!(e);
    }
    let periodos = |v: &Value| v["recebe"].as_array().cloned().unwrap_or_default();
    let campos: Vec<&str> = mudaram(&antes, &f, DA_CLINICA)
        .into_iter()
        .chain(mudaram(&antes, &f, &DO_PAPEL[..3]))
        .chain((periodos(&antes) != periodos(&f)).then_some("cnpj_desde"))
        .collect();
    let m = Mudanca {
        acao: "mudou_dados",
        alvo: "clinica",
        id: s.clinica.id,
        detalhe: json!({ "campos": campos }),
        avisa: None,
    };
    registra(&mut tx, s, m).await?;
    let (acertou, outro) = if antes["uf"] != f["uf"] || antes["ibge"] != f["ibge"] {
        fuso::acerta(&mut tx, s).await?
    } else {
        (false, None)
    };
    // O nome está na memória de cada servidor.
    let nome = antes["nome"] != f["nome"];
    if nome {
        publica(&mut tx, s.clinica.id, "cache", s.clinica.id, versao + 1).await?;
    }
    tx.commit().await?;
    if nome || acertou {
        app.esquece(s.clinica.id).await;
    }
    let mut f = da_clinica(f);
    if acertou {
        f["fuso_acertado"] = json!(true);
    }
    if let Some(z) = outro {
        f["outro_fuso"] = json!(z);
    }
    Ok(Json(f))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn crianca_usa_o_cpf_do_responsavel() {
        let f = json!({ "idade": 7, "cpf": null, "responsavel_cpf": "52998224725", "responsavel_nome": "Ana", "responsavel_parentesco": null });
        let p = pronta(f);
        assert_eq!(p["faltam"]["documento"], json!([]));
        assert_eq!(p["faltam"]["menor"], json!(["responsavel_parentesco"]));
        assert_eq!(p["faltam"]["nota"][0], "cep");
        let p = pronta(json!({ "idade": 58, "cpf": null }));
        assert_eq!((&p["menor"], &p["faltam"]["documento"]), (&json!(false), &json!(["cpf"])));
        assert_eq!(pronta(json!({ "idade": null }))["menor"], false);
    }

    #[test]
    fn o_dia_do_cnpj_separa_o_que_entrou_antes() {
        let dia = |m: u8, d: u8| Date::from_calendar_date(2026, m.try_into().unwrap(), d).unwrap();
        let p = |v: &[(Option<Date>, Option<&str>)]| -> Vec<Periodo> {
            v.iter().map(|(d, c)| Periodo { desde: d.map(Dia), cnpj: c.map(str::to_owned) }).collect()
        };
        let (jul, set) = (dia(7, 1), dia(9, 10));
        let (sempre, em) = (Desde::Sempre, Desde::Dia);
        // Do CPF para o CNPJ, no meio do ano, e a volta.
        let v = periodos(vec![], None, Some("A"), em(jul));
        assert_eq!(v, p(&[(None, None), (Some(jul), Some("A"))]));
        assert_eq!(periodos(v.clone(), Some("A"), None, sempre), p(&[(None, None)]));
        // Número digitado errado: o dia fica.
        assert_eq!(
            periodos(v.clone(), Some("A"), Some("B"), sempre),
            p(&[(None, None), (Some(jul), Some("B"))])
        );
        // Trocou de empresa, ou fechou a que tinha.
        let w = periodos(v.clone(), Some("A"), Some("B"), em(set));
        assert_eq!(w, p(&[(None, None), (Some(jul), Some("A")), (Some(set), Some("B"))]));
        assert_eq!(periodos(v.clone(), Some("A"), None, em(set)).last(), p(&[(Some(set), None)]).last());
        // Só o dia estava errado, para frente, para trás, ou nunca tinha sido dito.
        assert_eq!(
            periodos(v.clone(), Some("A"), Some("A"), em(set)),
            p(&[(None, None), (Some(set), Some("A"))])
        );
        assert_eq!(
            periodos(v, Some("A"), Some("A"), em(dia(2, 1))),
            p(&[(None, None), (Some(dia(2, 1)), Some("A"))])
        );
        assert_eq!(
            periodos(vec![], Some("A"), Some("A"), em(jul)),
            p(&[(None, None), (Some(jul), Some("A"))])
        );
        assert_eq!(periodos(vec![], Some("A"), Some("A"), sempre), p(&[(None, Some("A"))]));
        let so_a = p(&[(None, Some("A"))]);
        assert_eq!(periodos(so_a, Some("A"), Some("A"), em(jul)), p(&[(None, None), (Some(jul), Some("A"))]));
        // Dia de antes de tudo: o período que ele cobre some.
        assert_eq!(
            periodos(w, Some("B"), Some("B"), em(dia(1, 1))),
            p(&[(None, None), (Some(dia(1, 1)), Some("B"))])
        );
    }

    #[test]
    fn quem_tem_cpf_nao_deve_cnpj() {
        let falta = |f: Value| da_clinica(f)["faltam"].clone();
        let f = falta(json!({ "cpf": "52998224725", "cnpj": null }));
        assert_eq!(
            f["documento"],
            json!(["endereco", "telefone", "responsavel_nome", "responsavel_registro"])
        );
        assert_eq!(f["nota"][0], "cnpj", "a nota só sai com CNPJ");
        assert_eq!(falta(json!({ "cpf": null, "cnpj": null }))["documento"][0], "cnpj");
    }

    #[test]
    fn endereco_do_timbre() {
        let f = json!({ "rua": "Rua das Acácias", "numero": "120", "bairro": "Centro", "cidade": "São Paulo", "uf": "SP", "cep": "01310100" });
        assert_eq!(numa_linha(&f).unwrap(), "Rua das Acácias, 120, Centro, São Paulo SP, CEP 01310-100");
        assert!(numa_linha(&json!({ "rua": "x" })).is_none());
    }
}
