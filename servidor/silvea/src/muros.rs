//! Toda rota do programa recusa quem não entrou, quem veio da clínica vizinha e quem não tem o papel. O teste lê as
//! rotas do próprio código, como `cobertura`, e cobra a recusa uma por uma. Rota pública é exceção escrita.
//!
//! Sem sessão e do vizinho, só 401 serve. Sem papel, só `sem_acesso` serve: pedido que cai antes, por corpo
//! incompleto ou módulo desligado, não prova nada, e aí o papel tem de estar cobrado no código que atende a rota.
//! As rotas do painel da Silvea ficam de fora: têm sessão própria e testes em `plataforma`.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::Duration,
};

use apoio::Banca;
use axum::http::StatusCode;
use ia::Ia;
use nucleo::{Cargo, Permissao};
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::rotas::todas;

mod peso;

/// Um id que não é de ninguém: a recusa vem do muro, não de o alvo não existir.
const NINGUEM: &str = "00000000-0000-0000-0000-000000000000";

/// Abre sem nenhuma sessão, de propósito. Cada uma diz por quê. O teste cobra que continuem
/// abrindo e que ainda existam, para a lista não envelhecer. Caminho sem o prefixo `/api/v1`, como está no código.
const PUBLICAS: &[(&str, &str, &str)] = &[
    ("GET", "/saude", "só responde que está no ar"),
    ("GET", "/pronto", "números de dentro; de fora o balanceador barra, aqui o app responde"),
    ("GET", "/atende", "o balanceador pergunta se a clínica existe; de fora o balanceador barra"),
    ("GET", "/clinica", "o nome e a cara da clínica, para a tela de entrar"),
    ("POST", "/entrar", "a própria porta de entrar"),
    ("POST", "/entrar/esqueci", "quem perdeu a senha não tem sessão; a resposta é sempre a mesma"),
    ("GET", "/c/{codigo}", "o que o QR do papel abre, sem sessão"),
    ("POST", "/c/{codigo}", "o segredo do papel, digitado por quem confere"),
    ("GET", "/c/{codigo}/arquivo", "o arquivo que o validador do ITI busca"),
    ("GET", "/nuvem/volta", "a volta do prestador de assinatura: só repassa para a clínica"),
    ("GET", "/situacao", "a página pública de situação da Silvea"),
    ("GET", "/oferta", "os preços e os anúncios que o site mostra a qualquer visitante"),
    ("GET", "/aberta/openapi.json", "a descrição da API aberta, igual para todo mundo"),
    ("POST", "/tv", "a TV da sala pede o código que a recepção confirma"),
    ("GET", "/app.webmanifest", "o manifesto do app, que o navegador lê sem sessão"),
    ("POST", "/tropeco", "a tela que quebrou, mesmo antes de entrar"),
    ("POST", "/oauth/sair", "a IA de fora se desliga; a resposta é sempre a mesma, com ou sem passe"),
    ("POST", "/cartas/parar", "sair das cartas pelo link do próprio e-mail, com a prova dentro dele"),
    ("POST", "/interesse", "me avise quando abrir para a minha profissão, no site e na abertura"),
    ("GET", "/botao.js", "o botão de marcar, no site da clínica"),
    ("GET", "/marcar", "a página do botão de marcar"),
    ("POST", "/marcar", "a página do botão de marcar"),
    ("GET", "/.well-known/oauth-authorization-server", "por onde a IA de fora entra"),
    ("GET", "/.well-known/oauth-protected-resource", "por onde a IA de fora entra"),
    ("GET", "/.well-known/oauth-protected-resource/mcp", "por onde a IA de fora entra"),
];

/// Não usa a sessão da equipe: quem abre é outra chave. Terminado em barra, vale para tudo o que vem depois.
const OUTRA_CHAVE: &[(&str, &str)] = &[
    ("/p/", "o link do celular do paciente"),
    ("/ponte/", "a chave do programa que traz a imagem do aparelho, ou o código que a gera"),
    ("/aberta/", "a chave de ligação da API aberta"),
    ("/mcp", "o passe da IA de fora"),
    ("/oauth/passe", "o código e o passe da IA de fora"),
    ("/calendario/{arquivo}", "o segredo do calendário, no próprio endereço"),
    ("/chega/cobranca/stripe", "a assinatura de quem cobra, conferida no corpo do aviso"),
    ("/chega/{ligacao}/{segredo}", "o segredo da ligação, no próprio endereço"),
    ("/tv", "o passe da própria televisão"),
    ("/entrar/", "os passos seguintes da porta, com a senha já conferida"),
    ("/abertura/", "abrir a clínica, com o convite"),
];

