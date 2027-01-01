//! As perguntas antes da consulta. O paciente responde aos poucos, para e volta pelo mesmo link. O que ele diz
//! chega à equipe como resposta e como aviso: nada entra sozinho no cadastro nem nas alergias.

use std::collections::{BTreeMap, BTreeSet};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    areas::{self, AreaDaSaude},
    banco::Tx,
    clinica::Clinica,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    de_que_area,
    links::Assunto,
    paciente::{Assinatura, Conteudo, apelido},
    perguntas::{self, Pergunta},
    porta::{Aberto, Batida},
    texto::{aceita, aceita_opcional, limpa},
};

/// O que o paciente autoriza ao assinar. Vai para o banco com as palavras do dia do envio.
fn termo(clinica: &Clinica, area: &AreaDaSaude) -> String {
    let (onde, atende) = match area.palavras.responsavel {
        Some(_) => ("no prontuário do animal", "o atende"),
        None => ("no meu prontuário", "me atende"),
    };
    format!(
        "A clínica {} pode guardar minhas respostas {onde}. Só quem {atende} lê. Posso pedir para ver ou corrigir \
         quando quiser.",
        clinica.nome
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum TemAlergia {
    Nao,
    Sim,
    Nsei,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Ajuda {
    Letra,
    Calma,
    Roda,
    Libras,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Alergia {
    substancia: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reacao: Option<String>,
}

/// Só o que mudou. Nome e nascimento não mudam por aqui: são eles que dizem de quem é o prontuário.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Cadastro {
    #[serde(skip_serializing_if = "Option::is_none")]
    nome: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    telefone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    convenio: Option<String>,
}

/// Pode vir pela metade: só o envio exige tudo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Respostas {
    /// Passou pela tela dos dados e disse que é isso mesmo.
    dados_certos: bool,
    cadastro: Cadastro,
    motivo: Option<String>,
    conta: Option<String>,
    alergia: Option<TemAlergia>,
    alergias: Vec<Alergia>,
    sem_remedio: bool,
    remedios: Vec<String>,
    autorizacao: Option<Assinatura>,
    chamar: Option<String>,
    ajudas: BTreeSet<Ajuda>,
    /// As da área de quem vai atender, pelo id da pergunta.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    perguntas: BTreeMap<String, Value>,
}

impl Respostas {
    /// Dentro dos limites e sem espaço sobrando.
    fn confere(self, da_area: &[Pergunta]) -> Resposta<Self> {
        if self.alergias.len() > 30 || self.remedios.len() > 40 {
            return Err(Erro::invalido("lista_longa", "A lista ficou longa demais. Conte o resto no dia."));
        }
        let lista = |l: Vec<String>| -> Resposta<Vec<String>> {
            Ok(l.iter()
                .map(|t| aceita(t, 200))
                .collect::<Resposta<Vec<_>>>()?
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect())
        };
        let mut alergias = Vec::with_capacity(self.alergias.len());
        for a in &self.alergias {
            let substancia = aceita(&a.substancia, 120)?;
            if substancia.chars().count() >= 2 {
                alergias.push(Alergia { substancia, reacao: aceita_opcional(a.reacao.as_deref(), 200)? });
            }
        }
        let c = self.cadastro;
        Ok(Self {
            cadastro: Cadastro {
                nome: aceita_opcional(c.nome.as_deref(), 160)?,
                telefone: aceita_opcional(c.telefone.as_deref(), 30)?,
                email: aceita_opcional(c.email.as_deref(), 160)?,
                convenio: aceita_opcional(c.convenio.as_deref(), 80)?,
            },
            motivo: aceita_opcional(self.motivo.as_deref(), 80)?,
            conta: aceita_opcional(self.conta.as_deref(), 4000)?,
            alergias,
            remedios: lista(self.remedios)?,
            autorizacao: self.autorizacao.map(Assinatura::confere).transpose()?,
            chamar: aceita_opcional(self.chamar.as_deref(), 80)?,
            perguntas: perguntas::confere(da_area, &self.perguntas)?,
            ..self
        })
    }

    /// As perguntas sem resposta, pelo nome que a tela usa para voltar a elas. O motivo não entra: quem prefere
    /// contar só para quem atende manda sem ele.
    fn faltam(&self) -> Vec<&'static str> {
        [
            (self.dados_certos, "dados"),
            (self.alergia.is_some_and(|a| a != TemAlergia::Sim || !self.alergias.is_empty()), "alergia"),
            (self.sem_remedio || !self.remedios.is_empty(), "remedios"),
            (self.autorizacao.is_some(), "autorizacao"),
            (self.chamar.is_some(), "chamar"),
        ]
        .into_iter()
        .filter_map(|(tem, nome)| (!tem).then_some(nome))
        .collect()
    }
}

/// O que a clínica já tem do paciente.
#[derive(Default, Deserialize)]
struct Ficha {
    nome: String,
    telefone: Option<String>,
    email: Option<String>,
    convenio: Option<String>,
    alergias: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
struct Novidade {
    id: Uuid,
    tipo: &'static str,
    chave: String,
    dados: Value,
}

/// O que é novo e alguém precisa conferir. Repetir o que já está na ficha não vira aviso; negar uma alergia
/// registrada vira, porque um dos dois está errado.
fn novidades(r: &Respostas, f: &Ficha) -> Vec<Novidade> {
    let mut l = Vec::new();
    let mut mais = |tipo, chave: String, dados| l.push(Novidade { id: novo_id(), tipo, chave, dados });
    match r.alergia {
        Some(TemAlergia::Sim) => {
            let mut vistas: BTreeSet<String> = f.alergias.iter().map(|a| limpa(a)).collect();
            for a in &r.alergias {
                let c = limpa(&a.substancia);
                if vistas.insert(c.clone()) {
                    mais("alergia", c, json!(a));
                }
            }
        }
        Some(TemAlergia::Nao) if !f.alergias.is_empty() => {
            mais("alergia", "nega".into(), json!({ "nega": true, "registradas": f.alergias.len() }));
        }
        _ => {}
    }
    let mudou = |novo: &Option<String>, tem: Option<&str>, limpo: fn(&str) -> String| {
        novo.clone().filter(|n| tem.is_none_or(|t| limpo(t) != limpo(n)))
    };
    let numero = |t: &str| t.chars().filter(char::is_ascii_digit).collect();
    let c = &r.cadastro;
    let dados: Map<String, Value> = [
        ("nome", mudou(&c.nome, Some(&f.nome), str::to_owned)),
        ("telefone", mudou(&c.telefone, f.telefone.as_deref(), numero)),
        ("email", mudou(&c.email, f.email.as_deref(), str::to_lowercase)),
        ("convenio", mudou(&c.convenio, f.convenio.as_deref(), limpa)),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k.to_owned(), Value::from(v?))))
    .collect();
    if !dados.is_empty() {
        mais("cadastro", String::new(), Value::Object(dados));
    }
    l
}

