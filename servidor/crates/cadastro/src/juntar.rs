//! Duas fichas da mesma pessoa viram uma. Nada se apaga: a que sai fica guardada, apontando para a que ficou, e
//! desfazer devolve cada linha à ficha de antes. Quem decide é sempre a pessoa: aqui só se sugere.
//!
//! Evolução encerrada, receita assinada e lançamento confirmado não mudam nunca. Juntar troca só de quem é a linha,
//! por dentro de duas funções do banco (`junta_cadastros` e `separa_cadastros`), e o servidor não tem outro caminho.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::comum::{Hora, Mudanca, motivo, registra};

/// O nome de cada tabela na prévia. `true` é prontuário: quem não o lê vê só a soma.
pub const NOMES: &[(&str, &str, bool)] = &[
    ("alergias", "Alergias", true),
    ("anexos", "Arquivos", true),
    ("animais", "Dados do animal", false),
    ("aplicacoes", "Mapas de aplicação", true),
    ("arcadas", "Arcada dentária", true),
    ("atendimentos", "Atendimentos", true),
    ("autorizacoes", "Autorizações do convênio", false),
    ("glosas", "Recusas do convênio", false),
    ("avaliacoes", "Fichas e medidas", true),
    ("estudos", "Exames de imagem", true),
    ("imagem_pedidos", "Pedidos de exame de imagem", true),
    ("avisos_paciente", "Avisos do paciente", false),
    ("casa_programas", "Programas para casa", true),
    ("cirurgias", "Cirurgias", true),
    ("clube_adesoes", "Planos contratados", false),
    ("clube_pessoas", "Lugar em plano da clínica", false),
    ("clube_usos", "Usos do plano", false),
    ("compromissos", "Horários na agenda", false),
    ("cobrancas", "Conversas de cobrança", false),
    ("consentimentos", "Autorizações de uso de dados", false),
    ("contatos", "Contatos antes de virar paciente", false),
    ("degluticoes", "Provas de deglutição", true),
    ("documentos", "Documentos", false),
    ("espera", "Lista de espera", false),
    ("exames", "Exames", true),
    ("grupo_pessoas", "Grupos", false),
    ("infusoes", "Infusões", true),
    ("internacoes", "Internações", true),
    ("lancamentos", "Lançamentos do caixa", false),
    ("links", "Links enviados", false),
    ("mapa_achados", "Achados no desenho", true),
    ("mensagens", "Mensagens", false),
    ("obitos", "Óbito", true),
    ("opinioes", "Opiniões", false),
    ("orcamentos", "Orçamentos", false),
    ("pacotes", "Pacotes de sessões", false),
    ("pedidos_confirmacao", "Pedidos de confirmação", false),
    ("pes_achados", "Achados no pé", true),
    ("planos_alimentares", "Planos alimentares", true),
    ("prevencoes", "Prevenções", true),
    ("producao", "Produção", false),
    ("recados", "Recados da equipe", false),
    ("receitas", "Receitas", true),
    ("recordatorios", "Recordatórios", true),
    ("relacoes", "Mapas das relações", true),
    ("rotina_feitos", "O que as rotinas fizeram", false),
    ("series", "Séries de horários", false),
    ("sigilosas", "Anotações sigilosas", true),
    ("tarefas", "Tarefas", false),
    ("tratamentos", "Tratamentos por sessão", true),
    ("vacinas", "Vacinas", true),
    ("vaga_chamados", "Chamados para vaga", false),
    ("vig_usos", "Pacotes esterilizados usados", true),
];

fn pode(s: &Sessao) -> Resposta<()> {
    s.exige(Permissao::EditarPaciente)
}

/// Quem levou o quê, com nome que a pessoa entende.
fn por_nome(s: &Sessao, contas: &Map<String, Value>) -> Vec<Value> {
    let ve = s.permissoes.tem(Permissao::VerProntuario);
    let mut clinico = 0;
    let mut l = vec![];
    for (t, n) in contas {
        let n = n.as_i64().unwrap_or(0);
        let (nome, do_prontuario) =
            NOMES.iter().find(|x| x.0 == t).map_or((t.as_str(), true), |x| (x.1, x.2));
        if do_prontuario && !ve {
            clinico += n;
        } else if n > 0 {
            l.push(json!({ "tabela": t, "nome": nome, "quantos": n }));
        }
    }
    if clinico > 0 {
        l.push(json!({ "tabela": "prontuario", "nome": "Itens do prontuário", "quantos": clinico }));
    }
    l
}

