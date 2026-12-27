//! Modelos de documento. Os que vêm prontos moram aqui e o banco só guarda o que a clínica mudou, como nos
//! módulos. Texto entre colchetes é campo: uns o sistema preenche, os outros a pessoa responde.

use std::collections::BTreeMap;

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta,
    areas::{self, AreaDaSaude},
    auditoria,
    erro::{Busca, Caminho, Corpo},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    de_que_area,
    prontos::{Norma, PRONTOS, Pronto},
    texto::{aceita, limpa},
};

pub const TIPOS: [&str; 6] = ["atestado", "exame", "termo", "declaracao", "encaminhamento", "outro"];
pub const ASSINAM: [&str; 4] = ["profissional", "recepcao", "paciente", "os_dois"];

/// Leva a palavra de um profissional: só quem prescreve emite, e só quem vê prontuário lê.
#[must_use]
pub fn clinico(assina: &str) -> bool {
    matches!(assina, "profissional" | "os_dois")
}

/// Atestado, exame e encaminhamento sempre saem em nome de quem atende.
fn combina(tipo: &str, assina: &str) -> bool {
    TIPOS.contains(&tipo)
        && ASSINAM.contains(&assina)
        && (clinico(assina) || !matches!(tipo, "atestado" | "exame" | "encaminhamento"))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Modelo {
    pub id: Uuid,
    pub tipo: String,
    pub nome: String,
    pub texto: String,
    pub assina: String,
    /// Vazio serve a todas.
    pub areas: Vec<String>,
    pub ativo: bool,
    #[serde(with = "rfc3339::option", default)]
    pub mudado_em: Option<OffsetDateTime>,
    pub mudado_por: Option<String>,
    pub versao: i32,
}

impl From<&Pronto> for Modelo {
    fn from(p: &Pronto) -> Self {
        Self {
            id: p.id,
            tipo: p.tipo.into(),
            nome: p.nome.into(),
            texto: p.texto.into(),
            assina: p.assina.into(),
            areas: p.areas.iter().map(|a| (*a).to_owned()).collect(),
            ativo: true,
            mudado_em: None,
            mudado_por: None,
            versao: 0,
        }
    }
}

fn pronto(id: Uuid) -> Option<&'static Pronto> {
    PRONTOS.iter().find(|p| p.id == id)
}

#[must_use]
pub fn acha_pronto(id: Uuid) -> Option<Modelo> {
    pronto(id).map(Modelo::from)
}

/// Pedaço de um texto com campos.
#[derive(Debug, PartialEq, Eq)]
pub enum Parte<'a> {
    Texto(&'a str),
    Campo(&'a str),
}

#[must_use]
pub fn partes(mut t: &str) -> Vec<Parte<'_>> {
    let mut l = Vec::new();
    while let Some(abre) = t.find('[') {
        let dentro = &t[abre + 1..];
        // Colchete sem fim na mesma linha, ou vazio, é texto comum.
        let Some(fecha) = dentro.find([']', '\n']).filter(|f| *f > 0 && dentro.as_bytes()[*f] == b']') else {
            l.push(Parte::Texto(&t[..=abre]));
            t = dentro;
            continue;
        };
        if abre > 0 {
            l.push(Parte::Texto(&t[..abre]));
        }
        l.push(Parte::Campo(&dentro[..fecha]));
        t = &dentro[fecha + 1..];
    }
    if !t.is_empty() {
        l.push(Parte::Texto(t));
    }
    l
}

/// Campos pelo nome limpo: `[Hora de saída]` e `hora de saida` são o mesmo.
pub type Campos = BTreeMap<String, String>;

#[must_use]
pub fn chave(nome: &str) -> String {
    limpa(nome.trim())
}

/// O que o sistema sabe e ninguém troca: nome, data e quem assina não vêm da tela.
const FIXOS: &[&str] = &[
    "nome do paciente",
    "nome social",
    "nascimento",
    "cpf",
    "data",
    "profissional",
    "registro",
    "clinica",
    "nome do animal",
    "nome do tutor",
    "cpf do tutor",
];
/// O que o sistema sugere e a pessoa pode corrigir.
const SUGERIDOS: &[&str] = &[
    "hora de chegada",
    "hora de saida",
    "endereco do paciente",
    "especie",
    "raca",
    "sexo do animal",
    "idade do animal",
    "pelagem",
    "microchip",
    "peso do animal",
    "endereco do tutor",
    "telefone do tutor",
    "dia do obito",
];