/// Só o bastante para a pessoa reconhecer que é ela.
fn mascara(email: &str) -> String {
    match email.split_once('@') {
        Some((n, d)) => format!("{}***@{d}", n.chars().next().unwrap_or('*')),
        None => "***".into(),
    }
}

/// O link passa pela mão de quem o criou, e a data de nascimento está na ficha: os dois juntos não provam que é o
/// paciente. O que já foi escrito só volta ao aparelho em que foi escrito, ao link que saiu direto para o e-mail dele
/// ou ao link criado por quem pode ler o prontuário.
pub async fn para_o_paciente(tx: &mut Tx, app: &App, b: &Batida, l: &Aberto) -> Resposta<Conteudo> {
    let clinica = &*b.clinica;
    type Linha = (String, Value, Option<String>);
    let Some(vez) = crate::chegada::busca(tx, clinica, l).await? else { return Ok(None) };
    let a_pagar = crate::chegada::a_pagar(tx, app, clinica, &vez, l).await?;
    let l: Option<Linha> = sqlx::query_as(concat!(
        "select ",
        apelido!(),
        ", jsonb_build_object('respostas', case when e.entrega then coalesce(q.respostas, '{}') else '{}' end, \
             'guardadas', coalesce(q.respostas <> '{}', false) and not e.entrega, 'enviada_em', q.enviada_em, \
             'conferida', q.conferida_em is not null, 'versao', coalesce(q.versao, 0), \
             'cadastro', jsonb_build_object('nome', p.nome, 'telefone_final', right(regexp_replace(p.telefone, '\\D', '', 'g'), 4), \
                 'convenio', p.convenio)), \
             p.email \
         from compromissos c join pacientes p on p.id = c.paciente_id \
             left join preconsultas q on q.compromisso_id = c.id \
             cross join lateral (select coalesce(q.aparelho = any($3), false) or exists (select from links k \
                 where k.token_hash = $2 and (k.por_email or k.le_respostas or k.passe_hash = q.aparelho)) as entrega) e \
         where c.id = $1"
    ))
    .bind(l.assunto_id)
    .bind(b.link_resumo().as_slice())
    .bind(b.passes())
    .fetch_optional(&mut **tx)
    .await?;
    let Some((apelido, mut v, email)) = l else { return Ok(None) };
    let area = vez.area();
    // O horário, a fila e o que a pessoa já avisou: os mesmos do link de chegada.
    if let (Some(v), Value::Object(h)) = (v.as_object_mut(), vez.json()) {
        v.extend(h);
    }
    v["cadastro"]["email"] = json!(email.as_deref().map(mascara));
    v["termo"] = json!(termo(clinica, area));
    v["perguntas"] = json!(perguntas::da_area(area.id));
    v["apoio"] = perguntas::apoio(area);
    v["a_pagar"] = a_pagar;
    Ok(Some((apelido, v)))
}