/// Mesmo nome, ou mesmo nascimento com o primeiro e o último nome iguais, ou mesmo telefone com o primeiro nome
/// igual, porque família divide telefone. Dois CPF diferentes ou dois nascimentos diferentes são duas pessoas. Mesmo
/// CPF nunca aparece aqui: o banco não deixa entrar a segunda ficha. Grupo com mais de 20 é número da própria clínica
/// ou nome de teste, e não repetição.
const SUGESTOES: &str = "with p as materialized (select p.id, w.nome, split_part(w.nome, ' ', 1) as primeiro, \
         substring(w.nome from '[^ ]+$') as ultimo, p.nascimento, p.cpf, \
         case when length(regexp_replace(p.telefone, '\\D', '', 'g')) >= 8 then right(regexp_replace(p.telefone, '\\D', '', 'g'), 8) end as tel \
       from pacientes p join paciente_palavras w on w.clinica_id = p.clinica_id and w.paciente_id = p.id and w.palavra = '' \
       where p.junto_de is null), \
     g as (select array_agg(id) as ids from p group by nome having count(*) between 2 and 20 \
       union all select array_agg(id) from p where nascimento is not null group by nascimento, primeiro, ultimo having count(*) between 2 and 20 \
       union all select array_agg(id) from p where tel is not null group by tel, primeiro having count(*) between 2 and 20), \
     par as (select distinct a, b from g, unnest(ids) a, unnest(ids) b where a < b), \
     bom as (select a.id as a, b.id as b, array_remove(array[case when a.nome = b.nome then 'nome' end, \
           case when a.nascimento = b.nascimento then 'nascimento' end, case when a.tel = b.tel then 'telefone' end], null) as iguais \
       from par join p a on a.id = par.a join p b on b.id = par.b \
       where (a.cpf is null or b.cpf is null) and (a.nascimento = b.nascimento) is not false \
         and not exists (select 1 from juncao_recusas r where r.um = a.id and r.outro = b.id)) \
     select jsonb_build_object('iguais', iguais, 'fichas', (select jsonb_agg(jsonb_build_object('id', x.id, \
         'nome', coalesce(x.nome_social, x.nome), 'nascimento', x.nascimento, 'telefone', x.telefone, 'com_cpf', x.cpf is not null, \
         'criada_em', x.criado_em, 'versao', x.versao, 'horarios', (select count(*) from compromissos c where c.paciente_id = x.id)) \
         order by x.criado_em, x.id) from pacientes x where x.id in (s.a, s.b))) \
     from (select * from bom order by cardinality(iguais) desc, a, b limit 50) s order by cardinality(iguais) desc, a, b";

pub async fn sugestoes(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Value> = sqlx::query_scalar(SUGESTOES).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l })))
}

#[derive(Deserialize)]
pub struct Recusa {
    um: Uuid,
    outro: Uuid,
    /// `false` volta a sugerir.
    #[serde(default = "sim")]
    diferentes: bool,
}
fn sim() -> bool {
    true
}

