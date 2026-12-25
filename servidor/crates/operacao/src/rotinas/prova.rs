//! A prova no passado: o que a rotina teria feito com os dados de verdade da clínica, antes de alguém ligar. Não grava
//! nada, e usa a mesma conta do relógio.

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, banco::Tx, erro::Corpo, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{Date, Duration, OffsetDateTime, Time};
use uuid::Uuid;

use super::{
    Cena, MODULO, alvos,
    caminho::{Alvo, Evento, Plano, Que, Rotina, Trecho, exageros, planeja},
    gatilhos::{Fazer, Gatilho, Nivel, Passo, acha, numera},
    ja_pediram, ja_receberam, na_hora_boa,
};
use crate::tipos::{Dia, Hora};

/// Quantos nomes a linha do tempo mostra sem ninguém abrir um dia.
const NOMES: usize = 40;

#[derive(Deserialize)]
pub struct Provar {
    /// A rotina que já existe, para ela não contar com ela mesma.
    regra_id: Option<Uuid>,
    quando: String,
    passos: Option<Vec<Passo>>,
    #[serde(default = "prepara")]
    nivel: Nivel,
    profissional_id: Option<Uuid>,
    dias: u16,
    /// Abre um dia da linha do tempo, com todo mundo dele.
    dia: Option<Dia>,
}
fn prepara() -> Nivel {
    Nivel::Prepara
}

pub struct Passado {
    pub alvos: Vec<Alvo>,
    pub plano: Plano,
    solto: Plano,
    antes: super::caminho::Antes,
    de: OffsetDateTime,
}

/// O maior passo para trás e para a frente, em dias inteiros, com folga: é o tanto que a busca precisa se abrir.
pub fn alcance(passos: &[Passo]) -> (Duration, Duration) {
    let (menor, maior) = passos.iter().map(Passo::ordem).fold((0, 0), |(a, b), o| (a.min(o), b.max(o)));
    (
        Duration::minutes(i64::from(maior)) + Duration::days(2),
        Duration::minutes(i64::from(-menor)) + Duration::days(2),
    )
}

pub async fn no_passado(
    tx: &mut Tx,
    cena: &Cena,
    fuso: &str,
    r: Rotina<'_>,
    profissional: Option<Uuid>,
    dias: u16,
    fora: Option<Uuid>,
) -> Resposta<Passado> {
    let hoje = cena.agora.date().with_time(Time::MIDNIGHT).assume_offset(cena.off);
    let de = hoje - Duration::days(dias.into());
    let (atras, frente) = alcance(r.passos);
    let mut alvos = alvos::le(tx, r.g, de - atras, cena.agora + frente, profissional, fuso).await?;
    na_hora_boa(tx, cena, &mut alvos).await?;
    ja_pediram(tx, r.g, &mut alvos, cena.agora).await?;
    let antes = ja_receberam(tx, de, cena.agora, cena.off, fora).await?;
    let t = Trecho { de, ate: cena.agora, off: cena.off, sai_agora: false };
    let ja = HashSet::new();
    let plano = planeja(r, &alvos, &cena.freios, t, &antes, &ja);
    let solto = planeja(r, &alvos, &cena.freios.solto(), t, &antes, &ja);
    Ok(Passado { alvos, plano, solto, antes, de })
}

impl Passado {
    fn vai(&self) -> impl Iterator<Item = &Evento> {
        self.plano.eventos.iter().filter(|e| e.que == Que::Vai)
    }

    /// Quantas por dia, nos dias em que houve alguma. É contra isto que o freio de fora do normal compara depois.
    #[allow(clippy::cast_precision_loss)]
    pub fn normal(&self) -> Value {
        let mut dias: HashMap<Date, usize> = HashMap::new();
        for e in self.vai() {
            *dias.entry(e.quando.date()).or_default() += 1;
        }
        let total: usize = dias.values().sum();
        let media = if dias.is_empty() { 0.0 } else { total as f64 / dias.len() as f64 };
        json!({ "media": (media * 10.0).round() / 10.0, "pico": dias.values().max().copied().unwrap_or(0) })
    }

    /// Por pessoa, as mensagens de antes e as desta rotina, na mesma régua.
    fn por_pessoa(&self, plano: &Plano, passos: &[Passo]) -> HashMap<String, Vec<OffsetDateTime>> {
        let mut m: HashMap<String, Vec<OffsetDateTime>> = HashMap::new();
        for e in
            plano.eventos.iter().filter(|e| e.que == Que::Vai && passos[e.passo].fazer == Fazer::Mensagem)
        {
            if let Some(q) = &self.alvos[e.alvo].quem {
                m.entry(q.clone()).or_default().push(e.quando);
            }
        }
        for (q, l) in &mut m {
            if let Some(a) = self.antes.por_pessoa.get(q) {
                l.extend(a.iter().filter(|t| **t >= self.de));
            }
        }
        m
    }