#[derive(Deserialize)]
pub struct Envio {
    versao: i32,
    respostas: Respostas,
}

fn ja_conferida() -> Erro {
    Erro::conflito("ja_conferida", "A equipe já leu suas respostas. Conte o resto no dia.")
}

/// A linha deste compromisso, travada, com a versão 0 quando ainda não existe.
#[derive(sqlx::FromRow)]
struct Atual {
    versao: i32,
    respostas: Jsonb<Respostas>,
    enviada: bool,
    conferida: bool,
    ficha: Jsonb<Ficha>,
    profissional: Uuid,
}

async fn trava(tx: &mut Tx, l: &Aberto) -> Resposta<Atual> {
    // O paciente é quem fica travado: a linha da pré-consulta pode ainda não existir.
    let aberto: Option<Uuid> = sqlx::query_scalar(
        "select c.profissional_id from compromissos c join pacientes p on p.id = c.paciente_id \
         where c.id = $1 and c.situacao not in ('cancelado', 'faltou', 'finalizado') for no key update of p",
    )
    .bind(l.assunto_id)
    .fetch_optional(&mut **tx)
    .await?;
    let profissional = aberto.ok_or_else(|| l.fechado())?;
    Ok(sqlx::query_as(
        "select coalesce(q.versao, 0) as versao, coalesce(q.respostas, '{}') as respostas, \
             q.enviada_em is not null as enviada, q.conferida_em is not null as conferida, \
             jsonb_build_object('nome', p.nome, 'telefone', p.telefone, 'email', p.email, 'convenio', p.convenio, \
                 'alergias', (select coalesce(jsonb_agg(a.substancia), '[]') from alergias a \
                     where a.paciente_id = p.id and a.retirada_em is null)) as ficha, $3::uuid as profissional \
         from pacientes p left join preconsultas q on q.compromisso_id = $2 where p.id = $1",
    )
    .bind(l.paciente_id)
    .bind(l.assunto_id)
    .bind(profissional)
    .fetch_one(&mut **tx)
    .await?)
}

/// Guarda aos poucos. Mudar depois de enviar volta a ser rascunho até enviar de novo.
pub async fn grava(State(app): State<App>, b: Batida, Corpo(e): Corpo<Envio>) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::Preconsulta]).await?;
    let a = trava(&mut tx, &l).await?;
    let da_area = perguntas::da_area(de_que_area::de_quem_atende(&mut tx, Some(a.profissional)).await?.id);
    let r = e.respostas.confere(da_area)?;
    if a.conferida {
        return Err(ja_conferida());
    }
    if a.versao == e.versao + 1 && a.respostas.0 == r {
        // O mesmo envio de novo, por queda de rede.
        return Ok(Json(json!({ "versao": a.versao, "faltam": r.faltam() })));
    }
    if a.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let versao: i32 = sqlx::query_scalar(
        "insert into preconsultas (clinica_id, compromisso_id, respostas, perguntas, aparelho) values ($1, $2, $3, $4, $5) \
         on conflict (clinica_id, compromisso_id) do update set respostas = $3, perguntas = $4, enviada_em = null, termo = null, \
             aparelho = $5, versao = preconsultas.versao + 1 returning versao",
    )
    .bind(b.clinica.id)
    .bind(l.assunto_id)
    .bind(Jsonb(&r))
    .bind(perguntas::por_escrito(da_area, &r.perguntas))
    .bind(b.aparelho())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "versao": versao, "faltam": r.faltam() })))
}

