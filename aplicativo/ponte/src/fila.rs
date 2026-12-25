//! A fila em disco. Cada arquivo é `fila/<sha256>.<ext>`, com a etiqueta ao lado em `<sha256>.json`.
//!
//! - O arquivo nasce em `entrando/`, é escrito, firmado (fsync) e só então muda de nome para a fila. Quem responde ao
//!   aparelho espera por isso.
//! - O nome é o sha256 do conteúdo: o mesmo arquivo duas vezes é um só, aqui e na Silvea.
//! - A etiqueta entra antes do arquivo. Etiqueta sem arquivo é queda no meio, e o aparelho não recebeu "recebi".
//! - Sai daqui para `enviados/<dia>/` quando a Silvea e cada PACS confirmam, ou para `recusados/` com o motivo.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::lugar::{self, Lugar};

/// O teto da Silvea por arquivo.
pub const MAIOR: u64 = 512 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tipo {
    #[serde(rename = "application/dicom")]
    Dicom,
    #[serde(rename = "application/pdf")]
    Pdf,
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/png")]
    Png,
}

impl Tipo {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Dicom => "application/dicom",
            Self::Pdf => "application/pdf",
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
        }
    }
    fn final_(self) -> &'static str {
        match self {
            Self::Dicom => "dcm",
            Self::Pdf => "pdf",
            Self::Jpeg => "jpg",
            Self::Png => "png",
        }
    }
    /// Pelo conteúdo, nunca pelo nome.
    pub fn do_comeco(b: &[u8]) -> Option<Self> {
        if b.get(128..132) == Some(b"DICM") {
            Some(Self::Dicom)
        } else if b.starts_with(b"%PDF-") {
            Some(Self::Pdf)
        } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub sha: String,
    pub tipo: Tipo,
    /// `dicom` ou `pasta`.
    pub origem: String,
    pub aparelho: Option<String>,
    pub nome: Option<String>,
    pub pasta: Option<String>,
    pub tamanho: u64,
    pub recebido_em: DateTime<Utc>,
    /// A Silvea já confirmou.
    #[serde(default)]
    pub na_silvea: bool,
    /// Os PACS que ainda não confirmaram.
    #[serde(default)]
    pub pacs: Vec<String>,
    /// Por que não entrou, quando a resposta foi definitiva.
    #[serde(default)]
    pub recusa: Option<String>,
}

impl Item {
    pub fn arquivo(&self) -> String {
        format!("{}.{}", self.sha, self.tipo.final_())
    }
    fn etiqueta(&self) -> String {
        format!("{}.json", self.sha)
    }
    fn chave(&self) -> Chave {
        (self.recebido_em, self.sha.clone())
    }
    fn pronto(&self) -> bool {
        self.na_silvea && self.pacs.is_empty()
    }
}

type Chave = (DateTime<Utc>, String);

/// Para onde o item vai. Cada destino tem a própria espera.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destino {
    Silvea,
    Pacs(String),
}

#[derive(Debug, Default)]
struct Dentro {
    itens: BTreeMap<Chave, Item>,
    chaves: HashMap<String, Chave>,
    voando: HashSet<(Destino, String)>,
    espera: HashMap<(Destino, String), (Instant, u32)>,
    recusados: usize,
}