/// Não depende de papel: é da própria pessoa, ou quem decide é o registro e não o cargo. Cada uma com o motivo.
/// Fora daqui, sessão sem papel tem de levar recusa.
const QUALQUER_SESSAO: &[(&str, &str)] = &[
    ("/eu", "os próprios dados de quem entrou"),
    ("/eu/aparelhos", "os próprios aparelhos"),
    ("/eu/aparelhos/encerrar", "encerra as próprias sessões"),
    ("/eu/aparelhos/esquecer", "esquece o próprio aparelho de confiança"),
    ("/eu/certificado", "o próprio certificado"),
    ("/eu/certificado/confirmar", "o próprio certificado"),
    ("/eu/nuvem", "a autorização da própria sessão"),
    ("/eu/nuvem/papel", "a autorização da própria sessão"),
    ("/eu/nuvem/volta", "a autorização da própria sessão"),
    ("/eu/conferir", "confere a própria senha"),
    ("/eu/email/codigo", "o código vai para o próprio e-mail"),
    ("/eu/email/confirmar", "o próprio e-mail"),
    ("/eu/email/link", "o próprio e-mail"),
    ("/eu/fator", "o próprio segundo fator"),
    ("/eu/fator/confirmar", "o próprio segundo fator"),
    ("/eu/fator/desligar", "o próprio segundo fator"),
    ("/eu/fator/reservas", "o próprio segundo fator"),
    ("/eu/pin", "o próprio PIN"),
    ("/eu/prova", "a própria prova"),
    ("/meu-registro", "o próprio registro no conselho, na primeira vez, de quem tem o cargo de quem atende"),
    ("/eu/prova/esperar", "a própria prova"),
    ("/eu/avisos", "os próprios avisos"),
    ("/eu/avisos/vistos", "os próprios avisos"),
    ("/eu/senha", "a própria senha"),
    ("/sair", "a própria sessão"),
    ("/areas", "o que a clínica atende, para montar o menu"),
    (
        "/primeiros-passos",
        "os primeiros dias da própria pessoa; os números da clínica só vão para quem cuida dela",
    ),
    ("/primeiros-passos/visto", "o que a própria pessoa dispensou"),
    ("/ajustes", "os ajustes que a tela lê para desenhar"),
    ("/municipios", "a busca de cidade, que não é dado de ninguém"),
    ("/comunicados", "os avisos da Silvea para a equipe"),
    ("/ajuda", "os próprios chamados com a Silvea"),
    ("/ajuda/{id}", "quem abriu o chamado, ou quem cuida da clínica"),
    ("/ajuda/{id}/mensagens", "quem abriu o chamado, ou quem cuida da clínica"),
    ("/ajuda/{id}/resolvido", "quem abriu o chamado, ou quem cuida da clínica"),
    ("/mural", "o quadro de avisos da equipe"),
    ("/mural/{id}/lido", "a própria leitura do aviso"),
    ("/tarefas", "as tarefas da equipe"),
    ("/tarefas/{id}/feita", "as tarefas da equipe"),
    ("/equipe/colegas", "nome e cargo de quem trabalha na mesma casa"),
    ("/passagem", "a passagem de quem passou ou recebeu"),
    ("/recados", "as conversas de que a pessoa participa"),
    ("/recados/{id}", "só quem participa da conversa"),
    ("/recados/{id}/lido", "só quem participa da conversa"),
    ("/recados/{id}/resposta", "só quem participa da conversa"),
    ("/recados/direta", "abre conversa com um colega"),
    ("/estoque", "a lista de material, sem dado de paciente"),
    ("/estoque/movimentos", "qualquer pessoa da equipe dá baixa no que usou, e fica o nome"),
    ("/estoque/itens/{id}/movimentos", "o histórico do material, sem dado de paciente"),
    ("/relatorios", "os nomes dos relatórios que a pessoa pode abrir"),
    ("/ia", "o estado da IA na clínica"),
    ("/ia/pedidos", "os próprios pedidos à IA"),
    ("/ia/pedidos/{id}", "os próprios pedidos à IA"),
    ("/ia/pedidos/{id}/decidir", "os próprios pedidos à IA"),
    ("/ia/conversa", "lê a frase da própria pessoa, e nada da clínica é mostrado nem mudado"),
    ("/assistente/jeito", "o próprio jeito"),
    ("/assistente/conversas", "as próprias conversas"),
    ("/assistente/conversas/{id}", "as próprias conversas"),
    ("/assistente/conversas/{id}/falas", "as próprias conversas"),
    ("/assistente/conversas/{id}/voltar", "as próprias conversas"),
    ("/ia/perguntas", "escolhe um relatório pelo nome, e nenhum número da clínica sai"),
    ("/atendimentos/{id}/gravacoes", "só a gravação que a própria pessoa fez"),
    ("/gravacoes/{id}", "só a gravação que a própria pessoa fez"),
    ("/gravacoes/{id}/parar", "só a gravação que a própria pessoa fez"),
    (
        "/anexos/{id}/arquivo",
        "o tipo do arquivo diz o papel, e sem ele a resposta é a de arquivo que não existe",
    ),
];

/// Pedido inteiro para a rota em que a cobrança não se lê no código: assim ela é medida.
fn pedido_certo(caminho: &str) -> Option<Value> {
    Some(match caminho {
        "/clinica/certificado" | "/clinica/certificado/confirmar" => {
            json!({ "arquivo": "AA==", "senha": "x", "pin": "2468" })
        }
        "/ligacoes/ia/pedidos/{id}/aprovar" => json!({ "versao": 1 }),
        _ => return None,
    })
}

fn publica(metodo: &str, caminho: &str) -> bool {
    PUBLICAS.iter().any(|(m, c, _)| *m == metodo && *c == caminho)
}

fn arquivos(area: &str, dir: &Path, sai: &mut Vec<Fonte>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            arquivos(area, &p, sai);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let dentro = p.with_extension("").to_str().unwrap().split_once("/src/").unwrap().1.to_owned();
            let modulos = dentro.trim_end_matches("/mod").split('/').map(str::to_owned).collect();
            sai.push(Fonte { area: area.into(), modulos, texto: fs::read_to_string(&p).unwrap() });
        }
    }
}

/// Um arquivo do código: de que área é, os módulos até ele, com o dele por último, e o texto.
struct Fonte {
    area: String,
    modulos: Vec<String>,
    texto: String,
}

