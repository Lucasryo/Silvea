//! Ligar junto com o computador: Windows (serviço), macOS (launchd) e Linux (systemd). Cada um roda com a conta mais
//! fraca que ainda faz o trabalho, e só enxerga a própria pasta.

use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;

#[cfg(windows)]
mod windows;

/// O nome do serviço em todo lugar.
pub const NOME: &str = "silvea-ponte";

#[cfg(windows)]
pub use windows::{atende, desinstala, instala, mostra};

/// O serviço do Linux: conta própria criada na hora, disco do sistema só para leitura, sem outros poderes.
pub fn systemd(programa: &Path, dados: &Path) -> String {
    let padrao = Path::new("/var/lib/silvea-ponte");
    let pasta = if dados == padrao { String::new() } else { format!("ReadWritePaths={}\n", dados.display()) };
    format!(
        "[Unit]
Description=Silvea Ponte: liga os aparelhos do consultório à Silvea
Wants=network-online.target
After=network-online.target

[Service]
ExecStart={programa} --dados {dados} rodar
Restart=always
RestartSec=5
DynamicUser=yes
StateDirectory=silvea-ponte
StateDirectoryMode=0700
{pasta}UMask=0077
# Porta 104, a clássica do DICOM, só abre com este poder. É o único.
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=read-only
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
SystemCallArchitectures=native

[Install]
WantedBy=multi-user.target
",
        programa = programa.display(),
        dados = dados.display(),
    )
}

/// O serviço do macOS. `usuario` é quem instalou: o macOS não cria conta de serviço sozinho.
pub fn launchd(programa: &Path, dados: &Path, usuario: &str) -> String {
    let x = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{ETIQUETA}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>--dados</string>
    <string>{}</string>
    <string>rodar</string>
  </array>
  <key>UserName</key><string>{}</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>ThrottleInterval</key><integer>5</integer>
  <key>Umask</key><integer>63</integer>
</dict>
</plist>
"#,
        x(&programa.display().to_string()),
        x(&dados.display().to_string()),
        x(usuario),
    )
}

/// O nome que o launchd conhece.
pub const ETIQUETA: &str = "br.com.silvea.ponte";

#[cfg(not(windows))]
fn arquivos(dados: &Path) -> Result<(PathBuf, PathBuf, String), String> {
    if cfg!(target_os = "macos") {
        let quem =
            std::env::var("SUDO_USER").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "root".into());
        let programa = PathBuf::from("/usr/local/bin/ponte");
        let onde = PathBuf::from(format!("/Library/LaunchDaemons/{ETIQUETA}.plist"));
        let t = launchd(&programa, dados, &quem);
        return Ok((programa, onde, t));
    }
    if cfg!(target_os = "linux") {
        let programa = PathBuf::from("/usr/local/bin/ponte");
        let t = systemd(&programa, dados);
        return Ok((programa, PathBuf::from(format!("/etc/systemd/system/{NOME}.service")), t));
    }
    Err("Neste sistema a Ponte só roda no terminal: ponte rodar".into())
}

/// O que `instalar` escreveria, sem escrever.
#[cfg(not(windows))]
pub fn mostra(dados: &Path) -> Result<String, String> {
    let (programa, onde, texto) = arquivos(dados)?;
    Ok(format!("# Programa em {}\n# Serviço em {}\n\n{texto}", programa.display(), onde.display()))
}

#[cfg(not(windows))]
fn roda(programa: &str, args: &[&str]) -> Result<(), String> {
    let r = Command::new(programa).args(args).output().map_err(|e| format!("{programa} não rodou: {e}"))?;
    if r.status.success() {
        return Ok(());
    }
    Err(format!("{programa} {} não deu certo: {}", args.join(" "), String::from_utf8_lossy(&r.stderr).trim()))
}

#[cfg(not(windows))]
pub fn instala(dados: &Path) -> Result<String, String> {
    let (programa, onde, texto) = arquivos(dados)?;
    let admin = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Instalar pede administrador: rode com sudo.".to_owned(),
        _ => e.to_string(),
    };
    let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    if eu != programa {
        // Ao lado e troca de nome: o programa que está rodando não se escreve por cima.
        let novo = programa.with_extension("novo");
        std::fs::create_dir_all("/usr/local/bin").map_err(admin)?;
        std::fs::copy(&eu, &novo).map_err(admin)?;
        std::fs::rename(&novo, &programa).map_err(admin)?;
    }
    std::fs::write(&onde, texto).map_err(admin)?;
    if cfg!(target_os = "macos") {
        crate::lugar::cria_pasta(dados).map_err(admin)?;
        if let Ok(quem) = std::env::var("SUDO_USER") {
            roda("chown", &["-R", &quem, &dados.display().to_string()])?;
        }
        // Se já estava, tira antes. Não estar não é erro.
        let _ = roda("launchctl", &["bootout", &format!("system/{ETIQUETA}")]);
        roda("launchctl", &["bootstrap", "system", &onde.display().to_string()])?;
    } else {
        roda("systemctl", &["daemon-reload"])?;
        roda("systemctl", &["enable", NOME])?;
        roda("systemctl", &["restart", NOME])?;
    }
    Ok(instalada())
}

#[cfg(not(windows))]
pub fn desinstala() -> Result<String, String> {
    let (programa, onde, _) = arquivos(&crate::lugar::padrao())?;
    if cfg!(target_os = "macos") {
        let _ = roda("launchctl", &["bootout", &format!("system/{ETIQUETA}")]);
    } else {
        let _ = roda("systemctl", &["disable", "--now", NOME]);
    }
    for p in [&onde, &programa] {
        crate::lugar::apaga(p).map_err(|e| format!("{}: {e}. Rode com sudo.", p.display()))?;
    }
    Ok(saiu())
}

fn instalada() -> String {
    format!(
        "Pronto. A Ponte liga junto com o computador. A tela dela é http://127.0.0.1:{}",
        crate::tela::PORTA
    )
}

/// O que está na fila é de paciente: quem apaga é a pessoa, sabendo.
fn saiu() -> String {
    format!(
        "A Ponte não liga mais com o computador. O que ela guardou continua em {}. Confira se a fila está vazia antes de apagar.",
        crate::lugar::padrao().display()
    )
}

#[cfg(not(windows))]
pub fn atende(_: &Path, _: u16) -> Result<(), String> {
    Err("Este comando é só do Windows. Aqui o serviço usa: ponte rodar".into())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arquivos_do_servico() {
        let s = systemd(Path::new("/usr/local/bin/ponte"), Path::new("/var/lib/silvea-ponte"));
        assert!(s.contains("ExecStart=/usr/local/bin/ponte --dados /var/lib/silvea-ponte rodar\n"));
        assert!(!s.contains("ReadWritePaths"));
        let l = launchd(Path::new("/usr/local/bin/ponte"), Path::new("/Library/A & B"), "maria");
        assert!(l.contains("<string>/Library/A &amp; B</string>") && l.contains("<string>maria</string>"));
    }
}