fn sozinho(nome: &str) -> bool {
    FIXOS.contains(&nome) || SUGERIDOS.contains(&nome)
}

/// O que vai para o papel naquele campo: o que ninguém troca vem do sistema, e no resto vale o que a pessoa escreveu.
#[must_use]
pub fn valor<'a>(c: &str, sozinhos: &'a Campos, respostas: &'a Campos) -> Option<&'a str> {
    let (s, r) = (sozinhos.get(c), respostas.get(c));
    let v = if FIXOS.contains(&c) { s.or(r) } else { r.or(s) };
    v.map(String::as_str).filter(|v| !v.trim().is_empty())
}

/// Preenche numa passada só: resposta com colchete dentro não vira campo.
/// Devolve o texto e os campos que ficaram sem resposta, na ordem em que aparecem.
#[must_use]
pub fn preenche(base: &str, sozinhos: &Campos, respostas: &Campos) -> (String, Vec<String>) {
    let (mut t, mut faltam) = (String::with_capacity(base.len() + 200), Vec::<String>::new());
    for p in partes(base) {
        match p {
            Parte::Texto(x) => t.push_str(x),
            Parte::Campo(nome) => {
                let c = chave(nome);
                if let Some(v) = valor(&c, sozinhos, respostas) {
                    t.push_str(v.trim());
                } else {
                    t.push('[');
                    t.push_str(nome);
                    t.push(']');
                    if !faltam.iter().any(|f| chave(f) == c) {
                        faltam.push(nome.to_owned());
                    }
                }
            }
        }
    }
    (t, faltam)
}

/// O CID aparece no que a pessoa escreveu ou no modelo? Nome de paciente não conta: há quem se chame Cid.
#[must_use]
pub fn cita_cid(base: &str, respostas: &Campos) -> bool {
    let tem = |t: &str| {
        limpa(t).split(|c: char| !c.is_alphanumeric()).any(|p| matches!(p, "cid" | "cid10" | "cid11"))
    };
    partes(base).into_iter().any(|p| match p {
        Parte::Texto(t) => tem(t),
        Parte::Campo(n) => {
            let r = respostas.get(&chave(n));
            !sozinho(&chave(n)) && r.is_some_and(|r| !r.trim().is_empty() && (tem(n) || tem(r)))
        }
    })
}

/// Como vai para a tela: com os campos já separados entre o que preenche sozinho e o que pergunta.
#[derive(Serialize)]
pub struct ParaTela {
    #[serde(flatten)]
    modelo: Modelo,
    sozinhos: Vec<String>,
    perguntas: Vec<String>,
    /// O que manda ter esta folha. Vazio quando a Silvea não achou norma.
    normas: Vec<Norma>,
    /// O texto que segue a norma, como saiu da fábrica: o que está nele não sai por frase. Vazio sem norma.
    da_norma: &'static str,
    /// Texto da casa que ainda pede a leitura de um profissional. Some quando a clínica põe o dela.
    conferir: bool,
}

