//! Onde a Ponte guarda as coisas dela, e como escreve sem deixar arquivo pela metade.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// A pasta de dados do serviço em cada sistema. `PONTE_DADOS` e `--dados` mandam mais.
pub fn padrao() -> PathBuf {
    if let Some(p) = std::env::var_os("PONTE_DADOS") {
        return p.into();
    }
    if cfg!(windows) {
        let base =
            std::env::var_os("ProgramData").map_or_else(|| PathBuf::from("C:\\ProgramData"), PathBuf::from);
        return base.join("Silvea Ponte");
    }
    if cfg!(target_os = "macos") {
        return PathBuf::from("/Library/Application Support/Silvea Ponte");
    }
    PathBuf::from("/var/lib/silvea-ponte")
}

#[derive(Debug, Clone)]
pub struct Lugar {
    pub raiz: PathBuf,
}

impl Lugar {
    /// Cria o que falta. No Linux e no macOS só o dono lê; no Windows quem fecha a pasta é `ponte instalar`.
    pub fn abre(raiz: &Path) -> io::Result<Self> {
        cria_pasta(raiz)?;
        let l = Self { raiz: raiz.to_owned() };
        for p in [l.fila(), l.entrando(), l.enviados(), l.recusados(), l.registro()] {
            cria_pasta(&p)?;
        }
        Ok(l)
    }
    pub fn fila(&self) -> PathBuf {
        self.raiz.join("fila")
    }
    pub fn entrando(&self) -> PathBuf {
        self.raiz.join("entrando")
    }
    pub fn enviados(&self) -> PathBuf {
        self.raiz.join("enviados")
    }
    pub fn recusados(&self) -> PathBuf {
        self.raiz.join("recusados")
    }
    pub fn registro(&self) -> PathBuf {
        self.raiz.join("registro")
    }
    pub fn arquivo(&self, nome: &str) -> PathBuf {
        self.raiz.join(nome)
    }

    /// Uma Ponte por pasta: duas mandariam a mesma fila. A trava some sozinha quando o processo morre.
    pub fn tranca(&self) -> io::Result<Option<File>> {
        let f = OpenOptions::new().create(true).truncate(false).write(true).open(self.arquivo("trava"))?;
        match f.try_lock() {
            Ok(()) => Ok(Some(f)),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

pub fn cria_pasta(p: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        fs::DirBuilder::new().recursive(true).mode(0o700).create(p)?;
        // Pasta que já existia aberta demais fecha agora: aqui dentro há imagem de paciente.
        fs::set_permissions(p, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    fs::create_dir_all(p)
}

/// Cria um arquivo que só o dono lê.
pub fn cria_arquivo(p: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(p)
}

/// Garante que a troca de nome também sobrevive à queda de luz. O Windows não abre pasta, e o NTFS já anota a troca.
pub fn firma_pasta(p: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        File::open(p)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        Ok(())
    }
}

/// Escreve inteiro ou não escreve: arquivo ao lado, fsync e troca de nome.
pub fn grava(p: &Path, dados: &[u8]) -> io::Result<()> {
    let novo = p.with_extension("novo");
    let mut f = cria_arquivo(&novo)?;
    f.write_all(dados)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&novo, p)?;
    p.parent().map_or(Ok(()), firma_pasta)
}

pub fn grava_json<T: Serialize>(p: &Path, v: &T) -> io::Result<()> {
    grava(p, &serde_json::to_vec(v).map_err(io::Error::other)?)
}

/// Lê o que estava guardado. Arquivo que não existe ou estragou vale como nenhum: a Silvea manda tudo de novo.
pub fn le_json<T: DeserializeOwned>(p: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(p).ok()?).ok()
}

pub fn apaga(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