/// `São pessoas diferentes`: o par não aparece mais.
pub async fn recusa(State(app): State<App>, Quem(s): Quem, Corpo(r): Corpo<Recusa>) -> Resposta<StatusCode> {
    pode(&s)?;
    let (um, outro) = (r.um.min(r.outro), r.um.max(r.outro));
    let mut tx = app.tx(&s).await?;
    let achou: i64 = sqlx::query_scalar("select count(*) from pacientes where id in ($1, $2)")
        .bind(um)
        .bind(outro)
        .fetch_one(&mut *tx)
        .await?;
    if achou != 2 {
        return Err(Erro::NaoEncontrado);
    }
    let q = if r.diferentes {
        sqlx::query("insert into juncao_recusas (clinica_id, um, outro, usuario_id) values ($3, $1, $2, $4) on conflict do nothing")
            .bind(um)
            .bind(outro)
            .bind(s.clinica.id)
            .bind(s.usuario)
    } else {
        sqlx::query("delete from juncao_recusas where um = $1 and outro = $2").bind(um).bind(outro)
    };
    if q.execute(&mut *tx).await?.rows_affected() > 0 {
        let m = Mudanca {
            acao: if r.diferentes { "disse_pessoas_diferentes" } else { "voltou_a_comparar" },
            alvo: "paciente",
            id: um,
            detalhe: json!({ "outro": outro }),
            avisa: None,
        };
        registra(&mut tx, &s, m).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn contas(tx: &mut Tx, paciente: Uuid) -> Resposta<Map<String, Value>> {
    // Texto fixo: os nomes vêm da lista daqui, que um teste compara com a do banco.
    let sql = NOMES
        .iter()
        .map(|(t, ..)| format!("select '{t}' as t, count(*) as n from {t} where paciente_id = $1"))
        .collect::<Vec<_>>()
        .join(" union all ");
    let v: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select coalesce(jsonb_object_agg(t, n), '{{}}') from ({sql}) x"
    )))
    .bind(paciente)
    .fetch_one(&mut **tx)
    .await?;
    Ok(if let Value::Object(m) = v { m } else { Map::new() })
}

/// Id, o que a tela mostra, a quem já foi juntada, nascimento e CPF.
type Ficha = (Uuid, Value, Option<Uuid>, Option<time::Date>, Option<String>);

/// O que vai junto e o que impede, antes de qualquer coisa mudar.
pub async fn previa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((de, para)): Caminho<(Uuid, Uuid)>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let fichas: Vec<Ficha> = sqlx::query_as(
        "select id, jsonb_build_object('id', id, 'nome', coalesce(nome_social, nome), 'nascimento', nascimento, 'telefone', telefone, \
           'email', email, 'convenio', convenio, 'com_cpf', cpf is not null, 'criada_em', criado_em, 'versao', versao), \
           junto_de, nascimento, cpf from pacientes where id in ($1, $2)",
    )
    .bind(de)
    .bind(para)
    .fetch_all(&mut *tx)
    .await?;
    let acha = |id| fichas.iter().find(|f| f.0 == id).ok_or(Erro::NaoEncontrado);
    let (a, b) = (acha(de)?, acha(para)?);
    if de == para || a.2.is_some() || b.2.is_some() {
        return Err(regra("ja_juntado"));
    }
    let levou = contas(&mut tx, de).await?;
    let impede: Option<String> =
        sqlx::query_scalar("select impede_juntar($1, $2)").bind(de).bind(para).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    let mut avisos = vec![];
    if a.4.is_some() && b.4.is_some() {
        avisos.push("As duas fichas têm CPF, e eles são diferentes. Confira se é a mesma pessoa.");
    }
    if a.3.is_some() && b.3.is_some() && a.3 != b.3 {
        avisos.push("As datas de nascimento são diferentes. Confira se é a mesma pessoa.");
    }
    let impede = match impede.as_deref().map(regra) {
        Some(Erro::Conflito { codigo, mensagem }) => json!({ "codigo": codigo, "mensagem": mensagem }),
        _ => Value::Null,
    };
    Ok(Json(json!({
        "sai": a.1, "fica": b.1, "vai_junto": por_nome(&s, &levou), "avisos": avisos,
        "impede": impede,
    })))
}

#[derive(Deserialize)]
pub struct Juntar {
    id: Option<Uuid>,
    /// As versões que a prévia mostrou: se uma das fichas mudou depois, a pessoa olha de novo.
    versao_sai: i32,
    versao_fica: i32,
    motivo: String,
    pin: String,
}

