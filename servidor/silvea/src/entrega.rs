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

/// O teto do banco cobre os dois servidores com tudo aberto, mais quem entra por fora: a troca de versão, a cópia, a vigia
/// e uma pessoa olhando. Passar do teto é clínica ouvindo que não deu, na hora mais cheia do dia.
#[test]
fn as_conexoes_cabem_no_banco() {
    let numero = |texto: &str, antes: &str| -> Vec<usize> {
        texto
            .split(antes)
            .skip(1)
            .map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap())
            .collect()
    };
    let arquivos = [
        include_str!("../../../entrega/docker-compose.yml"),
        include_str!("../../../entrega/docker-compose.producao.yml"),
    ];
    let tetos: Vec<usize> = arquivos.iter().flat_map(|a| numero(a, "max_connections=")).collect();
    let comum: usize = arquivos.iter().flat_map(|a| numero(a, "SILVEA_CONEXOES: ")).sum();
    assert!(tetos.len() >= 3 && comum > 0, "a leitura dos arquivos quebrou: {tetos:?} {comum}");

    // Cada `Casa::nova` que vive com o servidor é um grupo à parte. As que acabam em `_ja` são de um instante, e o que vem
    // depois de `mod testes` não corre aqui.
    let lib = include_str!("../../crates/plataforma/src/lib.rs");
    let grupos: usize = [
        lib,
        include_str!("../../crates/plataforma/src/sistema.rs"),
        include_str!("../../crates/plataforma/src/vitrine.rs"),
        include_str!("../../crates/plataforma/src/correio.rs"),
        include_str!("../../crates/plataforma/src/assinatura/trabalha.rs"),
    ]
    .iter()
    .flat_map(|f| f.split("mod testes").next().unwrap().split("fn ").skip(1))
    .filter(|f| !f.split('(').next().unwrap().ends_with("_ja"))
    .map(|f| f.matches("Casa::nova(").count())
    .sum();
    let do_grupo = numero(lib, ".max_connections(")[0];
    assert!(grupos >= 6, "achei só {grupos} grupos: a leitura do painel quebrou");

    // Mais uma por servidor, a que fica ouvindo o banco. Três o Postgres guarda para quem administra.
    let servidores = 2 * (comum + 1 + grupos * do_grupo);
    let por_fora = 10;
    for teto in tetos {
        assert!(
            servidores + por_fora + 3 <= teto,
            "{servidores} dos servidores, {por_fora} por fora, e cabem {teto}"
        );
    }
}
