//! Quem entra pela rede da clínica: C-ECHO, C-STORE e a lista de trabalho. Uma linha de execução por aparelho.
//!
//! O "recebi" do C-STORE só sai depois que o arquivo está firmado no disco. Se a luz cair antes, o aparelho não ouviu
//! nada e manda de novo.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use dicom_object::InMemDicomObject;
use dicom_object::meta::FileMetaTableBuilder;
use dicom_transfer_syntax_registry::entries::{EXPLICIT_VR_LITTLE_ENDIAN, IMPLICIT_VR_LITTLE_ENDIAN};
use dicom_ul::pdu::{
    AbortRQSource, AssociationAC, AssociationRJ, AssociationRJResult, AssociationRJServiceUserReason,
    AssociationRJSource, AssociationRQ, PDataValue, PDataValueType, PresentationContextResult,
    PresentationContextResultReason, UserVariableItem,
};
use dicom_ul::{Pdu, read_pdu, write_pdu};

use super::comando::{self, Comando};
use super::{formato, trabalho};
use crate::fila::{Entrada, Guardou, Item, MAIOR, Tipo};
use crate::nuvem::{Aparelho, Config};
use crate::ponte::Ponte;

/// O maior pedaço que pedimos ao aparelho.
const PEDACO: u32 = 128 << 10;
/// Uns aparelhos passam do combinado. Muito acima disso não é aparelho.
const TOLERA: u32 = 4 << 20;
const JUNTOS: usize = 32;
/// Para se apresentar. Quem abre a porta e fica calado não segura lugar.
const APRESENTA: Duration = Duration::from_secs(30);
/// Entre uma imagem e outra: há ultrassom que fica ligado o exame inteiro.
const CALADO: Duration = Duration::from_secs(15 * 60);

/// Abre a porta que a Silvea configurou, troca quando ela muda, e tenta de novo se outra coisa a ocupa.
pub fn escuta(p: &Arc<Ponte>) {
    let abertas = Arc::new(AtomicUsize::new(0));
    let mut porta: Option<(u16, TcpListener)> = None;
    let mut tenta_em = Instant::now();
    while !p.parou() {
        let quer = p.config().map(|c| c.porta);
        if porta.as_ref().map(|(n, _)| *n) != quer {
            porta = None;
            if let Some(n) = quer.filter(|_| Instant::now() >= tenta_em) {
                match TcpListener::bind((Ipv4Addr::UNSPECIFIED, n)).and_then(|l| {
                    l.set_nonblocking(true)?;
                    Ok(l)
                }) {
                    Ok(l) => {
                        p.escutando(n, None);
                        porta = Some((n, l));
                    }
                    Err(e) => {
                        p.escutando(n, Some(porque_nao_abriu(n, &e)));
                        tenta_em = Instant::now() + Duration::from_secs(10);
                    }
                }
            }
        }
        let Some((_, l)) = &porta else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };
        match l.accept() {
            Ok((s, de)) => recebe(p, &abertas, s, de),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(50)),
            Err(_) => thread::sleep(Duration::from_millis(200)),
        }
    }
}

fn porque_nao_abriu(porta: u16, e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::AddrInUse => {
            format!("Outro programa deste computador já usa a porta {porta}. Troque a porta na Silvea.")
        }
        io::ErrorKind::PermissionDenied => {
            format!("O computador não deixou abrir a porta {porta}. Use uma acima de 1024.")
        }
        _ => format!("A porta {porta} não abriu: {e}"),
    }
}