impl ParaTela {
    /// Como `delas`, as profissões de quem vai ler, encontram a folha.
    fn para(modelo: Modelo, delas: &[&'static AreaDaSaude]) -> Self {
        let (mut sozinhos, mut perguntas) = (Vec::<String>::new(), Vec::<String>::new());
        for p in partes(&modelo.texto) {
            if let Parte::Campo(n) = p {
                let l = if sozinho(&chave(n)) { &mut sozinhos } else { &mut perguntas };
                if !l.iter().any(|x| chave(x) == chave(n)) {
                    l.push(n.to_owned());
                }
            }
        }
        let p = pronto(modelo.id);
        // Só as profissões que usam a folha: numa casa de duas, a norma de uma não aparece na folha da outra.
        let usam: Vec<&str> = delas
            .iter()
            .map(|a| a.id)
            .filter(|a| modelo.areas.is_empty() || modelo.areas.iter().any(|x| x == a))
            .collect();
        let normas: Vec<Norma> =
            p.map_or(&[][..], |p| p.normas).iter().filter(|n| n.serve(&usam)).copied().collect();
        // Folha com base na norma de outra profissão é, para esta, texto da casa.
        let conferir = modelo.versao == 0
            && p.is_some_and(|p| p.conferir || (!p.normas.is_empty() && normas.is_empty()));
        let da_norma = p.filter(|_| !normas.is_empty()).map_or("", |p| p.texto);
        Self { modelo, sozinhos, perguntas, normas, da_norma, conferir }
    }
}

/// Um modelo da clínica em JSON, para caber na consulta de quem precisa dele. `m` é a linha.
macro_rules! modelo_json {
    () => {
        "jsonb_build_object('id', m.id, 'tipo', m.tipo, 'nome', m.nome, 'texto', m.texto, 'assina', m.assina, \
             'areas', m.areas, 'ativo', m.ativo, 'mudado_em', m.mudado_em, 'versao', m.versao, \
             'mudado_por', (select u.nome from usuarios u where u.id = m.mudado_por))"
    };
}
pub(crate) use modelo_json;

fn area_desconhecida() -> Erro {
    Erro::invalido("area_desconhecida", "Esta área não existe. Recarregue a tela.")
}

#[derive(Deserialize)]
pub struct Filtro {
    area: Option<String>,
}

/// As folhas da área de quem está na sessão, ou da que a tela pedir. Modelo sem área serve a todas.
pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerDocumentos)?;
    let pedida = f.area.map(|a| areas::acha(&a).ok_or_else(area_desconhecida)).transpose()?;
    let mut tx = app.tx(&s).await?;
    let delas = match pedida {
        Some(a) => vec![a],
        None => de_que_area::da_sessao(&mut tx, &s).await?,
    };
    // Uma clínica tem poucas dezenas de modelos: o limite é só para nunca virar uma lista sem fim.
    let da_clinica: Vec<sqlx::types::Json<Modelo>> = sqlx::query_scalar(concat!(
        "select ",
        modelo_json!(),
        " from modelos_documento m order by m.nome, m.id limit 200"
    ))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut da_clinica: Vec<Modelo> = da_clinica.into_iter().map(|m| m.0).collect();
    let mut itens: Vec<ParaTela> = PRONTOS
        .iter()
        .map(|p| match da_clinica.iter().position(|m| m.id == p.id) {
            Some(i) => ParaTela::para(da_clinica.remove(i), &delas),
            None => ParaTela::para(p.into(), &delas),
        })
        .collect();
    itens.extend(da_clinica.into_iter().map(|m| ParaTela::para(m, &delas)));
    itens.retain(|m| {
        m.modelo.areas.is_empty() || delas.iter().any(|a| m.modelo.areas.iter().any(|x| x == a.id))
    });
    Ok(Json(json!({ "itens": itens, "areas": delas.iter().map(|a| a.id).collect::<Vec<_>>() })))
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    tipo: String,
    nome: String,
    texto: String,
    assina: String,
    #[serde(default = "ligado")]
    ativo: bool,
    /// Sem ela, fica a que já estava.
    areas: Option<Vec<String>>,
}

/// Sem repetir e na ordem. Vazia vale: serve a todas.
fn conhecidas(l: Vec<String>) -> Resposta<Vec<String>> {
    let mut sai: Vec<String> = Vec::with_capacity(l.len().min(areas::AREAS.len()));
    for a in l {
        let id = areas::acha(&a).ok_or_else(area_desconhecida)?.id;
        if !sai.iter().any(|x| x == id) {
            sai.push(id.to_owned());
        }
    }
    Ok(sai)
}

fn ligado() -> bool {
    true
}

