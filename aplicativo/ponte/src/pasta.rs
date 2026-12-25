//! A pasta vigiada, para aparelho que não fala DICOM: ele salva PDF, JPG ou PNG, e a Ponte manda. O original fica onde
//! está, sem mudar de nome. Quem escolhe o paciente na dúvida é a pessoa, na Silvea; o nome do arquivo e o da subpasta
//! vão junto para ajudar.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::fila::{Fila, Guardou, Item, MAIOR, Tipo};
use crate::lugar::{self, Lugar};
use crate::nuvem::Pasta;

/// Um dia para trás na primeira vez: a pasta de um ECG antigo tem anos de exame, e eles não são de hoje.
const PRIMEIRA: Duration = Duration::from_secs(24 * 3600);
const FUNDO: usize = 4;
const TETO: usize = 50_000;

type Marca = (u64, u64);

#[derive(Debug, Default, Serialize, Deserialize)]
struct Vista {
    caminho: String,
    /// Antes disto é passado, em milissegundos.
    desde: u64,
    /// O que já foi, por caminho relativo, com tamanho e hora: arquivo regravado vai de novo.
    foram: HashMap<String, Marca>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct EstadoPasta {
    pub id: String,
    pub caminho: String,
    pub permitida: bool,
    pub enviados: u64,
    pub erro: Option<String>,
}

#[derive(Debug)]
pub struct Vigia {
    lugar: Lugar,
    vistas: HashMap<String, Vista>,
    /// Como cada um estava na volta anterior. Só vai quem não mudou entre duas.
    antes: HashMap<PathBuf, Marca>,
    enviados: HashMap<String, u64>,
}

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Pasta que nunca se olha, mesmo permitida: raiz do disco, sistema e a pasta inteira de uma pessoa.
pub fn proibida(caminho: &str) -> Option<&'static str> {
    let p = Path::new(caminho);
    if !p.is_absolute() {
        return Some("Escreva o caminho inteiro da pasta.");
    }
    if p.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Some("O caminho não pode ter dois pontos seguidos.");
    }
    let c = caminho.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let raiz = c.is_empty() || (c.len() == 2 && c.ends_with(':'));
    let dentro = c.split_once(":/").map_or(c.trim_start_matches('/'), |(_, r)| r);
    let sistema = [
        "system",
        "library",
        "private",
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
        "etc",
        "proc",
        "sys",
        "dev",
    ];
    let primeiro = dentro.split('/').next().unwrap_or_default();
    let casa = matches!(primeiro, "users" | "home") && dentro.split('/').count() <= 2;
    (raiz || casa || sistema.contains(&primeiro))
        .then_some("Escolha a pasta só do aparelho, e não o disco inteiro nem a pasta de uma pessoa.")
}

impl Vigia {
    pub fn abre(lugar: Lugar) -> Self {
        let vistas = lugar::le_json(&lugar.arquivo("pastas.json")).unwrap_or_default();
        Self { lugar, vistas, antes: HashMap::new(), enviados: HashMap::new() }
    }

    /// Uma volta por todas as pastas. Quem chama espera uns segundos entre uma e outra.
    pub fn olha(&mut self, pastas: &[Pasta], permitidas: &[String], fila: &Fila) -> Vec<EstadoPasta> {
        let mut agora = HashMap::new();
        let mut mudou = false;
        let mut v = Vec::new();
        for p in pastas {
            let mut e =
                EstadoPasta { id: p.id.clone(), caminho: p.caminho.clone(), ..EstadoPasta::default() };
            e.permitida = permitidas.contains(&p.caminho);
            if let Some(m) = proibida(&p.caminho) {
                e.erro = Some(m.into());
            } else if e.permitida {
                match self.uma(p, fila, &mut agora) {
                    Ok(n) => {
                        *self.enviados.entry(p.id.clone()).or_default() += n;
                        mudou |= n > 0;
                    }
                    Err(x) => e.erro = Some(explica(&x)),
                }
            }
            e.enviados = self.enviados.get(&p.id).copied().unwrap_or_default();
            v.push(e);
        }
        self.antes = agora;
        let antes = self.vistas.len();
        self.vistas.retain(|id, _| pastas.iter().any(|p| p.id == *id));
        if mudou || antes != self.vistas.len() {
            // Se não gravar, o pior é mandar de novo, e a Silvea reconhece o repetido.
            let _ = lugar::grava_json(&self.lugar.arquivo("pastas.json"), &self.vistas);
        }
        v
    }

