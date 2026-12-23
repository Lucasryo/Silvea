//! De que área é o que está na tela: a de quem atende, se a clínica a tem; senão, as da clínica.

use nucleo::{
    Resposta, Sessao,
    areas::{self, AreaDaSaude},
    banco::Tx,
};
use uuid::Uuid;

type Linha = (Vec<String>, Option<String>, Option<String>);

async fn le(tx: &mut Tx, profissional: Option<Uuid>) -> Resposta<Linha> {
    Ok(sqlx::query_as(
        "select coalesce((select c.areas from clinica_areas c), '{}'), p.area, coalesce(f.conselho, p.conselho) \
         from (values ($1::uuid)) x(id) left join profissionais p on p.id = x.id \
             left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id",
    )
    .bind(profissional)
    .fetch_one(&mut **tx)
    .await?)
}

/// Como a área chama o encontro: "a consulta" ou "a sessão". O par é `ato`, em `web/src/areas/sistemas.ts`.
#[must_use]
pub fn ato(a: &AreaDaSaude) -> &'static str {
    match a.id {
        "medica" | "odonto" | "nutricao" | "veterinaria" => "consulta",
        _ => "sessão",
    }
}

/// As áreas de quem está na sessão. Recepção e gerência veem as da clínica inteira.
pub async fn da_sessao(tx: &mut Tx, s: &Sessao) -> Resposta<Vec<&'static AreaDaSaude>> {
    let (casa, dita, conselho) = le(tx, s.profissional).await?;
    let dela = areas::reconhece(dita.as_deref(), conselho.as_deref(), &casa);
    Ok(dela.map_or_else(|| areas::da_clinica(&casa), |a| vec![a]))
}

/// A área de quem vai atender.
pub async fn de_quem_atende(tx: &mut Tx, profissional: Option<Uuid>) -> Resposta<&'static AreaDaSaude> {
    let (casa, dita, conselho) = le(tx, profissional).await?;
    Ok(areas::da_pessoa(dita.as_deref(), conselho.as_deref(), &casa))
}