    /// O que dá para dizer com os números na mão, e só isso.
    fn fatos(&self, g: &Gatilho) -> Vec<String> {
        let mut l = vec![];
        let tocados: HashSet<usize> = self.vai().map(|e| e.alvo).collect();
        let conta = |fim: &str| {
            let (mut todos, mut com) = (0, 0);
            for (i, a) in self.alvos.iter().enumerate() {
                if a.fim.as_deref() == Some(fim)
                    && (self.de..=self.de + Duration::days(400)).contains(&a.ancora)
                {
                    todos += 1;
                    com += usize::from(tocados.contains(&i));
                }
            }
            (todos, com)
        };
        if g.id == "r_confirma" {
            let (faltas, com) = conta("faltou");
            if faltas > 0 {
                l.push(format!(
                    "{} no período. {} {} recebido o lembrete antes.",
                    plural(faltas, "pessoa faltou", "pessoas faltaram"),
                    if com == faltas { "Todas".to_owned() } else { com.to_string() },
                    if com == 1 && com != faltas { "teria" } else { "teriam" }
                ));
            }
        }
        if g.id == "r_vaga" {
            let vagas: HashSet<Uuid> = self.alvos.iter().map(|a| a.sobre).collect();
            let cheias: HashSet<Uuid> =
                self.alvos.iter().filter(|a| a.fim.is_some()).map(|a| a.sobre).collect();
            if !vagas.is_empty() {
                l.push(format!(
                    "{} com gente na espera. {} depois.",
                    plural(vagas.len(), "horário abriu", "horários abriram"),
                    if cheias.len() == 1 {
                        "1 foi ocupado".into()
                    } else {
                        format!("{} foram ocupados", cheias.len())
                    }
                ));
            }
        } else if self.plano.pararam > 0 {
            l.push(format!(
                "{} antes da hora: o caminho para quando {}.",
                plural(self.plano.pararam, "caso se resolveu", "casos se resolveram"),
                g.para_quando
            ));
        }
        let na_hora: HashSet<&String> = self
            .vai()
            .map(|e| &self.alvos[e.alvo])
            .filter(|a| a.hora_boa.is_some())
            .filter_map(|a| a.quem.as_ref())
            .collect();
        if !na_hora.is_empty() {
            l.push(format!(
                "{} na hora em que costuma responder.",
                plural(na_hora.len(), "pessoa receberia", "pessoas receberiam")
            ));
        }
        l
    }
}

pub fn plural(n: usize, um: &str, uns: &str) -> String {
    format!("{n} {}", if n == 1 { um } else { uns })
}

pub async fn prova(State(app): State<App>, Quem(s): Quem, Corpo(p): Corpo<Provar>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    app.exige_modulo(&s, MODULO).await?;
    let g = acha(&p.quando).ok_or_else(|| Erro::invalido("regra_desconhecida", "Escolha o que acontece."))?;
    if ![30, 90].contains(&p.dias) {
        return Err(Erro::invalido("periodo", "Escolha 30 ou 90 dias."));
    }
    let mut passos = g.confere(p.passos.unwrap_or_else(|| g.passos.to_vec()), p.nivel)?;
    numera(&mut passos, -1);
    let ajustes = app.ajustes(s.clinica.id).await?;
    let mut tx = app.tx(&s).await?;
    let cena = Cena::le(&mut tx, &s.clinica.fuso, OffsetDateTime::now_utc()).await?.com(&ajustes);
    if !cena.serve(g, &ajustes) {
        return Err(Erro::ModuloDesligado);
    }
    let de_quem: Option<String> = sqlx::query_scalar("select curto from profissionais where id = $1")
        .bind(p.profissional_id)
        .fetch_optional(&mut *tx)
        .await?;
    if p.profissional_id.is_some() && de_quem.is_none() {
        return Err(Erro::NaoEncontrado);
    }
    let r = Rotina { g, passos: &passos };
    let x = no_passado(&mut tx, &cena, &s.clinica.fuso, r, p.profissional_id, p.dias, p.regra_id).await?;
    tx.commit().await?;
    let ve_nome = s.permissoes.tem(Permissao::VerFichaPaciente)
        && (g.id != "r_conta" || s.permissoes.tem(Permissao::VerFinanceiro));
    let mut v = conta(&x, r, &cena, p.dias, p.dia.map(|d| d.0), ve_nome);
    v["frase"] = g.frase(&cena.voz, &passos, p.nivel, de_quem.as_deref()).into();
    v["gravou"] = false.into();
    Ok(Json(v))
}

