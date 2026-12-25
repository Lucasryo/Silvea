//! A cópia para o PACS da clínica (C-STORE) e o teste de contato (C-ECHO).

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::time::Duration;

use dicom_object::{FileMetaTable, InMemDicomObject};
use dicom_transfer_syntax_registry::entries::{EXPLICIT_VR_LITTLE_ENDIAN, IMPLICIT_VR_LITTLE_ENDIAN};
use dicom_ul::association::{ClientAssociation, ClientAssociationOptions, Error};
use dicom_ul::pdu::{AssociationRJServiceUserReason, AssociationRJSource, PDataValue, PDataValueType, Pdu};

use super::comando::{self, Comando};
use super::formato;
use crate::nuvem::Pacs;

/// O fim de cada arquivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Foi {
    Certo,
    /// Tentar de novo resolve: disco cheio lá, conversa que caiu.
    Depois(String),
    /// Não adianta repetir.
    Nunca(String),
}

type Conversa = ClientAssociation<std::net::TcpStream>;

fn abre(eu: &str, p: &Pacs, contextos: &[(String, Vec<String>)]) -> Result<Conversa, String> {
    let mut o = ClientAssociationOptions::new()
        .calling_ae_title(eu.to_owned())
        .called_ae_title(p.ae.trim().to_owned())
        .connection_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(120))
        .write_timeout(Duration::from_secs(60));
    for (classe, formatos) in contextos {
        o = o.with_presentation_context(classe.clone(), formatos.clone());
    }
    o.establish((p.endereco.trim(), p.porta)).map_err(|e| explica(eu, p, &e))
}

/// Por que o PACS não atendeu, em palavras.
fn explica(eu: &str, p: &Pacs, e: &Error) -> String {
    let onde = format!("{}:{}", p.endereco, p.porta);
    match e {
        Error::ToAddress { .. } => format!("O endereço {} não existe na rede.", p.endereco),
        Error::Connect { source, .. } | Error::Timeout { source, .. } => match source.kind() {
            io::ErrorKind::ConnectionRefused => {
                format!("O computador {} está ligado, mas ninguém atende na porta {}.", p.endereco, p.porta)
            }
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
                format!("Ninguém respondeu em {onde}. Está desligado, em outra rede, ou o firewall barrou.")
            }
            _ => format!("Não deu para chegar em {onde}: {source}"),
        },
        Error::Rejected { association_rj, .. } => match &association_rj.source {
            AssociationRJSource::ServiceUser(AssociationRJServiceUserReason::CalledAETitleNotRecognized) => {
                format!(
                    "O PACS atendeu, mas não se chama \"{}\". Acerte o nome (AE title) dele na Silvea.",
                    p.ae
                )
            }
            AssociationRJSource::ServiceUser(AssociationRJServiceUserReason::CallingAETitleNotRecognized) => {
                format!(
                    "O PACS atendeu, mas não conhece a Ponte. Cadastre nele o nome \"{eu}\" e o endereço deste computador."
                )
            }
            _ => format!("O PACS recusou a conversa. Confira nele se o nome \"{eu}\" está liberado."),
        },
        Error::NoAcceptedPresentationContexts { .. } => {
            "O PACS atendeu, mas não aceita este tipo de imagem.".into()
        }
        _ => format!("Em {onde} alguém atendeu, mas não falou DICOM."),
    }
}

/// Bate na porta e espera o "estou aqui".
pub fn eco(eu: &str, p: &Pacs) -> Result<(), String> {
    let formatos = vec![formato::IMPLICITO.to_owned()];
    let mut a = abre(eu, p, &[(super::ECO.into(), formatos)])?;
    let id = a.presentation_contexts().first().map_or(1, |c| c.id);
    let q = Comando { classe: super::ECO.into(), qual: comando::ECO, numero: 1, ..Comando::default() };
    let r = pergunta(&mut a, id, &q, None).map_err(|_| "O PACS atendeu e se calou no meio.".to_owned())?;
    let _ = a.release();
    match r.situacao {
        Some(comando::CERTO) => Ok(()),
        s => Err(format!("O PACS respondeu com o erro {:04X}.", s.unwrap_or(0xffff))),
    }
}

fn pergunta(a: &mut Conversa, id: u8, q: &Comando, dados: Option<&mut dyn Read>) -> io::Result<Comando> {
    a.send(&Pdu::PData {
        data: vec![PDataValue {
            presentation_context_id: id,
            value_type: PDataValueType::Command,
            is_last: true,
            data: q.escreve(),
        }],
    })
    .map_err(io::Error::other)?;
    if let Some(d) = dados {
        let mut w = a.send_pdata(id);
        let r = io::copy(&mut BufReader::with_capacity(256 << 10, d), &mut w).and_then(|_| w.flush());
        match r {
            Ok(()) => w.finish()?,
            Err(e) => {
                // Largar no meio sem fechar: o PACS não pode achar que a imagem acabou aqui.
                w.abandon();
                return Err(e);
            }
        }
    }
    let mut b = Vec::new();
    loop {
        match a.receive().map_err(io::Error::other)? {
            Pdu::PData { data } => {
                for v in data {
                    b.extend(v.data);
                    if v.is_last {
                        return Comando::le(&b).ok_or_else(|| io::Error::other("resposta ilegível"));
                    }
                }
            }
            _ => return Err(io::ErrorKind::ConnectionAborted.into()),
        }
    }
}

struct Pronto {
    onde: usize,
    classe: String,
    instancia: String,
    formato: String,
    arquivo: File,
}

