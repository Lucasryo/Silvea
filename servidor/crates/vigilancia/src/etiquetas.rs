//! A etiqueta que nasce do lote. O QR abre o pacote na tela, em qualquer celular com acesso.

use assinatura::{Casa, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Resposta, auditoria,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{Etiqueta, Etiquetas, Formato, Peca};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::tipos::{Dia, esteriliza};

#[derive(Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Tamanho {
    #[default]
    Rolo,
    A4,
}

#[derive(Deserialize)]
pub struct Qual {
    #[serde(default)]
    papel: Tamanho,
    /// Só um pacote, quando a etiqueta rasgou.
    pacote: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
struct Linha {
    o_que: String,
    codigo: String,
    data: Dia,
    vence_em: Dia,
    metodo: String,
    por: String,
    reprovado: bool,
}

/// O mesmo endereço que a clínica usa todo dia. O código sozinho não abriria nada na câmera do telefone.
fn endereco(app: &App, slug: &str, dominio: Option<&str>, codigo: &str) -> String {
    let letra = if app.config.cookie_seguro { "s" } else { "" };
    let casa = dominio.map_or_else(|| format!("{slug}.{}", app.config.dominio_base), str::to_owned);
    format!("http{letra}://{casa}/vigilancia/pacote/{codigo}")
}

pub async fn imprime(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    esteriliza(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let linhas: Vec<Linha> = sqlx::query_as(
        "select p.o_que, p.codigo, (c.quando at time zone $2)::date as data, p.vence_em, c.metodo, u.nome as por, \
             p.recolhido_em is not null as reprovado \
         from vig_ciclos c join vig_pacotes p on p.ciclo_id = c.id join usuarios u on u.id = c.por \
         where c.id = $1 and ($3::uuid is null or p.id = $3) order by p.n",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .bind(q.pacote)
    .fetch_all(&mut *tx)
    .await?;
    if linhas.is_empty() {
        return Err(Erro::NaoEncontrado);
    }
    let itens: Vec<Linha> = linhas.into_iter().filter(|l| !l.reprovado).collect();
    if itens.is_empty() {
        return Err(Erro::conflito("pacote_recolhido", "Pacote recolhido não ganha etiqueta."));
    }
    let dominio: Option<String> = sqlx::query_scalar("select dominio from clinicas where id = $1")
        .bind(s.clinica.id)
        .fetch_one(&mut *tx)
        .await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let d = json!({ "de": "etiquetas", "quantas": itens.len() });
    auditoria::registra(&mut tx, &s, "imprimiu", "ciclo", Some(id), Some(d)).await?;
    tx.commit().await?;
    let itens = itens
        .into_iter()
        .map(|l| Etiqueta {
            endereco: endereco(&app, &s.clinica.slug, dominio.as_deref(), &l.codigo),
            nome: l.o_que,
            codigo: l.codigo,
            data: l.data.0,
            limite: l.vence_em.0,
            metodo: l.metodo,
            por: l.por,
        })
        .collect();
    let casa = casa.em(if q.papel == Tamanho::A4 { Formato::A4 } else { Formato::Etiqueta });
    Ok(papeis::resposta(casa.imprime(Peca::Etiquetas(Etiquetas { itens })).await?, "etiquetas"))
}
