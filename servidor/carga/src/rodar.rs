//! Um dia de clínica em 40 segundos: recepção marca e recebe, quem atende escreve, e todas as telas ouvem.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use hdrhistogram::Histogram;
use nucleo::novo_id;
use reqwest::Method;
use serde_json::{Value, json};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use crate::{
    Opcoes, PROFISSIONAIS, Resultado, Sorte,
    medida::{Pedidor, Pessoa, micros, ms, novo, tranca},
};

/// Um compromisso como as telas da clínica o conhecem agora.
#[derive(Clone)]
struct Cartao {
    versao: i64,
    situacao: String,
    profissional: Uuid,
}

#[derive(Default)]
struct Sala {
    cartoes: HashMap<Uuid, Cartao>,
    /// Mudança que alguém acabou de pedir, e quando: para medir quanto leva até a tela do outro.
    enviadas: HashMap<(Uuid, i64), Instant>,
}

struct Turno {
    pedidor: Pedidor,
    salas: Vec<Mutex<Sala>>,
    avisos: Mutex<Histogram<u64>>,
    telas: AtomicU64,
    caidas: AtomicU64,
    recusadas: AtomicU64,
    pacientes: u64,
    ritmo: f64,
    fim: Instant,
    hoje: time::Date,
}

/// O dia da clínica, no fuso das clínicas de carga.
fn hoje() -> Resultado<time::Date> {
    Ok(OffsetDateTime::now_utc().to_offset(UtcOffset::from_hms(-3, 0, 0)?).date())
}

pub async fn rodar(o: &Opcoes) -> Resultado<bool> {
    let pessoas: u32 = o.pega("pessoas", 1200)?;
    let clinicas: u32 = o.pega("clinicas", 30)?;
    let segundos: u64 = o.pega("segundos", 40)?;
    let aquecer = Duration::from_secs(o.pega("aquecer", 10)?);
    let comeco = Instant::now();
    let t = Arc::new(Turno {
        pedidor: Pedidor::novo(
            &o.pega("alvo", "http://127.0.0.1:8081".to_owned())?,
            o.pega("dominio", "localhost".to_owned())?,
            aquecer,
        )?,
        salas: (0..clinicas).map(|_| Mutex::default()).collect(),
        avisos: Mutex::new(novo()?),
        telas: AtomicU64::new(0),
        caidas: AtomicU64::new(0),
        recusadas: AtomicU64::new(0),
        pacientes: o.pega("pacientes", 5000)?,
        ritmo: o.pega("ritmo", 1.0)?,
        fim: comeco + aquecer + Duration::from_secs(segundos),
        hoje: hoje()?,
    });
    t.pedidor.confere_no_ar().await?;
    println!("{pessoas} pessoas em {clinicas} clínicas, ritmo {}, {segundos} s depois da chegada", t.ritmo);

    let mut gente = tokio::task::JoinSet::new();
    for i in 0..pessoas {
        let t = t.clone();
        let p = Arc::new(Pessoa::nova(i, clinicas));
        gente.spawn(async move {
            let mut s = Sorte::nova(u64::from(i) + 1);
            // Chegam espalhadas pelo primeiro terço, e o resto da chegada serve para esquentar.
            tokio::time::sleep(aquecer.mul_f64(s.ate(1000) as f64 / 1500.0)).await;
            let tela = tokio::spawn(ouve(t.clone(), p.clone()));
            let r = trabalha(&t, &p, &mut s).await;
            tela.abort();
            r
        });
    }
    let vigia = tokio::spawn(acompanha(t.clone()));
    while let Some(r) = gente.join_next().await {
        r??;
    }
    let (memoria, vagas, conexoes) = vigia.await?;

    let limite = o.pega("limite-p95-ms", 50.0)?;
    let bom = t.pedidor.mostra(segundos as f64, limite)?;
    let avisos = tranca(&t.avisos);
    println!(
        "aviso ao vivo, do toque de um até a tela dos outros: {} entregas, p50 {:.1}, p95 {:.1}, p99 {:.1}, máx {:.1} ms",
        avisos.len(),
        ms(&avisos, 0.5),
        ms(&avisos, 0.95),
        ms(&avisos, 0.99),
        avisos.max() as f64 / 1000.0
    );
    let (caidas, recusadas) = (t.caidas.load(Relaxed), t.recusadas.load(Relaxed));
    println!("telas ao vivo: {caidas} caíram, {recusadas} recusadas");
    if memoria == 0 {
        println!("servidor: atrás do balanceador, sem os números de dentro");
    } else {
        println!(
            "servidor: {} telas abertas e {memoria} MB no pico, no mínimo {vagas} vagas e {conexoes} conexões livres",
            t.telas.load(Relaxed)
        );
    }
    let bom = bom && caidas == 0 && recusadas == 0;
    println!("{}", if bom { "dentro das metas" } else { "FORA DAS METAS" });
    Ok(bom)
}

