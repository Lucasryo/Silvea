//! O prontuário que sai com quem não o lê. Vai no mesmo arquivo, fechado com senha, e a senha fica com quem atende: levar os
//! dados embora não pode depender de alguém dar à gerência o acesso ao prontuário, nem pode dar esse acesso a ela.
//!
//! Em clínica de duas profissões ou mais, cada uma é uma pasta com a própria senha, com as mesmas linhas que quem atende nela
//! já vê na tela.

use axum::{Json, extract::State};
use nucleo::{
    App, Cargo, Erro, Permissao as P, Resposta, Sessao,
    areas::{self, AreaDaSaude},
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::{Quem, novo_token},
};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use super::{Parte, Pedido, Separa, VAI, separa};
use crate::comum::{Hora, Mudanca, registra};

#[derive(sqlx::FromRow)]
struct Pessoa {
    id: Uuid,
    nome: String,
    cargo: Cargo,
    mais: i64,
    menos: i64,
    atende: bool,
    area: Option<String>,
    conselho: Option<String>,
}

/// Quem está ativo e lê o prontuário de `area`. Nulo é a clínica de uma profissão só.
fn le(p: &Pessoa, area: Option<&str>, casa: &[String]) -> bool {
    let pode = p.cargo.permissoes(p.mais, p.menos, p.atende);
    let sua = areas::reconhece(p.area.as_deref(), p.conselho.as_deref(), casa).map(|a| a.id);
    pode.tem(P::VerProntuario)
        && (area.is_none() || !p.atende || !pode.tem(P::EditarProntuario) || sua.is_none() || sua == area)
}

/// A mesma regra, para quem pede a senha.
fn alcanca(s: &Sessao, area: Option<&str>) -> bool {
    s.permissoes.tem(P::VerProntuario)
        && (area.is_none() || s.area.is_none() || !s.permissoes.tem(P::EditarProntuario) || s.area == area)
}

/// Uma pasta fechada: de que profissão é e quem a abre.
pub(super) struct Pasta {
    area: Option<&'static AreaDaSaude>,
    quem: Vec<(Uuid, String, bool)>,
}

impl Pasta {
    fn nome(&self) -> String {
        self.area.map_or_else(|| "prontuario".to_owned(), |a| format!("prontuario-{}", a.id))
    }
    pub(super) fn quem_abre(&self) -> Vec<&str> {
        self.quem.iter().map(|q| q.1.as_str()).collect()
    }
}

/// O que sai fechado para quem pede: nada, para quem já lê tudo.
pub(super) async fn pastas(tx: &mut Tx, s: &Sessao, separado: bool) -> Resposta<Vec<Pasta>> {
    let ve = s.permissoes.tem(P::VerProntuario);
    if ve && !separado {
        return Ok(vec![]);
    }
    let casa = areas::da_casa(tx).await?;
    let da_clinica = areas::da_clinica(&casa);
    let gente: Vec<Pessoa> = sqlx::query_as(
        "select u.id, u.nome, u.cargo, u.permissoes_mais as mais, u.permissoes_menos as menos, p.id is not null as atende, \
             p.area, coalesce(f.conselho, p.conselho) as conselho \
         from usuarios u left join profissionais p on p.clinica_id = u.clinica_id and p.usuario_id = u.id and p.ativo \
             left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         where u.ativo order by p.id is null, u.nome, u.id",
    )
    .fetch_all(&mut **tx)
    .await?;
    let uma = |area: Option<&'static AreaDaSaude>| Pasta {
        area,
        quem: gente
            .iter()
            .filter(|p| le(p, area.map(|a| a.id), &casa))
            .map(|p| (p.id, p.nome.clone(), p.atende))
            .collect(),
    };
    Ok(if da_clinica.len() < 2 {
        vec![uma(None)]
    } else {
        da_clinica.into_iter().filter(|a| !(ve && s.area == Some(a.id))).map(|a| uma(Some(a))).collect()
    })
}

/// Vinte letras e números sem o que se confunde, em grupos de quatro: dá para ditar e para copiar à mão.
fn senha() -> Resposta<String> {
    const LETRAS: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let (sorteio, _) = novo_token()?;
    let b = sorteio.as_bytes();
    let mut s = String::with_capacity(24);
    for (i, par) in b.chunks_exact(2).take(20).enumerate() {
        if i > 0 && i % 4 == 0 {
            s.push('-');
        }
        let par = std::str::from_utf8(par).ok().and_then(|p| usize::from_str_radix(p, 16).ok());
        let n = par.ok_or_else(|| Erro::Interno("sorteio da senha".into()))?;
        s.push(char::from(LETRAS[n % 32]));
    }
    Ok(s)
}