#[derive(Debug)]
pub struct Fila {
    lugar: Lugar,
    dentro: Mutex<Dentro>,
    /// Quem mexe nos arquivos espera a vez aqui, sem segurar a fila em memória.
    disco: Mutex<()>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Resumo {
    /// Esperando a Silvea.
    pub esperando: usize,
    pub tamanho: u64,
    pub mais_velha_em: Option<DateTime<Utc>>,
    /// Já na Silvea, esperando um PACS.
    pub so_pacs: usize,
    pub recusados: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guardou {
    Novo,
    JaEstava,
}

fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Quanto esperar depois de `n` tropeços seguidos: 5 s, 10 s, 20 s... até 5 minutos.
pub fn recuo(n: u32) -> Duration {
    Duration::from_secs((5u64 << n.saturating_sub(1).min(6)).min(300))
}

impl Fila {
    /// Relê o que ficou da última vez e conserta o que a queda deixou pela metade.
    pub fn abre(lugar: Lugar) -> io::Result<Self> {
        for a in fs::read_dir(lugar.entrando())? {
            // Nunca foi confirmado ao aparelho: ele manda de novo.
            lugar::apaga(&a?.path())?;
        }
        let mut d = Dentro::default();
        let fila = lugar.fila();
        let nomes: HashSet<String> =
            fs::read_dir(&fila)?.flatten().map(|a| a.file_name().to_string_lossy().into_owned()).collect();
        for nome in &nomes {
            let p = fila.join(nome);
            if nome.ends_with(".novo") {
                lugar::apaga(&p)?;
            } else if nome.ends_with(".json") {
                match lugar::le_json::<Item>(&p) {
                    Some(i) if nomes.contains(&i.arquivo()) => {
                        d.chaves.insert(i.sha.clone(), i.chave());
                        d.itens.insert(i.chave(), i);
                    }
                    Some(_) => lugar::apaga(&p)?,
                    // Etiqueta ilegível: o arquivo ao lado é o que importa, e o laço de baixo o recupera.
                    None => {}
                }
            }
        }
        for nome in &nomes {
            let Some((sha, ext)) = nome.split_once('.') else { continue };
            let tipo =
                [Tipo::Dicom, Tipo::Pdf, Tipo::Jpeg, Tipo::Png].into_iter().find(|t| t.final_() == ext);
            let Some(tipo) = tipo.filter(|_| !d.chaves.contains_key(sha)) else { continue };
            // O disco estragou a etiqueta, não a imagem: ela segue sem dizer de que aparelho veio.
            let m = fs::metadata(fila.join(nome))?;
            let i = Item {
                sha: sha.to_owned(),
                tipo,
                origem: if tipo == Tipo::Dicom { "dicom" } else { "pasta" }.into(),
                aparelho: None,
                nome: None,
                pasta: None,
                tamanho: m.len(),
                recebido_em: m.modified().map_or_else(|_| Utc::now(), Into::into),
                na_silvea: false,
                pacs: vec![],
                recusa: None,
            };
            lugar::grava_json(&fila.join(i.etiqueta()), &i)?;
            d.chaves.insert(i.sha.clone(), i.chave());
            d.itens.insert(i.chave(), i);
        }
        d.recusados = conta_etiquetas(&lugar.recusados());
        Ok(Self { lugar, dentro: Mutex::new(d), disco: Mutex::new(()) })
    }

    pub fn entrada(&self) -> io::Result<Entrada> {
        let caminho = self.lugar.entrando().join(format!("{}.parte", uuid::Uuid::now_v7()));
        let arquivo = BufWriter::with_capacity(256 << 10, lugar::cria_arquivo(&caminho)?);
        Ok(Entrada { caminho, arquivo: Some(arquivo), conta: Sha256::new(), tamanho: 0 })
    }

    /// Firma no disco e põe na fila. Só depois disto se responde "recebi".
    pub fn guarda(&self, mut e: Entrada, monta: impl FnOnce(String, u64) -> Item) -> io::Result<Guardou> {
        let Some(b) = e.arquivo.take() else { return Err(io::Error::other("entrada já fechada")) };
        let f = b.into_inner().map_err(io::IntoInnerError::into_error)?;
        f.sync_all()?;
        drop(f);
        let sha: String = e.conta.finalize_reset().iter().map(|b| format!("{b:02x}")).collect();
        let _vez = tranca(&self.disco);
        if tranca(&self.dentro).chaves.contains_key(&sha) {
            return Ok(Guardou::JaEstava);
        }
        let i = monta(sha, e.tamanho);
        let fila = self.lugar.fila();
        lugar::grava_json(&fila.join(i.etiqueta()), &i)?;
        fs::rename(&e.caminho, fila.join(i.arquivo()))?;
        lugar::firma_pasta(&fila)?;
        let mut d = tranca(&self.dentro);
        d.chaves.insert(i.sha.clone(), i.chave());
        d.itens.insert(i.chave(), i);
        Ok(Guardou::Novo)
    }

    pub fn caminho(&self, i: &Item) -> PathBuf {
        self.lugar.fila().join(i.arquivo())
    }

    /// Os próximos para este destino, do mais antigo ao mais novo, sem os que esperam a vez. Quem pega devolve com
    /// `larga`, `adia` ou `chegou`.
    pub fn pega(&self, destino: &Destino, quantos: usize) -> Vec<Item> {
        let agora = Instant::now();
        let mut d = tranca(&self.dentro);
        let mut v = Vec::new();
        for i in d.itens.values() {
            let quer = match destino {
                Destino::Silvea => !i.na_silvea,
                Destino::Pacs(id) => i.pacs.contains(id),
            };
            let k = (destino.clone(), i.sha.clone());
            if quer && !d.voando.contains(&k) && d.espera.get(&k).is_none_or(|(q, _)| *q <= agora) {
                v.push(i.clone());
                if v.len() == quantos {
                    break;
                }
            }
        }
        for i in &v {
            d.voando.insert((destino.clone(), i.sha.clone()));
        }
        v
    }

    pub fn larga(&self, destino: &Destino, sha: &str) {
        tranca(&self.dentro).voando.remove(&(destino.clone(), sha.to_owned()));
    }

    /// Falhou por agora: volta para a fila com espera crescente.
    pub fn adia(&self, destino: &Destino, sha: &str) {
        let k = (destino.clone(), sha.to_owned());
        let mut d = tranca(&self.dentro);
        d.voando.remove(&k);
        let n = d.espera.get(&k).map_or(1, |(_, n)| n + 1);
        d.espera.insert(k, (Instant::now() + recuo(n), n));
    }

    /// O destino confirmou. Quando todos confirmaram, o arquivo sai da fila.
    pub fn chegou(&self, destino: &Destino, sha: &str, guarda_dias: u32) -> io::Result<()> {
        let _vez = tranca(&self.disco);
        let k = (destino.clone(), sha.to_owned());
        let i = {
            let mut d = tranca(&self.dentro);
            d.voando.remove(&k);
            d.espera.remove(&k);
            let Some(chave) = d.chaves.get(sha).cloned() else { return Ok(()) };
            let Some(i) = d.itens.get_mut(&chave) else { return Ok(()) };
            match destino {
                Destino::Silvea => i.na_silvea = true,
                Destino::Pacs(id) => i.pacs.retain(|p| p != id),
            }
            let i = i.clone();
            if i.pronto() {
                d.itens.remove(&chave);
                d.chaves.remove(sha);
            }
            i
        };
        self.fecha(&i, guarda_dias)
    }

    /// A Silvea disse que não, em definitivo. O arquivo não se perde: fica em `recusados`, com o motivo. Se ainda há
    /// PACS esperando a cópia dele, vai depois dela.
    pub fn recusou(&self, sha: &str, motivo: &str) -> io::Result<()> {
        let _vez = tranca(&self.disco);
        let k = (Destino::Silvea, sha.to_owned());
        let i = {
            let mut d = tranca(&self.dentro);
            d.voando.remove(&k);
            d.espera.remove(&k);
            let Some(chave) = d.chaves.get(sha).cloned() else { return Ok(()) };
            let Some(i) = d.itens.get_mut(&chave) else { return Ok(()) };
            i.recusa = Some(motivo.to_owned());
            i.na_silvea = true;
            let i = i.clone();
            if i.pronto() {
                d.itens.remove(&chave);
                d.chaves.remove(sha);
            }
            i
        };
        self.fecha(&i, 0)
    }

    /// Grava onde o item está agora. Pronto, ele sai da fila: guardado, apagado ou na pasta dos recusados.
    fn fecha(&self, i: &Item, guarda_dias: u32) -> io::Result<()> {
        let fila = self.lugar.fila();
        if !i.pronto() {
            return lugar::grava_json(&fila.join(i.etiqueta()), i);
        }
        if i.recusa.is_some() {
            muda(&fila, &self.lugar.recusados(), i)?;
            tranca(&self.dentro).recusados = conta_etiquetas(&self.lugar.recusados());
            return Ok(());
        }
        if guarda_dias == 0 {
            // O arquivo antes da etiqueta: se cair no meio, a etiqueta sozinha se apaga ao ligar.
            lugar::apaga(&fila.join(i.arquivo()))?;
            return lugar::apaga(&fila.join(i.etiqueta()));
        }
        let dia = self.lugar.enviados().join(Local::now().format("%Y-%m-%d").to_string());
        lugar::cria_pasta(&dia)?;
        muda(&fila, &dia, i)
    }

    /// Devolve à fila tudo o que foi recusado. Quem pede é uma pessoa.
    pub fn tenta_recusados(&self) -> io::Result<usize> {
        self.devolve(&self.lugar.recusados(), None)
    }

    /// Manda outra vez o que já foi, dos dias que a Ponte ainda guarda.
    pub fn reenvia(&self, dia: NaiveDate, pacs: &[String]) -> io::Result<usize> {
        self.devolve(&self.lugar.enviados().join(dia.format("%Y-%m-%d").to_string()), Some(pacs))
    }

    fn devolve(&self, de: &Path, pacs: Option<&[String]>) -> io::Result<usize> {
        let _vez = tranca(&self.disco);
        let mut n = 0;
        if !de.exists() {
            return Ok(0);
        }
        for a in fs::read_dir(de)? {
            let p = a?.path();
            if p.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Some(mut i) = lugar::le_json::<Item>(&p).filter(|i| de.join(i.arquivo()).exists()) else {
                continue;
            };
            i.recusa = None;
            i.na_silvea = false;
            if let Some(p) = pacs.filter(|_| i.tipo == Tipo::Dicom) {
                i.pacs = p.to_vec();
            }
            muda(de, &self.lugar.fila(), &i)?;
            let mut d = tranca(&self.dentro);
            d.chaves.insert(i.sha.clone(), i.chave());
            d.itens.insert(i.chave(), i);
            n += 1;
        }
        tranca(&self.dentro).recusados = conta_etiquetas(&self.lugar.recusados());
        Ok(n)
    }

    /// PACS que saiu do cadastro não segura mais ninguém.
    pub fn so_estes_pacs(&self, ids: &[String], guarda_dias: u32) -> io::Result<()> {
        let sobrando: Vec<(String, String)> = {
            let d = tranca(&self.dentro);
            let fora = |i: &Item| -> Vec<(String, String)> {
                i.pacs.iter().filter(|p| !ids.contains(p)).map(|p| (p.clone(), i.sha.clone())).collect()
            };
            d.itens.values().flat_map(fora).collect()
        };
        for (pacs, sha) in sobrando {
            self.chegou(&Destino::Pacs(pacs), &sha, guarda_dias)?;
        }
        Ok(())
    }

    /// A internet voltou: ninguém precisa terminar a espera.
    pub fn acorda(&self, destino: &Destino) {
        tranca(&self.dentro).espera.retain(|(q, _), _| q != destino);
    }

    pub fn resumo(&self) -> Resumo {
        let d = tranca(&self.dentro);
        let mut r = Resumo { recusados: d.recusados, ..Resumo::default() };
        for i in d.itens.values() {
            if i.na_silvea {
                r.so_pacs += 1;
                continue;
            }
            r.esperando += 1;
            r.tamanho += i.tamanho;
            r.mais_velha_em.get_or_insert(i.recebido_em);
        }
        r
    }

    pub fn para_pacs(&self, id: &str) -> usize {
        tranca(&self.dentro).itens.values().filter(|i| i.pacs.iter().any(|p| p == id)).count()
    }

    pub fn vazia(&self) -> bool {
        tranca(&self.dentro).itens.is_empty()
    }

    /// Apaga do disco o que já foi confirmado há mais dias do que a clínica pediu para guardar.
    pub fn faxina(&self, guarda_dias: u32) -> io::Result<()> {
        let _vez = tranca(&self.disco);
        let hoje = Local::now().date_naive();
        for a in fs::read_dir(self.lugar.enviados())? {
            let a = a?;
            let dia = a.file_name().to_string_lossy().parse::<NaiveDate>().ok();
            if dia.is_some_and(|d| (hoje - d).num_days() >= i64::from(guarda_dias.max(1))) {
                fs::remove_dir_all(a.path())?;
            }
        }
        Ok(())
    }
}

/// Etiqueta nova no destino, arquivo, e só então a etiqueta velha.
fn muda(de: &Path, para: &Path, i: &Item) -> io::Result<()> {
    lugar::grava_json(&para.join(i.etiqueta()), i)?;
    fs::rename(de.join(i.arquivo()), para.join(i.arquivo()))?;
    lugar::apaga(&de.join(i.etiqueta()))?;
    lugar::firma_pasta(para)
}

fn conta_etiquetas(p: &Path) -> usize {
    let e = |a: &fs::DirEntry| a.path().extension().is_some_and(|e| e == "json");
    fs::read_dir(p).into_iter().flatten().flatten().filter(e).count()
}

/// Um arquivo chegando. Largado no meio, apaga o que escreveu.
#[derive(Debug)]
pub struct Entrada {
    caminho: PathBuf,
    arquivo: Option<BufWriter<File>>,
    conta: Sha256,
    tamanho: u64,
}

impl Entrada {
    pub fn tamanho(&self) -> u64 {
        self.tamanho
    }
}

impl Write for Entrada {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.tamanho + b.len() as u64 > MAIOR {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "passa de 512 MB"));
        }
        let Some(f) = self.arquivo.as_mut() else { return Err(io::Error::other("entrada já fechada")) };
        let n = f.write(b)?;
        self.conta.update(b.get(..n).unwrap_or_default());
        self.tamanho += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.arquivo.as_mut().map_or(Ok(()), Write::flush)
    }
}