fn le_cabeca(p: &Path) -> io::Result<(FileMetaTable, File)> {
    let mut f = File::open(p)?;
    let mut preambulo = [0u8; 128];
    f.read_exact(&mut preambulo)?;
    // Lê só a cabeça: o resto do arquivo continua na posição certa para ir direto à rede.
    let meta = FileMetaTable::from_reader(&mut f).map_err(io::Error::other)?;
    Ok((meta, f))
}

/// Manda vários numa conversa só. Volta o fim de cada um, na mesma ordem.
pub fn manda(eu: &str, p: &Pacs, arquivos: &[&Path]) -> Vec<Foi> {
    let mut fim = vec![Foi::Depois("A conversa com o PACS caiu no meio.".into()); arquivos.len()];
    let mut prontos = Vec::new();
    for (onde, a) in arquivos.iter().enumerate() {
        match le_cabeca(a) {
            Ok((m, arquivo)) => prontos.push(Pronto {
                onde,
                classe: formato::limpo(m.media_storage_sop_class_uid()).to_owned(),
                instancia: formato::limpo(m.media_storage_sop_instance_uid()).to_owned(),
                formato: m.transfer_syntax().to_owned(),
                arquivo,
            }),
            Err(_) => poe(&mut fim, onde, Foi::Nunca("O arquivo não abre como DICOM.".into())),
        }
    }
    if prontos.is_empty() {
        return fim;
    }
    // Sem compressão, oferecemos os dois jeitos: todo PACS é obrigado a aceitar o Implicit.
    let contextos: BTreeSet<(String, Vec<String>)> = prontos
        .iter()
        .map(|a| {
            let f = if formato::sem_compressao(&a.formato) {
                vec![formato::EXPLICITO.to_owned(), formato::IMPLICITO.to_owned()]
            } else {
                vec![a.formato.clone()]
            };
            (a.classe.clone(), f)
        })
        .collect();
    let contextos: Vec<_> = contextos.into_iter().collect();
    let mut conversa = match abre(eu, p, &contextos) {
        Ok(c) => c,
        Err(e) => {
            // Atendeu e não aceita nenhum destes tipos: repetir dá no mesmo.
            let nunca = e.contains("não aceita este tipo");
            for a in &prontos {
                poe(&mut fim, a.onde, if nunca { Foi::Nunca(e.clone()) } else { Foi::Depois(e.clone()) });
            }
            return fim;
        }
    };
    let aceitos: Vec<(u8, String, String)> = conversa
        .presentation_contexts()
        .iter()
        .map(|c| (c.id, c.abstract_syntax.clone(), formato::limpo(&c.transfer_syntax).to_owned()))
        .collect();
    for (n, mut a) in prontos.into_iter().enumerate() {
        let serve = |(_, classe, ts): &&(u8, String, String)| {
            *classe == a.classe
                && (*ts == a.formato || (formato::sem_compressao(ts) && formato::sem_compressao(&a.formato)))
        };
        let Some((id, _, ts)) = aceitos.iter().find(serve) else {
            let t = format!("O PACS não aceita esta imagem em {}.", formato::nome(&a.formato));
            poe(&mut fim, a.onde, Foi::Nunca(t));
            continue;
        };
        let q = Comando {
            classe: a.classe.clone(),
            qual: comando::GUARDA,
            numero: (n % 60_000) as u16 + 1,
            tem_dados: true,
            instancia: a.instancia.clone(),
            ..Comando::default()
        };
        let r = if *ts == a.formato {
            pergunta(&mut conversa, *id, &q, Some(&mut a.arquivo))
        } else {
            match troca(&mut a.arquivo, &a.formato, ts) {
                Ok(b) => pergunta(&mut conversa, *id, &q, Some(&mut &b[..])),
                Err(e) => {
                    poe(
                        &mut fim,
                        a.onde,
                        Foi::Nunca(format!("Não deu para passar a imagem ao formato do PACS: {e}")),
                    );
                    continue;
                }
            }
        };
        match r {
            Ok(r) => poe(&mut fim, a.onde, situacao(r.situacao.unwrap_or(comando::NAO_ENTENDI))),
            // O resto fica como estava: vai na próxima.
            Err(_) => {
                let _ = conversa.abort();
                return fim;
            }
        }
    }
    let _ = conversa.release();
    fim
}

fn poe(fim: &mut [Foi], onde: usize, f: Foi) {
    if let Some(x) = fim.get_mut(onde) {
        *x = f;
    }
}

fn situacao(s: u16) -> Foi {
    match s {
        // 0111: já tem esta imagem. B000, B006, B007: guardou com ressalva.
        0x0000 | 0x0111 | 0xb000..=0xbfff => Foi::Certo,
        0xa700..=0xa7ff | 0x0110 => Foi::Depois("O PACS está sem espaço ou ocupado.".into()),
        _ => Foi::Nunca(format!("O PACS recusou a imagem com o erro {s:04X}.")),
    }
}

/// Entre os dois jeitos sem compressão muda só a etiqueta de cada campo, não a imagem.
fn troca(f: &mut File, de: &str, para: &str) -> io::Result<Vec<u8>> {
    let ts = |t: &str| {
        if t == formato::EXPLICITO {
            EXPLICIT_VR_LITTLE_ENDIAN.erased()
        } else {
            IMPLICIT_VR_LITTLE_ENDIAN.erased()
        }
    };
    let o = InMemDicomObject::read_dataset_with_ts(BufReader::new(f), &ts(de)).map_err(io::Error::other)?;
    let mut b = Vec::new();
    o.write_dataset_with_ts(&mut b, &ts(para)).map_err(io::Error::other)?;
    Ok(b)
}
