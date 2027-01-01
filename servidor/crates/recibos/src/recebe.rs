//! Quem recebe sem CNPJ: a pessoa dona do CPF da clínica, com o registro dela. O CPF sai só nos papéis do dinheiro que
//! entrou ou voltou (recibo, segunda via, recibo anual e estorno), e é aqui o único lugar que o lê para imprimir.

use nucleo::{Resposta, banco::Tx};
use papel::Recebedor;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Como fica escrito no recibo: o papel de ontem não muda se a clínica mudar hoje.
#[derive(Clone, Serialize, Deserialize, FromRow)]
pub struct Recebeu {
    pub nome: String,
    pub cpf: String,
    pub registro: Option<String>,
}

impl From<Recebeu> for Recebedor {
    fn from(r: Recebeu) -> Self {
        Self { nome: r.nome, cpf: Some(r.cpf), registro: r.registro }
    }
}

/// Vazio quando a clínica tem CNPJ, ou quando ainda não disse o CPF. Com mais de um profissional, é o dono do CPF; sem
/// achar o dono, vale o responsável da clínica, e nunca quem só atendeu.
pub async fn quem(tx: &mut Tx) -> Resposta<Option<Recebeu>> {
    Ok(sqlx::query_as(
        "select coalesce(p.nome, nullif(f.responsavel_nome, ''), nullif(f.razao_social, ''), c.nome) as nome, f.cpf, \
             coalesce(nullif(p.conselho, ''), nullif(f.responsavel_registro, '')) as registro \
         from clinicas c join clinica_ficha f on f.clinica_id = c.id \
         left join lateral (select p.nome, p.conselho, x.cpf = f.cpf as dono, count(*) over () as quantos \
             from profissionais p left join profissionais_ficha x on x.profissional_id = p.id \
             where p.ativo and (x.cpf is null or x.cpf = f.cpf) \
             order by x.cpf = f.cpf desc nulls last, p.ordem, p.id limit 1) p \
           on p.dono or (p.quantos = 1 and (select count(*) from profissionais t where t.ativo) = 1) \
         where c.id = clinica_atual() and c.cnpj is null and f.cpf is not null",
    )
    .fetch_optional(&mut **tx)
    .await?)
}