pub async fn envia(State(app): State<App>, b: Batida) -> Resposta<Json<Value>> {
    let (mut tx, l) = b.para(&app, &[Assunto::Preconsulta]).await?;
    let a = trava(&mut tx, &l).await?;
    let r = a.respostas.0;
    if a.conferida {
        return Err(ja_conferida());
    }
    if a.enviada {
        return Ok(Json(json!({ "versao": a.versao, "enviada": true })));
    }
    let area = de_que_area::de_quem_atende(&mut tx, Some(a.profissional)).await?;
    if !r.faltam().is_empty() {
        return Err(Erro::invalido("falta_responder", "Ainda faltam respostas."));
    }
    let n = novidades(&r, &a.ficha.0);
    // Aviso igual que alguém já conferiu não volta. O que o paciente retirou continua na fila, marcado.
    let (versao, _): (i32, Option<i64>) = sqlx::query_as(
        "with q as ( \
             update preconsultas set enviada_em = now(), termo = $3, versao = versao + 1 where compromisso_id = $2 \
             returning versao), \
         n as (select * from jsonb_to_recordset($4) as x(id uuid, tipo text, chave text, dados jsonb)), \
         novos as ( \
             insert into avisos_paciente (clinica_id, id, paciente_id, tipo, assunto_id, chave, dados) \
             select $1, n.id, $5, n.tipo, $2, n.chave, n.dados from n where not exists ( \
                 select from avisos_paciente v where v.paciente_id = $5 and v.assunto_id = $2 and v.tipo = n.tipo \
                     and v.chave = n.chave and v.dados = n.dados and v.conferido_em is not null) \
             on conflict (clinica_id, assunto_id, tipo, chave) where conferido_em is null \
                 do update set dados = excluded.dados returning id), \
         retirados as ( \
             update avisos_paciente v set dados = v.dados || '{\"retirada\": true}' \
             where v.assunto_id = $2 and v.paciente_id = $5 and v.conferido_em is null \
                 and not exists (select from n where n.tipo = v.tipo and n.chave = v.chave)), \
         hist as ( \
             insert into auditoria (clinica_id, id, acao, alvo, alvo_id) \
             values ($1, $6, 'paciente_enviou_preconsulta', 'compromisso', $2)) \
         select q.versao, (select count(avisa('aviso', novos.id, 0)) from novos) from q",
    )
    .bind(b.clinica.id)
    .bind(l.assunto_id)
    .bind(termo(&b.clinica, area))
    .bind(Jsonb(&n))
    .bind(l.paciente_id)
    .bind(novo_id())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "versao": versao, "enviada": true })))
}

/// As respostas para quem vai atender. Só o que já foi enviado: rascunho ainda é do paciente.
pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let (v, _): (Value, Option<i32>) = sqlx::query_as(
        "select jsonb_build_object('compromisso_id', c.id, 'paciente_id', c.paciente_id, 'situacao', \
                 case when q.conferida_em is not null then 'conferida' when q.enviada_em is not null then 'enviada' \
                      when q.compromisso_id is not null then 'comecou' else 'nao_comecou' end, \
                 'respostas', case when q.enviada_em is not null then q.respostas end, \
                 'perguntas', case when q.enviada_em is not null then q.perguntas end, 'termo', q.termo, \
                 'enviada_em', q.enviada_em, 'conferida_em', q.conferida_em, \
                 'conferida_por', (select u.nome from usuarios u where u.id = q.conferida_por), \
                 'versao', coalesce(q.versao, 0)), \
             case when q.enviada_em is not null then anota_leitura($2, c.paciente_id) end \
         from compromissos c left join preconsultas q on q.compromisso_id = c.id where c.id = $1 \
             and (c.profissional_id = any($3)) is not true",
    )
    .bind(compromisso)
    .bind(s.usuario)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct Conferencia {
    versao: i32,
}