impl Drop for Entrada {
    fn drop(&mut self) {
        // O Windows não apaga arquivo aberto. Se já mudou de nome, não há o que apagar.
        self.arquivo = None;
        let _ = lugar::apaga(&self.caminho);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn lugar() -> Lugar {
        Lugar::abre(&std::env::temp_dir().join(format!("ponte-fila-{}", uuid::Uuid::now_v7()))).unwrap()
    }
    fn item(sha: String, tamanho: u64, pacs: &[&str]) -> Item {
        Item {
            sha,
            tipo: Tipo::Dicom,
            origem: "dicom".into(),
            aparelho: Some("US1".into()),
            nome: None,
            pasta: None,
            tamanho,
            recebido_em: Utc::now(),
            na_silvea: false,
            pacs: pacs.iter().map(|p| (*p).to_owned()).collect(),
            recusa: None,
        }
    }
    fn poe(f: &Fila, dados: &[u8], pacs: &[&str]) -> Guardou {
        let mut e = f.entrada().unwrap();
        e.write_all(dados).unwrap();
        f.guarda(e, |s, t| item(s, t, pacs)).unwrap()
    }

    #[test]
    fn repetido_e_um_so_e_a_fila_volta_depois_de_religar() {
        let l = lugar();
        let f = Fila::abre(l.clone()).unwrap();
        assert_eq!(poe(&f, b"um", &[]), Guardou::Novo);
        assert_eq!(poe(&f, b"um", &[]), Guardou::JaEstava);
        assert_eq!(poe(&f, b"dois", &[]), Guardou::Novo);
        // Uma entrada no meio quando a máquina caiu, e uma etiqueta que ficou sem arquivo.
        fs::write(l.entrando().join("x.parte"), b"meio").unwrap();
        lugar::grava_json(&l.fila().join("abc.json"), &item("abc".into(), 1, &[])).unwrap();
        // E uma etiqueta que o disco estragou.
        let quem = f.pega(&Destino::Silvea, 1).remove(0);
        assert_eq!(quem.tamanho, 2);
        fs::write(l.fila().join(quem.etiqueta()), b"{").unwrap();
        drop(f);

        let f = Fila::abre(l.clone()).unwrap();
        assert_eq!(f.resumo().esperando, 2);
        assert!(fs::read_dir(l.entrando()).unwrap().next().is_none());
        assert!(!l.fila().join("abc.json").exists());
        let v = f.pega(&Destino::Silvea, 9);
        assert_eq!(v.len(), 2);
        assert!(f.pega(&Destino::Silvea, 9).is_empty(), "o que está voando não sai duas vezes");
        fs::remove_dir_all(l.raiz).unwrap();
    }

    #[test]
    fn so_sai_do_disco_quando_a_silvea_e_o_pacs_confirmam() {
        let l = lugar();
        let f = Fila::abre(l.clone()).unwrap();
        poe(&f, b"imagem", &["p1"]);
        let i = f.pega(&Destino::Silvea, 1).remove(0);
        f.chegou(&Destino::Silvea, &i.sha, 3).unwrap();
        assert!(f.caminho(&i).exists());
        assert_eq!((f.resumo().esperando, f.resumo().so_pacs), (0, 1));
        drop(f);
        let f = Fila::abre(l.clone()).unwrap();
        assert!(f.pega(&Destino::Silvea, 1).is_empty(), "o que a Silvea já tem não vai de novo");
        f.chegou(&Destino::Pacs("p1".into()), &i.sha, 3).unwrap();
        assert!(f.vazia());
        let hoje = Local::now().date_naive();
        let dia = l.enviados().join(hoje.to_string());
        assert_eq!(fs::read_dir(&dia).unwrap().count(), 2);
        assert_eq!(f.reenvia(hoje, &["p2".into()]).unwrap(), 1);
        assert_eq!((f.resumo().esperando, f.para_pacs("p2")), (1, 1));
        f.so_estes_pacs(&[], 0).unwrap();
        f.chegou(&Destino::Silvea, &i.sha, 0).unwrap();
        assert_eq!(fs::read_dir(l.fila()).unwrap().count(), 0);
        fs::create_dir_all(l.enviados().join("2020-01-01")).unwrap();
        f.faxina(3).unwrap();
        assert!(!l.enviados().join("2020-01-01").exists() && dia.exists());
        fs::remove_dir_all(l.raiz).unwrap();
    }

    #[test]
    fn recusado_fica_guardado_com_o_motivo_e_volta_quando_pedem() {
        let l = lugar();
        let f = Fila::abre(l.clone()).unwrap();
        poe(&f, b"torto", &["p1"]);
        let i = f.pega(&Destino::Silvea, 1).remove(0);
        f.recusou(&i.sha, "não é imagem").unwrap();
        assert_eq!((f.resumo().recusados, f.para_pacs("p1")), (0, 1), "o PACS ainda recebe a cópia dele");
        f.chegou(&Destino::Pacs("p1".into()), &i.sha, 0).unwrap();
        assert_eq!((f.resumo().recusados, f.resumo().esperando), (1, 0));
        let g: Item = lugar::le_json(&l.recusados().join(i.etiqueta())).unwrap();
        assert_eq!(g.recusa.as_deref(), Some("não é imagem"));
        assert_eq!(f.tenta_recusados().unwrap(), 1);
        assert_eq!((f.resumo().recusados, f.resumo().esperando), (0, 1));
        fs::remove_dir_all(l.raiz).unwrap();
    }

    #[test]
    fn espera_cresce_e_para_em_cinco_minutos() {
        let v: Vec<u64> = [1, 2, 3, 7, 40].into_iter().map(|n| recuo(n).as_secs()).collect();
        assert_eq!(v, [5, 10, 20, 300, 300]);
    }

    #[test]
    fn tipo_vem_do_conteudo() {
        let mut d = vec![0; 128];
        d.extend(b"DICM");
        assert_eq!(Tipo::do_comeco(&d), Some(Tipo::Dicom));
        assert_eq!(Tipo::do_comeco(b"%PDF-1.7"), Some(Tipo::Pdf));
        assert_eq!(Tipo::do_comeco(b"MZ"), None);
    }
}
