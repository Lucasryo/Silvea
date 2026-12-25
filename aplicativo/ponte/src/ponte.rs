//! O coração: junta a fila, a rede da clínica e a Silvea, e mantém cada parte andando sozinha.
//!
//! Uma linha de execução por trabalho, sem motor assíncrono: escutar, bater, enviar (três), copiar para o PACS, olhar
//! pastas e a faxina. Se uma para, as outras seguem.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io;
use std::net::{IpAddr, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Days, Local, Utc};
use serde::Serialize;

use crate::dicom::pacs::{self, Foi};
use crate::dicom::{self, rede};
use crate::fila::{Destino, Fila, Item, Resumo, recuo};
use crate::guarda::{Guarda, Pareado};
use crate::lista::{Listas, ResumoLista};
use crate::lugar::{self, Lugar};
use crate::nuvem::{
    self, Batida, Config, Escuta, Etiqueta, ItemLista, Nuvem, PacsVisto, Pedido, Tropeco, Visto,
};
use crate::pasta::{EstadoPasta, Vigia};
use crate::registro::{Linha, Registro};
use crate::{VERSAO, diagnostico};

/// Quantos arquivos vão ao mesmo tempo. Tomografia são centenas de arquivos pequenos: um por vez, a demora é da
/// distância até o servidor e não da internet da clínica.
const ENVIOS: usize = 3;
const VISTOS: usize = 200;
const CADA_VOLTA: Duration = Duration::from_millis(250);

type Trabalho = fn(&Arc<Ponte>);

#[derive(Debug, Clone)]
pub struct Opcoes {
    /// De quanto em quanto tempo se fala com a Silvea.
    pub batida: Duration,
    /// De quanto em quanto tempo se olham as pastas.
    pub pastas: Duration,
}

impl Default for Opcoes {
    fn default() -> Self {
        Self { batida: Duration::from_secs(30), pastas: Duration::from_secs(5) }
    }
}

#[derive(Debug, Clone, Default)]
struct Pausa {
    ate: Option<Instant>,
    vezes: u32,
    /// Foi a Silvea que pediu: a volta da internet não encurta.
    pedida: bool,
}

#[derive(Debug, Default)]
struct Estado {
    pareado: Option<(Pareado, String)>,
    chave_vencida: bool,
    config: Option<Config>,
    certo_em: Option<DateTime<Utc>>,
    caiu_em: Option<DateTime<Utc>>,
    erro: Option<String>,
    relogio_s: i64,
    escuta_erro: Option<String>,
    escutando: Option<u16>,
    vistos: HashMap<(String, String), Visto>,
    pacs: HashMap<String, PacsVisto>,
    pastas: Vec<EstadoPasta>,
    pausa: Pausa,
    ultimo_envio: Option<DateTime<Utc>>,
    enviados: u64,
    pedidos: HashSet<String>,
}

#[derive(Debug)]
pub struct Ponte {
    pub lugar: Lugar,
    pub registro: Registro,
    pub guarda: Guarda,
    pub fila: Fila,
    opcoes: Opcoes,
    estado: Mutex<Estado>,
    listas: Mutex<Listas>,
    parar: AtomicBool,
    bate_ja: AtomicBool,
    /// Uma batida por vez: a da tela e a do relógio não se atropelam.
    batendo: Mutex<()>,
    _trava: File,
}

fn tranca<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// O que a tela local e o `ponte status` mostram. Sem nome de paciente: a tela fica aberta no balcão.
#[derive(Debug, Serialize)]
pub struct Retrato {
    pub versao: &'static str,
    pub agora: DateTime<Utc>,
    pub maquina: String,
    pub pareado: Option<Pareado>,
    pub chave_vencida: bool,
    pub ligada: bool,
    pub certo_em: Option<DateTime<Utc>>,
    pub caiu_em: Option<DateTime<Utc>>,
    pub erro: Option<String>,
    pub relogio_s: i64,
    pub escuta: Option<Escuta>,
    pub escuta_erro: Option<String>,
    pub aparelhos: Vec<AparelhoNaTela>,
    pub pacs: Vec<PacsNaTela>,
    pub pastas: Vec<EstadoPasta>,
    pub fila: Resumo,
    pub enviados: u64,
    pub ultimo_envio: Option<DateTime<Utc>>,
    pub lista: Option<ResumoLista>,
    pub registro: Vec<Linha>,
}