/// Diz que alguém leu. Daqui em diante o paciente não muda mais. Os avisos se resolvem um a um.
pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(compromisso): Caminho<Uuid>,
    Corpo(e): Corpo<Conferencia>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    let dono: Option<Uuid> = sqlx::query_scalar("select profissional_id from compromissos where id = $1")
        .bind(compromisso)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    areas::de_outra(&mut tx, &s).await?.exige(dono)?;
    let versao: Option<i32> = sqlx::query_scalar(
        "with q as ( \
             update preconsultas set conferida_em = now(), conferida_por = $3, versao = versao + 1 \
             where compromisso_id = $2 and versao = $4 and enviada_em is not null and conferida_em is null \
             returning versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $5, $3, 'conferiu_preconsulta', 'compromisso', $2 from q) \
         select versao from q",
    )
    .bind(s.clinica.id)
    .bind(compromisso)
    .bind(s.usuario)
    .bind(e.versao)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(versao) = versao {
        tx.commit().await?;
        return Ok(Json(json!({ "versao": versao, "situacao": "conferida" })));
    }
    let (enviada, conferida): (bool, bool) = sqlx::query_as(
        "select enviada_em is not null, conferida_em is not null from preconsultas where compromisso_id = $1",
    )
    .bind(compromisso)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    Err(if conferida {
        Erro::conflito("ja_conferida", "Outra pessoa já conferiu estas respostas.")
    } else if enviada {
        Erro::VersaoAntiga
    } else {
        Erro::conflito("falta_enviar", "O paciente ainda está respondendo.")
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ficha() -> Ficha {
        Ficha {
            nome: "Bruno Lacerda".into(),
            telefone: Some("(11) 90000-2210".into()),
            email: Some("bruno@exemplo.example".into()),
            convenio: None,
            alergias: vec!["Penicilina".into()],
        }
    }

    fn respostas(v: Value) -> Respostas {
        serde_json::from_value::<Respostas>(v).unwrap().confere(&[]).unwrap()
    }

    #[test]
    fn so_o_que_e_novo_vira_aviso() {
        let r = respostas(json!({ "alergia": "sim", "alergias": [{ "substancia": "penicilina" },
            { "substancia": "Dipirona", "reacao": "coceira" }, { "substancia": "DIPIRONA" }],
            "cadastro": { "telefone": "11900002210", "email": "Bruno@exemplo.example", "convenio": "Convênio Cedro" } }));
        let l = novidades(&r, &ficha());
        let visto: Vec<_> = l.iter().map(|n| (n.tipo, n.chave.as_str(), n.dados.clone())).collect();
        assert_eq!(
            visto,
            [
                ("alergia", "dipirona", json!({ "substancia": "Dipirona", "reacao": "coceira" })),
                ("cadastro", "", json!({ "convenio": "Convênio Cedro" })),
            ]
        );
    }

    #[test]
    fn negar_alergia_registrada_avisa() {
        let r = respostas(json!({ "alergia": "nao" }));
        assert_eq!(novidades(&r, &ficha())[0].dados, json!({ "nega": true, "registradas": 1 }));
        assert!(novidades(&r, &Ficha { alergias: vec![], ..ficha() }).is_empty());
        assert!(novidades(&respostas(json!({ "alergia": "nsei" })), &ficha()).is_empty());
    }

    #[test]
    fn diz_o_que_falta() {
        assert_eq!(respostas(json!({})).faltam(), ["dados", "alergia", "remedios", "autorizacao", "chamar"]);
        assert!(
            respostas(json!({ "alergia": "sim" })).faltam().contains(&"alergia"),
            "sim sem dizer qual não vale"
        );
        assert!(serde_json::from_value::<Respostas>(json!({ "diagnostico": "x" })).is_err());
    }

    #[test]
    fn email_so_com_a_primeira_letra() {
        assert_eq!(mascara("bruno@exemplo.example"), "b***@exemplo.example");
        assert_eq!(mascara("x"), "***");
    }
}