fn regra(r: &str) -> Erro {
    match r {
        "ja_juntado" => Erro::conflito("ja_juntado", "Uma destas fichas já foi juntada a outra."),
        "alergia_diferente" => Erro::conflito(
            "alergia_diferente",
            "A mesma alergia está nas duas fichas com gravidade diferente. Quem atende precisa acertar antes.",
        ),
        "atendimento_aberto" => Erro::conflito(
            "atendimento_aberto",
            "Há um atendimento aberto em cada ficha, com o mesmo profissional. Encerre um deles antes.",
        ),
        "dois_planos" => Erro::conflito(
            "dois_planos",
            "As duas fichas estão em um plano da clínica. Tire uma delas do plano, ou cancele o plano dela, e junte de novo.",
        ),
        "ja_saiu_do_plano" => Erro::conflito(
            "ja_saiu_do_plano",
            "A ficha que fica já saiu do plano em que a outra está. Junte ao contrário: fique com a que ainda está no plano.",
        ),
        "dois_planos_alimentares" => Erro::conflito(
            "dois_planos_alimentares",
            "Cada ficha tem um plano alimentar valendo. Encerre um deles antes.",
        ),
        "mesmo_grupo" => Erro::conflito(
            "mesmo_grupo",
            "As duas fichas estão no mesmo grupo. Tire uma delas do grupo antes.",
        ),
        "mesma_vaga" => Erro::conflito(
            "mesma_vaga",
            "As duas fichas foram chamadas para a mesma vaga da agenda. Anote a resposta de uma delas antes.",
        ),
        "tutor_diferente" => Erro::conflito(
            "tutor_diferente",
            "As duas fichas têm tutor ou contato diferente. Deixe as duas com o mesmo tutor e junte de novo.",
        ),
        "dois_internados" => Erro::conflito(
            "dois_internados",
            "As duas fichas estão internadas agora. Dê alta em uma delas antes.",
        ),
        "ja_separado" => Erro::conflito("ja_separado", "Esta junção já foi desfeita."),
        "junto_depois" => Erro::conflito(
            "junto_depois",
            "A ficha que ficou foi juntada a outra depois. Desfaça primeiro a mais nova.",
        ),
        _ => Erro::Interno(format!("junção: {r}")),
    }
}

fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some(
            r @ ("ja_juntado"
            | "alergia_diferente"
            | "atendimento_aberto"
            | "dois_planos"
            | "ja_saiu_do_plano"
            | "ja_separado"
            | "junto_depois"
            | "dois_planos_alimentares"
            | "mesmo_grupo"
            | "mesma_vaga"
            | "tutor_diferente"
            | "dois_internados"),
        ) => regra(r),
        Some("paciente_cpf") => Erro::conflito(
            "cpf_repetido",
            "O CPF desta ficha foi usado em outra depois da junção. Acerte o CPF antes de desfazer.",
        ),
        _ => e,
    }
}