/// O texto de cada função com este nome, da assinatura até a chave que a fecha.
fn funcoes<'a>(texto: &'a str, nome: &str) -> Vec<&'a str> {
    let mut sai = vec![];
    for (i, _) in texto.match_indices(&format!("fn {nome}")) {
        let depois = &texto[i + 3 + nome.len()..];
        // Método não é o que uma rota chama, e às vezes tem o mesmo nome.
        let metodo = ["(&self", "(&mut self", "(self", "(mut self"].iter().any(|x| depois.starts_with(x));
        if metodo || !depois.starts_with(['(', '<']) {
            continue;
        }
        let linha = texto[..i].rfind('\n').map_or(0, |n| n + 1);
        let recuo: String = texto[linha..i].chars().take_while(|c| *c == ' ').collect();
        let fim = texto[i..].find(&format!("\n{recuo}}}")).map_or(texto.len(), |n| i + n);
        sai.push(&texto[i..fim]);
    }
    sai
}

/// O que está entre o parêntese aberto e o que o fecha, e o que vem depois.
fn dentro(depois_de_abrir: &str) -> (&str, &str) {
    let mut fundo = 1;
    let fim = depois_de_abrir
        .find(|c| {
            fundo += i32::from(c == '(') - i32::from(c == ')');
            fundo == 0
        })
        .unwrap_or(depois_de_abrir.len());
    (&depois_de_abrir[..fim], depois_de_abrir.get(fim + 1..).unwrap_or(""))
}

/// Se a função cobra papel e para quando falta. Pergunta que só muda a resposta (`.is_ok()`) não conta. Segue
/// para as funções da mesma área que recebem a sessão, porque muitas cobram num `entra(&s)`.
fn cobra(fontes: &[Fonte], de: &Fonte, corpo: &str, fundo: u8) -> bool {
    let corpo: String =
        corpo.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
    if corpo.contains("Erro::SemAcesso") {
        return true;
    }
    for chama in [".exige(", ".exige_profissional(", ".exige_cuidado("] {
        for (i, _) in corpo.match_indices(chama) {
            let depois = dentro(&corpo[i + chama.len()..]).1.trim_start();
            if ![".is_ok", ".is_err", ".ok("].iter().any(|x| depois.starts_with(x)) {
                return true;
            }
        }
    }
    fundo > 0
        && corpo.match_indices('(').any(|(i, _)| {
            let leva = dentro(&corpo[i + 1..]).0.split(',').any(|a| matches!(a.trim(), "&s" | "s"));
            let antes = &corpo[..i];
            let n =
                antes.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':')).map_or(0, |n| n + 1);
            leva && !antes[n..].is_empty() && todas_cobram(fontes, &acha(fontes, de, &antes[n..]), fundo - 1)
        })
}

/// Na dúvida de qual função é, todas têm de cobrar.
fn todas_cobram(fontes: &[Fonte], quais: &[(&Fonte, &str)], fundo: u8) -> bool {
    !quais.is_empty() && quais.iter().all(|(f, c)| cobra(fontes, f, c, fundo))
}

/// As funções a que um nome como `regras::cria` pode se referir, na mesma área. Sem módulo, a do próprio arquivo
/// vence.
fn acha<'a>(fontes: &'a [Fonte], de: &Fonte, nome: &str) -> Vec<(&'a Fonte, &'a str)> {
    let partes: Vec<&str> = nome.split("::").filter(|p| !matches!(*p, "crate" | "super" | "self")).collect();
    let Some((nome, antes)) = partes.split_last() else { return vec![] };
    let todas = |serve: &dyn Fn(&Fonte) -> bool| -> Vec<_> {
        let l = fontes.iter().filter(|f| f.area == de.area && serve(f));
        l.flat_map(|f| funcoes(&f.texto, nome).into_iter().map(move |c| (f, c))).collect()
    };
    // Do lugar mais certo ao mais largo: no módulo dito, e depois no que ele reexporta dos de dentro.
    let certo = match antes.last() {
        Some(m) => todas(&|f| f.modulos.last().is_some_and(|x| x == m)),
        None => todas(&|f| f.modulos == de.modulos),
    };
    if !certo.is_empty() {
        return certo;
    }
    if let Some(m) = antes.last() {
        return todas(&|f| f.modulos.iter().any(|x| x == m));
    }
    // Sem módulo: a que o arquivo importou. Sem achar de onde veio, todas as de mesmo nome.
    let palavra = |c: char| c.is_alphanumeric() || c == '_';
    let acima = de.modulos.iter().rev().nth(1).map_or("lib", String::as_str);
    let importa = |f: &Fonte| {
        let traz = de.texto.split("\nuse ").skip(1).filter_map(|u| u.split_once(';')).map(|u| u.0);
        traz.map(|u| u.split("::").collect::<Vec<_>>()).any(|u| {
            u.windows(2).any(|p| {
                let de_onde = p[0].rsplit(|c| !palavra(c)).next().unwrap();
                let de_onde = if de_onde == "super" { acima } else { de_onde };
                f.modulos.last().is_some_and(|m| m == de_onde)
                    && p[1].split(|c| !palavra(c)).any(|x| x == *nome)
            })
        })
    };
    let trazida = todas(&importa);
    if trazida.is_empty() { todas(&|_| true) } else { trazida }
}

