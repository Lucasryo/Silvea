//! Lê a frase que a pessoa escreveu e devolve a regra desenhada. É por listas de palavras, sem modelo de fora: o que
//! não reconhece, diz que não reconheceu, e nunca adivinha.

use std::ops::Range;

use axum::{Json, extract::State};
use nucleo::{App, Permissao, Resposta, erro::Corpo, sessao::Quem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    Cena, MODULO,
    gatilhos::{Fazer, Gatilho, Lado, Nivel, Para, Passo, acha, numera, relogio, tempo},
};
use crate::{frases, tipos::exige_texto};

/// Um pedaço da frase que virou alguma coisa, para a tela sublinhar o que entendeu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Trecho {
    pub de: usize,
    pub ate: usize,
    pub o_que: &'static str,
}

#[derive(Debug, Default)]
pub struct Lido {
    pub gatilho: Option<&'static str>,
    /// Uma das regras que a tela cumpre na hora, com o limite.
    pub regra: Option<(&'static str, Option<i32>, &'static str)>,
    pub passos: Vec<Passo>,
    pub nivel: Option<Nivel>,
    pub trechos: Vec<Trecho>,
    /// Palavras que pareciam importantes e ninguém entendeu.
    pub sobrou: Vec<String>,
    pub avisos: Vec<&'static str>,
}

struct Palavra {
    /// Sem acento e minúscula.
    t: String,
    de: usize,
    ate: usize,
    usada: bool,
}

fn sem_acento(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }
}

/// `de` e `ate` contam letras, como a tela conta.
fn palavras(t: &str) -> Vec<Palavra> {
    let mut l: Vec<Palavra> = vec![];
    let mut atual: Option<Palavra> = None;
    for (i, c) in t.chars().enumerate() {
        let c = sem_acento(c.to_lowercase().next().unwrap_or(c));
        if c.is_alphanumeric() || matches!(c, ':' | '-') && atual.is_some() {
            let p = atual.get_or_insert(Palavra { t: String::new(), de: i, ate: i, usada: false });
            p.t.push(c);
            p.ate = i + 1;
        } else {
            l.extend(atual.take());
        }
    }
    l.extend(atual);
    for p in &mut l {
        while p.t.ends_with([':', '-']) {
            p.t.pop();
            p.ate -= 1;
        }
    }
    l
}

/// Acha uma sequência. `*` no fim da palavra aceita qualquer terminação, e `_` pula uma.
fn acha_seq(l: &[Palavra], seq: &str, desde: usize) -> Option<Range<usize>> {
    let s: Vec<&str> = seq.split(' ').collect();
    (desde..(l.len() + 1).saturating_sub(s.len())).map(|i| i..i + s.len()).find(|r| {
        s.iter().zip(&l[r.clone()]).all(|(q, p)| match q.strip_suffix('*') {
            _ if *q == "_" => true,
            Some(ini) => p.t.starts_with(ini),
            None => p.t == *q,
        })
    })
}

fn numero(t: &str) -> Option<i32> {
    const N: [&str; 16] = [
        "zero", "um", "dois", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove", "dez", "onze",
        "doze", "treze", "quatorze", "quinze",
    ];
    t.parse().ok().filter(|n| (0..=999).contains(n)).or_else(|| {
        N.iter().position(|n| *n == t).and_then(|n| i32::try_from(n).ok()).or(match t {
            "uma" => Some(1),
            "duas" => Some(2),
            "vinte" => Some(20),
            "trinta" => Some(30),
            _ => None,
        })
    })
}

/// Do mais certo para o mais solto: a primeira que casa vence. `confirmou` vence `horário`.
#[rustfmt::skip]
const ASSUNTOS: &[(&str, &[&str])] = &[
    ("r_estoque", &["estoque", "material _ acaba*", "acabando", "acabar _ material", "insumo*"]),
    ("r_resumo", &["resumo*", "agenda de amanha", "dia de amanha", "agenda do dia seguinte", "como vai ser _ dia"]),
    ("r_aniversario", &["aniversari*", "parabens", "faz anos"]),
    ("r_preparo", &["preparo*", "jejum"]),
    ("r_orcamento", &["orcamento*", "proposta*"]),
    ("r_vaga", &["lista de espera", "horario vag*", "horario que abri*", "vaga*", "abrir um horario", "abre um horario", "abriu um horario",
        "preencha _ horario*", "quem espera", "na espera"]),
    ("r_confirma", &["nao confirm*", "nao respond* a confirmacao", "confirm*", "lembrete*", "lembre da consulta", "lembrar da consulta"]),
    ("r_conta", &["conta* em aberto", "conta* aberta*", "conta* venc*", "parcela*", "nao pag*", "em atraso", "deve*", "cobranca*", "cobre*", "conta*", "pagamento*"]),
    ("r_falta", &["falt*", "nao vei*", "nao compare*", "nao apare*", "furou", "furaram"]),
    ("r_retorno", &["retorno*", "revisao", "nao volt*", "precisa voltar", "sumi*"]),
];