fn recebe(p: &Arc<Ponte>, abertas: &Arc<AtomicUsize>, s: TcpStream, de: SocketAddr) {
    if abertas.load(Ordering::Relaxed) >= JUNTOS {
        p.registro.avisa("Aparelhos demais ao mesmo tempo. O de agora vai tentar de novo.");
        return;
    }
    abertas.fetch_add(1, Ordering::Relaxed);
    let (p, conta) = (Arc::clone(p), Arc::clone(abertas));
    let linha = thread::Builder::new().name("aparelho".into()).spawn(move || {
        // Devolve o lugar mesmo se a conversa tropeçar.
        struct Lugar(Arc<AtomicUsize>);
        impl Drop for Lugar {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        let _lugar = Lugar(conta);
        // No Windows a conexão herda o "não espera" de quem escuta.
        if s.set_nonblocking(false).is_err() || s.set_nodelay(true).is_err() {
            return;
        }
        let ip = de.ip().to_canonical();
        if let Err(e) = conversa(&p, s, ip)
            && !matches!(e.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset)
        {
            p.registro.avisa(format!("A conversa com {ip} caiu: {e}"));
        }
    });
    if linha.is_err() {
        abertas.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Por que alguém não entrou, para o aparelho e para a pessoa.
#[derive(Debug, PartialEq, Eq)]
pub struct Recusa {
    pub razao: Porque,
    pub texto: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Porque {
    NomeDaPonte,
    Desconhecido,
}

/// Só entra aparelho aceito na Silvea, do endereço dele, chamando a Ponte pelo nome certo.
pub fn porteiro<'a>(c: &'a Config, chamou: &str, quem: &str, ip: IpAddr) -> Result<&'a Aparelho, Recusa> {
    let dele = |a: &&Aparelho| a.ip.as_deref().is_none_or(|i| i.trim().parse() == Ok(ip));
    let nome = |a: &&Aparelho| a.ae.trim() == quem;
    let recusa = |razao, texto: String| Err(Recusa { razao, texto });
    let achado = c.aparelhos.iter().filter(nome).find(dele);
    if let Some(a) = achado.filter(|a| a.aceito) {
        if chamou != c.ae.trim() {
            return recusa(
                Porque::NomeDaPonte,
                format!(
                    "O aparelho achou a Ponte, mas chama por outro nome: ele diz \"{chamou}\" e a Ponte se chama \"{}\". \
                     No aparelho, acerte o nome do destino (Called AE).",
                    c.ae
                ),
            );
        }
        return Ok(a);
    }
    if achado.is_some() {
        return recusa(Porque::Desconhecido, "Espera alguém aceitar na Silvea.".into());
    }
    if let Some(a) = c.aparelhos.iter().filter(nome).find(|a| a.aceito) {
        return recusa(
            Porque::Desconhecido,
            format!(
                "Este nome é do {}, cadastrado em {}, mas quem bateu veio de {ip}. Se o endereço dele mudou, acerte na Silvea.",
                a.nome,
                a.ip.as_deref().unwrap_or("outro endereço")
            ),
        );
    }
    recusa(Porque::Desconhecido, "Aparelho novo quer entrar. Aceite na Silvea se ele é da clínica.".into())
}

struct Conversa {
    s: TcpStream,
    /// O maior pedaço que o aparelho aceita.
    cabe: usize,
}

struct Combinado {
    id: u8,
    classe: String,
    formato: &'static str,
}

fn torto(t: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, t.to_owned())
}

impl Conversa {
    /// Lê uma mensagem inteira, sem confiar no tamanho que ela diz ter.
    fn le(&mut self, teto: u32) -> io::Result<Pdu> {
        let mut b = vec![0u8; 6];
        self.s.read_exact(&mut b)?;
        let tam = b.get(2..6).and_then(|t| t.try_into().ok()).map_or(0, u32::from_be_bytes);
        if tam > teto || !matches!(b.first(), Some(1..=7)) {
            return Err(torto("não é uma mensagem DICOM"));
        }
        let mais = (&mut self.s).take(u64::from(tam)).read_to_end(&mut b)?;
        if mais as u32 != tam {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let r = read_pdu(&b[..], dicom_ul::pdu::MAXIMUM_PDU_SIZE, false);
        r.ok().flatten().ok_or_else(|| torto("a mensagem DICOM veio quebrada"))
    }

    fn diz(&mut self, m: &Pdu) -> io::Result<()> {
        let mut b = Vec::new();
        write_pdu(&mut b, m).map_err(io::Error::other)?;
        self.s.write_all(&b)
    }

    fn manda(&mut self, id: u8, tipo: &PDataValueType, dados: &[u8]) -> io::Result<()> {
        let mut pedacos = dados.chunks(self.cabe).peekable();
        while let Some(c) = pedacos.next() {
            let v = PDataValue {
                presentation_context_id: id,
                value_type: tipo.clone(),
                is_last: pedacos.peek().is_none(),
                data: c.to_vec(),
            };
            self.diz(&Pdu::PData { data: vec![v] })?;
        }
        Ok(())
    }

    fn responde(&mut self, id: u8, c: &Comando) -> io::Result<()> {
        self.manda(id, &PDataValueType::Command, &c.escreve())
    }
}

fn conversa(p: &Ponte, s: TcpStream, ip: IpAddr) -> io::Result<()> {
    s.set_read_timeout(Some(APRESENTA))?;
    s.set_write_timeout(Some(Duration::from_secs(60)))?;
    let mut c = Conversa { s, cabe: 16 << 10 };
    let Pdu::AssociationRQ(rq) = c.le(1 << 20)? else {
        return Err(torto("começou sem se apresentar"));
    };
    let (chamou, quem) = (super::ae(&rq.called_ae_title), super::ae(&rq.calling_ae_title));
    let Some(config) = p.config() else { return Ok(()) };
    let aparelho = match porteiro(&config, &chamou, &quem, ip) {
        Ok(a) => a.clone(),
        Err(r) => {
            p.registro.avisa(format!("{quem} ({ip}) não entrou. {}", r.texto));
            p.viu(&quem, ip, |v| v.erro = Some(r.texto));
            let razao = match r.razao {
                Porque::NomeDaPonte => AssociationRJServiceUserReason::CalledAETitleNotRecognized,
                Porque::Desconhecido => AssociationRJServiceUserReason::CallingAETitleNotRecognized,
            };
            return c.diz(&Pdu::AssociationRJ(AssociationRJ {
                result: AssociationRJResult::Permanent,
                source: AssociationRJSource::ServiceUser(razao),
            }));
        }
    };
    let (combinados, queixa) = combina(&mut c, rq)?;
    if let Some(q) = &queixa {
        p.registro.avisa(format!("{quem} ({ip}): {q}"));
    }
    p.viu(&quem, ip, |v| v.erro = queixa);
    c.s.set_read_timeout(Some(CALADO))?;
    atende(p, &mut c, &combinados, &aparelho, &quem, ip)
}

/// Aceita o que sabemos guardar, e diz em palavras o que o aparelho ofereceu que não serve.
fn combina(c: &mut Conversa, rq: AssociationRQ) -> io::Result<(Vec<Combinado>, Option<String>)> {
    for v in &rq.user_variables {
        if let UserVariableItem::MaxLength(n) = v {
            // Zero quer dizer sem limite. Os seis são o cabeçalho de cada pedaço.
            let n = if *n == 0 { PEDACO } else { (*n).clamp(1024, PEDACO) };
            c.cabe = n as usize - 6;
        }
    }
    let mut combinados: Vec<Combinado> = Vec::new();
    let mut fora: Vec<(String, Vec<String>)> = Vec::new();
    let mut respostas = Vec::new();
    for pc in rq.presentation_contexts {
        let classe = formato::limpo(&pc.abstract_syntax).to_owned();
        let conhecemos = classe == super::ECO || classe == super::LISTA || classe.starts_with(super::GUARDAR);
        let (reason, ts) = if !conhecemos {
            (PresentationContextResultReason::AbstractSyntaxNotSupported, formato::IMPLICITO)
        } else if let Some(ts) = serve(&classe, &pc.transfer_syntaxes) {
            combinados.push(Combinado { id: pc.id, classe, formato: ts });
            (PresentationContextResultReason::Acceptance, ts)
        } else {
            fora.push((classe, pc.transfer_syntaxes));
            (PresentationContextResultReason::TransferSyntaxesNotSupported, formato::IMPLICITO)
        };
        respostas.push(PresentationContextResult { id: pc.id, reason, transfer_syntax: ts.to_owned() });
    }
    c.diz(&Pdu::AssociationAC(AssociationAC {
        protocol_version: 1,
        application_context_name: "1.2.840.10008.3.1.1.1".into(),
        calling_ae_title: rq.calling_ae_title,
        called_ae_title: rq.called_ae_title,
        presentation_contexts: respostas,
        user_variables: vec![
            UserVariableItem::MaxLength(PEDACO),
            UserVariableItem::ImplementationClassUID(super::CLASSE.into()),
            UserVariableItem::ImplementationVersionName(super::NOME.into()),
        ],
    }))?;
    fora.retain(|(classe, _)| !combinados.iter().any(|c| c.classe == *classe));
    let mut nomes: Vec<&str> = fora.iter().flat_map(|(_, f)| f.iter().map(|t| formato::nome(t))).collect();
    nomes.sort_unstable();
    nomes.dedup();
    let queixa = (!nomes.is_empty()).then(|| {
        format!(
            "O aparelho só oferece a imagem em {}. No menu de envio dele, escolha sem compressão ou JPEG Baseline.",
            nomes.join(", ")
        )
    });
    Ok((combinados, queixa))
}

fn serve(classe: &str, oferecidos: &[String]) -> Option<&'static str> {
    let ts = formato::escolhe(classe, oferecidos)?;
    // Eco e lista não têm imagem: só fazem sentido sem compressão.
    (classe.starts_with(super::GUARDAR) || formato::sem_compressao(ts)).then_some(ts)
}

/// O que está chegando agora em cada conversa.
enum Chegando {
    Nada,
    Imagem(Comando, Entrada),
    Pergunta(Comando, Vec<u8>),
    /// Já deu errado: engole o resto e responde no fim, que é quando o aparelho escuta.
    Perdida(Comando, u16, &'static str),
}

fn atende(
    p: &Ponte,
    c: &mut Conversa,
    combinados: &[Combinado],
    aparelho: &Aparelho,
    quem: &str,
    ip: IpAddr,
) -> io::Result<()> {
    let mut comando: Vec<u8> = Vec::new();
    let mut chegando = Chegando::Nada;
    let mut guardadas = 0u32;
    let fim = loop {
        let pedacos = match c.le(TOLERA) {
            Ok(Pdu::PData { data }) => data,
            Ok(Pdu::ReleaseRQ) => break c.diz(&Pdu::ReleaseRP),
            Ok(Pdu::AbortRQ { .. }) => break Ok(()),
            Ok(_) => {
                let _ = c.diz(&Pdu::AbortRQ { source: AbortRQSource::ServiceUser });
                break Err(torto("mensagem fora de hora"));
            }
            Err(e) => break Err(e),
        };
        for v in pedacos {
            let id = v.presentation_context_id;
            let Some(com) = combinados.iter().find(|x| x.id == id) else {
                let _ = c.diz(&Pdu::AbortRQ { source: AbortRQSource::ServiceUser });
                return Err(torto("usou um formato que não foi combinado"));
            };
            if v.value_type == PDataValueType::Command {
                comando.extend(&v.data);
                if comando.len() > 64 << 10 {
                    return Err(torto("comando grande demais"));
                }
                if !v.is_last {
                    continue;
                }
                let Some(q) = Comando::le(&std::mem::take(&mut comando)) else {
                    return Err(torto("comando ilegível"));
                };
                chegando = comeca(p, c, com, q)?;
                continue;
            }
            chegando = match chegando {
                Chegando::Imagem(q, mut e) => match e.write_all(&v.data) {
                    Ok(()) if v.is_last => {
                        let r = guarda(p, e, quem);
                        let (situacao, texto) = match r {
                            Ok(g) => {
                                if g == Guardou::Novo {
                                    guardadas += 1;
                                }
                                p.viu(quem, ip, |v| v.recebidos += 1);
                                (comando::CERTO, "")
                            }
                            Err(e) => {
                                sem_disco(p, quem, ip, &e);
                                (comando::SEM_LUGAR, "Sem espaco no computador da Ponte")
                            }
                        };
                        c.responde(id, &Comando { comentario: texto.into(), ..q.resposta(situacao) })?;
                        Chegando::Nada
                    }
                    Ok(()) => Chegando::Imagem(q, e),
                    Err(x) => {
                        let grande = e.tamanho() + v.data.len() as u64 > MAIOR;
                        let texto = if grande {
                            "Arquivo maior que 512 MB"
                        } else {
                            "Sem espaco no computador da Ponte"
                        };
                        if grande {
                            let t = "Uma imagem passou de 512 MB e não entrou. No aparelho, grave o vídeo mais curto ou em JPEG.";
                            p.registro.avisa(format!("{quem} ({ip}): {t}"));
                            p.viu(quem, ip, |v| v.erro = Some(t.into()));
                        } else {
                            sem_disco(p, quem, ip, &x);
                        }
                        drop(e);
                        fecha_perdida(c, id, v.is_last, q, comando::SEM_LUGAR, texto)?
                    }
                },
                Chegando::Pergunta(q, mut b) => {
                    b.extend(&v.data);
                    if b.len() > 1 << 20 {
                        return Err(torto("pergunta grande demais"));
                    }
                    if v.is_last {
                        procura(p, c, com, &q, &b, aparelho, quem)?;
                        Chegando::Nada
                    } else {
                        Chegando::Pergunta(q, b)
                    }
                }
                Chegando::Perdida(q, s, t) => fecha_perdida(c, id, v.is_last, q, s, t)?,
                Chegando::Nada => return Err(torto("dados sem comando")),
            };
        }
    };
    if guardadas > 0 {
        p.registro.diz(format!(
            "{quem} ({ip}) mandou {guardadas} {}.",
            if guardadas == 1 { "imagem" } else { "imagens" }
        ));
    }
    fim
}

fn fecha_perdida(
    c: &mut Conversa,
    id: u8,
    ultimo: bool,
    q: Comando,
    situacao: u16,
    texto: &'static str,
) -> io::Result<Chegando> {
    if !ultimo {
        return Ok(Chegando::Perdida(q, situacao, texto));
    }
    c.responde(id, &Comando { comentario: texto.into(), ..q.resposta(situacao) })?;
    Ok(Chegando::Nada)
}

fn sem_disco(p: &Ponte, quem: &str, ip: IpAddr, e: &io::Error) {
    let t = "Este computador não conseguiu gravar a imagem. Veja se o disco está cheio. O aparelho guarda e manda de novo.";
    p.registro.avisa(format!("{quem} ({ip}): {t} ({e})"));
    p.viu(quem, ip, |v| v.erro = Some(t.into()));
}

fn comeca(p: &Ponte, c: &mut Conversa, com: &Combinado, q: Comando) -> io::Result<Chegando> {
    match q.qual {
        comando::ECO => {
            c.responde(com.id, &q.resposta(comando::CERTO))?;
            Ok(Chegando::Nada)
        }
        comando::GUARDA if q.tem_dados && com.classe.starts_with(super::GUARDAR) => {
            if !super::uid_certo(&q.instancia) {
                return Ok(Chegando::Perdida(q, comando::UID_TORTO, "Identificador da imagem invalido"));
            }
            let classe = if super::uid_certo(&q.classe) { &q.classe } else { &com.classe };
            match cabecalho(p, classe, &q.instancia, com.formato) {
                Ok(e) => Ok(Chegando::Imagem(q, e)),
                Err(e) => {
                    p.registro.avisa(format!("A fila não abriu um arquivo novo: {e}"));
                    Ok(Chegando::Perdida(q, comando::SEM_LUGAR, "Sem espaco no computador da Ponte"))
                }
            }
        }
        comando::PROCURA if q.tem_dados && com.classe == super::LISTA => {
            Ok(Chegando::Pergunta(q, Vec::new()))
        }
        // Respondemos a lista de uma vez: quando o cancelar chega, já acabou.
        comando::CANCELA => Ok(Chegando::Nada),
        _ if q.qual & comando::RESPOSTA != 0 => Err(torto("respondeu sem pergunta")),
        _ if q.tem_dados => Ok(Chegando::Perdida(q, comando::CLASSE_FORA, "A Ponte nao faz isto")),
        _ => {
            c.responde(com.id, &q.resposta(comando::NAO_FACO))?;
            Ok(Chegando::Nada)
        }
    }
}

/// Começa o arquivo no formato que todo programa abre: preâmbulo, `DICM` e o grupo 0002. O resto é o que o aparelho
/// mandar, byte por byte, sem passar por leitura nenhuma.
fn cabecalho(p: &Ponte, classe: &str, instancia: &str, ts: &str) -> io::Result<Entrada> {
    let mut e = p.fila.entrada()?;
    let meta = FileMetaTableBuilder::new()
        .media_storage_sop_class_uid(classe)
        .media_storage_sop_instance_uid(instancia)
        .transfer_syntax(ts)
        .implementation_class_uid(super::CLASSE)
        .implementation_version_name(super::NOME)
        .build()
        .map_err(io::Error::other)?;
    let mut b = vec![0u8; 128];
    b.extend(b"DICM");
    meta.write(&mut b).map_err(io::Error::other)?;
    e.write_all(&b)?;
    Ok(e)
}

fn guarda(p: &Ponte, e: Entrada, quem: &str) -> io::Result<Guardou> {
    let pacs = p.config().map(|c| c.pacs.into_iter().map(|x| x.id).collect()).unwrap_or_default();
    p.fila.guarda(e, |sha, tamanho| Item {
        sha,
        tipo: Tipo::Dicom,
        origem: "dicom".into(),
        aparelho: Some(quem.to_owned()),
        nome: None,
        pasta: None,
        tamanho,
        recebido_em: Utc::now(),
        na_silvea: false,
        pacs,
        recusa: None,
    })
}

fn procura(
    p: &Ponte,
    c: &mut Conversa,
    com: &Combinado,
    q: &Comando,
    pergunta: &[u8],
    aparelho: &Aparelho,
    quem: &str,
) -> io::Result<()> {
    let ts = if com.formato == formato::EXPLICITO {
        EXPLICIT_VR_LITTLE_ENDIAN.erased()
    } else {
        IMPLICIT_VR_LITTLE_ENDIAN.erased()
    };
    let nao = |c: &mut Conversa, s: u16, t: &str| {
        c.responde(com.id, &Comando { comentario: t.into(), ..q.resposta(s) })
    };
    let Ok(pergunta) = InMemDicomObject::read_dataset_with_ts(pergunta, &ts) else {
        return nao(c, comando::NAO_ENTENDI, "Pergunta ilegivel");
    };
    let Some((itens, lista_das)) = p.lista_de_agora() else {
        // Lista vazia seria mentira: pode haver paciente, nós é que não sabemos.
        p.registro.avisa(format!("{quem} pediu a lista do dia, e ela ainda não veio da Silvea."));
        return nao(c, comando::SEM_LUGAR, "A lista do dia ainda nao chegou da Silvea");
    };
    let quem_pergunta = trabalho::Quem { ae: quem, modalidade: aparelho.modalidade.as_deref(), lista_das };
    let respostas = trabalho::responde(&pergunta, &itens, &quem_pergunta);
    p.registro.diz(format!("{quem} pediu a lista do dia: {} na resposta.", respostas.len()));
    for r in &respostas {
        let mut b = Vec::new();
        if r.write_dataset_with_ts(&mut b, &ts).is_err() {
            // Um horário que não se escreve não esconde os outros. O erro cita o texto, então ele não vai no registro.
            p.registro.avisa("Um horário da lista não coube no formato do aparelho.");
            continue;
        }
        c.responde(com.id, &Comando { tem_dados: true, ..q.resposta(comando::PENDENTE) })?;
        c.manda(com.id, &PDataValueType::Data, &b)?;
    }
    c.responde(com.id, &q.resposta(comando::CERTO))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn config() -> Config {
        let a = |ae: &str, ip: Option<&str>, aceito| Aparelho {
            id: ae.into(),
            ae: ae.into(),
            ip: ip.map(Into::into),
            nome: format!("Aparelho {ae}"),
            modalidade: None,
            aceito,
        };
        Config {
            ae: "SILVEA".into(),
            porta: 11112,
            aparelhos: vec![a("US1", Some("10.0.0.5"), true), a("CR1", None, true), a("NOVO", None, false)],
            ..Config::default()
        }
    }

    #[test]
    fn porta_so_abre_para_quem_e_da_clinica() {
        let c = config();
        let ip: IpAddr = "10.0.0.5".parse().unwrap();
        let outro: IpAddr = "10.0.0.9".parse().unwrap();
        assert_eq!(porteiro(&c, "SILVEA", "US1", ip).unwrap().id, "US1");
        assert_eq!(porteiro(&c, "SILVEA", "CR1", outro).unwrap().id, "CR1");
        let r = porteiro(&c, "SILVEIA", "US1", ip).unwrap_err();
        assert_eq!(r.razao, Porque::NomeDaPonte);
        assert!(r.texto.contains("\"SILVEIA\"") && r.texto.contains("\"SILVEA\""));
        let r = porteiro(&c, "SILVEA", "US1", outro).unwrap_err();
        assert!(r.texto.contains("10.0.0.9") && r.texto.contains("10.0.0.5"), "{}", r.texto);
        assert!(porteiro(&c, "SILVEA", "NOVO", ip).unwrap_err().texto.contains("aceitar"));
        // Quem não é conhecido não fica sabendo que errou o nome.
        assert_eq!(porteiro(&c, "QUALQUER", "X", ip).unwrap_err().razao, Porque::Desconhecido);
    }
}