/// Cada rota escrita no arquivo, com todos os métodos que ele aceita. Mesmo fôlego de
/// `cobertura::escritas`, com o GET junto.
fn rotas_do_arquivo(fonte: &str) -> Vec<(String, String, String)> {
    let mut sai = vec![];
    for resto in fonte.split(concat!(".rou", "te(")).skip(1) {
        let Some(resto) = resto.trim_start().strip_prefix('"') else { continue };
        let Some((caminho, resto)) = resto.split_once('"') else { continue };
        let resto = dentro(resto).0;
        for m in ["get", "post", "put", "patch", "delete"] {
            for (i, abre) in resto.match_indices(&format!("{m}(")) {
                if resto[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':') {
                    continue;
                }
                let quem = resto[i + abre.len()..].trim_start();
                let fim = quem.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'));
                sai.push((
                    m.to_uppercase(),
                    caminho.to_owned(),
                    quem[..fim.unwrap_or(quem.len())].to_owned(),
                ));
            }
        }
    }
    sai
}

fn fontes() -> Vec<Fonte> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut sai = vec![];
    let cargo = fs::read_to_string(raiz.join("silvea/Cargo.toml")).unwrap();
    for c in cargo.lines().filter_map(|l| l.strip_suffix(".workspace = true")) {
        let area = raiz.join("crates").join(c).join("src");
        if c != "apoio" && area.is_dir() {
            arquivos(c, &area, &mut sai);
        }
    }
    arquivos("silvea", &raiz.join("silvea/src"), &mut sai);
    // Rota montada dentro de um teste não é rota do sistema.
    for f in &mut sai {
        if let Some(i) = f.texto.find("#[cfg(test)]\nmod testes {") {
            f.texto.truncate(i);
        }
    }
    sai
}

/// As permissões que o código da rota cobra, pelo nome, seguindo as mesmas funções que [`cobra`] segue. Papel cobrado de
/// outro jeito (o da profissão, o do dono do registro) não tem nome e não entra.
fn permissoes(fontes: &[Fonte], de: &Fonte, corpo: &str, fundo: u8, sai: &mut BTreeSet<&'static str>) {
    let corpo: String =
        corpo.lines().filter(|l| !l.trim_start().starts_with("//")).flat_map(|l| [l, "\n"]).collect();
    let palavra = |c: char| c.is_alphanumeric() || c == '_';
    for p in Permissao::TODAS {
        let nome = p.nome();
        if corpo
            .match_indices(nome)
            .any(|(i, _)| !corpo[..i].ends_with(palavra) && !corpo[i + nome.len()..].starts_with(palavra))
        {
            sai.insert(nome);
        }
    }
    if fundo == 0 {
        return;
    }
    for (i, _) in corpo.match_indices('(') {
        let leva = dentro(&corpo[i + 1..]).0.split(',').any(|a| matches!(a.trim(), "&s" | "s"));
        let antes = &corpo[..i];
        let n = antes.rfind(|c: char| !(palavra(c) || c == ':')).map_or(0, |n| n + 1);
        if leva && !antes[n..].is_empty() {
            for (f, c) in acha(fontes, de, &antes[n..]) {
                permissoes(fontes, f, c, fundo - 1, sai);
            }
        }
    }
}

/// Cada rota, e se quem a atende cobra papel no código.
fn do_codigo(fontes: &[Fonte]) -> BTreeMap<(String, String), bool> {
    let mut l = BTreeMap::new();
    for f in fontes {
        for (m, c, quem) in rotas_do_arquivo(&f.texto) {
            let sim = todas_cobram(fontes, &acha(fontes, f, &quem), 3);
            // A mesma rota escrita duas vezes só vale se as duas cobram.
            l.entry((m, c)).and_modify(|x| *x &= sim).or_insert(sim);
        }
    }
    // As da API aberta nascem de uma tabela, como no documento delas.
    for r in ligacoes::aberta::escritas() {
        l.entry(r).or_insert(false);
    }
    // Servem arquivo estático, não a API: não têm muro de sessão.
    l.retain(|(_, c), _| !matches!(c.as_str(), "/pecas" | "/ligar-ia"));
    l
}

/// O caminho com um id que não existe no lugar de cada `{parte}`.
fn com_id(caminho: &str) -> String {
    let mut s = String::new();
    let mut dentro = false;
    for ch in caminho.chars() {
        match ch {
            '{' => {
                dentro = true;
                s.push_str(NINGUEM);
            }
            '}' => dentro = false,
            _ if dentro => {}
            c => s.push(c),
        }
    }
    s
}

/// `/c/...` e `/situacao` ficam fora do `/api/v1`; o resto está dentro.
fn endereco(caminho: &str) -> String {
    let raiz = caminho == "/saude"
        || caminho == "/situacao"
        || caminho == "/app.webmanifest"
        || caminho.starts_with("/c/")
        || caminho.starts_with("/marcar")
        || caminho.starts_with("/chega/")
        || caminho.starts_with("/calendario/")
        || caminho.starts_with("/mcp")
        || caminho.starts_with("/.well-known/")
        || caminho.starts_with("/oauth/");
    let caminho = com_id(caminho);
    if raiz { caminho } else { format!("/api/v1{caminho}") }
}

fn corpo(metodo: &str, caminho: &str) -> Option<Value> {
    (metodo != "GET").then(|| pedido_certo(caminho).unwrap_or_else(|| json!({ "versao": 0 })))
}

