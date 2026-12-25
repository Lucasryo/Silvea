//! O balanceador de `entrega/nginx.conf` deixa passar o que o servidor aceita, e não deixa passar o nome de rede que o
//! navegador escreveu.
#![allow(clippy::unwrap_used)]

const CONF: &str = include_str!("../../../entrega/nginx.conf");
/// Onde estão as rotas com teto próprio, e o que vem antes delas no endereço.
const COM_ARQUIVO: &[(&str, &str, &str)] = &[
    ("/api/v1", "pub fn rotas_de_arquivo()", include_str!("../../crates/cadastro/src/lib.rs")),
    ("/api/v1", "pub fn rotas_de_arquivo()", include_str!("../../crates/financeiro/src/lib.rs")),
    ("/api/v1", "pub fn rotas_de_arquivo()", include_str!("../../crates/imagens/src/lib.rs")),
    ("", "pub fn rotas_publicas(", include_str!("../../crates/ligacoes/src/lib.rs")),
];
/// Rotas dessas listas que recebem pouco: cabem no teto comum.
const PEQUENAS: &[&str] = &["/api/v1/levar", "/marcar", "/mcp", "/oauth/passe", "/oauth/sair"];

/// Cada `location`: o que ela pega e o que tem dentro.
fn lugares() -> Vec<(&'static str, &'static str)> {
    CONF.split("location ")
        .skip(1)
        .filter_map(|p| p.split_once('{'))
        .map(|(o_que, dentro)| (o_que.trim(), dentro.split_once("\n    }").map_or(dentro, |d| d.0)))
        .collect()
}

/// Só os jeitos de escrever que usamos: igual, começo, e `~ ^...$` com um grupo e com `[^/]+`.
fn pega(o_que: &str, rota: &str) -> bool {
    if let Some(certa) = o_que.strip_prefix("= ") {
        return certa == rota;
    }
    let Some(jeito) = o_que.strip_prefix("~ ^") else { return rota.starts_with(o_que) };
    let jeito = jeito.trim_end_matches('$').replace("[^/]+", "{}");
    match (jeito.split_once('('), jeito.rsplit_once(')')) {
        (Some((antes, _)), Some((meio, depois))) => {
            meio.split_once('(').unwrap().1.split('|').any(|m| format!("{antes}{m}{depois}") == rota)
        }
        _ => jeito == rota,
    }
}

#[test]
fn arquivo_que_o_servidor_aceita_passa_no_balanceador() {
    let mut vistas = 0;
    for (antes, onde, fonte) in COM_ARQUIVO {
        let corpo = fonte.split_once(onde).unwrap().1.split_once("\n}").unwrap().0;
        for pedaco in corpo.split(".route(").skip(1) {
            let rota = pedaco.split('"').nth(1).unwrap();
            // `{id}` vira `{}`: o nome do pedaço não importa.
            let rota: String = rota
                .split('/')
                .map(|p| if p.starts_with('{') { "{}" } else { p })
                .collect::<Vec<_>>()
                .join("/");
            let rota = format!("{antes}{rota}");
            if !["post(", "put("].iter().any(|m| pedaco.contains(m)) || PEQUENAS.contains(&rota.as_str()) {
                continue;
            }
            vistas += 1;
            let teto = lugares().into_iter().filter(|(o, _)| *o != "/").find(|(o, _)| pega(o, &rota));
            assert!(
                teto.is_some_and(|(_, d)| d.contains("client_max_body_size")),
                "{rota} aceita arquivo, e o nginx.conf corta em 512 KB"
            );
        }
    }
    assert!(vistas >= 6, "achei só {vistas}: a leitura das rotas quebrou");
}

/// Quem escreve um cabeçalho dentro de um lugar perde ali todos os que vinham de cima, e o da rede é um deles.
#[test]
fn a_rede_de_quem_pede_e_sempre_o_balanceador_que_escreve() {
    assert!(CONF.contains("\n  proxy_set_header X-Real-IP $remote_addr;"));
    for (o_que, dentro) in lugares() {
        assert!(!dentro.contains("proxy_set_header"), "{o_que}");
    }
}