#[derive(Debug, Serialize)]
pub struct AparelhoNaTela {
    pub nome: String,
    pub ae: String,
    pub ip: String,
    pub modalidade: Option<String>,
    /// `aceito`, `espera` ou `nunca_visto`.
    pub situacao: &'static str,
    pub visto_em: Option<DateTime<Utc>>,
    pub recebidos: u64,
    pub erro: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PacsNaTela {
    pub nome: String,
    pub endereco: String,
    pub esperando: usize,
    pub certo: Option<bool>,
    pub erro: Option<String>,
}

impl Ponte {
    /// Abre a pasta de dados. `None` quando outra Ponte já cuida dela.
    pub fn abre(raiz: &Path, opcoes: Opcoes) -> io::Result<Option<Arc<Self>>> {
        let lugar = Lugar::abre(raiz)?;
        let Some(trava) = lugar.tranca()? else { return Ok(None) };
        let registro = Registro::novo(lugar.registro());
        registro.limpa();
        let guarda = Guarda::nova(lugar.clone());
        let fila = Fila::abre(lugar.clone())?;
        let vistos: Vec<Visto> = lugar::le_json(&lugar.arquivo("vistos.json")).unwrap_or_default();
        let pareado = guarda.pareado();
        let estado = Estado {
            // Configuração só vale com o par dela.
            config: pareado.as_ref().and_then(|_| guarda.config()),
            pareado,
            vistos: vistos.into_iter().map(|v| ((v.ae.clone(), v.ip.clone()), v)).collect(),
            ..Estado::default()
        };
        let listas = Listas::abre(&lugar);
        registro.diz(format!("Ponte {VERSAO} ligada. Na fila: {}.", fila.resumo().esperando));
        Ok(Some(Arc::new(Self {
            lugar,
            registro,
            guarda,
            fila,
            opcoes,
            estado: Mutex::new(estado),
            listas: Mutex::new(listas),
            parar: AtomicBool::new(false),
            bate_ja: AtomicBool::new(false),
            batendo: Mutex::new(()),
            _trava: trava,
        })))
    }

