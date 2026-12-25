//! O programa: `ponte` no terminal, no serviço do sistema ou com dois toques.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use ponte::ponte::{Opcoes, Ponte};
use ponte::{VERSAO, lugar, servico, tela};
use serde_json::Value;

const AJUDA: &str = "\
A Ponte liga os aparelhos do consultório à Silvea.

  ponte                              liga aqui mesmo e abre a tela
  ponte rodar                        liga aqui mesmo, sem abrir a tela
  ponte parear ENDERECO CODIGO       ponte parear lumiar.silvea.app ABCD2345
  ponte status                       como está agora
  ponte testar                       confere tudo e diz o que está errado
  ponte pasta                        as pastas que a Silvea pediu para olhar
  ponte pasta permitir CAMINHO       deixa a Ponte ler esta pasta
  ponte pasta negar CAMINHO
  ponte recusados                    manda de novo o que a Silvea recusou
  ponte reenviar AAAA-MM-DD          manda de novo o que foi enviado neste dia
  ponte instalar [--mostrar]         liga junto com o computador
  ponte desinstalar

Opções: --dados PASTA, --tela PORTA (0 escolhe uma livre)";

struct Pedido {
    dados: PathBuf,
    tela: u16,
    opcoes: Opcoes,
    mostrar: bool,
    resto: Vec<String>,
}

fn diz(t: impl AsRef<str>) {
    // Terminal fechado no meio não é erro da Ponte.
    let _ = writeln!(io::stdout(), "{}", t.as_ref());
}

fn le(args: impl Iterator<Item = String>) -> Result<Pedido, String> {
    let mut p = Pedido {
        dados: lugar::padrao(),
        tela: tela::PORTA,
        opcoes: Opcoes::default(),
        mostrar: false,
        resto: vec![],
    };
    let mut args = args;
    while let Some(a) = args.next() {
        let mut valor = || args.next().ok_or(format!("Falta o valor de {a}."));
        let milis = |v: String| v.parse().map(Duration::from_millis).map_err(|_| "Número errado.".to_owned());
        match a.as_str() {
            "--dados" => p.dados = valor()?.into(),
            "--tela" => p.tela = valor()?.parse().map_err(|_| "A porta é um número.")?,
            "--mostrar" => p.mostrar = true,
            // Só para os testes, que não podem esperar meio minuto.
            "--batida-ms" => p.opcoes.batida = milis(valor()?)?,
            "--pastas-ms" => p.opcoes.pastas = milis(valor()?)?,
            "-h" | "--help" | "--ajuda" => p.resto.insert(0, "ajuda".into()),
            "-V" | "--version" | "--versao" => p.resto.insert(0, "versao".into()),
            _ if a.starts_with("--") => return Err(format!("Não conheço {a}. Veja: ponte ajuda")),
            _ => p.resto.push(a),
        }
    }
    Ok(p)
}

fn main() -> ExitCode {
    match le(std::env::args().skip(1)).and_then(|p| faz(&p)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(t) => {
            let _ = writeln!(io::stderr(), "{t}");
            ExitCode::FAILURE
        }
    }
}

fn faz(p: &Pedido) -> Result<(), String> {
    let r: Vec<&str> = p.resto.iter().map(String::as_str).collect();
    match r.as_slice() {
        [] => abre_ou_liga(p),
        ["rodar"] => roda(p, false),
        ["servico"] => servico::atende(&p.dados, p.tela),
        ["parear", endereco, codigo @ ..] if !codigo.is_empty() => parear(p, endereco, &codigo.concat()),
        ["status"] => status(p),
        ["testar"] => testar(p),
        ["pasta"] => pastas(p),
        ["pasta", "permitir", caminho] => permite(p, caminho, true),
        ["pasta", "negar", caminho] => permite(p, caminho, false),
        ["recusados"] => {
            let r = pede(p, "POST", "/recusados", Some(&Value::Null))?;
            diz(format!("Voltaram para a fila: {}.", r["voltaram"]));
            Ok(())
        }
        ["reenviar", dia] => reenviar(p, dia),
        ["instalar"] if p.mostrar => {
            diz(servico::mostra(&p.dados)?);
            Ok(())
        }
        ["instalar"] => servico::instala(&p.dados).map(diz),
        ["desinstalar"] => servico::desinstala().map(diz),
        ["versao"] => {
            diz(format!("Ponte {VERSAO}"));
            Ok(())
        }
        ["ajuda", ..] => {
            diz(AJUDA);
            Ok(())
        }
        _ => Err(format!("Não entendi. Comandos:\n\n{AJUDA}")),
    }
}