pub async fn junta(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((de, para)): Caminho<(Uuid, Uuid)>,
    Corpo(j): Corpo<Juntar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    pode(&s)?;
    let motivo = motivo(&j.motivo)?;
    app.exige_pin(&s, &j.pin).await?;
    let id = j.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // A resposta se perdeu e a tela mandou de novo.
    let ja = sqlx::query("select 1 from juncoes where id = $1 and de = $2 and para = $3")
        .bind(id)
        .bind(de)
        .bind(para)
        .fetch_optional(&mut *tx)
        .await?;
    if ja.is_none() {
        // Primeiro a fila da clínica, na mesma ordem da função: quem confere não pode prender a ficha antes dela.
        sqlx::query("select fila_do_repasse($1)").bind(s.clinica.id).execute(&mut *tx).await?;
        let versoes: Vec<(Uuid, i32)> =
            sqlx::query_as("select id, versao from pacientes where id in ($1, $2) order by id for update")
                .bind(de)
                .bind(para)
                .fetch_all(&mut *tx)
                .await?;
        for (ficha, versao) in [(de, j.versao_sai), (para, j.versao_fica)] {
            let v = versoes.iter().find(|v| v.0 == ficha).ok_or(Erro::NaoEncontrado)?;
            if v.1 != versao {
                return Err(Erro::VersaoAntiga);
            }
        }
        let levou: Option<Value> = sqlx::query_scalar("select junta_cadastros($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(de)
            .bind(para)
            .bind(s.usuario)
            .bind(&motivo)
            .fetch_one(&mut *tx)
            .await
            .map_err(traduz)?;
        let detalhe =
            json!({ "juncao": id, "saiu": de, "levou": levou.ok_or(Erro::NaoEncontrado)?, "motivo": motivo });
        let m = Mudanca {
            acao: "juntou_fichas",
            alvo: "paciente",
            id: para,
            detalhe,
            avisa: Some(("paciente", j.versao_fica + 1)),
        };
        registra(&mut tx, &s, m).await?;
    }
    let r = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(sqlx::FromRow)]
struct Juncao {
    id: Uuid,
    sai: Value,
    fica: Value,
    motivo: String,
    levou: Value,
    completou: Vec<String>,
    feita_por: String,
    feita_em: Hora,
    desfeita_em: Option<Hora>,
    desfeita_motivo: Option<String>,
    versao: i32,
}

macro_rules! juncoes {
    ($resto:literal) => {
        concat!(
            "select j.id, jsonb_build_object('id', a.id, 'nome', coalesce(a.nome_social, a.nome)) as sai, \
               jsonb_build_object('id', b.id, 'nome', coalesce(b.nome_social, b.nome)) as fica, j.motivo, j.levou, j.completou, \
               u.nome as feita_por, j.feita_em, j.desfeita_em, j.desfeita_motivo, j.versao \
             from juncoes j join pacientes a on a.clinica_id = j.clinica_id and a.id = j.de \
             join pacientes b on b.clinica_id = j.clinica_id and b.id = j.para \
             join usuarios u on u.clinica_id = j.clinica_id and u.id = j.feita_por ",
            $resto
        )
    };
}

impl Juncao {
    fn mostra(&self, s: &Sessao) -> Value {
        json!({
            "id": self.id, "sai": self.sai, "fica": self.fica, "motivo": self.motivo, "completou": self.completou,
            "levou": self.levou.as_object().map(|m| por_nome(s, m)), "feita_por": self.feita_por, "feita_em": self.feita_em,
            "desfeita_em": self.desfeita_em, "desfeita_motivo": self.desfeita_motivo, "versao": self.versao,
        })
    }
}

async fn uma(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Value> {
    let j: Option<Juncao> =
        sqlx::query_as(juncoes!("where j.id = $1")).bind(id).fetch_optional(&mut **tx).await?;
    j.map(|j| j.mostra(s)).ok_or(Erro::NaoEncontrado)
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Juncao> =
        sqlx::query_as(juncoes!("order by j.feita_em desc, j.id desc limit 100")).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.iter().map(|j| j.mostra(&s)).collect::<Vec<_>>() })))
}

#[derive(Deserialize)]
pub struct Separar {
    versao: i32,
    motivo: String,
    pin: String,
}

pub async fn separa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(j): Corpo<Separar>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    let motivo = motivo(&j.motivo)?;
    app.exige_pin(&s, &j.pin).await?;
    let mut tx = app.tx(&s).await?;
    let (versao, para): (i32, Uuid) = sqlx::query_as("select versao, para from juncoes where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    // Duas pessoas ao mesmo tempo: a segunda para em `ja_separado`, por dentro da função.
    if versao != j.versao {
        return Err(Erro::VersaoAntiga);
    }
    let voltou: Option<Value> = sqlx::query_scalar("select separa_cadastros($1, $2, $3)")
        .bind(id)
        .bind(s.usuario)
        .bind(&motivo)
        .fetch_one(&mut *tx)
        .await
        .map_err(traduz)?;
    let detalhe = json!({ "juncao": id, "voltou": voltou.ok_or(Erro::NaoEncontrado)?, "motivo": motivo });
    // Versão zero: a tela busca de novo, seja qual for a que tem.
    let m =
        Mudanca { acao: "separou_fichas", alvo: "paciente", id: para, detalhe, avisa: Some(("paciente", 0)) };
    registra(&mut tx, &s, m).await?;
    let r = uma(&mut tx, &s, id).await?;
    tx.commit().await?;
    Ok(Json(r))
}