fn conta(x: &Passado, r: Rotina<'_>, cena: &Cena, dias: u16, dia: Option<Date>, ve_nome: bool) -> Value {
    let Rotina { g, passos } = r;
    let eventos = &x.plano.eventos;
    let (mut mensagens, mut tarefas, mut segurou, mut esperou) = (0, 0, 0, 0);
    let mut pessoas = HashSet::new();
    // Um ponto por meia hora de cada dia: a tela desenha o período sem receber mil nomes.
    let mut pontos: BTreeMap<(Date, i16), [usize; 3]> = BTreeMap::new();
    let mut por_dia: BTreeMap<Date, usize> = BTreeMap::new();
    let mut motivos: BTreeMap<&str, usize> = BTreeMap::new();
    for e in eventos {
        let meia = i16::from(e.quando.hour()) * 60 + i16::from(e.quando.minute()) / 30 * 30;
        let p = pontos.entry((e.quando.date(), meia)).or_default();
        match (&e.que, passos[e.passo].fazer) {
            (Que::Vai, f) => {
                *por_dia.entry(e.quando.date()).or_default() += 1;
                if f == Fazer::Mensagem {
                    mensagens += 1;
                    p[0] += 1;
                    pessoas.extend(x.alvos[e.alvo].quem.clone());
                } else {
                    tarefas += 1;
                    p[1] += 1;
                }
            }
            (q, _) => {
                p[2] += 1;
                match q {
                    Que::Segura(t) => {
                        segurou += 1;
                        *motivos
                            .entry(if t.starts_with("Já tinha") {
                                "Já tinha recebido o bastante em sete dias."
                            } else {
                                t
                            })
                            .or_default() += 1;
                    }
                    _ => esperou += 1,
                }
            }
        }
    }
    let ex = exageros(
        &x.por_pessoa(&x.solto, passos),
        &x.por_pessoa(&x.plano, passos),
        cena.off,
        cena.freios.semana,
    );
    let dono: HashMap<&str, &Alvo> = x.alvos.iter().filter_map(|a| Some((a.quem.as_deref()?, a))).collect();
    let exagero: Vec<Value> = ex
        .iter()
        .take(12)
        .map(|e| {
            let a = dono.get(e.quem.as_str());
            json!({ "nome": a.and_then(|a| a.nome.as_ref()).filter(|_| ve_nome), "seriam": e.seriam, "em_dias": e.em_dias,
                "recebe": e.recebe, "horas": e.horas.iter().map(|t| Hora(*t)).collect::<Vec<_>>() })
        })
        .collect();
    let do_dia = eventos.iter().filter(|e| dia.is_none_or(|d| e.quando.date() == d));
    let mostra: Vec<&Evento> =
        if dia.is_some() { do_dia.take(300).collect() } else { do_dia.rev().take(NOMES).collect() };
    let casos: Vec<Value> = mostra
        .into_iter()
        .map(|e| {
            let a = &x.alvos[e.alvo];
            let (que, porque) = match &e.que {
                Que::Vai => ("vai", None),
                Que::Segura(t) => ("segura", Some(t.as_str())),
                Que::Espera => ("espera", Some("O dia já tinha chegado ao teto. Ficaria para o dia seguinte.")),
            };
            json!({ "quando": Hora(e.quando), "nome": a.nome.as_ref().filter(|_| ve_nome), "paciente_id": a.paciente_id.filter(|_| ve_nome),
                "passo": e.passo, "faz": passos[e.passo].fazer, "que": que, "porque": porque,
                "texto": ve_nome.then(|| cena.escreve(g, &passos[e.passo], e.passo, a, e.quando)) })
        })
        .collect();
    let maior = por_dia.iter().max_by_key(|(d, n)| (**n, std::cmp::Reverse(**d)));
    json!({
        "dias": dias, "de": Dia(x.de.date()), "ate": Dia(cena.agora.date()),
        "mensagens": mensagens, "tarefas": tarefas, "pessoas": pessoas.len(), "segurou": segurou, "esperou": esperou,
        "motivos": motivos.iter().map(|(t, n)| json!({ "texto": t, "quantos": n })).collect::<Vec<_>>(),
        "pararam": x.plano.pararam, "normal": x.normal(),
        "maior_dia": maior.map(|(d, n)| json!({ "dia": Dia(*d), "quantos": n })),
        "pontos": pontos.iter().map(|((d, m), [vai, tarefa, segura])| json!({ "dia": Dia(*d), "min": m, "vai": vai,
            "tarefa": tarefa, "segura": segura })).collect::<Vec<_>>(),
        "exageros": exagero, "quantos_exageros": ex.len(), "fatos": x.fatos(g), "casos": casos,
        "freios": { "semana": cena.freios.semana, "dia": cena.freios.dia, "de": cena.freios.de, "ate": cena.freios.ate },
    })
}
