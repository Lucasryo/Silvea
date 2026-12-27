//! O que o site diz que um plano não tem, o servidor recusa em quem contratou esse plano. A lista é a do site,
//! `web/src/vitrine/no-site.json`: recurso novo na divisão entra em `ONDE`, com a rota que o cobra.

#![allow(clippy::unwrap_used)]

use apoio::Banca;
use nucleo::Cargo;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

use crate::rotas::todas;

/// Um id que não é de ninguém: com o módulo, a resposta é que não achou; sem ele, a recusa vem antes.
const NINGUEM: &str = "00000000-0000-0000-0000-000000000000";

fn onde() -> Vec<(&'static str, &'static str, String, Value)> {
    let ve = |modulo, rota: &str| (modulo, "GET", rota.to_owned(), Value::Null);
    let faz = |modulo, rota: &str, corpo| (modulo, "POST", rota.replace("{id}", NINGUEM), corpo);
    vec![
        faz("agendamento_online", "/links", json!({ "assunto": "agendar", "assunto_id": NINGUEM })),
        ve("api", "/ligacoes/chaves"),
        faz(
            "assinar_lote",
            "/assinar-lote",
            json!({ "pin": "2468", "itens": [{ "tipo": "receita", "id": NINGUEM, "versao": 1 }] }),
        ),
        ve("campanhas", "/campanhas"),
        faz("consulta_falada", "/atendimentos/{id}/gravacoes", json!({ "concordou": true })),
        faz("ia_escrita", "/atendimentos/{id}/organizar", json!({ "texto": "dor de cabeça há dois dias" })),
        ve("ia_ligada", "/ligacoes/ia"),
        faz(
            "ia_numeros",
            "/ia/perguntas",
            json!({ "texto": "quanto entrou", "hoje": "2026-12-21", "relatorios": [{ "id": "caixa", "nome": "Caixa", "diz": "O que entrou" }] }),
        ),
        ve("margem", "/relatorios/margem?de=2026-12-01&ate=2026-12-21"),
        ve("pasta_contador", "/contador?mes=2026-12"),
        ve("pix_automatico", "/pix/ultimos"),
        ve("previsao_caixa", "/caixa/frente"),
        ve("repasses", "/repasses?mes=2026-12"),
        ve("rotinas", "/regras/feitos"),
    ]
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_o_plano_nao_tem_o_servidor_recusa(dono: PgPool) {
    let site: Map<String, Value> =
        serde_json::from_str(include_str!("../../../web/src/vitrine/no-site.json")).unwrap();
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", ia::Ia::nova(None, None))).await;
    let casa = &b.casas[0];
    let onde = onde();
    // A clínica ligou tudo, e a pessoa pode tudo: quem recusa é só o plano.
    let ids: Vec<&str> = onde.iter().map(|o| o.0).collect();
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select $1, m, 'ligado' from unnest($2::text[]) m")
        .bind(casa.id)
        .bind(&ids)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update usuarios set permissoes_mais = $2 where id = $1")
        .bind(casa.pessoas[&Cargo::Profissional].id)
        .bind(nucleo::permissao::Permissoes::de(nucleo::Permissao::TODAS).0)
        .execute(&b.dono)
        .await
        .unwrap();
    let mut erradas = vec![];
    for (plano, diz) in &site {
        sqlx::query(
            "insert into contratos (clinica_id, plano_id, responsavel) values ($1, $2, 'Sofia Lins') \
             on conflict (clinica_id) do update set plano_id = excluded.plano_id",
        )
        .bind(casa.id)
        .bind(plano)
        .execute(&b.dono)
        .await
        .unwrap();
        b.app.esquece_modulos(casa.id).await;
        let fora: Vec<&str> = diz["fora"].as_array().unwrap().iter().map(|m| m.as_str().unwrap()).collect();
        for m in &fora {
            assert!(ids.contains(m), "{m} saiu do plano {plano} e falta a rota que o cobra, em ONDE");
        }
        for (modulo, metodo, rota, corpo) in &onde {
            let corpo = (!corpo.is_null()).then(|| corpo.clone());
            let (st, v) = b.pede(0, Cargo::Profissional, metodo, &format!("/api/v1{rota}"), corpo).await;
            let codigo = v["erro"]["codigo"].as_str().unwrap_or_default();
            // Pedido torto cairia antes do plano, e não provaria nada.
            let torto = matches!(codigo, "sem_acesso" | "pedido_invalido") || st.is_server_error();
            if torto || (codigo == "modulo_desligado") != fora.contains(modulo) {
                erradas.push(format!("{modulo} no plano {plano}: {st} {v}"));
            }
        }
    }
    assert!(erradas.is_empty(), "{erradas:#?}");
}