    fn uma(&mut self, p: &Pasta, fila: &Fila, agora: &mut HashMap<PathBuf, Marca>) -> io::Result<u64> {
        let raiz = PathBuf::from(&p.caminho);
        let mut achados = Vec::new();
        percorre(&raiz, 0, &mut achados)?;
        let vista = self.vistas.entry(p.id.clone()).or_default();
        if vista.caminho != p.caminho {
            let desde = ms(SystemTime::now() - PRIMEIRA);
            *vista = Vista { caminho: p.caminho.clone(), desde, foram: HashMap::new() };
            lugar::grava_json(&self.lugar.arquivo("pastas.json"), &self.vistas)?;
            return self.uma(p, fila, agora);
        }
        let mut n = 0;
        let mut vivos = HashMap::new();
        for (caminho, marca) in achados {
            let rel = caminho.strip_prefix(&raiz).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            if marca.1 < vista.desde {
                continue;
            }
            if vista.foram.get(&rel) == Some(&marca) {
                vivos.insert(rel, marca);
                continue;
            }
            let parado = self.antes.get(&caminho) == Some(&marca);
            agora.insert(caminho.clone(), marca);
            if !parado || marca.0 == 0 {
                continue;
            }
            match poe(&caminho, &rel, p, fila) {
                Ok(foi) => {
                    n += u64::from(foi);
                    vivos.insert(rel, marca);
                }
                // Ainda aberto pelo aparelho, ou sem permissão neste arquivo: tenta na próxima volta.
                Err(e)
                    if matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ResourceBusy) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        // O que saiu da pasta sai da memória. Assim ela não cresce para sempre.
        let mudou = vivos.len() != vista.foram.len() || n > 0;
        vista.foram = vivos;
        if mudou && n == 0 {
            let _ = lugar::grava_json(&self.lugar.arquivo("pastas.json"), &self.vistas);
        }
        Ok(n)
    }
}

fn percorre(p: &Path, fundo: usize, v: &mut Vec<(PathBuf, Marca)>) -> io::Result<()> {
    for a in fs::read_dir(p)? {
        let a = a?;
        let nome = a.file_name().to_string_lossy().into_owned();
        // Escondidos e os temporários de quem ainda está gravando.
        let ext = nome.rsplit('.').next().unwrap_or_default().to_lowercase();
        if nome.starts_with(['.', '~']) || matches!(ext.as_str(), "tmp" | "part" | "partial" | "crdownload") {
            continue;
        }
        // `file_type` não segue atalho: um atalho não leva a Ponte para fora da pasta.
        let t = a.file_type()?;
        if t.is_dir() && fundo < FUNDO {
            // Subpasta que não abre não esconde as outras.
            let _ = percorre(&a.path(), fundo + 1, v);
        } else if t.is_file() && v.len() < TETO {
            let Ok(m) = a.metadata() else { continue };
            v.push((a.path(), (m.len(), m.modified().map_or(0, ms))));
        }
    }
    Ok(())
}

/// Copia para a fila. Diz `false` para o que a Silvea não lê, que fica marcado e não se olha mais.
fn poe(caminho: &Path, rel: &str, p: &Pasta, fila: &Fila) -> io::Result<bool> {
    let mut f = File::open(caminho)?;
    let mut comeco = Vec::with_capacity(132);
    (&mut f).take(132).read_to_end(&mut comeco)?;
    let Some(tipo) = Tipo::do_comeco(&comeco) else { return Ok(false) };
    if f.metadata()?.len() > MAIOR {
        return Ok(false);
    }
    let mut e = fila.entrada()?;
    io::copy(&mut (&comeco[..]).chain(f), &mut e)?;
    let nome: String = rel.chars().rev().take(200).collect::<Vec<_>>().into_iter().rev().collect();
    let r = fila.guarda(e, |sha, tamanho| Item {
        sha,
        tipo,
        origem: "pasta".into(),
        aparelho: None,
        nome: Some(nome),
        pasta: Some(p.id.clone()),
        tamanho,
        recebido_em: Utc::now(),
        na_silvea: false,
        pacs: vec![],
        recusa: None,
    })?;
    Ok(r == Guardou::Novo)
}

pub fn explica(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "Esta pasta não existe neste computador.".into(),
        io::ErrorKind::PermissionDenied => {
            "A Ponte não tem permissão para ler esta pasta. Dê leitura a ela, ou use uma pasta fora da área de uma pessoa.".into()
        }
        io::ErrorKind::StorageFull => "O disco deste computador está cheio.".into(),
        _ => format!("A pasta não abriu: {e}"),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fila::Destino;

    #[test]
    fn espera_parar_de_crescer_e_nao_manda_duas_vezes() {
        let raiz = std::env::temp_dir().join(format!("ponte-pasta-{}", uuid::Uuid::now_v7()));
        let l = Lugar::abre(&raiz.join("dados")).unwrap();
        let ecg = raiz.join("ecg");
        fs::create_dir_all(ecg.join("Nair Coelho")).unwrap();
        let fila = Fila::abre(l.clone()).unwrap();
        let mut v = Vigia::abre(l.clone());
        let caminho = ecg.to_string_lossy().into_owned();
        let pastas = [Pasta { id: "p1".into(), caminho: caminho.clone(), modalidade: None }];
        let pdf = ecg.join("Nair Coelho/ecg 1.pdf");
        fs::write(&pdf, b"%PDF-1.7 meio").unwrap();
        fs::write(ecg.join("programa.exe"), b"MZ....").unwrap();
        let velho = ecg.join("velho.pdf");
        fs::write(&velho, b"%PDF-1.7 velho").unwrap();
        File::options()
            .write(true)
            .open(&velho)
            .unwrap()
            .set_modified(SystemTime::now() - PRIMEIRA * 3)
            .unwrap();

        assert!(!v.olha(&pastas, &[], &fila)[0].permitida);
        assert!(v.antes.is_empty(), "sem permissão nem se abre a pasta");
        let sim = [caminho];
        v.olha(&pastas, &sim, &fila);
        assert!(fila.vazia());
        fs::write(&pdf, b"%PDF-1.7 meio e o resto").unwrap();
        v.olha(&pastas, &sim, &fila);
        assert!(fila.vazia(), "ainda estava crescendo");
        assert_eq!(v.olha(&pastas, &sim, &fila)[0].enviados, 1);
        let i = fila.pega(&Destino::Silvea, 9);
        assert_eq!(i.len(), 1);
        assert_eq!((i[0].nome.as_deref(), i[0].tipo), (Some("Nair Coelho/ecg 1.pdf"), Tipo::Pdf));
        assert!(pdf.exists(), "o original fica");
        fila.chegou(&Destino::Silvea, &i[0].sha, 0).unwrap();

        let mut v = Vigia::abre(l);
        v.olha(&pastas, &sim, &fila);
        v.olha(&pastas, &sim, &fila);
        assert!(fila.vazia(), "religar não manda de novo");
        fs::remove_dir_all(&ecg).unwrap();
        assert!(v.olha(&pastas, &sim, &fila)[0].erro.as_deref().unwrap().contains("não existe"));
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn nunca_o_disco_inteiro() {
        for c in ["/", "/etc/x", "/home/fulano", "ecg", "/srv/../etc"] {
            assert!(proibida(c).is_some(), "{c}");
        }
        for c in ["/srv/ecg", "/home/fulano/ecg"] {
            assert!(proibida(c).is_none(), "{c}");
        }
    }
}
