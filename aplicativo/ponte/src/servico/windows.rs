//! O serviço do Windows. Roda na conta virtual `NT SERVICE\SilveaPonte`, que não é administradora e não tem senha.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept,
    ServiceErrorControl, ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod, ServiceInfo,
    ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

use crate::ponte::{Opcoes, Ponte};
use crate::{lugar, tela};

const SERVICO: &str = "SilveaPonte";
const TITULO: &str = "Silvea Ponte";
const CONTA: &str = "NT SERVICE\\SilveaPonte";

define_windows_service!(entrada, principal);

fn programa() -> PathBuf {
    let base =
        std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from("C:\\Program Files"), PathBuf::from);
    base.join("Silvea Ponte").join("ponte.exe")
}

/// Só o gerente de serviços chama isto.
pub fn atende(_: &Path, _: u16) -> Result<(), String> {
    service_dispatcher::start(SERVICO, entrada).map_err(|_| {
        "Este comando é do Windows. Para ligar a Ponte aqui: ponte rodar. Para sempre: ponte instalar".into()
    })
}

fn principal(_: Vec<OsString>) {
    let (fim, espera) = mpsc::channel();
    let ouve = move |c| match c {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = fim.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let Ok(avisa) = service_control_handler::register(SERVICO, ouve) else { return };
    let estado = |s: ServiceState, saida: u32| {
        let _ = avisa.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: s,
            controls_accepted: if s == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(saida),
            checkpoint: 0,
            wait_hint: Duration::from_secs(10),
            process_id: None,
        });
    };
    estado(ServiceState::StartPending, 0);
    let Ok(Some(p)) = Ponte::abre(&lugar::padrao(), Opcoes::default()) else {
        estado(ServiceState::Stopped, 1);
        return;
    };
    if let Err(e) = p.liga() {
        p.registro.avisa(format!("Não ligou: {e}"));
        estado(ServiceState::Stopped, 1);
        return;
    }
    if let Err(e) = tela::liga(&p, tela::PORTA) {
        p.registro.avisa(format!("A tela local não abriu: {e}"));
    }
    estado(ServiceState::Running, 0);
    let _ = espera.recv();
    // A fila está no disco: parar é só parar.
    p.para();
    p.registro.diz("Ponte desligada pelo Windows.");
    estado(ServiceState::Stopped, 0);
}

/// Os comandos do Windows que fecham a pasta e abrem a porta, na ordem.
fn comandos(dados: &Path, exe: &Path) -> Vec<(&'static str, Vec<String>)> {
    let t = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let (dados, exe) = (dados.display().to_string(), exe.display().to_string());
    vec![
        // Só o sistema, os administradores e o serviço leem a pasta. Números no lugar dos nomes: valem em qualquer língua.
        (
            "icacls",
            t(&[
                &dados,
                "/inheritance:r",
                "/grant:r",
                "*S-1-5-18:(OI)(CI)F",
                "*S-1-5-32-544:(OI)(CI)F",
                &format!("{CONTA}:(OI)(CI)M"),
            ]),
        ),
        ("netsh", t(&["advfirewall", "firewall", "delete", "rule", &format!("name={TITULO}")])),
        // Só a rede local, e nunca em rede pública.
        (
            "netsh",
            t(&[
                "advfirewall",
                "firewall",
                "add",
                "rule",
                &format!("name={TITULO}"),
                "dir=in",
                "action=allow",
                &format!("program={exe}"),
                "protocol=TCP",
                "remoteip=localsubnet",
                "profile=private,domain",
            ]),
        ),
    ]
}

pub fn mostra(dados: &Path) -> Result<String, String> {
    let exe = programa();
    let mut v = vec![
        format!("Programa em {}", exe.display()),
        format!("Serviço {SERVICO}, automático, na conta {CONTA}"),
        format!("Dados em {}", dados.display()),
    ];
    v.extend(comandos(dados, &exe).into_iter().map(|(p, a)| format!("{p} {}", a.join(" "))));
    Ok(v.join("\n"))
}

fn admin(e: impl std::fmt::Display) -> String {
    format!("{e}. Abra o terminal como administrador e tente de novo.")
}

pub fn instala(dados: &Path) -> Result<String, String> {
    if dados != lugar::padrao() {
        return Err("O serviço usa a pasta padrão. Tire o --dados.".into());
    }
    let exe = programa();
    let g = ServiceManager::local_computer(
        None::<&OsStr>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .map_err(admin)?;
    // Atualizar é instalar por cima: o serviço para antes, porque o Windows não troca programa aberto.
    let _ = para(&g);
    let eu = std::env::current_exe().map_err(|e| e.to_string())?;
    if eu != exe {
        if let Some(p) = exe.parent() {
            std::fs::create_dir_all(p).map_err(admin)?;
        }
        std::fs::copy(&eu, &exe).map_err(admin)?;
    }
    lugar::cria_pasta(dados).map_err(admin)?;
    let info = ServiceInfo {
        name: SERVICO.into(),
        display_name: TITULO.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe.clone(),
        launch_arguments: vec!["servico".into()],
        dependencies: vec![],
        account_name: Some(CONTA.into()),
        account_password: None,
    };
    let acesso = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START;
    let s = match g.open_service(SERVICO, acesso) {
        Ok(s) => {
            s.change_config(&info).map_err(admin)?;
            s
        }
        Err(_) => g.create_service(&info, acesso).map_err(admin)?,
    };
    s.set_description("Liga os aparelhos do consultório à Silvea.").map_err(admin)?;
    // Caiu, volta em 5 segundos, sempre.
    let volta = ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(5) };
    s.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![volta.clone(), volta.clone(), volta]),
    })
    .map_err(admin)?;
    for (n, (programa, args)) in comandos(dados, &exe).into_iter().enumerate() {
        let r = Command::new(programa).args(&args).output().map_err(admin)?;
        // A primeira tira da pasta quem não devia ler: sem ela não se liga. A segunda apaga uma regra que pode não haver.
        if !r.status.success() && n != 1 {
            return Err(admin(format!(
                "{programa} não deu certo: {}",
                String::from_utf8_lossy(&r.stdout).trim()
            )));
        }
    }
    s.start::<&OsStr>(&[]).map_err(admin)?;
    Ok(super::instalada())
}

fn para(g: &ServiceManager) -> windows_service::Result<()> {
    let s = g.open_service(SERVICO, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)?;
    if s.query_status()?.current_state != ServiceState::Stopped {
        s.stop()?;
        for _ in 0..50 {
            if s.query_status()?.current_state == ServiceState::Stopped {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    Ok(())
}

pub fn desinstala() -> Result<String, String> {
    let g = ServiceManager::local_computer(None::<&OsStr>, ServiceManagerAccess::CONNECT).map_err(admin)?;
    let _ = para(&g);
    let s = g.open_service(SERVICO, ServiceAccess::DELETE).map_err(admin)?;
    s.delete().map_err(admin)?;
    let regra = format!("name={TITULO}");
    let _ = Command::new("netsh").args(["advfirewall", "firewall", "delete", "rule", &regra]).output();
    Ok(super::saiu())
}