/// O que não carrega sentido e pode sobrar sem aviso.
const SOLTAS: &str = " a o as os e de da do das dos em no na nos nas para pra por com que quem quando se um uma uns umas ao aos ate \
 mais menos ja nao ainda ele ela eles elas eu nos me lhe seu sua seus suas esse essa este esta isso isto cada todo toda todos todas \
 favor quero queria gostaria preciso silvea sistema faca fazer favor sempre so somente ate tambem entao ali la mesmo mesma vez \
 paciente pacientes cliente clientes pessoa pessoas tutor tutores animal animais consulta consultas sessao sessoes horario horarios \
 atendimento atendimentos clinica gente dele dela deles seja for foi ficar fica esta estao estiver tiver tem ter dia dias hora horas minuto \
 minutos semana semanas mes meses depois antes apos avise avisa avisar mande manda mandar envie enviar mensagem mensagens recado \
 lembre lembrar pergunte perguntar whatsapp caso apenas alguem ou qual pelo pela sobre entre atende atendem passar passou tentar tente \
 fez faz feito novamente volta novo outra outro liga ligar remarcar remarque chame chamar ofereca oferecer oferta ofereco parabenize deseje exame exames item itens nosso nossa dr dra doutor doutora ";

fn marca(l: &mut [Palavra], r: Range<usize>, o_que: &'static str, sai: &mut Vec<Trecho>) {
    sai.push(Trecho { de: l[r.start].de, ate: l[r.end - 1].ate, o_que });
    for p in &mut l[r] {
        p.usada = true;
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Pedaco {
    dias: Option<i16>,
    hora: Option<i16>,
    min: Option<i32>,
    onde: usize,
}

/// `às 16h`, `16:30`, `4 da tarde`, `meio-dia`.
fn le_hora(l: &[Palavra], i: usize) -> Option<(i16, Range<usize>)> {
    let p = l[i].t.as_str();
    if matches!(p, "meio-dia" | "meiodia") {
        return Some((720, i..i + 1));
    }
    if p == "meio" && l.get(i + 1).is_some_and(|x| x.t == "dia") {
        return Some((720, i..i + 2));
    }
    let com_as = i > 0 && matches!(l[i - 1].t.as_str(), "as" | "a" | "pelas" | "das" | "ate" | "la");
    let (h, m) = if let Some((h, m)) = p.split_once([':', 'h']) {
        (
            h.parse::<i16>().ok()?,
            if m.is_empty() { 0 } else { m.trim_end_matches("min").parse::<i16>().ok()? },
        )
    } else if com_as {
        (i16::try_from(numero(p)?).ok()?, 0)
    } else {
        return None;
    };
    let mut fim = i + 1;
    if !p.contains([':', 'h']) && l.get(fim).is_some_and(|x| matches!(x.t.as_str(), "horas" | "hora" | "h")) {
        // "às 3 horas antes" é tempo corrido, não relógio.
        if l.get(fim + 1).is_some_and(|x| matches!(x.t.as_str(), "antes" | "depois")) {
            return None;
        }
        fim += 1;
    }
    let mut h = h;
    if l.get(fim).is_some_and(|x| x.t == "da")
        && let Some(turno) = l.get(fim + 1).map(|x| x.t.as_str())
        && matches!(turno, "manha" | "tarde" | "noite")
    {
        if turno != "manha" && h < 12 {
            h += 12;
        }
        fim += 2;
    }
    let ini = if i > 0 && matches!(l[i - 1].t.as_str(), "as" | "pelas") { i - 1 } else { i };
    ((0..24).contains(&h) && (0..60).contains(&m)).then(|| (h * 60 + m, ini..fim))
}

/// `3 horas antes`, `dois dias depois`, `depois de uma semana`, `em 3 dias`, `véspera`, `no dia seguinte`.
fn le_distancia(l: &[Palavra], i: usize, para_tras: bool) -> Option<(Pedaco, Range<usize>)> {
    for (seq, dias) in [
        ("na vespera", -1),
        ("vespera", -1),
        ("no dia anterior", -1),
        ("do dia anterior", -1),
        ("dia anterior", -1),
        ("no dia seguinte", 1),
        ("do dia seguinte", 1),
        ("dia seguinte", 1),
        ("no mesmo dia", 0),
        ("mesmo dia", 0),
        ("no dia", 0),
    ] {
        if acha_seq(l, seq, i).is_some_and(|r| r.start == i) {
            let n = seq.split(' ').count();
            return Some((Pedaco { dias: Some(dias), onde: i, ..Pedaco::default() }, i..i + n));
        }
    }
    let n = numero(&l[i].t)?;
    let unidade = l.get(i + 1)?.t.as_str();
    let min = match unidade {
        "minuto" | "minutos" | "min" => n,
        "hora" | "horas" | "h" => n * 60,
        "dia" | "dias" => n * 1440,
        "semana" | "semanas" => n * 7 * 1440,
        "mes" | "meses" => n * 30 * 1440,
        _ => return None,
    };
    let (mut ini, mut fim) = (i, i + 2);
    let antes_dele = |k: usize| i.checked_sub(k).map_or("", |j| l[j].t.as_str());
    let depois = l.get(fim).map_or("", |x| x.t.as_str());
    let sinal = if depois == "antes" {
        fim += 1;
        -1
    } else if matches!(depois, "depois" | "apos") {
        fim += 1;
        1
    } else if matches!(antes_dele(1), "apos" | "em" | "ha") {
        ini -= 1;
        1
    } else if matches!(antes_dele(1), "de") && antes_dele(2) == "depois" {
        ini -= 2;
        1
    } else if para_tras {
        -1
    } else {
        1
    };
    let p = if min >= 1440 {
        Pedaco { dias: i16::try_from(sinal * min / 1440).ok(), onde: i, ..Pedaco::default() }
    } else {
        Pedaco { min: Some(sinal * min), onde: i, ..Pedaco::default() }
    };
    Some((p, ini..fim))
}

fn tempos(l: &mut [Palavra], para_tras: bool, sai: &mut Vec<Trecho>) -> Vec<Pedaco> {
    let mut v: Vec<Pedaco> = vec![];
    let mut i = 0;
    while i < l.len() {
        if l[i].usada {
            i += 1;
        } else if let Some((p, r)) = le_distancia(l, i, para_tras) {
            i = r.end;
            marca(l, r, "quando", sai);
            // A hora dita antes do dia, "às 16h do dia anterior", é do mesmo passo.
            match v.last_mut() {
                Some(u)
                    if u.dias.is_none() && u.min.is_none() && p.dias.is_some() && p.onde - u.onde <= 4 =>
                {
                    u.dias = p.dias;
                }
                _ => v.push(p),
            }
        } else if let Some((h, r)) = le_hora(l, i) {
            i = r.end;
            marca(l, r.clone(), "quando", sai);
            match v.last_mut() {
                Some(u) if u.hora.is_none() && u.min.is_none() && r.start - u.onde <= 5 => u.hora = Some(h),
                _ => v.push(Pedaco { hora: Some(h), onde: r.start, ..Pedaco::default() }),
            }
        } else {
            i += 1;
        }
    }
    v
}

/// O que cada passo faz: a palavra mais perto dele, para trás, decide.
fn quem_faz(l: &[Palavra]) -> Vec<(usize, Fazer, Option<Para>)> {
    let mut v: Vec<(usize, Fazer, Option<Para>)> = vec![];
    for (seq, f, p) in [
        ("ligue", Fazer::Tarefa, Some(Para::Recepcao)),
        ("ligar", Fazer::Tarefa, Some(Para::Recepcao)),
        ("telefone*", Fazer::Tarefa, Some(Para::Recepcao)),
        ("tarefa*", Fazer::Tarefa, Some(Para::Recepcao)),
        ("avis* a recepcao", Fazer::Tarefa, Some(Para::Recepcao)),
        ("avis* o financeiro", Fazer::Tarefa, Some(Para::Financeiro)),
        ("avis* a gerencia", Fazer::Tarefa, Some(Para::Gerencia)),
        ("avis* quem atende", Fazer::Tarefa, Some(Para::Quem)),
        ("mensage*", Fazer::Mensagem, None),
        ("mand*", Fazer::Mensagem, None),
        ("envi*", Fazer::Mensagem, None),
        ("pergunt*", Fazer::Mensagem, None),
        ("lembr*", Fazer::Mensagem, None),
        ("ofere*", Fazer::Mensagem, None),
        ("cham*", Fazer::Mensagem, None),
        ("avis* quem", Fazer::Mensagem, None),
        ("avis* o paciente", Fazer::Mensagem, None),
    ] {
        let mut i = 0;
        while let Some(r) = acha_seq(l, seq, i) {
            i = r.start + 1;
            if !v.iter().any(|(j, ..)| *j == r.start) {
                v.push((r.start, f, p));
            }
        }
    }
    v.sort_by_key(|x| x.0);
    v
}

fn le_nivel(l: &mut [Palavra], sai: &mut Vec<Trecho>) -> Option<Nivel> {
    for (seq, n) in [
        ("so mostr*", Nivel::Mostra),
        ("me mostr*", Nivel::Mostra),
        ("apenas mostr*", Nivel::Mostra),
        ("sem perguntar", Nivel::Sozinha),
        ("sem pedir", Nivel::Sozinha),
        ("sozinh*", Nivel::Sozinha),
        ("automatic*", Nivel::Sozinha),
        ("deix* pront*", Nivel::Prepara),
        ("prepar* e espere", Nivel::Prepara),
        ("espere _ aprovar", Nivel::Prepara),
        ("eu aprov*", Nivel::Prepara),
        ("eu confir*", Nivel::Prepara),
    ] {
        if let Some(r) = acha_seq(l, seq, 0) {
            marca(l, r, "nivel", sai);
            return Some(n);
        }
    }
    None
}

/// As regras que a tela cumpre na hora também se escrevem: `quando esperar mais de 20 minutos, avise quem atende`.
fn le_regra(l: &mut [Palavra], sai: &mut Vec<Trecho>) -> Option<(&'static str, Option<i32>, &'static str)> {
    let (id, r) = [
        ("espera", "espera* mais"),
        ("espera", "esperando mais"),
        ("espera", "esperar mais"),
        ("passa", "consulta passa*"),
        ("passa", "sessao passa*"),
        ("passa", "atras* mais"),
        ("semass", "sem assinar"),
        ("semass", "nao assin*"),
    ]
    .iter()
    .find_map(|(id, seq)| acha_seq(l, seq, 0).map(|r| (*id, r)))?;
    marca(l, r, "o_que", sai);
    let q = frases::quando(id)?;
    let limite = (0..l.len()).find_map(|i| {
        let (p, r) = le_distancia(l, i, false)?;
        Some((p.min.or(p.dias.map(|d| i32::from(d) * 1440))?, r))
    });
    if let Some((_, r)) = &limite {
        marca(l, r.clone(), "quando", sai);
    }
    let acao = if id == "semass" {
        "lembra"
    } else if acha_seq(l, "quem atende", 0).is_some() || acha_seq(l, "dr*", 0).is_some() {
        "quem"
    } else {
        "ligar"
    };
    Some((id, limite.map(|(n, _)| n).or(q.faixa.map(|f| f.inicial)), acao))
}

pub fn le(texto: &str) -> Lido {
    let mut l = palavras(texto);
    let mut r = Lido::default();
    if let Some(x) = le_regra(&mut l, &mut r.trechos) {
        r.regra = Some(x);
        return r;
    }
    r.nivel = le_nivel(&mut l, &mut r.trechos);
    let acoes = quem_faz(&l);
    let achou =
        ASSUNTOS.iter().find_map(|(id, s)| s.iter().find_map(|q| acha_seq(&l, q, 0)).map(|r| (*id, r)));
    if let Some((id, onde)) = achou {
        r.gatilho = Some(id);
        marca(&mut l, onde, "o_que", &mut r.trechos);
    }
    if let Some(g) = r.gatilho.and_then(acha) {
        let t = tempos(&mut l, g.lado == Lado::Antes, &mut r.trechos);
        r.passos = passos(g, &t, &acoes, &mut r.avisos);
        for (i, ..) in &acoes {
            l[*i].usada = true;
        }
    }
    for (seq, aviso) in [
        ("sms", "A Silvea escreve para o WhatsApp da clínica. SMS não existe aqui."),
        ("e-mail*", "A Silvea escreve para o WhatsApp da clínica. E-mail não existe aqui."),
        ("email*", "A Silvea escreve para o WhatsApp da clínica. E-mail não existe aqui."),
        ("desconto*", "A rotina não dá desconto. Quem combina preço é gente."),
        ("cancel*", "A rotina não desmarca ninguém. Ela avisa, e a equipe decide."),
    ] {
        if let Some(x) = acha_seq(&l, seq, 0).filter(|x| !l[x.start].usada) {
            l[x.start].usada = true;
            r.avisos.push(aviso);
        }
    }
    let letras: Vec<char> = texto.chars().collect();
    r.sobrou = l
        .iter()
        .filter(|p| !p.usada && !SOLTAS.contains(&format!(" {} ", p.t)) && numero(&p.t).is_none())
        .map(|p| letras[p.de..p.ate].iter().collect())
        .collect();
    r.trechos.sort_by_key(|t| t.de);
    r
}

fn passos(
    g: &Gatilho,
    t: &[Pedaco],
    acoes: &[(usize, Fazer, Option<Para>)],
    avisos: &mut Vec<&'static str>,
) -> Vec<Passo> {
    let padrao = &g.passos[0];
    let mut v = vec![];
    for p in t.iter().take(super::gatilhos::PASSOS) {
        let (mut fazer, mut para) = acoes
            .iter()
            .rfind(|a| a.0 <= p.onde)
            .or(acoes.first())
            .map_or((padrao.fazer, padrao.para), |a| (a.1, a.2));
        if g.de_casa {
            fazer = Fazer::Tarefa;
            para = para.or(padrao.para);
        }
        let hora = p.hora.or(padrao.hora).unwrap_or(600);
        let mut x = match (p.min, p.dias) {
            (Some(m), _) => Passo::em(m, fazer, para),
            (None, Some(d)) => Passo::no_dia(d, hora, fazer, para),
            (None, None) => Passo::no_dia(padrao.dias.unwrap_or(0), hora, fazer, para),
        };
        if g.lado == Lado::Logo && x.min.is_none() {
            x = Passo::em(5, fazer, para);
        }
        v.push(x);
    }
    if v.is_empty() {
        avisos.push("Você não disse a hora. Pus a que a maioria usa, e dá para trocar.");
        v = g.passos.to_vec();
        if let Some((_, f, p)) = acoes.first().filter(|_| !g.de_casa) {
            v.truncate(1);
            (v[0].fazer, v[0].para) = (*f, *p);
        }
    }
    v
}

#[derive(Deserialize)]
pub struct Frase {
    texto: String,
}

/// Devolve a regra desenhada, o que entendeu, o que faltou e o que sobrou. Não grava nada.
pub async fn entende(State(app): State<App>, Quem(s): Quem, Corpo(f): Corpo<Frase>) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    app.exige_modulo(&s, MODULO).await?;
    let texto = exige_texto(f.texto, 3, 400, "Frase")?;
    let mut lido = le(&texto);
    let ajustes = app.ajustes(s.clinica.id).await?;
    let mut tx = app.tx(&s).await?;
    let cena = Cena::le(&mut tx, &s.clinica.fuso, OffsetDateTime::now_utc()).await?;
    let quem: Vec<(Uuid, String, String)> =
        sqlx::query_as("select id, curto, nome from profissionais where ativo order by ordem, id limit 200")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;

    // O nome de quem atende: "da Marina", "do Dr. Davi". Só vale quando aponta para uma pessoa só.
    let limpa = |t: &str| t.chars().flat_map(char::to_lowercase).map(sem_acento).collect::<String>();
    let ditas: Vec<String> = palavras(&texto).into_iter().map(|p| p.t).collect();
    let dela: Vec<&(Uuid, String, String)> = quem
        .iter()
        .filter(|(_, curto, nome)| {
            let n = limpa(&format!("{curto} {nome}"));
            n.split_whitespace().any(|x| x.len() > 3 && ditas.iter().any(|d| d == x))
        })
        .collect();
    let profissional = if let [p] = dela[..] { Some(p) } else { None };
    if let Some((_, curto, nome)) = profissional {
        let n = limpa(&format!("{curto} {nome}"));
        lido.sobrou.retain(|x| !n.split_whitespace().any(|y| y == limpa(x)));
    }

    if let Some((id, limite, acao)) = lido.regra {
        let r = frases::Regra {
            id: Uuid::nil(),
            quando: id.into(),
            limite,
            acao: acao.into(),
            exceto: None,
            profissional: profissional.map(|p| p.0),
            ligada: true,
        };
        return Ok(Json(json!({
            "entendi": true, "tipo": "regra", "quando": id, "limite": limite, "acao": acao,
            "profissional_id": profissional.map(|p| p.0), "frase": frases::frase(&r, profissional.map(|p| p.1.as_str())),
            "trechos": lido.trechos, "faltou": [], "sobrou": [], "avisos": ["Quem é avisado, e em que caso não vale, você escolhe ao desenhar."],
        })));
    }
    let g = lido.gatilho.and_then(acha);
    let Some(g) = g.filter(|g| cena.serve(g, &ajustes)) else {
        let faltou = if g.is_some() {
            "Entendi o assunto, mas esta parte do sistema está desligada na clínica."
        } else {
            "Faltou o que acontece. Diga, por exemplo, quem não confirmou, quem faltou ou um horário que abriu."
        };
        return Ok(Json(json!({
            "entendi": false, "tipo": null, "trechos": lido.trechos, "faltou": [faltou], "sobrou": lido.sobrou, "avisos": lido.avisos,
        })));
    };
    let pedido = lido.nivel.unwrap_or(Nivel::Prepara);
    let nivel = pedido.min(g.teto);
    let mut faltou = vec![];
    if pedido > g.teto {
        faltou.extend(g.porque_teto.map(str::to_owned));
    }
    let mut passos = match g.confere(lido.passos.clone(), nivel) {
        Ok(p) => p,
        Err(e) => {
            faltou.push(format!("{e} Pus os passos de sempre no lugar."));
            g.passos.to_vec()
        }
    };
    numera(&mut passos, -1);
    Ok(Json(json!({
        "entendi": true, "tipo": "rotina", "quando": g.id, "passos": passos, "nivel": nivel,
        "profissional_id": profissional.map(|p| p.0),
        "frase": g.frase(&cena.voz, &passos, nivel, profissional.map(|p| p.1.as_str())),
        "trechos": lido.trechos, "faltou": faltou, "sobrou": lido.sobrou, "avisos": lido.avisos,
    })))
}

/// As horas e as distâncias que a tela oferece ao tocar num pedaço, já em palavras.
pub fn escolhas(g: &Gatilho) -> Value {
    let horas: Vec<Value> =
        (16..=39).map(|n| n * 30).map(|m: i16| json!({ "hora": m, "texto": relogio(m) })).collect();
    let min: &[i32] =
        if g.lado == Lado::Logo { &[5, 15, 30, 60, 120, 180] } else { &[30, 60, 90, 120, 180, 240, 360] };
    let sinal = if g.lado == Lado::Antes { -1 } else { 1 };
    json!({
        "horas": horas,
        "min": min.iter().map(|m| json!({ "min": m * sinal, "texto": tempo(*m) })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    type Curto = (Option<i16>, Option<i16>, Option<i32>, Fazer);

    fn p(t: &str) -> (Option<&'static str>, Vec<Curto>) {
        let l = le(t);
        (l.gatilho, l.passos.iter().map(|p| (p.dias, p.hora, p.min, p.fazer)).collect())
    }
    use Fazer::{Mensagem as M, Tarefa as T};

    #[test]
    fn a_frase_do_pedido() {
        let t = "avise quem não confirmou até as 16h do dia anterior";
        assert_eq!(p(t), (Some("r_confirma"), vec![(Some(-1), Some(960), None, M)]));
        let l = le(t);
        assert_eq!(l.sobrou, Vec::<String>::new());
        let letras: Vec<char> = t.chars().collect();
        let lidos: Vec<String> = l.trechos.iter().map(|x| letras[x.de..x.ate].iter().collect()).collect();
        assert_eq!(lidos, ["não confirmou", "as 16h", "do dia anterior"]);
    }

    #[test]
    fn caminhos_de_mais_de_um_passo() {
        assert_eq!(
            p(
                "Mande mensagem para quem não confirmou na véspera às 16:30, de novo 3 horas antes e peça para a recepção ligar 1 hora antes"
            ),
            (
                Some("r_confirma"),
                vec![(Some(-1), Some(990), None, M), (None, None, Some(-180), M), (None, None, Some(-60), T)]
            )
        );
        assert_eq!(
            p("Quem faltou: chame no dia seguinte às 10h e outra vez depois de 3 dias"),
            (Some("r_falta"), vec![(Some(1), Some(600), None, M), (Some(3), Some(600), None, M)])
        );
    }

    #[test]
    fn cada_assunto_tem_as_suas_palavras() {
        for (t, id) in [
            ("ofereça o horário vago para a lista de espera", "r_vaga"),
            ("quando alguém desmarcar, chame quem está na espera", "r_vaga"),
            ("lembre quem está com o retorno vencido", "r_retorno"),
            ("orçamento sem resposta há 5 dias, pergunte se ficou dúvida", "r_orcamento"),
            ("avise com jeito quem está com conta em aberto", "r_conta"),
            ("dê parabéns no aniversário", "r_aniversario"),
            ("mande o preparo do exame dois dias antes", "r_preparo"),
            ("mande para quem atende o resumo do dia seguinte às 18h", "r_resumo"),
            ("avise a gerência quando o estoque estiver no fim", "r_estoque"),
            ("chame de volta quem não veio", "r_falta"),
        ] {
            assert_eq!(le(t).gatilho, Some(id), "{t}");
        }
        assert_eq!(p("orçamento sem resposta há 5 dias").1, [(Some(5), Some(600), None, M)]);
        assert_eq!(p("mande o preparo do exame dois dias antes").1, [(Some(-2), Some(600), None, M)]);
    }

    #[test]
    fn diz_o_que_nao_entendeu() {
        let l = le("avise por e-mail quem não confirmou e toque violino");
        assert_eq!(l.gatilho, Some("r_confirma"));
        assert_eq!(l.sobrou, ["toque", "violino"]);
        assert!(l.avisos.iter().any(|a| a.contains("E-mail")));
        let l = le("faça um café");
        assert!(l.gatilho.is_none() && l.regra.is_none());
        assert_eq!(l.sobrou, ["café"]);
        assert_eq!(le("").gatilho, None);
    }

    #[test]
    fn nivel_dito() {
        assert_eq!(le("confirme sozinha na véspera às 16h").nivel, Some(Nivel::Sozinha));
        assert_eq!(le("só mostre quem não confirmou").nivel, Some(Nivel::Mostra));
        assert_eq!(le("deixe pronta a mensagem para quem faltou").nivel, Some(Nivel::Prepara));
    }

    #[test]
    fn as_regras_da_tela_tambem_se_escrevem() {
        assert_eq!(
            le("quando esperar mais de 25 minutos, avise quem atende").regra,
            Some(("espera", Some(25), "quem"))
        );
        assert_eq!(le("receita sem assinar há 2 horas").regra, Some(("semass", Some(120), "lembra")));
    }

    #[test]
    fn horas_de_gente() {
        assert_eq!(p("quem não confirmou às 4 da tarde na véspera").1, [(Some(-1), Some(960), None, M)]);
        assert_eq!(p("quem não confirmou, meio-dia do dia anterior").1, [(Some(-1), Some(720), None, M)]);
        assert_eq!(p("quem não confirmou, 30 minutos antes").1, [(None, None, Some(-30), M)]);
    }

    /// Nada que alguém escreva derruba a leitura.
    #[test]
    fn aguenta_qualquer_texto() {
        for t in [
            "às",
            "- : -",
            "999999999999 dias",
            "às 99h",
            "quem faltou às 900h",
            "quem faltou às 9000:00",
            "3",
            "de de de",
            "12:",
            "h",
            "çãé às 7h07min",
            "ate as",
        ] {
            let _ = le(t);
        }
    }
}