/// `versao` 0 é a primeira vez que a clínica mexe, num modelo pronto ou num que ela está criando.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<ParaTela>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let (nome, texto) = (aceita(&e.nome, 120)?, aceita(&e.texto, 20_000)?);
    if nome.chars().count() < 2 || texto.is_empty() {
        return Err(Erro::invalido("pedido_invalido", "O modelo precisa de nome e texto."));
    }
    if !combina(&e.tipo, &e.assina) {
        return Err(Erro::invalido(
            "quem_assina",
            "Atestado, pedido de exame e encaminhamento são sempre assinados por quem atende.",
        ));
    }
    let areas = e.areas.map(conhecidas).transpose()?;
    let de_fabrica = acha_pronto(id).map(|p| p.areas).unwrap_or_default();
    let mut tx = app.tx(&s).await?;
    let m: Option<sqlx::types::Json<Modelo>> = sqlx::query_scalar(concat!(
        "with m as ( \
             insert into modelos_documento (clinica_id, id, tipo, nome, texto, assina, ativo, mudado_por, areas) \
             select $1, $2, $3, $4, $5, $6, $7, $8, coalesce($10, $11) where $9 = 0 or exists ( \
                 select from modelos_documento x where x.id = $2) \
             on conflict (clinica_id, id) do update set tipo = $3, nome = $4, texto = $5, assina = $6, ativo = $7, \
                 areas = coalesce($10, modelos_documento.areas), mudado_por = $8, mudado_em = now(), versao = modelos_documento.versao + 1 \
             where modelos_documento.versao = $9 returning *) \
         select ",
        modelo_json!(),
        " from m"
    ))
    .bind(s.clinica.id)
    .bind(id)
    .bind(&e.tipo)
    .bind(nome)
    .bind(texto)
    .bind(&e.assina)
    .bind(e.ativo)
    .bind(s.usuario)
    .bind(e.versao)
    .bind(areas)
    .bind(de_fabrica)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(m) = m else {
        let existe: bool = sqlx::query_scalar("select exists (select from modelos_documento where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    auditoria::registra(&mut tx, &s, "mudou_modelo", "modelo_documento", Some(id), None).await?;
    let delas = de_que_area::da_sessao(&mut tx, &s).await?;
    tx.commit().await?;
    Ok(Json(ParaTela::para(m.0, &delas)))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn campos(l: &[(&str, &str)]) -> Campos {
        l.iter().map(|(k, v)| (chave(k), (*v).to_owned())).collect()
    }

    #[test]
    fn separa_texto_e_campo() {
        use Parte::{Campo, Texto};
        assert_eq!(partes("Oi, [nome]. Até."), [Texto("Oi, "), Campo("nome"), Texto(". Até.")]);
        assert_eq!(partes("[a][b]"), [Campo("a"), Campo("b")]);
        assert_eq!(partes("x [] y"), [Texto("x ["), Texto("] y")]);
        assert_eq!(partes("sem fim [aqui\nnão]"), [Texto("sem fim ["), Texto("aqui\nnão]")]);
        assert!(partes("").is_empty());
    }

    #[test]
    fn preenche_o_que_da_e_diz_o_que_falta() {
        let s = campos(&[("nome do paciente", "Nair Coelho"), ("hora de saída", "10:20")]);
        let r = campos(&[("exames", "Hemograma [completo]"), ("hora de saida", "10:40")]);
        let (t, f) =
            preenche("Para [Nome do paciente]: [exames], às [hora de saída]. [motivo] e [Motivo].", &s, &r);
        assert_eq!(t, "Para Nair Coelho: Hemograma [completo], às 10:40. [motivo] e [Motivo].");
        assert_eq!(f, ["motivo"], "um campo repetido se pergunta uma vez, e resposta não vira campo");
    }

    #[test]
    fn nome_e_profissional_nao_vem_da_tela() {
        let s = campos(&[("profissional", "Dra. Marina Falcão")]);
        let r = campos(&[("profissional", "Outra pessoa")]);
        assert_eq!(preenche("[profissional]", &s, &r).0, "Dra. Marina Falcão");
    }

    #[test]
    fn cid_no_texto_ou_na_resposta_mas_nao_no_nome() {
        assert!(cita_cid("CID: [cid]", &campos(&[])));
        assert!(cita_cid("Atesto. [cid]", &campos(&[("cid", "M54.5")])));
        assert!(cita_cid("[motivo]", &campos(&[("motivo", "lombalgia (CID M54.5)")])));
        assert!(!cita_cid("Atesto. [cid]", &campos(&[])));
        assert!(!cita_cid(
            "[nome do paciente] [motivo]",
            &campos(&[("motivo", "decidido"), ("nome do paciente", "Cid")])
        ));
    }

    #[test]
    fn prontos_servem() {
        for p in PRONTOS {
            assert!(combina(p.tipo, p.assina) && !partes(p.texto).is_empty(), "{}", p.nome);
        }
        assert!(
            !combina("atestado", "recepcao") && !combina("x", "profissional") && combina("termo", "paciente")
        );
    }
}