/// A casa 0 atende de tudo, com tudo ligado, para nenhuma recusa ser só de módulo desligado.
async fn tudo_ligado(b: &Banca) {
    b.atende(&[
        "medica",
        "odonto",
        "nutricao",
        "psicologia",
        "veterinaria",
        "fono",
        "reabilitacao",
        "ocupacional",
        "estetica",
    ])
    .await;
    let modulos: Vec<&str> = nucleo::modulos::MODULOS.iter().map(|m| m.id).collect();
    for tabela in ["recursos_clinica", "modulos_clinica"] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "insert into {tabela} (clinica_id, modulo, estado) select $1, m, 'ligado' from unnest($2::text[]) m \
             on conflict (clinica_id, modulo) do update set estado = 'ligado'"
        )))
        .bind(b.casas[0].id)
        .bind(&modulos)
        .execute(&b.dono)
        .await
        .unwrap();
    }
    b.app.esquece_modulos(b.casas[0].id).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn todas_as_rotas_tem_muro(dono: PgPool) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
    tudo_ligado(&b).await;
    // Uma pessoa sem papel nenhum na casa 0: tudo o que o cargo daria foi tirado.
    let sem = b.casas[0].pessoas[&Cargo::Recepcao].token.clone();
    sqlx::query("update usuarios set permissoes_menos = (1::bigint << 40) - 1 where id = $1")
        .bind(b.casas[0].pessoas[&Cargo::Recepcao].id)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, b.casas[0].pessoas[&Cargo::Recepcao].id).await;
    // Token de quem manda na casa 1, o vizinho.
    let vizinho = b.casas[1].pessoas[&Cargo::Gerencia].token.clone();

    let fontes = fontes();
    let rotas = do_codigo(&fontes);
    assert!(rotas.len() > 100, "poucas rotas lidas: {}", rotas.len());

    let mut furos = vec![];
    // Linha de rota que não existe mais não protege nada, e esconde a que entrar com o mesmo nome.
    let existe = |c: &str| rotas.keys().any(|(_, x)| x == c || (c.ends_with('/') && x.starts_with(c)));
    let listadas = PUBLICAS.iter().map(|l| l.1).chain(OUTRA_CHAVE.iter().chain(QUALQUER_SESSAO).map(|l| l.0));
    furos.extend(listadas.filter(|c| !existe(c)).map(|c| format!("está na lista e não existe: {c}")));

    // Sair encerra a sessão com que se mede: vai por último, senão as de depois só provariam que ela acabou.
    let (sair, resto): (Vec<_>, Vec<_>) = rotas.iter().partition(|((_, c), _)| c == "/sair");
    for ((metodo, caminho), cobrada) in resto.into_iter().chain(sair) {
        if caminho.starts_with("/plataforma") {
            continue; // Só respondem no endereço do painel; da clínica, o `separa` já some com elas.
        }
        let url = endereco(caminho);
        let pede = async |cookie: Option<&str>| {
            let cookie = cookie.map(|t| format!("silvea_sessao={t}"));
            let (st, _, v) =
                b.pede_cru(b.casas[0].slug, cookie.as_deref(), metodo, &url, corpo(metodo, caminho)).await;
            (st, v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
        };
        let mut furo = |que: &str, (st, codigo): &(StatusCode, String)| {
            furos.push(format!("{que}: {metodo} {caminho} -> {st} {codigo}"));
        };
        let fora = pede(None).await;
        if publica(metodo, caminho) {
            // Id inventado responde 404 sem deixar de ser pública; só 401 quer dizer que a porta fechou.
            if fora.0 == StatusCode::UNAUTHORIZED {
                furo("era pública e fechou", &fora);
            }
            continue;
        }
        let (do_lado, sem_papel) = (pede(Some(&vizinho)).await, pede(Some(&sem)).await);
        if OUTRA_CHAVE.iter().any(|(c, _)| caminho == c || (c.ends_with('/') && caminho.starts_with(c))) {
            for r in [&fora, &do_lado, &sem_papel] {
                if r.0.is_success() {
                    furo("abriu sem a chave dela", r);
                }
            }
            continue;
        }
        if fora.0 != StatusCode::UNAUTHORIZED {
            furo("sem sessão", &fora);
        }
        if do_lado.0 != StatusCode::UNAUTHORIZED {
            furo("clínica vizinha", &do_lado);
        }
        let livre = QUALQUER_SESSAO.iter().any(|(c, _)| c == caminho);
        if !livre && sem_papel.1 != "sem_acesso" && (sem_papel.0.is_success() || !cobrada) {
            furo("sem papel", &sem_papel);
        }
    }
    assert!(furos.is_empty(), "{} furos:\n{}", furos.len(), furos.join("\n"));
}

/// Que permissão abre cada rota está escrito em `permissoes-das-rotas.txt`. Trocar uma por outra no código não passa sem
/// trocar lá também, à vista de quem revisa. Para gravar o arquivo de novo: `SILVEA_GRAVA=1 cargo test --locked -p silvea a_permissao_de_cada_rota`.
#[test]
fn a_permissao_de_cada_rota_e_a_escrita() {
    let fontes = fontes();
    let mut l = BTreeMap::<String, BTreeSet<&str>>::new();
    for f in &fontes {
        for (m, c, quem) in rotas_do_arquivo(&f.texto) {
            let sai = l.entry(format!("{m} {c}")).or_default();
            for (f, corpo) in acha(&fontes, f, &quem) {
                permissoes(&fontes, f, corpo, 3, sai);
            }
        }
    }
    let agora: Vec<String> = l
        .into_iter()
        .filter(|(_, p)| !p.is_empty())
        .map(|(r, p)| format!("{r}: {}", p.into_iter().collect::<Vec<_>>().join(" ")))
        .collect();
    let onde = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/permissoes-das-rotas.txt");
    if std::env::var_os("SILVEA_GRAVA").is_some() {
        fs::write(&onde, agora.join("\n") + "\n").unwrap();
    }
    let escrito = fs::read_to_string(&onde).unwrap();
    let escrito: Vec<&str> = escrito.lines().collect();
    let sobra: Vec<&str> = escrito.iter().filter(|e| !agora.iter().any(|a| a == *e)).copied().collect();
    let falta: Vec<&String> = agora.iter().filter(|a| !escrito.contains(&a.as_str())).collect();
    assert!(
        sobra.is_empty() && falta.is_empty(),
        "a permissão destas rotas não é a escrita em permissoes-das-rotas.txt\nno arquivo: {sobra:#?}\nno código: {falta:#?}"
    );
}