fn abre(p: &Pedido) -> Result<Option<Arc<Ponte>>, String> {
    Ponte::abre(&p.dados, p.opcoes.clone()).map_err(|e| {
        let dica = if e.kind() == io::ErrorKind::PermissionDenied {
            " Abra o terminal como administrador, ou escolha outra pasta com --dados."
        } else {
            ""
        };
        format!("A pasta da Ponte não abriu ({}): {e}.{dica}", p.dados.display())
    })
}

fn roda(p: &Pedido, mostra: bool) -> Result<(), String> {
    let Some(ponte) = abre(p)? else {
        return Err("Já há uma Ponte ligada neste computador. Veja: ponte status".into());
    };
    ponte.liga().map_err(|e| e.to_string())?;
    match tela::liga(&ponte, p.tela) {
        Ok(porta) => {
            diz(format!("Ponte ligada. A tela está em http://127.0.0.1:{porta}"));
            if mostra {
                navegador(porta);
            }
        }
        // Sem tela, o trabalho continua.
        Err(e) => diz(format!("Ponte ligada, mas a tela não abriu na porta {}: {e}", p.tela)),
    }
    loop {
        std::thread::park();
    }
}

/// Dois toques no programa: se o serviço já cuida de tudo, só abre a tela.
fn abre_ou_liga(p: &Pedido) -> Result<(), String> {
    if pede(p, "GET", "/estado", None).is_ok() {
        navegador(porta_da_tela(p));
        return Ok(());
    }
    roda(p, true)
}

fn navegador(porta: u16) {
    let url = format!("http://127.0.0.1:{porta}");
    let (programa, args): (&str, Vec<&str>) = if cfg!(windows) {
        ("rundll32", vec!["url.dll,FileProtocolHandler", &url])
    } else if cfg!(target_os = "macos") {
        ("open", vec![&url])
    } else {
        ("xdg-open", vec![&url])
    };
    let _ = std::process::Command::new(programa).args(args).spawn();
}

fn porta_da_tela(p: &Pedido) -> u16 {
    lugar::le_json(&p.dados.join("tela.json")).unwrap_or(p.tela)
}

/// Fala com a Ponte que está ligada, pela tela dela.
fn pede(p: &Pedido, metodo: &str, caminho: &str, corpo: Option<&Value>) -> Result<Value, String> {
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .proxy(None)
        .timeout_connect(Some(Duration::from_secs(3)))
        .timeout_recv_response(Some(Duration::from_secs(150)))
        .build()
        .into();
    let url = format!("http://127.0.0.1:{}{caminho}", porta_da_tela(p));
    let r = match (metodo, corpo) {
        ("POST", c) => agente.post(url).header("x-ponte", "1").send_json(c.unwrap_or(&Value::Null)),
        _ => agente.get(url).call(),
    };
    let mut r = r.map_err(
        |_| "A Ponte não está ligada neste computador. Para ligar: ponte instalar, ou ponte rodar.",
    )?;
    let certo = r.status().is_success();
    let v: Value = r.body_mut().read_json().map_err(|_| "A Ponte respondeu algo que não entendi.")?;
    if certo {
        return Ok(v);
    }
    Err(v["erro"]["mensagem"].as_str().unwrap_or("A Ponte recusou o pedido.").to_owned())
}

fn parear(p: &Pedido, endereco: &str, codigo: &str) -> Result<(), String> {
    // Com o serviço no ar, é ele quem pareia. Parado, grava direto na pasta.
    let clinica = match pede(p, "GET", "/estado", None) {
        Ok(e) if e["pareado"].is_null() || e["chave_vencida"] == true => {
            let c = serde_json::json!({ "endereco": endereco, "codigo": codigo });
            pede(p, "POST", "/parear", Some(&c))?["clinica"].as_str().unwrap_or_default().to_owned()
        }
        Ok(e) => {
            return Err(format!(
                "Esta Ponte já está pareada com {}. Para trocar, pare o serviço e rode este comando de novo.",
                e["pareado"]["clinica"].as_str().unwrap_or("uma clínica")
            ));
        }
        Err(_) => {
            let Some(ponte) = abre(p)? else {
                return Err("A Ponte está ligada, mas a tela dela não responde.".into());
            };
            ponte.pareia(endereco, codigo)?
        }
    };
    diz(format!("Pronto. Esta Ponte agora é da clínica {clinica}."));
    Ok(())
}