    /// Põe cada trabalho para andar.
    pub fn liga(self: &Arc<Self>) -> io::Result<()> {
        let mut trabalhos: Vec<(&str, Trabalho)> = vec![
            ("escuta", rede::escuta),
            ("batida", Self::bate_sempre),
            ("pacs", |p| p.copia_sempre()),
            ("pastas", |p| p.olha_pastas()),
            ("faxina", |p| p.faxina()),
        ];
        trabalhos.extend((0..ENVIOS).map(|_| ("envio", (|p| p.envia_sempre()) as Trabalho)));
        for (nome, faz) in trabalhos {
            let p = Arc::clone(self);
            thread::Builder::new().name(nome.into()).spawn(move || {
                while !p.parou() {
                    // Um tropeço num arquivo não pode calar o trabalho para sempre: recomeça e deixa escrito.
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| faz(&p)));
                    if r.is_err() {
                        p.registro.avisa(format!("O trabalho {nome} tropeçou e recomeçou."));
                        thread::sleep(Duration::from_secs(5));
                    }
                }
            })?;
        }
        Ok(())
    }

    pub fn para(&self) {
        self.parar.store(true, Ordering::Relaxed);
    }

    pub fn parou(&self) -> bool {
        self.parar.load(Ordering::Relaxed)
    }

    fn espera(&self, quanto: Duration, acorda: impl Fn() -> bool) {
        let fim = Instant::now() + quanto;
        while Instant::now() < fim && !self.parou() && !acorda() {
            thread::sleep(CADA_VOLTA.min(quanto));
        }
    }

    pub fn config(&self) -> Option<Config> {
        tranca(&self.estado).config.clone()
    }

    fn nuvem(&self) -> Option<Nuvem> {
        let e = tranca(&self.estado);
        let (p, chave) = e.pareado.as_ref().filter(|_| !e.chave_vencida)?;
        Some(Nuvem::nova(&p.endereco, chave))
    }

    // Parear

    /// Um passo: endereço da clínica e o código de oito letras da Silvea.
    pub fn pareia(&self, digitado: &str, codigo: &str) -> Result<String, String> {
        let endereco = nuvem::endereco(digitado)?;
        let codigo: String =
            codigo.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase();
        if codigo.len() != 8 {
            return Err("O código tem 8 letras. Ele aparece na Silvea, em Ligar aparelhos.".into());
        }
        let outra = self.guarda.de_quem().is_some_and(|p| p.endereco != endereco);
        if outra && !self.fila.vazia() {
            // O que está na fila é de paciente da outra clínica. Ele não pode mudar de dono.
            return Err("Ainda há imagens da clínica anterior esperando para sair. Deixe a fila esvaziar antes de trocar.".into());
        }
        let r = Nuvem::pareia(&endereco, &codigo, &maquina()).map_err(|e| match e {
            Tropeco::Outro { qual, .. } if qual == "codigo_invalido" => {
                "Este código não vale. Ele serve uma vez e por pouco tempo: gere outro na Silvea.".to_owned()
            }
            Tropeco::Espere(_) => "Foram muitas tentativas. Espere um minuto e tente de novo.".into(),
            Tropeco::Outro { codigo: 404, .. } => {
                "Neste endereço não há uma clínica da Silvea que aceite a Ponte. Confira o endereço.".into()
            }
            outro => outro.to_string(),
        })?;
        let p = Pareado { endereco, ponte_id: r.ponte_id, clinica: r.clinica.nome, desde: Utc::now() };
        self.guarda
            .pareia(&p, &r.chave)
            .map_err(|e| format!("A chave veio, mas este computador não gravou: {e}"))?;
        let clinica = p.clinica.clone();
        {
            let mut e = tranca(&self.estado);
            if outra {
                e.config = None;
                e.vistos.clear();
                e.pacs.clear();
                *tranca(&self.listas) = Listas::default();
            }
            e.pareado = Some((p, r.chave));
            e.chave_vencida = false;
            e.pausa = Pausa::default();
        }
        self.registro.diz(format!("Pareada com {clinica}."));
        self.bate_ja.store(true, Ordering::Relaxed);
        Ok(clinica)
    }

    /// A tela só pareia quando não há par que funcione. Trocar de clínica com tudo certo é no terminal, por quem
    /// administra o computador.
    pub fn precisa_parear(&self) -> bool {
        let e = tranca(&self.estado);
        e.pareado.is_none() || e.chave_vencida
    }

    // Batida

    fn bate_sempre(self: &Arc<Self>) {
        while !self.parou() {
            self.bate_ja.store(false, Ordering::Relaxed);
            // Sem par ou com erro, o motivo já está na tela.
            let _ = self.bate();
            self.espera(self.opcoes.batida, || self.bate_ja.load(Ordering::Relaxed));
        }
    }

    /// Uma ida e volta à Silvea: conta como está tudo aqui e traz a configuração, a lista e os pedidos.
    pub fn bate(self: &Arc<Self>) -> Result<(), Tropeco> {
        let _vez = tranca(&self.batendo);
        let Some(n) = self.nuvem() else {
            return Err(if tranca(&self.estado).pareado.is_some() {
                Tropeco::Chave
            } else {
                Tropeco::SemRede("Esta Ponte ainda não foi pareada.".into())
            });
        };
        let fila = self.fila.resumo();
        let b = {
            let e = tranca(&self.estado);
            let escuta = e.config.as_ref().map(|c| Escuta { ae: c.ae.clone(), porta: c.porta, ip: meu_ip() });
            let mut aparelhos: Vec<Visto> = e.vistos.values().cloned().collect();
            aparelhos.sort_by_key(|v| std::cmp::Reverse(v.visto_em));
            Batida {
                versao: VERSAO,
                maquina: maquina(),
                fila: fila.esperando,
                mais_velha_em: fila.mais_velha_em,
                escuta: escuta.unwrap_or_default(),
                aparelhos,
                pacs: e.pacs.values().cloned().collect(),
            }
        };
        let r = match n.batida(&b) {
            Ok(r) => r,
            Err(t) => {
                self.caiu(&t);
                return Err(t);
            }
        };
        let voltou = {
            let mut e = tranca(&self.estado);
            e.relogio_s = (Utc::now() - r.agora).num_seconds();
            e.certo_em = Some(Utc::now());
            e.erro = None;
            if !e.pausa.pedida {
                e.pausa = Pausa::default();
            }
            e.caiu_em.take().is_some()
        };
        if voltou {
            self.registro.diz("A Silvea respondeu de novo.");
            self.fila.acorda(&Destino::Silvea);
        }
        self.aplica(r.config);
        self.atualiza_lista(&n, &r.lista_versao);
        self.atende_pedidos(&n, r.pedidos);
        let vistos: Vec<Visto> = tranca(&self.estado).vistos.values().cloned().collect();
        let _ = lugar::grava_json(&self.lugar.arquivo("vistos.json"), &vistos);
        Ok(())
    }

    fn caiu(&self, t: &Tropeco) {
        let texto = t.to_string();
        let nova = {
            let mut e = tranca(&self.estado);
            e.chave_vencida |= matches!(t, Tropeco::Chave);
            e.caiu_em.get_or_insert_with(Utc::now);
            e.erro.replace(texto.clone()).as_ref() != Some(&texto)
        };
        if nova {
            self.registro.avisa(format!("Sem a Silvea. {texto} O que chegar espera aqui."));
        }
    }

    fn aplica(&self, mut c: Config) {
        c.ae = dicom::ae(&c.ae);
        if c.ae.is_empty() || c.porta == 0 {
            self.registro.avisa("A configuração veio sem nome ou sem porta. Fica valendo a anterior.");
            return;
        }
        if self.config().as_ref() == Some(&c) {
            return;
        }
        if let Err(e) = self.guarda.guarda_config(&c) {
            self.registro.avisa(format!("A configuração nova vale agora, mas não foi gravada: {e}"));
        }
        let ids: Vec<String> = c.pacs.iter().map(|p| p.id.clone()).collect();
        let dias = c.guarda_dias;
        {
            let mut e = tranca(&self.estado);
            // Aparelho que acabou de ser aceito deixa de esperar já, sem precisar bater de novo.
            for a in c.aparelhos.iter().filter(|a| a.aceito) {
                for v in e.vistos.values_mut().filter(|v| v.ae == a.ae.trim() && v.recebidos == 0) {
                    v.erro = None;
                }
            }
            e.pacs.retain(|id, _| ids.contains(id));
            e.config = Some(c);
        }
        if let Err(e) = self.fila.so_estes_pacs(&ids, dias) {
            self.registro.avisa(format!("A fila não gravou a troca de PACS: {e}"));
        }
        self.registro.diz("A configuração mudou na Silvea.");
    }

    fn atualiza_lista(&self, n: &Nuvem, versao: &serde_json::Value) {
        let hoje = Local::now().date_naive();
        let amanha = hoje.checked_add_days(Days::new(1)).unwrap_or(hoje);
        let mesma = tranca(&self.listas).confere(hoje, versao);
        // A de amanhã vem junto quando a de hoje muda, e de dez em dez minutos: se a internet faltar cedo, a clínica
        // abre com a lista na mão.
        let falta_amanha = tranca(&self.listas).idade_min(amanha).is_none_or(|m| m >= 10);
        let mut dias = Vec::new();
        if !mesma {
            dias.push(hoje);
        }
        if !mesma || falta_amanha {
            dias.push(amanha);
        }
        if dias.is_empty() {
            return;
        }
        for d in dias {
            match n.lista(d) {
                Ok(l) => tranca(&self.listas).poe(d, l),
                Err(e) => self.registro.avisa(format!("A lista do dia não veio. {e}")),
            }
        }
        if let Err(e) = tranca(&self.listas).guarda(&self.lugar) {
            self.registro.avisa(format!("A lista do dia não foi gravada neste computador: {e}"));
        }
    }

    pub fn lista_de_agora(&self) -> Option<(Vec<ItemLista>, Option<DateTime<Local>>)> {
        tranca(&self.listas).de_agora()
    }

    fn atende_pedidos(self: &Arc<Self>, n: &Nuvem, pedidos: Vec<Pedido>) {
        for q in pedidos {
            if !tranca(&self.estado).pedidos.insert(q.id.clone()) {
                continue;
            }
            // Testar pode demorar o tempo de um aparelho desligado: a batida não espera.
            let (p, n) = (Arc::clone(self), n.clone());
            let r = thread::Builder::new().name("pedido".into()).spawn(move || {
                let (certo, texto) = match q.tipo.as_str() {
                    "testar_aparelho" => diagnostico::aparelho(&p, &q.alvo_id),
                    "testar_pacs" => diagnostico::pacs(&p, &q.alvo_id),
                    _ => (false, "Esta versão da Ponte não conhece este pedido. Atualize a Ponte.".into()),
                };
                if n.responde(&q.id, certo, &texto).is_err() {
                    // Volta na próxima batida.
                    tranca(&p.estado).pedidos.remove(&q.id);
                }
            });
            if r.is_err() {
                self.registro.avisa("O computador não deixou abrir mais uma tarefa.");
            }
        }
    }

    // Aparelhos

    pub fn escutando(&self, porta: u16, erro: Option<String>) {
        let nova = {
            let mut e = tranca(&self.estado);
            e.escutando = erro.is_none().then_some(porta);
            let nova = e.escuta_erro != erro || erro.is_none();
            e.escuta_erro.clone_from(&erro);
            nova
        };
        match erro {
            Some(t) if nova => self.registro.avisa(t),
            None => self.registro.diz(format!("Esperando os aparelhos em {}, porta {porta}.", meu_ip())),
            _ => {}
        }
    }

    pub fn viu(&self, ae: &str, ip: IpAddr, muda: impl FnOnce(&mut Visto)) {
        let mut e = tranca(&self.estado);
        if e.vistos.len() >= VISTOS && !e.vistos.contains_key(&(ae.to_owned(), ip.to_string())) {
            // Alguém varrendo a rede não enche a lista: sai o desconhecido mais antigo.
            let velho = e.vistos.iter().filter(|(_, v)| v.recebidos == 0).min_by_key(|(_, v)| v.visto_em);
            let Some(k) = velho.map(|(k, _)| k.clone()) else { return };
            e.vistos.remove(&k);
        }
        let v = e.vistos.entry((ae.to_owned(), ip.to_string())).or_insert_with(|| Visto {
            ae: ae.to_owned(),
            ip: ip.to_string(),
            visto_em: Utc::now(),
            recebidos: 0,
            erro: None,
        });
        v.visto_em = Utc::now();
        muda(v);
    }

    pub fn vistos(&self) -> Vec<Visto> {
        tranca(&self.estado).vistos.values().cloned().collect()
    }

    // Envio

    fn envia_sempre(self: &Arc<Self>) {
        while !self.parou() {
            let segura = tranca(&self.estado).pausa.ate.is_some_and(|q| q > Instant::now());
            let n = if segura { None } else { self.nuvem() };
            let vez = n.and_then(|n| Some((n, self.fila.pega(&Destino::Silvea, 1).pop()?)));
            match vez {
                Some((n, i)) => self.envia(&n, &i),
                None => thread::sleep(CADA_VOLTA),
            }
        }
    }

    fn envia(&self, n: &Nuvem, i: &Item) {
        let etiqueta = Etiqueta {
            origem: &i.origem,
            aparelho: i.aparelho.as_deref(),
            nome: i.nome.as_deref(),
            pasta: i.pasta.as_deref(),
        };
        let dias = self.config().map_or(0, |c| c.guarda_dias);
        let gravou = match n.manda(&i.sha, &self.fila.caminho(i), i.tipo.mime(), &etiqueta) {
            Ok(_) => {
                let r = self.fila.chegou(&Destino::Silvea, &i.sha, dias);
                let mut e = tranca(&self.estado);
                e.pausa = Pausa::default();
                e.enviados += 1;
                e.ultimo_envio = Some(Utc::now());
                r
            }
            Err(Tropeco::Recusado(motivo)) => {
                self.registro
                    .avisa(format!("A Silvea não aceitou um arquivo, e ele foi para os recusados. {motivo}"));
                self.fila.recusou(&i.sha, &motivo)
            }
            Err(Tropeco::Chave) => {
                self.fila.larga(&Destino::Silvea, &i.sha);
                self.caiu(&Tropeco::Chave);
                Ok(())
            }
            Err(Tropeco::Espere(quanto)) => {
                self.fila.larga(&Destino::Silvea, &i.sha);
                self.pausa(quanto);
                Ok(())
            }
            Err(t @ (Tropeco::SemRede(_) | Tropeco::Outro { .. })) => {
                // O arquivo espera a vez dele, e a fila toda respira: o defeito pode ser de um só ou de tudo.
                self.fila.adia(&Destino::Silvea, &i.sha);
                self.registro.avisa(format!("Um arquivo não saiu e volta à fila. {t}"));
                self.pausa(None);
                Ok(())
            }
        };
        if let Err(e) = gravou {
            self.registro.avisa(format!("A fila não gravou o que aconteceu: {e}"));
        }
    }

    fn pausa(&self, pedida: Option<Duration>) {
        let agora = Instant::now();
        let mut e = tranca(&self.estado);
        // Três envios que caem juntos são uma queda só.
        if pedida.is_none() && e.pausa.ate.is_some_and(|q| q > agora) {
            return;
        }
        e.pausa.vezes += 1;
        e.pausa.ate = Some(agora + pedida.unwrap_or_else(|| recuo(e.pausa.vezes)));
        e.pausa.pedida = pedida.is_some();
    }

    // PACS

    fn copia_sempre(self: &Arc<Self>) {
        let mut espera: HashMap<String, (Instant, u32)> = HashMap::new();
        while !self.parou() {
            let c = self.config().unwrap_or_default();
            let mut fez = false;
            for p in &c.pacs {
                if espera.get(&p.id).is_some_and(|(q, _)| *q > Instant::now()) {
                    continue;
                }
                let destino = Destino::Pacs(p.id.clone());
                let itens = self.fila.pega(&destino, 50);
                if itens.is_empty() {
                    continue;
                }
                fez = true;
                let caminhos: Vec<_> = itens.iter().map(|i| self.fila.caminho(i)).collect();
                let fim = pacs::manda(
                    &c.ae,
                    p,
                    &caminhos.iter().map(std::path::PathBuf::as_path).collect::<Vec<_>>(),
                );
                let mut erro = None;
                let mut caiu = false;
                for (i, f) in itens.iter().zip(fim) {
                    let r = match f {
                        Foi::Certo => self.fila.chegou(&destino, &i.sha, c.guarda_dias),
                        Foi::Nunca(t) => {
                            // A Silvea tem a imagem; é só a cópia que não vai.
                            erro = Some(t);
                            self.fila.chegou(&destino, &i.sha, c.guarda_dias)
                        }
                        Foi::Depois(t) => {
                            erro = Some(t);
                            caiu = true;
                            self.fila.larga(&destino, &i.sha);
                            Ok(())
                        }
                    };
                    if let Err(e) = r {
                        self.registro.avisa(format!("A fila não gravou o que aconteceu: {e}"));
                    }
                }
                if caiu {
                    let n = espera.get(&p.id).map_or(1, |(_, n)| n + 1);
                    espera.insert(p.id.clone(), (Instant::now() + recuo(n), n));
                } else {
                    espera.remove(&p.id);
                }
                if let Some(t) = &erro {
                    self.registro.avisa(format!("Cópia para {}: {t}", p.nome));
                }
                self.pacs_viu(&p.id, erro);
            }
            if !fez {
                self.espera(Duration::from_secs(1), || false);
            }
        }
    }

    pub fn pacs_viu(&self, id: &str, erro: Option<String>) {
        let v = PacsVisto { id: id.to_owned(), certo: erro.is_none(), erro };
        tranca(&self.estado).pacs.insert(id.to_owned(), v);
    }

    // Pastas e faxina

    fn olha_pastas(self: &Arc<Self>) {
        let mut v = Vigia::abre(self.lugar.clone());
        let mut antes: HashMap<String, u64> = HashMap::new();
        while !self.parou() {
            let pastas = self.config().map(|c| c.pastas).unwrap_or_default();
            let estado = v.olha(&pastas, &self.guarda.permitidas(), &self.fila);
            for e in &estado {
                let a = antes.insert(e.id.clone(), e.enviados).unwrap_or(0);
                if e.enviados > a {
                    self.registro.diz(format!("Uma pasta vigiada trouxe {} para a fila.", e.enviados - a));
                }
            }
            tranca(&self.estado).pastas = estado;
            self.espera(self.opcoes.pastas, || false);
        }
    }

    pub fn permite_pasta(&self, id: &str, sim: bool) -> Result<(), String> {
        let c = self.config().unwrap_or_default();
        let Some(p) = c.pastas.iter().find(|p| p.id == id) else {
            return Err("Esta pasta saiu do cadastro.".into());
        };
        if let Some(m) = crate::pasta::proibida(&p.caminho).filter(|_| sim) {
            return Err(m.into());
        }
        self.guarda.permite(&p.caminho, sim).map_err(|e| e.to_string())
    }

    fn faxina(self: &Arc<Self>) {
        while !self.parou() {
            self.registro.limpa();
            // Sem configuração não se sabe o prazo: não se apaga nada.
            if let Some(c) = self.config()
                && let Err(e) = self.fila.faxina(c.guarda_dias)
            {
                self.registro.avisa(format!("A faxina não apagou o que já foi enviado: {e}"));
            }
            self.espera(Duration::from_secs(3600), || false);
        }
    }

    // Tela

    pub fn retrato(&self) -> Retrato {
        let fila = self.fila.resumo();
        let lista = tranca(&self.listas).resumo();
        let e = tranca(&self.estado);
        let c = e.config.clone().unwrap_or_default();
        let ja = e.config.is_some();
        let mut vistos: Vec<&Visto> = e.vistos.values().collect();
        vistos.sort_by_key(|v| std::cmp::Reverse(v.visto_em));
        let mut aparelhos: Vec<AparelhoNaTela> = Vec::new();
        let mut usados = HashSet::new();
        for a in &c.aparelhos {
            let dele = |v: &&&Visto| v.ae == a.ae.trim() && a.ip.as_deref().is_none_or(|i| i.trim() == v.ip);
            let v = vistos.iter().find(dele);
            if let Some(v) = v {
                usados.insert((v.ae.clone(), v.ip.clone()));
            }
            aparelhos.push(AparelhoNaTela {
                nome: a.nome.clone(),
                ae: a.ae.clone(),
                ip: v.map(|v| v.ip.clone()).or_else(|| a.ip.clone()).unwrap_or_default(),
                modalidade: a.modalidade.clone(),
                situacao: match (a.aceito, v) {
                    (false, _) => "espera",
                    (true, None) => "nunca_visto",
                    (true, Some(_)) => "aceito",
                },
                visto_em: v.map(|v| v.visto_em),
                recebidos: v.map_or(0, |v| v.recebidos),
                erro: v.and_then(|v| v.erro.clone()),
            });
        }
        for v in vistos.into_iter().filter(|v| !usados.contains(&(v.ae.clone(), v.ip.clone()))) {
            aparelhos.push(AparelhoNaTela {
                nome: String::new(),
                ae: v.ae.clone(),
                ip: v.ip.clone(),
                modalidade: None,
                situacao: "espera",
                visto_em: Some(v.visto_em),
                recebidos: v.recebidos,
                erro: v.erro.clone(),
            });
        }
        let pacs = c.pacs.iter().map(|p| {
            let v = e.pacs.get(&p.id);
            PacsNaTela {
                nome: p.nome.clone(),
                endereco: format!("{}:{}", p.endereco, p.porta),
                esperando: self.fila.para_pacs(&p.id),
                certo: v.map(|v| v.certo),
                erro: v.and_then(|v| v.erro.clone()),
            }
        });
        Retrato {
            versao: VERSAO,
            agora: Utc::now(),
            maquina: maquina(),
            pareado: e.pareado.as_ref().map(|(p, _)| p.clone()),
            chave_vencida: e.chave_vencida,
            ligada: e.certo_em.is_some() && e.caiu_em.is_none(),
            certo_em: e.certo_em,
            caiu_em: e.caiu_em,
            erro: e.erro.clone(),
            relogio_s: e.relogio_s,
            escuta: ja.then(|| Escuta { ae: c.ae.clone(), porta: c.porta, ip: meu_ip() }),
            escuta_erro: e.escuta_erro.clone(),
            aparelhos,
            pacs: pacs.collect(),
            pastas: e.pastas.clone(),
            fila,
            enviados: e.enviados,
            ultimo_envio: e.ultimo_envio,
            lista,
            registro: self.registro.ultimas(),
        }
    }
}

/// O nome do computador, para a pessoa saber na Silvea qual Ponte é qual.
pub fn maquina() -> String {
    let do_ambiente = ["COMPUTERNAME", "HOSTNAME"].into_iter().find_map(|v| std::env::var(v).ok());
    let nome = do_ambiente.or_else(|| std::fs::read_to_string("/etc/hostname").ok()).or_else(|| {
        let o = std::process::Command::new("hostname").output().ok()?;
        String::from_utf8(o.stdout).ok()
    });
    nome.map(|n| n.trim().chars().take(60).collect::<String>())
        .filter(|n| !n.is_empty())
        .unwrap_or("computador".into())
}

/// O endereço deste computador na rede da clínica: é o que se digita no aparelho. Nenhum pacote sai daqui, o sistema
/// só diz por qual placa sairia.
pub fn meu_ip() -> String {
    let s = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("192.0.2.1:9")?;
        s.local_addr()
    });
    s.map(|a| a.ip().to_string()).unwrap_or_else(|_| "127.0.0.1".into())
}