/// Enquanto falta a pessoa dizer que é ela, nenhuma rota do prontuário abre, para ler nem para escrever. Quais são, quem diz
/// é a permissão escrita de cada rota: rota clínica nova entra aqui sozinha. A agenda e o cadastro seguem abertos.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn com_a_prova_pendente_o_prontuario_espera_e_o_resto_segue(dono: PgPool) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
    tudo_ligado(&b).await;
    let p = &b.casas[0].pessoas[&Cargo::Profissional];
    sqlx::query("update usuarios set permissoes_mais = (1::bigint << 35) - 1 where id = $1")
        .bind(p.id)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, p.id).await;
    let cookie = format!("silvea_sessao={}", p.token);
    let pede = async |metodo: &str, caminho: &str| {
        let (url, corpo) = (endereco(caminho), corpo(metodo, caminho));
        let pedido = b.pede_cru(b.casas[0].slug, Some(&cookie), metodo, &url, corpo);
        // O que fica aberto, contando o que muda, não termina: abriu, e não pediu nada.
        match tokio::time::timeout(Duration::from_secs(5), pedido).await {
            Ok((st, _, v)) => (st, v["erro"]["codigo"].as_str().unwrap_or_default() == "prove_que_e_voce"),
            Err(_) => (StatusCode::OK, false),
        }
    };
    let clinica: Vec<&str> = nucleo::Permissao::TODAS
        .iter()
        .filter(|x| nucleo::sessao::CLINICAS.tem(**x))
        .map(|x| x.nome())
        .collect();
    let rotas: Vec<(&str, &str, bool, bool)> = include_str!("permissoes-das-rotas.txt")
        .lines()
        .map(|l| {
            let (rota, quais) = l.split_once(": ").unwrap();
            let (metodo, caminho) = rota.split_once(' ').unwrap();
            let do_prontuario = |x: &str| clinica.contains(&x);
            (metodo, caminho, quais.split(' ').all(do_prontuario), quais.split(' ').any(do_prontuario))
        })
        .collect();
    assert!(rotas.iter().filter(|r| r.2).count() > 150, "poucas rotas do prontuário");

    for (metodo, caminho, so, _) in rotas.iter().filter(|r| r.0 == "GET") {
        assert!(!pede(metodo, caminho).await.1, "sem nada pendente, {caminho} ({so}) pediu a prova");
    }
    sqlx::query("insert into provas_pendentes (clinica_id, usuario_id, dada_por) values ($1, $2, $3)")
        .bind(b.casas[0].id)
        .bind(p.id)
        .bind(b.casas[0].pessoas[&Cargo::Gerencia].id)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, p.id).await;
    let (mut furos, mut pediram) = (vec![], 0);
    for (metodo, caminho, so, alguma) in rotas {
        // O que não é do prontuário só se lê: gravar com tudo liberado mudaria a casa no meio da conta.
        if !so && (alguma || metodo != "GET") {
            continue;
        }
        let (st, pediu) = pede(metodo, caminho).await;
        pediram += usize::from(pediu);
        // Corpo incompleto e endereço torto se recusam antes de olhar quem pede: ali basta que não abra.
        if pediu && !so || so && (st.is_success() || st.is_server_error()) {
            furos.push(format!("{metodo} {caminho} -> {st}"));
        }
    }
    assert!(pediram > 100, "só {pediram} rotas pediram a prova");
    assert!(furos.is_empty(), "{} furos:\n{}", furos.len(), furos.join("\n"));
}

/// Quem não cuida da equipe não lê, nem pela volta, o que mudou na ficha de quem atende.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_volta_da_ficha_de_quem_atende_e_de_quem_cuida_da_equipe(dono: PgPool) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
    let c = &b.casas[0];
    let rota = format!("/api/v1/profissionais/{}/ficha", c.profissional);
    let muda = json!({ "versao": 0, "telefone": "11987654321" });
    assert_eq!(b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(muda)).await.0, StatusCode::OK);
    let volta = format!("/api/v1/passos/{}/desfazer", b.passo(0).await);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", &volta, None).await.0, StatusCode::OK);
    for quem in [Cargo::Recepcao, Cargo::Financeiro] {
        let (st, v) = b.pede(0, quem, "GET", &volta, None).await;
        assert!(st.is_client_error() && !v.to_string().contains("Ficha"), "{quem:?}: {v}");
    }
}

/// Chave de fora leva a clínica junto: senão um id da vizinha, aceito no corpo de um pedido, ficaria gravado na nossa linha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn nenhuma_ligacao_entre_tabelas_atravessa_a_clinica(dono: PgPool) {
    let soltas: Vec<String> = sqlx::query_scalar(
        "with da_clinica as (select attrelid as tabela, attnum as n from pg_attribute a join pg_class c on c.oid = a.attrelid \
             where attname = 'clinica_id' and relkind in ('r', 'p') and relnamespace = 'public'::regnamespace) \
         select k.conrelid::regclass || ' (' || k.conname || ')' from pg_constraint k \
         join da_clinica a on a.tabela = k.conrelid join da_clinica b on b.tabela = k.confrelid \
         where k.contype = 'f' and not exists (select from unnest(k.conkey, k.confkey) x(daqui, de_la) where x.daqui = a.n and x.de_la = b.n) \
         order by 1",
    )
    .fetch_all(&dono)
    .await
    .unwrap();
    assert!(soltas.is_empty(), "ligação sem a clínica: {soltas:#?}");
}