/// Sorteia a senha de cada pasta, guarda para quem a abre e avisa essas pessoas.
pub(super) async fn fecha(tx: &mut Tx, s: &Sessao, l: &[Pasta], arquivos: bool) -> Resposta<Vec<Parte>> {
    let mut partes = Vec::with_capacity(l.len());
    for p in l {
        let senha = senha()?;
        sqlx::query(
            "insert into levar_senhas (clinica_id, id, area, senha, pedida_por) values ($1, $2, $3, $4, $5)",
        )
        .bind(s.clinica.id)
        .bind(novo_id())
        .bind(p.area.map(|a| a.id))
        .bind(&senha)
        .bind(s.usuario)
        .execute(&mut **tx)
        .await?;
        let separa: Separa = match p.area {
            Some(a) => {
                let outra = areas::de_outra_que(tx, a.id, None).await?;
                Some((a.id, outra)).filter(|x| !x.1.profissionais.is_empty())
            }
            None => None,
        };
        partes.push(Parte {
            pasta: format!("{}/", p.nome()),
            senha: Some(senha),
            // Os nomes vão junto, para a pasta se explicar sozinha, e com eles o que de saúde saiu das tabelas abertas.
            tabelas: VAI
                .iter()
                .filter(|t| t.1 == P::VerProntuario || matches!(t.0, "pacientes" | "avisos_paciente"))
                .map(|t| t.0)
                .collect(),
            ve: true,
            separa,
            arquivos,
        });
    }
    // Avisa quem atende. Se ninguém que lê atende, avisa quem lê.
    let todos: Vec<&(Uuid, String, bool)> =
        l.iter().flat_map(|p| &p.quem).filter(|q| q.0 != s.usuario).collect();
    let atende = todos.iter().any(|q| q.2);
    let mut para: Vec<Uuid> = todos.iter().filter(|q| q.2 || !atende).map(|q| q.0).collect();
    para.sort_unstable();
    para.dedup();
    let texto = format!(
        "{} baixou os dados da clínica. O prontuário saiu fechado, e a senha está em Minha conta: anote e guarde.",
        s.nome.chars().take(120).collect::<String>()
    );
    let itens: Vec<Value> = para.into_iter().map(|q| json!({ "id": novo_id(), "para": q })).collect();
    sqlx::query(
        "with t as (insert into tarefas (clinica_id, id, texto, de, para) \
             select $1, x.id, $2, $3, x.para from jsonb_to_recordset($4) x(id uuid, para uuid) returning id, versao) \
         select count(avisa('tarefa', t.id, t.versao)) from t",
    )
    .bind(s.clinica.id)
    .bind(texto)
    .bind(s.usuario)
    .bind(J(&itens))
    .execute(&mut **tx)
    .await?;
    Ok(partes)
}

/// O que dizer no LEIA-ME sobre as pastas fechadas.
pub(super) fn explica(l: &[Pasta]) -> String {
    let mut t = String::from(
        "\r\nO prontuário vai junto, fechado com senha, porque quem pediu não tem acesso a ele:\r\n",
    );
    for p in l {
        let quem = p.quem_abre();
        let quem = if quem.is_empty() { "ninguém ativo na equipe".to_owned() } else { quem.join(", ") };
        t.push_str(&format!("- pasta {}: a senha está com {quem}\r\n", p.nome()));
    }
    t.push_str(
        "A senha aparece em Minha conta, para quem atende. Anote e guarde junto do arquivo: sem ela ninguém abre, nem a \
         Silvea depois que a clínica for apagada.\r\n\
         Abre com programa que leia zip com AES-256, como o 7-Zip (gratuito, no Windows) ou o Keka (no Mac). O Windows \
         sozinho não abre.\r\n",
    );
    t
}

/// O que vai sair, antes de pedir o PIN: o tamanho, e se alguém consegue abrir o que vai fechado.
pub async fn previa(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(P::ConfigurarModulos)?;
    app.exige_modulo(&s, "levar_dados").await?;
    let mut tx = app.tx(&s).await?;
    let separa = separa(&mut tx, &s).await?;
    let l = pastas(&mut tx, &s, separa.is_some()).await?;
    let (arquivos, bytes): (i64, i64) = sqlx::query_as(
        "select count(*), coalesce(sum(t), 0)::bigint from (select tamanho as t from anexos where situacao = 'pronto' \
         union all select tamanho from papeis) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "arquivos": arquivos,
        "bytes": bytes,
        "fechadas": l.iter().map(|p| json!({ "area": p.area.map(|a| a.nome), "quem_abre": p.quem_abre() })).collect::<Vec<_>>(),
    })))
}

#[derive(Serialize, sqlx::FromRow)]
struct Guardada {
    id: Uuid,
    area: Option<String>,
    criada_em: Hora,
    por: String,
}

/// Os arquivos que já saíram fechados. A senha em si só vem com o PIN.
pub async fn senhas(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(P::VerProntuario)?;
    let mut tx = app.tx(&s).await?;
    let l: Vec<Guardada> = sqlx::query_as(
        "select l.id, l.area, l.criada_em, u.nome as por from levar_senhas l \
         join usuarios u on u.clinica_id = l.clinica_id and u.id = l.pedida_por order by l.criada_em desc, l.id desc limit 100",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens: Vec<Value> = l
        .iter()
        .filter(|g| alcanca(&s, g.area.as_deref()))
        .take(20)
        .map(|g| {
            let area = g.area.as_deref().and_then(areas::acha).map(|a| a.nome);
            json!({ "id": g.id, "area": area, "criada_em": g.criada_em, "por": g.por })
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

pub async fn mostra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pedido>,
) -> Resposta<Json<Value>> {
    s.exige(P::VerProntuario)?;
    app.exige_pin(&s, &p.pin).await?;
    let mut tx = app.tx(&s).await?;
    let (area, senha): (Option<String>, String) =
        sqlx::query_as("select area, senha from levar_senhas where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Erro::NaoEncontrado)?;
    if !alcanca(&s, area.as_deref()) {
        return Err(Erro::NaoEncontrado);
    }
    let m = Mudanca {
        acao: "viu_senha_do_arquivo",
        alvo: "clinica",
        id: s.clinica.id,
        detalhe: json!({}),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(Json(json!({ "senha": senha })))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn a_senha_se_dita_e_nao_se_repete() {
        let (a, b) = (senha().unwrap(), senha().unwrap());
        assert_eq!((a.len(), a.matches('-').count()), (24, 4), "{a}");
        assert_ne!(a, b);
        assert!(a.chars().all(|c| c == '-' || (c.is_ascii_alphanumeric() && !"01IO".contains(c))), "{a}");
    }
}
