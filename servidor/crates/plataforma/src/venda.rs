//! Está tudo pronto para vender? Junta num lugar só o que estava em quatro telas: a porta, os preços, a cobrança e o
//! e-mail. Só lê, e não pergunta nada lá fora: conta o que a última conversa disse.

use axum::{Json, extract::State};
use nucleo::Resposta;
use serde_json::{Value, json};
use sqlx::types::Json as J;

use crate::{Casa, quem::Quem};

/// `GET /plataforma/venda`.
pub async fn ve(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut v: J<Value> = sqlx::query_scalar(
        "select jsonb_build_object( \
           'porta', (select jsonb_build_object('porta', porta, 'teste_dias', teste_dias, 'plano', plano_id) from abertura_porta), \
           'planos', (select coalesce(jsonb_agg(jsonb_build_object('id', id, 'nome', nome, 'preco', preco, 'pessoas', usuarios_ate, \
               'pessoa_a_mais', pessoa_a_mais) order by usuarios_ate nulls last, id), '[]') \
             from planos p where coalesce((to_jsonb(p) ->> 'no_site')::boolean, id in ('essencial', 'clinica', 'rede')) \
               or id = (select plano_id from abertura_porta)), \
           'cobranca', (select jsonb_build_object('ligada', ligado, 'teste', coalesce((campos ->> 'teste')::boolean, false), \
               'usada_em', usado_em, 'erro', ultimo_erro) from plataforma_provedores where id = 'cobranca'), \
           'email', (select jsonb_build_object('ligado', ligado, 'usado_em', usado_em, 'erro', ultimo_erro, 'esperando', correio_esperando()) \
             from plataforma_provedores where id = 'email'), \
           'falhando', (select coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'nome', c.nome, 'porque', a.falhou_porque) order by a.falhas desc, c.nome), '[]') \
             from assinaturas a join clinicas c on c.id = a.clinica_id where a.falhas >= 3))",
    )
    .fetch_one(&casa.banco)
    .await?;
    // O que o dono preencheu em Dados da Silvea. Sem a tabela, a tela usa o que está escrito no site.
    let tem: bool = sqlx::query_scalar("select to_regclass('public.silvea_dados') is not null")
        .fetch_one(&casa.banco)
        .await?;
    let dados: Option<J<Value>> = if tem {
        sqlx::query_scalar("select to_jsonb(d) - 'versao' from silvea_dados d limit 1")
            .fetch_optional(&casa.banco)
            .await?
    } else {
        None
    };
    v.0["dados"] = json!(dados);
    Ok(Json(v.0))
}