const VIZINHA: &str = "md5('lumiar')::uuid";

/// A clínica de exemplo inteira ao lado da nossa, e o token de quem pode tudo na nossa.
async fn com_a_vizinha(dono: PgPool) -> (Banca, String) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
    b.atende(&[
        "medica",
        "odonto",
        "nutricao",
        "psicologia",
        "veterinaria",
        "fono",
        "reabilitacao",
        "ocupacional",
        "estetica",
    ])
    .await;
    let p = &b.casas[0].pessoas[&Cargo::Profissional];
    for sql in [
        "update clinicas set slug = 'ex-' || slug".to_owned(),
        include_str!("../../../banco/exemplo.sql").to_owned(),
        format!(
            "update usuarios set permissoes_mais = (1::bigint << 35) - 1 where id = '{}'; \
             insert into recursos_clinica (clinica_id, modulo, estado) select '{1}', unnest(array['{2}']), 'ligado' \
               on conflict (clinica_id, modulo) do update set estado = 'ligado'; \
             insert into modulos_clinica (clinica_id, modulo, estado) select '{1}', unnest(array['{2}']), 'ligado' \
               on conflict (clinica_id, modulo) do update set estado = 'ligado'",
            p.id,
            b.casas[0].id,
            nucleo::modulos::MODULOS.iter().map(|m| m.id).collect::<Vec<_>>().join("','")
        ),
    ] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&b.dono).await.unwrap();
    }
    b.app.esquece_modulos(b.casas[0].id).await;
    b.app.esquece_pessoa(b.casas[0].id, p.id).await;
    let token = p.token.clone();
    (b, token)
}

/// O que a vizinha tem, tabela por tabela. Um pedido nosso que mudasse ou acrescentasse algo lá mudaria a conta.
async fn retrato(b: &Banca) -> BTreeMap<String, String> {
    let tabelas: Vec<String> = sqlx::query_scalar(
        "select c.relname::text from pg_class c join pg_attribute a on a.attrelid = c.oid and a.attname = 'clinica_id' \
         where c.relkind = 'r' and c.relnamespace = 'public'::regnamespace order by 1",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let mut l = BTreeMap::new();
    for t in tabelas {
        let sql = format!(
            "select md5(coalesce(string_agg(x::text, '' order by x::text), '')) from {t} x where clinica_id = {VIZINHA}"
        );
        l.insert(t, sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&b.dono).await.unwrap());
    }
    l
}

/// Sessão nossa, com tudo liberado, e no caminho um id que existe de verdade na vizinha: a resposta tem de ser a mesma de
/// um id que não é de ninguém. Diferença, mesmo entre duas recusas, já conta que o registro existe.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn id_da_vizinha_no_caminho_e_como_id_de_ninguem(dono: PgPool) {
    let (b, token) = com_a_vizinha(dono).await;
    let antes = retrato(&b).await;
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    for t in antes.keys() {
        let sql =
            format!("select (select to_jsonb(x) ->> 'id' from {t} x where clinica_id = {VIZINHA} limit 1)");
        let id: Option<String> =
            sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&b.dono).await.unwrap();
        ids.extend(id.filter(|i| i.len() == 36).map(|i| (t.clone(), i)));
    }
    assert!(ids.len() > 30, "a vizinha tem pouca coisa: {}", ids.len());

    let fontes = fontes();
    let mut palavras: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in &fontes {
        palavras
            .entry(&f.area)
            .or_default()
            .extend(f.texto.split(|c: char| !(c.is_alphanumeric() || c == '_')));
    }
    let cookie = format!("silvea_sessao={token}");
    let (mut furos, mut medidas) = (vec![], 0);
    for f in &fontes {
        for (metodo, caminho, _) in rotas_do_arquivo(&f.texto) {
            let fora = OUTRA_CHAVE
                .iter()
                .any(|(c, _)| caminho == *c || (c.ends_with('/') && caminho.starts_with(c)));
            if !caminho.contains('{')
                || fora
                || publica(&metodo, &caminho)
                || caminho.starts_with("/plataforma")
            {
                continue;
            }
            let url = endereco(&caminho);
            let pede = async |url: &str| {
                let (st, _, v) =
                    b.pede_cru("ex-lumiar", Some(&cookie), &metodo, url, corpo(&metodo, &caminho)).await;
                (st, v)
            };
            let ninguem = pede(&url).await;
            let ninguem_diz = ninguem.1.to_string();
            for (tabela, id) in ids.iter().filter(|(t, _)| palavras[f.area.as_str()].contains(t.as_str())) {
                medidas += 1;
                let dela = pede(&url.replace(NINGUEM, id)).await;
                let iguais = dela.0 == ninguem.0 && dela.1.to_string().replace(id, NINGUEM) == ninguem_diz;
                if !iguais {
                    furos.push(format!(
                        "{metodo} {caminho} com id de {tabela}: {} {} e não {} {}",
                        dela.0, dela.1, ninguem.0, ninguem.1
                    ));
                }
            }
        }
    }
    assert!(medidas > 1000, "poucas medidas: {medidas}");
    assert!(furos.is_empty(), "{} furos:\n{}", furos.len(), furos.join("\n"));
    assert_eq!(antes, retrato(&b).await, "nada da vizinha muda");
}