fn status(p: &Pedido) -> Result<(), String> {
    let e = pede(p, "GET", "/estado", None)?;
    let t = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    if e["pareado"].is_null() {
        diz("Ligada, mas ainda sem clínica. Pareie: ponte parear ENDERECO CODIGO");
        return Ok(());
    }
    diz(format!("Clínica    {} ({})", t(&e["pareado"]["clinica"]), t(&e["pareado"]["endereco"])));
    let silvea =
        if e["ligada"] == true { "ligada".into() } else { format!("sem contato. {}", t(&e["erro"])) };
    diz(format!("Silvea     {silvea}"));
    if let Some(x) = e["escuta"].as_object() {
        diz(format!("Destino    nome {}, endereço {}, porta {}", t(&x["ae"]), t(&x["ip"]), x["porta"]));
    }
    if let Some(x) = e["escuta_erro"].as_str() {
        diz(format!("           {x}"));
    }
    let f = &e["fila"];
    diz(format!(
        "Fila       {} esperando, {} recusados, {} enviados desde que ligou",
        f["esperando"], f["recusados"], e["enviados"]
    ));
    match e["lista"]["quantos"].as_u64() {
        Some(n) => diz(format!("Lista      {n} hoje, conferida em {}", hora(&e["lista"]["conferida_em"]))),
        None => diz("Lista      ainda não veio"),
    }
    for a in e["aparelhos"].as_array().into_iter().flatten() {
        let nome = if a["nome"] == "" { t(&a["ae"]) } else { t(&a["nome"]) };
        let como = match a["situacao"].as_str() {
            Some("aceito") => format!("visto em {}, {} imagens", hora(&a["visto_em"]), a["recebidos"]),
            Some("nunca_visto") => "ainda não procurou a Ponte".into(),
            _ => "quer entrar: aceite na Silvea".into(),
        };
        diz(format!("Aparelho   {nome} {}: {como}. {}", t(&a["ip"]), t(&a["erro"])));
    }
    for x in e["pacs"].as_array().into_iter().flatten() {
        diz(format!("PACS       {}: {} esperando. {}", t(&x["nome"]), x["esperando"], t(&x["erro"])));
    }
    Ok(())
}

fn hora(v: &Value) -> String {
    let d = v.as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
    d.map_or_else(|| "nunca".into(), |d| d.with_timezone(&chrono::Local).format("%d/%m %H:%M").to_string())
}

fn testar(p: &Pedido) -> Result<(), String> {
    let r = pede(p, "POST", "/testar", None)?;
    let mut torto = 0;
    for x in r.as_array().into_iter().flatten() {
        let certo = x["certo"] == true;
        torto += usize::from(!certo);
        let marca = if certo { "certo " } else { "VEJA  " };
        diz(format!(
            "{marca} {}: {}",
            x["nome"].as_str().unwrap_or_default(),
            x["texto"].as_str().unwrap_or_default()
        ));
    }
    if torto > 0 { Err(format!("\n{torto} para conferir.")) } else { Ok(()) }
}

fn pastas(p: &Pedido) -> Result<(), String> {
    let e = pede(p, "GET", "/estado", None)?;
    let v = e["pastas"].as_array().cloned().unwrap_or_default();
    if v.is_empty() {
        diz("A Silvea não pediu nenhuma pasta. Cadastre lá, em Ligar aparelhos.");
    }
    for x in v {
        let como = if x["permitida"] == true { "permitida" } else { "espera você permitir" };
        diz(format!(
            "{}: {como}. {}",
            x["caminho"].as_str().unwrap_or_default(),
            x["erro"].as_str().unwrap_or_default()
        ));
    }
    Ok(())
}

fn permite(p: &Pedido, caminho: &str, sim: bool) -> Result<(), String> {
    let e = pede(p, "GET", "/estado", None)?;
    let id = e["pastas"]
        .as_array()
        .and_then(|v| v.iter().find(|x| x["caminho"] == caminho))
        .map(|x| x["id"].clone());
    let Some(id) = id else {
        return Err("A Silvea não pediu esta pasta. Veja o caminho exato em: ponte pasta".into());
    };
    pede(p, "POST", "/pasta", Some(&serde_json::json!({ "id": id, "permitir": sim })))?;
    diz(if sim { "Permitida. A Ponte já está olhando." } else { "A Ponte não olha mais esta pasta." });
    Ok(())
}

/// Precisa da pasta de dados só para ela, então o serviço tem de estar parado.
fn reenviar(p: &Pedido, dia: &str) -> Result<(), String> {
    let dia = dia.parse().map_err(|_| "Escreva o dia assim: 2026-12-21")?;
    if !Path::new(&p.dados).exists() {
        return Err("A Ponte nunca foi ligada neste computador.".into());
    }
    let Some(ponte) = abre(p)? else { return Err("Pare o serviço da Ponte antes, e ligue depois.".into()) };
    let pacs: Vec<String> =
        ponte.config().map(|c| c.pacs.into_iter().map(|x| x.id).collect()).unwrap_or_default();
    let n = ponte.fila.reenvia(dia, &pacs).map_err(|e| e.to_string())?;
    diz(if n == 0 {
        "Nada guardado deste dia. A Ponte só guarda pelo tempo que a clínica escolheu.".to_owned()
    } else {
        format!("{n} de volta à fila. Eles saem quando a Ponte ligar.")
    });
    Ok(())
}
