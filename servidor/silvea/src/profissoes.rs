//! O que é de uma profissão, o servidor recusa às outras, mesmo com o módulo ligado e as duas na mesma clínica.
//! Módulo novo com `.de(...)` entra em `ONDE`, com uma rota dele, ou em `SEM_ROTA`, com o porquê.
#![allow(clippy::unwrap_used)]

use apoio::Banca;
use nucleo::{
    Cargo, Permissao,
    areas::AREAS,
    modulos::{self, MODULOS, Padrao},
    permissao,
};
use serde_json::json;
use sqlx::PgPool;

use crate::rotas::todas;

const ONDE: &[(&str, &str)] = &[
    ("infusao", "/infusoes/sala"),
    ("arcada_3d", "/pacientes/{p}/arcada"),
    ("mapa_aplicacao", "/pacientes/{p}/aplicacoes"),
    ("sessoes_fisio", "/tratamentos"),
    ("para_casa", "/para-casa/modelos"),
    ("nota_sigilosa", "/pacientes/{p}/sigilosas"),
    ("mapa_relacoes", "/pacientes/{p}/relacoes"),
    ("boca_garganta", "/pacientes/{p}/mapas/garganta"),
    ("casa_comodos", "/pacientes/{p}/mapas/casa"),
    ("calculos", "/pacientes/{p}/calculos"),
    ("vacinas", "/pacientes/{p}/vacinas"),
    ("nutricao", "/planos-alimentares"),
    ("grupos", "/grupos"),
    ("empresas", "/empresas"),
    ("veterinaria", "/tutores"),
    ("internacao", "/internacao"),
    ("cirurgia_animal", "/cirurgias"),
    ("fotos_comparadas", "/pacientes/{p}/fotos/series"),
    ("imagens", "/pacientes/{p}/imagens"),
    ("mapa_pe", "/pacientes/{p}/pes"),
    ("telemedicina", "/videos?dia=2026-12-21"),
    ("vigilancia", "/vigilancia/hoje"),
    ("esterilizacao", "/ciclos"),
    ("pacotes", "/pacotes-vendidos"),
];
const SEM_ROTA: &[(&str, &str)] = &[
    ("alergia_interacao", "é um aviso dentro da receita, e a receita tem regra própria"),
    ("familia", "muda a ficha, que é de todos"),
    ("preferencias", "muda a ficha, que é de todos"),
    ("envio_exames", "é do link do paciente"),
    ("papeis_em_dia", "a mesma rota abre pela vigilância, que é das outras áreas"),
];

#[test]
fn todo_modulo_de_profissao_esta_na_conta() {
    for m in MODULOS.iter().filter(|m| !m.areas.is_empty() && m.padrao != Padrao::EmBreve) {
        let vezes = ONDE.iter().chain(SEM_ROTA).filter(|x| x.0 == m.id).count();
        assert_eq!(vezes, 1, "{}", m.id);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_profissao_nao_abre_a_ferramenta_da_outra(dono: PgPool) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", ia::Ia::nova(None, None))).await;
    let casa = &b.casas[0];
    let ids: Vec<&str> = MODULOS.iter().filter(|m| m.padrao != Padrao::EmBreve).map(|m| m.id).collect();
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) select $1, m, 'ligado' from unnest($2::text[]) m \
         on conflict (clinica_id, modulo) do update set estado = 'ligado'",
    )
    .bind(casa.id)
    .bind(&ids)
    .execute(&b.dono)
    .await
    .unwrap();
    // Tem todas as permissões e nenhum conselho: a área é a primeira da clínica. Quem recusa é o módulo.
    sqlx::query("update profissionais set conselho = null where id = $1")
        .bind(casa.profissional)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update usuarios set permissoes_mais = $2 where id = $1")
        .bind(casa.pessoas[&Cargo::Profissional].id)
        .bind(permissao::Permissoes::de(Permissao::TODAS).0)
        .execute(&b.dono)
        .await
        .unwrap();
    let mut erradas = vec![];
    for dela in AREAS {
        let outras = AREAS.iter().map(|a| a.id).filter(|a| *a != dela.id);
        let areas: Vec<&str> = std::iter::once(dela.id).chain(outras).collect();
        b.atende(&areas).await;
        for (modulo, rota) in ONDE {
            let rota = format!("/api/v1{}", rota.replace("{p}", &casa.paciente.to_string()));
            let (st, v) = b.pede(0, Cargo::Profissional, "GET", &rota, None).await;
            let recusou = v["erro"]["codigo"] == json!("modulo_desligado");
            // Sem isto, uma rota que não olha a permissão certa passaria por recusada.
            let aberta = st.is_success() || v["erro"]["codigo"] == json!("nao_encontrado");
            let serve = modulos::acha(modulo).unwrap().serve(&[dela.id.to_owned()]);
            if (serve && !aberta) || (!serve && !recusou) {
                erradas.push(format!("{} em {modulo}: {st} {v}", dela.id));
            }
        }
    }
    assert!(erradas.is_empty(), "{erradas:#?}");
}
