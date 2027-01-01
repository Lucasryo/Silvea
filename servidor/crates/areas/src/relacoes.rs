//! Mapa das relações: a família e a rede de apoio de quem é atendido, num desenho só. Tem a mesma guarda da anotação
//! sigilosa: fecha aqui, antes do banco, sempre do mesmo tamanho, e só o autor abre. Nenhum erro ou aviso deste
//! arquivo leva o que está no desenho.

use std::collections::HashSet;

use axum::{
    Json,
    extract::State,
    response::{IntoResponse as _, Response},
};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    cofre::Cofre,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    prova::exige_prova,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, format_description::well_known::Rfc3339, macros::format_description};
use uuid::Uuid;

use crate::{
    comum::{anota_calado, leu, texto},
    sigilosas::{abre_texto, enche, so_o_autor},
};

const MODULO: &str = "mapa_relacoes";
/// O que o cofre fecha, sempre inteiro. Mudou aqui, muda a regra `relacoes_fechada` do banco.
const CHEIO: usize = 65_536;
const PESSOAS: usize = 60;
const LACOS: usize = 120;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pessoa {
    id: String,
    nome: String,
    #[serde(default)]
    papel: Option<String>,
    geracao: i8,
    #[serde(default)]
    idade: Option<u8>,
    #[serde(default)]
    falecida: bool,
    x: f64,
    y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Tipo {
    Proximo,
    Distante,
    Conflito,
    Rompido,
    Casal,
    Separado,
    Filho,
    Cuida,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Laco {
    de: String,
    para: String,
    tipo: Tipo,
    #[serde(default)]
    nota: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Desenho {
    pessoas: Vec<Pessoa>,
    lacos: Vec<Laco>,
    nota: Option<String>,
}

fn fora() -> Erro {
    Erro::invalido(
        "fora_da_faixa",
        "Uma das pessoas ficou fora do desenho. Arraste de volta e guarde de novo.",
    )
}

impl Pessoa {
    fn confere(self) -> Resposta<Self> {
        let letra = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
        if self.id.is_empty() || self.id.len() > 40 || !self.id.chars().all(letra) {
            return Err(Erro::invalido("pedido_invalido", "O desenho veio incompleto. Recarregue a tela."));
        }
        let lugar = |v: f64| if (0.0..=1.0).contains(&v) { Ok((v * 1e4).round() / 1e4) } else { Err(fora()) };
        if !(-2..=2).contains(&self.geracao) || self.idade.is_some_and(|i| i > 130) {
            return Err(Erro::invalido("fora_da_faixa", "Confira a idade e a geração de cada pessoa."));
        }
        // Uma inicial já serve: aqui ninguém precisa do nome inteiro.
        let nome = texto(Some(self.nome.split_whitespace().collect::<Vec<_>>().join(" ")), 40, "O nome")?
            .ok_or_else(|| {
                Erro::invalido("falta_nome", "Cada pessoa precisa de um nome ou de uma inicial.")
            })?;
        Ok(Self {
            nome,
            papel: texto(self.papel, 40, "O papel")?,
            x: lugar(self.x)?,
            y: lugar(self.y)?,
            ..self
        })
    }
}

impl Desenho {
    fn confere(self) -> Resposta<Self> {
        if self.pessoas.len() > PESSOAS {
            return Err(Erro::invalido("pessoas_demais", "O mapa vai até 60 pessoas."));
        }
        if self.lacos.len() > LACOS {
            return Err(Erro::invalido("lacos_demais", "O mapa vai até 120 laços."));
        }
        let pessoas = self.pessoas.into_iter().map(Pessoa::confere).collect::<Resposta<Vec<_>>>()?;
        let ids: HashSet<&str> = pessoas.iter().map(|p| p.id.as_str()).collect();
        if ids.len() < pessoas.len() {
            return Err(Erro::invalido("pessoa_repetida", "A mesma pessoa está duas vezes no mapa."));
        }
        let mut vistos = HashSet::new();
        for l in &self.lacos {
            if l.de == l.para || !ids.contains(l.de.as_str()) || !ids.contains(l.para.as_str()) {
                return Err(Erro::invalido("laco_solto", "Um laço não liga duas pessoas do mapa."));
            }
            // Só em filho e em cuida a ordem diz alguma coisa.
            let ordem = matches!(l.tipo, Tipo::Filho | Tipo::Cuida) || l.de < l.para;
            let par = if ordem { (&l.de, &l.para) } else { (&l.para, &l.de) };
            if !vistos.insert((par, l.tipo)) {
                return Err(Erro::invalido(
                    "laco_repetido",
                    "As mesmas duas pessoas têm o mesmo laço duas vezes.",
                ));
            }
        }
        let nota_do_laco =
            |l: Laco| -> Resposta<Laco> { Ok(Laco { nota: texto(l.nota, 200, "A nota do laço")?, ..l }) };
        Ok(Self {
            lacos: self.lacos.into_iter().map(nota_do_laco).collect::<Resposta<_>>()?,
            nota: texto(self.nota, 2000, "A nota do mapa")?,
            pessoas,
        })
    }

    fn fecha(&self, cofre: &Cofre, assunto: &str) -> Resposta<Vec<u8>> {
        let claro = serde_json::to_string(self).map_err(|_| Erro::Interno("mapa sem forma".into()))?;
        let claro = enche(&claro, CHEIO).ok_or_else(|| {
            Erro::invalido("texto_longo", "O mapa passou do tamanho. Encurte as notas dos laços.")
        })?;
        cofre.fecha(assunto, &claro)
    }

    fn abre(cofre: &Cofre, assunto: &str, cifra: &[u8]) -> Resposta<Self> {
        // O erro do leitor pode citar o texto: não sai daqui.
        serde_json::from_str(&abre_texto(cofre, assunto, cifra)?)
            .map_err(|_| Erro::Interno("mapa com formato estranho".into()))
    }
}

/// O autor no assunto, como na sigilosa: trocar o dono da linha no banco não abre o mapa.
fn assunto(clinica: Uuid, id: Uuid, autor: Uuid) -> String {
    format!("relacoes/{clinica}/{id}/{autor}")
}

fn hora(q: OffsetDateTime) -> Option<String> {
    q.format(&Rfc3339).ok()
}

#[derive(Deserialize)]
pub struct Qual {
    /// Só faz falta depois de juntar dois cadastros, quando o autor fica com dois mapas.
    mapa: Option<Uuid>,
}

type Meu = (Uuid, i32, OffsetDateTime, Vec<u8>);

/// O mapa de quem está na sessão. Pedido pelo id e de outra pessoa, a cifra nem sai do banco.
async fn meu(
    tx: &mut Tx,
    s: &Sessao,
    paciente: Uuid,
    qual: Option<Uuid>,
) -> Resposta<Result<Option<Meu>, Response>> {
    let achou: Option<Meu> = sqlx::query_as(
        "select id, versao, quando, decode(cifra, 'base64') from relacoes \
         where paciente_id = $1 and autor_id = $2 and ($3::uuid is null or id = $3) order by quando desc, id desc limit 1",
    )
    .bind(paciente)
    .bind(s.usuario)
    .bind(qual)
    .fetch_optional(&mut **tx)
    .await?;
    if achou.is_none() && qual.is_some() {
        let ha: bool =
            sqlx::query_scalar("select exists (select from relacoes where paciente_id = $1 and id = $2)")
                .bind(paciente)
                .bind(qual)
                .fetch_one(&mut **tx)
                .await?;
        return if ha {
            Ok(Err(so_o_autor("Só quem desenhou abre este mapa.")))
        } else {
            Err(Erro::NaoEncontrado)
        };
    }
    Ok(Ok(achou))
}

async fn mapas(tx: &mut Tx, s: &Sessao, paciente: Uuid) -> Resposta<Value> {
    Ok(sqlx::query_scalar(
        "select coalesce(jsonb_agg(jsonb_build_object('id', r.id, 'de', jsonb_build_object('id', r.autor_id, 'nome', u.nome), \
             'minha', r.autor_id = $2, 'quando', r.quando, 'versao', r.versao) order by r.quando desc, r.id desc), '[]') \
         from (select id, autor_id, clinica_id, quando, versao from relacoes where paciente_id = $1 \
               order by quando desc, id desc limit 50) r \
         join usuarios u on u.clinica_id = r.clinica_id and u.id = r.autor_id",
    )
    .bind(paciente)
    .bind(s.usuario)
    .fetch_one(&mut **tx)
    .await?)
}

fn para_a_tela(
    d: &Desenho,
    id: Option<Uuid>,
    versao: i32,
    quando: Option<OffsetDateTime>,
    mapas: &Value,
) -> Value {
    json!({ "id": id, "versao": versao, "quando": quando.and_then(hora), "pessoas": d.pessoas, "lacos": d.lacos,
        "nota": d.nota, "mapas": mapas })
}

pub async fn ve(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let cofre = app.cofre()?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    leu(&mut tx, &s, paciente).await?;
    let achou = match meu(&mut tx, &s, paciente, q.mapa).await? {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let mapas = mapas(&mut tx, &s, paciente).await?;
    tx.commit().await?;
    Ok(Json(match achou {
        Some((id, versao, quando, cifra)) => {
            let d = Desenho::abre(cofre, &assunto(s.clinica.id, id, s.usuario), &cifra)?;
            para_a_tela(&d, Some(id), versao, Some(quando), &mapas)
        }
        None => para_a_tela(&Desenho::default(), None, 0, None, &mapas),
    })
    .into_response())
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    pessoas: Vec<Pessoa>,
    lacos: Vec<Laco>,
    #[serde(default)]
    nota: Option<String>,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Response> {
    s.exige(Permissao::EditarProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let cofre = app.cofre()?;
    let d = Desenho { pessoas: e.pessoas, lacos: e.lacos, nota: e.nota }.confere()?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    // A primeira vez não tem linha para travar: dois toques juntos fariam dois mapas.
    sqlx::query("select from pacientes where id = $1 for no key update")
        .bind(paciente)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let atual = match meu(&mut tx, &s, paciente, q.mapa).await? {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let tem = atual.as_ref().map_or(0, |a| a.1);
    let igual = match &atual {
        Some((id, _, _, cifra)) => Desenho::abre(cofre, &assunto(s.clinica.id, *id, s.usuario), cifra)? == d,
        None => false,
    };
    // Nada mudou, ou é o mesmo envio de novo por queda de rede: não vira passo nem mexe na data.
    if let (true, Some((id, versao, quando, _))) = (igual && (tem == e.versao || tem - 1 == e.versao), &atual)
    {
        let mapas = mapas(&mut tx, &s, paciente).await?;
        tx.commit().await?;
        return Ok(Json(para_a_tela(&d, Some(*id), *versao, Some(*quando), &mapas)).into_response());
    }
    if tem != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let id = atual.map_or_else(novo_id, |a| a.0);
    let cifra = d.fecha(cofre, &assunto(s.clinica.id, id, s.usuario))?;
    let (versao, quando): (i32, OffsetDateTime) = sqlx::query_as(
        "insert into relacoes (clinica_id, id, paciente_id, autor_id, cifra) \
         values ($1, $2, $3, $4, translate(encode($5, 'base64'), E'\\n', '')) \
         on conflict (clinica_id, id) do update set cifra = excluded.cifra, quando = now(), versao = relacoes.versao + 1 \
         returning versao, quando",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(paciente)
    .bind(s.usuario)
    .bind(&cifra)
    .fetch_one(&mut *tx)
    .await?;
    let acao = if tem == 0 { "guardou_relacoes" } else { "mudou_relacoes" };
    anota_calado(&mut tx, &s, acao, paciente, id).await?;
    let mapas = mapas(&mut tx, &s, paciente).await?;
    tx.commit().await?;
    Ok(Json(para_a_tela(&d, Some(id), versao, Some(quando), &mapas)).into_response())
}

const DIA: &[time::format_description::BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");

type Versao = (Date, OffsetDateTime, i32, Vec<u8>);

/// Como o mapa terminou cada dia, do mais novo ao mais velho, com `dia` ou sem.
async fn dias(tx: &mut Tx, id: Uuid, dia: Option<Date>) -> Resposta<Vec<Versao>> {
    Ok(sqlx::query_as(
        "select dia, quando, versao, decode(cifra, 'base64') from relacoes_versoes \
         where relacao_id = $1 and ($2::date is null or dia = $2) order by dia desc limit 20",
    )
    .bind(id)
    .bind(dia)
    .fetch_all(&mut **tx)
    .await?)
}

pub async fn versoes(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(paciente): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let cofre = app.cofre()?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    leu(&mut tx, &s, paciente).await?;
    let achou = match meu(&mut tx, &s, paciente, q.mapa).await? {
        Ok(a) => a,
        Err(r) => return Ok(r),
    };
    let mut itens = vec![];
    if let Some((id, ..)) = achou {
        let assunto = assunto(s.clinica.id, id, s.usuario);
        for (dia, quando, versao, cifra) in dias(&mut tx, id, None).await? {
            let d = Desenho::abre(cofre, &assunto, &cifra)?;
            itens.push(json!({ "dia": dia.format(DIA).ok(), "quando": hora(quando), "versao": versao,
                "pessoas": d.pessoas.len(), "lacos": d.lacos.len() }));
        }
    }
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })).into_response())
}

pub async fn de_um_dia(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho((paciente, dia)): Caminho<(Uuid, String)>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let dia = Date::parse(&dia, DIA).map_err(|_| Erro::invalido("data_invalida", "Confira a data."))?;
    let cofre = app.cofre()?;
    let mut tx = app.tx(&s).await?;
    exige_prova(&mut tx, &s).await?;
    leu(&mut tx, &s, paciente).await?;
    let achou = match meu(&mut tx, &s, paciente, q.mapa).await? {
        Ok(a) => a.ok_or(Erro::NaoEncontrado)?,
        Err(r) => return Ok(r),
    };
    let (dia, quando, versao, cifra) =
        dias(&mut tx, achou.0, Some(dia)).await?.pop().ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    let d = Desenho::abre(cofre, &assunto(s.clinica.id, achou.0, s.usuario), &cifra)?;
    Ok(Json(
        json!({ "dia": dia.format(DIA).ok(), "quando": hora(quando), "versao": versao, "pessoas": d.pessoas,
        "lacos": d.lacos, "nota": d.nota }),
    )
    .into_response())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    fn desenho(v: Value) -> Resposta<Desenho> {
        serde_json::from_value::<Desenho>(v).unwrap().confere()
    }
    fn gente(id: &str) -> Value {
        json!({ "id": id, "nome": "Lia", "geracao": 0, "x": 0.5, "y": 0.123_456 })
    }
    fn codigo(v: Value) -> String {
        desenho(v).unwrap_err().to_string()
    }

    #[test]
    fn o_mapa_mais_cheio_cabe_e_todos_fecham_do_mesmo_tamanho() {
        let c = Cofre::sorteado().unwrap();
        let a = assunto(novo_id(), novo_id(), novo_id());
        let pessoas: Vec<Value> = (0..PESSOAS)
            .map(|i| {
                json!({ "id": format!("{}-{i:03}", "a".repeat(32)), "nome": "é".repeat(40), "papel": "ã".repeat(40),
                    "geracao": -2, "idade": 100, "falecida": true, "x": 0.1234, "y": 0.4321 })
            })
            .collect();
        let lacos: Vec<Value> = (0..LACOS)
            .map(|i| {
                json!({ "de": pessoas[i % 60]["id"], "para": pessoas[(i + 1 + i / 60) % 60]["id"], "tipo": "conflito",
                    "nota": "uma nota de tamanho cheio ".repeat(8).chars().take(200).collect::<String>() })
            })
            .collect();
        let cheio = desenho(json!({ "pessoas": pessoas, "lacos": lacos, "nota": "x".repeat(2000) })).unwrap();
        let vazio = desenho(json!({ "pessoas": [], "lacos": [], "nota": null })).unwrap();
        for d in [&cheio, &vazio] {
            let f = d.fecha(&c, &a).unwrap();
            // 87.428 letras em base64: a regra do banco.
            assert_eq!((f.len(), f.len().div_ceil(3) * 4), (17 + CHEIO + 16, 87_428));
            assert_eq!(&Desenho::abre(&c, &a, &f).unwrap(), d);
            assert!(Desenho::abre(&c, &assunto(novo_id(), novo_id(), novo_id()), &f).is_err());
        }
    }

    #[test]
    fn recusa_o_desenho_que_nao_fecha() {
        let laco = |de: &str, para: &str, tipo: &str| json!({ "de": de, "para": para, "tipo": tipo });
        let dois = |l: Value| json!({ "pessoas": [gente("a"), gente("b")], "lacos": l, "nota": null });
        for (v, certo) in [
            (json!({ "pessoas": [gente("a"), gente("a")], "lacos": [], "nota": null }), "pessoa_repetida"),
            (dois(json!([laco("a", "c", "casal")])), "laco_solto"),
            (dois(json!([laco("a", "a", "cuida")])), "laco_solto"),
            (dois(json!([laco("a", "b", "casal"), laco("b", "a", "casal")])), "laco_repetido"),
            (json!({ "pessoas": vec![gente("a"); 61], "lacos": [], "nota": null }), "pessoas_demais"),
            (dois(json!(vec![laco("a", "b", "casal"); 121])), "lacos_demais"),
            (json!({ "pessoas": [], "lacos": [], "nota": "x".repeat(2001) }), "texto_longo"),
        ] {
            assert!(codigo(v).starts_with(certo), "{certo}");
        }
        for (campo, valor, certo) in [
            ("x", json!(1.2), "fora_da_faixa"),
            ("geracao", json!(3), "fora_da_faixa"),
            ("idade", json!(140), "fora_da_faixa"),
            ("nome", json!("  "), "falta_nome"),
            ("id", json!("a b"), "pedido_invalido"),
        ] {
            let mut p = gente("a");
            p[campo] = valor;
            assert!(
                codigo(json!({ "pessoas": [p], "lacos": [], "nota": null })).starts_with(certo),
                "{campo}"
            );
        }
        // Cuidar um do outro são dois laços, e inicial basta.
        let mut p = gente("b");
        p["nome"] = json!("M");
        let d = json!({ "pessoas": [gente("a"), p], "lacos": [laco("a", "b", "cuida"), laco("b", "a", "cuida")], "nota": null });
        assert_eq!(desenho(d).unwrap().pessoas[0].y, 0.1235);
    }
}