/// O mesmo no corpo: cada pedido passa inteiro com os nossos ids, e cai com um só trocado pelo da vizinha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn id_da_vizinha_no_corpo_nao_entra(dono: PgPool) {
    let (b, token) = com_a_vizinha(dono).await;
    let c = &b.casas[0];
    let tipo = nucleo::novo_id();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem) values ('{0}', '{tipo}', 'Consulta', 30, 1); \
         insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select '{0}', d, 0, 1439 from generate_series(0, 6) d; \
         insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) select '{0}', gen_random_uuid(), '{1}', d, 0, 1439 from generate_series(0, 6) d",
        c.id, c.profissional
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let antes = retrato(&b).await;
    let cookie = format!("silvea_sessao={token}");
    let dela = async |quem: &str| -> String {
        let sql = format!("select id::text from {quem} where clinica_id = {VIZINHA} order by id limit 1");
        sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&b.dono).await.unwrap()
    };
    let quando = (time::OffsetDateTime::now_utc() + time::Duration::days(3)).date();
    let casos = [
        (
            "/agenda/espera",
            json!({ "paciente_id": c.paciente, "tipo_id": tipo }),
            vec!["paciente_id", "tipo_id"],
        ),
        (
            "/agenda/compromissos",
            json!({ "paciente_id": c.paciente, "profissional_id": c.profissional, "tipo_id": tipo, "sala_id": c.sala, "inicio": format!("{quando}T14:00:00Z") }),
            vec!["paciente_id", "profissional_id", "tipo_id", "sala_id"],
        ),
        ("/atendimentos", json!({ "paciente_id": c.paciente }), vec!["paciente_id"]),
        ("/receitas", json!({ "paciente_id": c.paciente, "itens": [] }), vec!["paciente_id"]),
        (
            "/tarefas",
            json!({ "texto": "Avise quando chegar.", "paciente_id": c.paciente }),
            vec!["paciente_id"],
        ),
        ("/profissionais", json!({ "nome": "Dra. Nova", "sala_id": c.sala }), vec!["sala_id"]),
        (
            "/ligacoes/calendarios",
            json!({ "profissional_id": c.profissional, "mostra": "ocupado" }),
            vec!["profissional_id"],
        ),
    ];
    let mut furos = vec![];
    for (rota, certo, campos) in casos {
        let pede = async |mut corpo: Value| {
            corpo["id"] = json!(nucleo::novo_id());
            let (st, _, v) =
                b.pede_cru("ex-lumiar", Some(&cookie), "POST", &format!("/api/v1{rota}"), Some(corpo)).await;
            (st, v)
        };
        for campo in campos {
            let mut com = certo.clone();
            com[campo] = json!(
                dela(match campo {
                    "paciente_id" => "pacientes",
                    "profissional_id" => "profissionais",
                    "tipo_id" => "tipos_atendimento",
                    _ => "salas",
                })
                .await
            );
            let (st, v) = pede(com).await;
            if !st.is_client_error() {
                furos.push(format!("POST {rota} com {campo} da vizinha: {st} {v}"));
            }
        }
        // Por último: o que se marca aqui ocuparia a hora dos pedidos de cima.
        let (st, v) = pede(certo).await;
        if !st.is_success() {
            furos.push(format!("{rota} nem com os nossos ids: {st} {v}"));
        }
    }
    assert!(furos.is_empty(), "{}", furos.join("\n"));
    assert_eq!(antes, retrato(&b).await, "nada da vizinha muda");
}

/// Quem saiu não entra por porta nenhuma: nem pela sessão, nem pela chave que criou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chave_de_quem_saiu_nao_abre(dono: PgPool) {
    let (b, token) = com_a_vizinha(dono).await;
    let quem = b.casas[0].pessoas[&Cargo::Profissional].id;
    let chave = format!("{}{}", "slc_", "a".repeat(64));
    sqlx::query(
        "insert into ligacoes_chaves (clinica_id, id, nome, resumo, comeco, alcance, criada_por, expira_em) \
         values ($1, $2, 'Site', $3, 'slc_aaa', '{agenda.ler}', $4, now() + interval '9 days')",
    )
    .bind(b.casas[0].id)
    .bind(nucleo::novo_id())
    .bind(nucleo::sessao::resume(&chave).as_slice())
    .bind(quem)
    .execute(&b.dono)
    .await
    .unwrap();
    let pela_chave = async || {
        let p = axum::http::Request::get("/api/v1/aberta")
            .header("host", "ex-lumiar.localhost:8081")
            .header("authorization", format!("Bearer {chave}"))
            .body(axum::body::Body::empty())
            .unwrap();
        b.manda(p).await.0
    };
    let cookie = format!("silvea_sessao={token}");
    let pela_sessao = async || b.pede_cru("ex-lumiar", Some(&cookie), "GET", "/api/v1/eu", None).await.0;
    assert_eq!((pela_chave().await, pela_sessao().await), (StatusCode::OK, StatusCode::OK));
    sqlx::query("update usuarios set ativo = false where id = $1").bind(quem).execute(&b.dono).await.unwrap();
    b.app.esquece_pessoa(b.casas[0].id, quem).await;
    assert_eq!(
        (pela_chave().await, pela_sessao().await),
        (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED)
    );
}

#[test]
fn com_id_troca_as_partes() {
    assert_eq!(com_id("/pacientes/{id}/vacinas/{v}"), format!("/pacientes/{NINGUEM}/vacinas/{NINGUEM}"));
    assert_eq!(com_id("/eu"), "/eu");
}