/// Olha o servidor a cada segundo e guarda o pior momento.
async fn acompanha(t: Arc<Turno>) -> (u64, u64, u64) {
    let (mut memoria, mut vagas, mut conexoes) = (0, u64::MAX, u64::MAX);
    while Instant::now() < t.fim {
        if let Some(v) = t.pedidor.pronto().await {
            let n = |k: &str| v[k].as_u64();
            memoria = memoria.max(n("memoria_mb").unwrap_or(0));
            vagas = vagas.min(n("vagas_livres").unwrap_or(u64::MAX));
            conexoes = conexoes.min(n("conexoes_livres").unwrap_or(u64::MAX));
            t.telas.fetch_max(n("telas_abertas").unwrap_or(0), Relaxed);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    (memoria, vagas, conexoes)
}

impl Turno {
    async fn pausa(&self, s: &mut Sorte) {
        let ms = 5000 + s.ate(5000);
        tokio::time::sleep(Duration::from_millis(ms).div_f64(self.ritmo)).await;
    }
    fn anota(&self, p: &Pessoa, c: &Value) {
        let (Some(id), Some(versao)) = (uuid(&c["id"]), c["versao"].as_i64()) else { return };
        let mut sala = tranca(&self.salas[p.clinica as usize]);
        if sala.cartoes.get(&id).is_none_or(|a| a.versao <= versao) {
            sala.cartoes.insert(
                id,
                Cartao {
                    versao,
                    situacao: c["situacao"].as_str().unwrap_or("").into(),
                    profissional: uuid(&c["profissional_id"]).unwrap_or_default(),
                },
            );
        }
    }
    fn vai_mudar(&self, p: &Pessoa, id: Uuid, versao: i64) {
        tranca(&self.salas[p.clinica as usize]).enviadas.insert((id, versao), Instant::now());
    }
    /// Um cartão qualquer de hoje que passe no filtro.
    fn escolhe(&self, p: &Pessoa, s: &mut Sorte, f: impl Fn(&Cartao) -> bool) -> Option<(Uuid, Cartao)> {
        let sala = tranca(&self.salas[p.clinica as usize]);
        let l: Vec<_> = sala.cartoes.iter().filter(|(_, c)| f(c)).collect();
        s.um(&l).map(|(id, c)| (**id, (*c).clone()))
    }
}

fn uuid(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}

/// A tela aberta: ouve os avisos e mede quanto demoraram.
async fn ouve(t: Arc<Turno>, p: Arc<Pessoa>) {
    loop {
        let q = t.pedidor.pedido(&p, Method::GET, "/ao-vivo").timeout(Duration::from_secs(3600));
        match q.send().await {
            Ok(r) if r.status().is_success() => {
                let mut fluxo = r.bytes_stream();
                let mut resto = String::new();
                while let Some(Ok(b)) = fluxo.next().await {
                    resto.push_str(&String::from_utf8_lossy(&b));
                    while let Some(i) = resto.find("\n\n") {
                        aviso(&t, &p, &resto[..i]);
                        resto.drain(..i + 2);
                    }
                }
                t.caidas.fetch_add(1, Relaxed);
            }
            _ => {
                t.recusadas.fetch_add(1, Relaxed);
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

fn aviso(t: &Turno, p: &Pessoa, bloco: &str) {
    let campo =
        |n: &str| bloco.lines().find_map(|l| l.strip_prefix(n)?.strip_prefix(':')).map(str::trim_start);
    if campo("event") != Some("compromisso") {
        return;
    }
    let Some(c) = campo("data").and_then(|d| serde_json::from_str::<Value>(d).ok()) else { return };
    let (Some(id), Some(versao)) = (uuid(&c["id"]), c["versao"].as_i64()) else { return };
    let enviada = tranca(&t.salas[p.clinica as usize]).enviadas.get(&(id, versao)).copied();
    if let Some(e) = enviada.filter(|e| *e > t.pedidor.vale_desde) {
        // Cheio não acontece: `micros` já corta no máximo do histograma.
        let _ = tranca(&t.avisos).record(micros(e.elapsed()));
    }
    t.anota(p, &c);
}

/// O que cada cargo faz, em partes de 100. A sobra é olhar a agenda.
struct Mistura {
    busca: u64,
    ficha: u64,
    situacao: u64,
    marca: u64,
    escreve: u64,
    linha: u64,
    le: u64,
    receita: u64,
}

fn mistura(numero: u32) -> Mistura {
    // Mesma divisão de cargos de `semear`.
    let (busca, ficha, situacao, marca, escreve, linha, le, receita) = match numero {
        1..=8 => (4, 6, 0, 0, 55, 9, 8, 8),
        9..=14 => (15, 17, 23, 0, 0, 10, 10, 0),
        15..=34 => (28, 17, 18, 12, 0, 0, 0, 0),
        35..=37 => (30, 30, 0, 0, 0, 0, 0, 0),
        _ => (20, 15, 5, 5, 0, 0, 0, 0),
    };
    Mistura { busca, ficha, situacao, marca, escreve, linha, le, receita }
}

/// O que a pessoa tem aberto na mão.
#[derive(Default)]
struct Mesa {
    etag: Option<String>,
    atendimento: Option<(Uuid, i64, String)>,
}

async fn trabalha(t: &Turno, p: &Pessoa, s: &mut Sorte) -> Resultado<()> {
    let mut mesa = Mesa::default();
    t.pedidor.pede(p, "abrir o sistema", Method::GET, "/eu", None, None).await?;
    agenda(t, p, &mut mesa).await?;
    let m = mistura(p.numero);
    // Cada uma num ponto diferente da pausa, senão as 1200 andariam juntas.
    tokio::time::sleep(Duration::from_millis(s.ate(7500)).div_f64(t.ritmo)).await;
    while Instant::now() < t.fim {
        let mut n = s.ate(100);
        let mut caiu_em = |parte: u64| {
            let aqui = n < parte;
            n = n.saturating_sub(parte).max(if aqui { 1000 } else { 0 });
            aqui
        };
        if caiu_em(m.busca) {
            let termo = s.um(&["mar", "ana", "silva", "ros lim", "jo", "vera co", "raf", "so pra"]).copied();
            let caminho = format!("/pacientes?busca={}", termo.unwrap_or("mar").replace(' ', "%20"));
            t.pedidor.pede(p, "buscar paciente", Method::GET, &caminho, None, None).await?;
        } else if caiu_em(m.ficha) {
            let caminho = format!("/pacientes/{}", p.id(5, 1 + s.ate(t.pacientes)));
            t.pedidor.pede(p, "ficha", Method::GET, &caminho, None, None).await?;
        } else if caiu_em(m.linha) {
            let caminho = format!("/pacientes/{}/linha", p.id(5, 1 + s.ate(t.pacientes)));
            t.pedidor.pede(p, "linha do tempo", Method::GET, &caminho, None, None).await?;
        } else if caiu_em(m.le) {
            le(t, p, s).await?;
        } else if caiu_em(m.receita) {
            receita(t, p, s).await?;
        } else if caiu_em(m.situacao) {
            situacao(t, p, s).await?;
        } else if caiu_em(m.marca) {
            marca(t, p, s).await?;
        } else if caiu_em(m.escreve) {
            escreve(t, p, s, &mut mesa).await?;
        } else {
            agenda(t, p, &mut mesa).await?;
        }
        t.pausa(s).await;
    }
    Ok(())
}

async fn agenda(t: &Turno, p: &Pessoa, mesa: &mut Mesa) -> Resultado<()> {
    let caminho = format!("/agenda?de={0}&ate={0}", t.hoje);
    let v = t.pedidor.pede(p, "agenda do dia", Method::GET, &caminho, None, mesa.etag.as_deref()).await?;
    if v.codigo == 200 {
        for c in v.corpo["compromissos"].as_array().into_iter().flatten() {
            t.anota(p, c);
        }
        mesa.etag = v.etag;
    }
    Ok(())
}

async fn situacao(t: &Turno, p: &Pessoa, s: &mut Sorte) -> Resultado<()> {
    let Some((id, c)) = t.escolhe(p, s, |c| matches!(c.situacao.as_str(), "marcado" | "confirmado")) else {
        return Ok(());
    };
    let para = if c.situacao == "marcado" { "confirmado" } else { "chegou" };
    t.vai_mudar(p, id, c.versao + 1);
    let caminho = format!("/agenda/compromissos/{id}/situacao");
    let corpo = json!({ "versao": c.versao, "para": para });
    let v = t.pedidor.pede(p, "mudar situação", Method::POST, &caminho, Some(&corpo), None).await?;
    if v.codigo < 300 {
        t.anota(p, &v.corpo);
    }
    Ok(())
}

async fn marca(t: &Turno, p: &Pessoa, s: &mut Sorte) -> Resultado<()> {
    let (prof, tipo) = (p.id(2, 1 + s.ate(u64::from(PROFISSIONAIS))), p.id(4, 1 + s.ate(3)));
    let de = t.hoje + time::Duration::days(1 + i64::try_from(s.ate(20))?);
    let caminho = format!("/agenda/vagas?profissional_id={prof}&tipo_id={tipo}&de={de}&dias=7");
    let v = t.pedidor.pede(p, "procurar vaga", Method::GET, &caminho, None, None).await?;
    let vagas = v.corpo["itens"].as_array().cloned().unwrap_or_default();
    let Some(vaga) = s.um(&vagas) else { return Ok(()) };
    // Lê as opções e toca numa.
    tokio::time::sleep(Duration::from_millis(800 + s.ate(1500)).div_f64(t.ritmo)).await;
    let id = novo_id();
    let corpo = json!({
        "id": id, "paciente_id": p.id(5, 1 + s.ate(t.pacientes)), "profissional_id": prof,
        "sala_id": vaga["sala_id"], "tipo_id": tipo, "inicio": vaga["inicio"],
    });
    t.vai_mudar(p, id, 1);
    t.pedidor.pede(p, "marcar", Method::POST, "/agenda/compromissos", Some(&corpo), None).await?;
    Ok(())
}

async fn escreve(t: &Turno, p: &Pessoa, s: &mut Sorte, mesa: &mut Mesa) -> Resultado<()> {
    let Some((id, versao, texto)) = &mut mesa.atendimento else {
        let eu = p.id(2, u64::from(p.numero));
        let meu =
            |c: &Cartao| c.profissional == eu && matches!(c.situacao.as_str(), "atendimento" | "chegou");
        let Some((comp, c)) = t.escolhe(p, s, meu) else { return Ok(()) };
        if c.situacao == "chegou" {
            t.vai_mudar(p, comp, c.versao + 1);
        }
        let corpo = json!({ "id": novo_id(), "compromisso_id": comp });
        let v =
            t.pedidor.pede(p, "abrir atendimento", Method::POST, "/atendimentos", Some(&corpo), None).await?;
        if let (Some(id), Some(versao)) = (uuid(&v.corpo["id"]), v.corpo["versao"].as_i64()) {
            let texto = v.corpo["texto"].as_str().unwrap_or("").to_owned();
            mesa.atendimento = Some((id, versao, texto));
        }
        return Ok(());
    };
    // O texto cresce como numa consulta de verdade, e vai inteiro a cada vez.
    if texto.len() < 6000 {
        texto.push_str("Refere melhora parcial, dorme bem, sem febre. Dor ao dobrar o corpo para a frente. ");
    }
    let corpo = json!({
        "versao": versao, "texto": texto, "exame": {},
        "marcas": [{ "id": "m1", "regiao": "lombar", "lado": "direito", "tipo": "dor", "forca": 1 + s.ate(9), "desde": "ontem", "nota": "" }],
    });
    let caminho = format!("/atendimentos/{id}/rascunho");
    let v = t.pedidor.pede(p, "salvar rascunho", Method::PUT, &caminho, Some(&corpo), None).await?;
    match (v.codigo, v.corpo["versao"].as_i64()) {
        (200, Some(n)) => *versao = n,
        // A mesma pessoa em outro aparelho, ou uma rodada anterior: abre de novo e segue.
        (409, _) => mesa.atendimento = None,
        _ => {}
    }
    Ok(())
}

/// Abre um atendimento já encerrado de hoje. O servidor só responde depois de gravar quem leu.
async fn le(t: &Turno, p: &Pessoa, s: &mut Sorte) -> Resultado<()> {
    let Some((comp, _)) = t.escolhe(p, s, |c| c.situacao == "finalizado") else { return Ok(()) };
    // `semear` dá ao atendimento o mesmo número do compromisso.
    let (_, _, _, resto) = comp.as_fields();
    let n = resto[4..].iter().fold(0, |n, b| n << 8 | u64::from(*b));
    let caminho = format!("/atendimentos/{}", p.id(7, n));
    t.pedidor.pede(p, "ler atendimento", Method::GET, &caminho, None, None).await?;
    Ok(())
}

/// Procura o remédio, grava o rascunho, ajusta, lê os avisos e assina com PIN.
async fn receita(t: &Turno, p: &Pessoa, s: &mut Sorte) -> Resultado<()> {
    let termo = s.um(&["amox", "para", "losa", "sert"]).copied().unwrap_or("para");
    let v = t
        .pedidor
        .pede(p, "buscar remédio", Method::GET, &format!("/medicamentos?busca={termo}"), None, None)
        .await?;
    let Some(m) = v.corpo["itens"].as_array().and_then(|l| l.first()).cloned() else { return Ok(()) };
    let mut item = json!({ "medicamento_id": m["id"], "nome": m["nome"], "unidade": m["unidade"], "tipo": m["tipo"], "instrucao": "" });
    let pausa = async |s: &mut Sorte| {
        tokio::time::sleep(Duration::from_millis(1000 + s.ate(1500)).div_f64(t.ritmo)).await;
    };
    pausa(s).await;
    // Um em nove pacientes tem alergia a penicilina: o aviso que trava aparece de verdade.
    let corpo =
        json!({ "id": novo_id(), "paciente_id": p.id(5, 1 + s.ate(t.pacientes)), "itens": [item.clone()] });
    let r = t.pedidor.pede(p, "criar receita", Method::POST, "/receitas", Some(&corpo), None).await?;
    let Some(id) = uuid(&r.corpo["id"]) else { return Ok(()) };
    pausa(s).await;
    for (k, v) in [("dose", 1), ("vezes", 2), ("dias", 7), ("quantidade", 14)] {
        item[k] = json!(v);
    }
    let corpo = json!({ "versao": r.corpo["versao"], "itens": [item] });
    let r = t
        .pedidor
        .pede(p, "ajustar receita", Method::PUT, &format!("/receitas/{id}"), Some(&corpo), None)
        .await?;
    pausa(s).await;
    let cientes: Vec<Value> = r.corpo["avisos"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| json!({ "id": a["id"], "justificativa": "Conferido com o paciente, uso anterior sem reação." }))
        .collect();
    let corpo = json!({ "versao": r.corpo["versao"], "pin": crate::PIN, "cientes": cientes });
    let caminho = format!("/receitas/{id}/assinar");
    t.pedidor.pede(p, "assinar com PIN", Method::POST, &caminho, Some(&corpo), None).await?;
    Ok(())
}
