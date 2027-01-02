//! Da receita, da folha de infusão e do atendimento para o papel. Separa a receita nas folhas que a farmácia pede.

use assinatura::{
    Caneta, Casa,
    dados::{self, Doente, Medico},
    papeis::{self, Papel, Rascunho},
    saude::{self, Documento},
};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{Assinatura, ItemReceita, Peca, Secao, TipoReceita};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json as Jsonb;
use time::Date;
use uuid::Uuid;

use crate::{
    avisos::{Item, Jeito},
    catalogo::Folha,
    cuidado,
    farmacia::{self, Farmacia},
    leitura,
    ritmo::{tem_dias_certos, tempo},
    selo::{self, Assinou},
    texto::{em_partes, palavras},
};

/// Portaria 344, artigo 57: no máximo três substâncias da lista C1 em cada receita.
const CONTROLADOS_POR_FOLHA: usize = 3;

/// Validade e vias quando a clínica não mudou. Quem lista os ajustes é `operacao::ajustes`, com os mesmos números.
const DIAS_ANTIBIOTICO: i64 = 10;
const DIAS_CONTROLE: i64 = 30;
/// Este e as duas vias não mudam por clínica: a fonte está em `farmacia`.
const DIAS_RETIDA: i64 = 90;
const VIAS: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoFolha {
    Simples,
    Antimicrobiano,
    /// Fica na farmácia sem ser antibiótico nem controlado: os de GLP-1.
    Retida,
    ControleEspecial,
    /// Sem remédio nenhum: o que a psicologia prescreve.
    Cuidado,
    /// Talonário oficial, à mão. O sistema só anota o número.
    Notificacao,
}

impl TipoFolha {
    fn de(i: &Item) -> Self {
        match i.folha {
            _ if i.pede_notificacao() => Self::Notificacao,
            Folha::Simples if farmacia::retido(&i.nome) => Self::Retida,
            Folha::Simples => Self::Simples,
            Folha::Antibiotico => Self::Antimicrobiano,
            Folha::Controlado => Self::ControleEspecial,
        }
    }
}

/// Uma folha da receita, como a tela mostra antes e depois de assinar.
#[derive(Debug, Clone, Serialize)]
pub struct FolhaDaReceita {
    pub tipo: TipoFolha,
    /// Posições na lista de itens.
    pub itens: Vec<usize>,
    /// Vias e validade que sairiam agora, à mão. Só no rascunho: depois vale o que está escrito no papel.
    pub vias: Vec<String>,
    pub validade: Option<String>,
    /// O que a farmácia aceita. No rascunho, assinando hoje; depois, no dia em que foi assinada.
    pub farmacia: Option<Farmacia>,
    /// O papel que saiu. Vazio no rascunho e no que é de talonário.
    pub papel: Option<Papel>,
}

/// Na ordem em que a pessoa escreveu, dentro de cada tipo.
#[must_use]
pub fn separa(itens: &[Item], cuidado: bool) -> Vec<(TipoFolha, Vec<usize>)> {
    if cuidado {
        return if itens.is_empty() {
            vec![]
        } else {
            vec![(TipoFolha::Cuidado, (0..itens.len()).collect())]
        };
    }
    let mut sai = vec![];
    for t in [
        TipoFolha::Simples,
        TipoFolha::Antimicrobiano,
        TipoFolha::Retida,
        TipoFolha::ControleEspecial,
        TipoFolha::Notificacao,
    ] {
        let deles: Vec<usize> =
            itens.iter().enumerate().filter(|(_, i)| TipoFolha::de(i) == t).map(|(n, _)| n).collect();
        let cabem = if t == TipoFolha::ControleEspecial { CONTROLADOS_POR_FOLHA } else { itens.len().max(1) };
        sai.extend(deles.chunks(cabem).map(|c| (t, c.to_vec())));
    }
    sai
}

fn numero(ajustes: &Value, chave: &str, padrao: i64) -> i64 {
    ajustes[chave].as_i64().unwrap_or(padrao)
}

fn validade(t: TipoFolha, ajustes: &Value) -> Option<String> {
    let dias = match t {
        TipoFolha::Simples => numero(ajustes, "receita_dias_simples", 0),
        TipoFolha::Antimicrobiano => numero(ajustes, "receita_dias_antibiotico", DIAS_ANTIBIOTICO),
        TipoFolha::Retida => DIAS_RETIDA,
        TipoFolha::ControleEspecial => numero(ajustes, "receita_dias_controle", DIAS_CONTROLE),
        TipoFolha::Notificacao | TipoFolha::Cuidado => 0,
    };
    (dias > 0)
        .then(|| format!("Vale por {dias} {}, a contar de hoje", if dias == 1 { "dia" } else { "dias" }))
}

/// Assinada com certificado é um arquivo só: as vias são coisa do papel de verdade (RDC 1.000/2025, artigo 10).
/// `obrigada`: a farmácia só aceita no papel, e aí são sempre duas, mesmo que a clínica tenha escolhido uma.
fn vias(t: TipoFolha, ajustes: &Value, digital: bool, obrigada: bool) -> Vec<String> {
    let (chave, nomes) = match t {
        TipoFolha::Antimicrobiano | TipoFolha::Retida => {
            ("receita_vias_antibiotico", ["1ª via, paciente", "2ª via, farmácia"])
        }
        TipoFolha::ControleEspecial => ("receita_vias_controle", ["1ª via, farmácia", "2ª via, paciente"]),
        _ => return vec![],
    };
    let uma_so = !obrigada && t != TipoFolha::Retida && numero(ajustes, chave, VIAS) < 2;
    if digital || uma_so { vec![] } else { nomes.map(Into::into).to_vec() }
}

/// Em que dia a receita foi assinada, ou hoje, e se é de animal.
#[derive(Clone, Copy)]
pub struct Quando {
    pub dia: Date,
    pub animal: bool,
}

/// As folhas para a tela. `papeis` são os que já saíram.
#[must_use]
pub fn na_tela(
    itens: &[Item],
    cuidado: bool,
    ajustes: &Value,
    papeis: &[Papel],
    rascunho: bool,
    q: Quando,
) -> Vec<FolhaDaReceita> {
    separa(itens, cuidado)
        .into_iter()
        .enumerate()
        .map(|(n, (tipo, itens))| FolhaDaReceita {
            tipo,
            itens,
            vias: if rascunho {
                vias(tipo, ajustes, false, farmacia::so_no_papel(tipo, q.dia))
            } else {
                vec![]
            },
            validade: if rascunho { validade(tipo, ajustes) } else { None },
            farmacia: farmacia::diz(tipo, q.dia, q.animal),
            papel: papeis.iter().find(|p| usize::try_from(p.ordem) == Ok(n)).cloned(),
        })
        .collect()
}

fn feminina(unidade: &str) -> bool {
    unidade.split(' ').next().is_some_and(|p| p.ends_with('a') || p.ends_with("ção") || p.ends_with("são"))
}

/// "comprimidos", "cápsulas", "aplicações". Medida como mL fica como está.
fn plural(unidade: &str, n: f64) -> String {
    let (primeira, resto) = unidade.split_once(' ').unwrap_or((unidade, ""));
    if n < 2.0
        || primeira.chars().any(char::is_uppercase)
        || matches!(primeira, "ml" | "mg" | "g" | "mcg" | "ui")
    {
        return unidade.to_owned();
    }
    let p = if let Some(t) = primeira.strip_suffix("ão") {
        format!("{t}ões")
    } else if primeira.ends_with(['a', 'e', 'i', 'o', 'u']) {
        format!("{primeira}s")
    } else if primeira.ends_with(['r', 'z']) {
        format!("{primeira}es")
    } else {
        primeira.to_owned()
    };
    if resto.is_empty() { p } else { format!("{p} {resto}") }
}

fn quantidade(i: &Item, por_extenso: bool) -> Option<String> {
    let q = i.quantidade?;
    let un = plural(&i.unidade, f64::from(q));
    if !por_extenso {
        return Some(format!("{q} {un}"));
    }
    let mut t = papel::escrita::extenso(u64::from(q.unsigned_abs()));
    if feminina(&i.unidade) {
        // Duzentas e vinte e duas cápsulas.
        t = t.replace("entos", "entas");
        for (m, f) in [("um", "uma"), ("dois", "duas")] {
            if t == m || t.ends_with(&format!(" {m}")) {
                t = format!("{}{f}", &t[..t.len() - m.len()]);
            }
        }
    }
    Some(format!("{q} ({t}) {un}"))
}

/// Número como se escreve aqui: 1,5.
fn decimal(n: f64) -> String {
    let t = format!("{n:.3}");
    t.trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// A frase dos campos. É esta que o papel leva e que a tela mostra.
#[must_use]
pub fn monta(i: &Item) -> String {
    if i.dose.is_none() && i.vezes.is_none() && !i.se_precisar {
        return String::new();
    }
    // Creme e pomada se passam: ninguém conta aplicação.
    if i.unidade == "aplicação" && i.dose.is_none_or(|d| (d - 1.0).abs() < 0.001) {
        let t = posologia(&Item { dose: None, instrucao: String::new(), ..i.clone() });
        return frase(&format!("Aplicar {}", t.trim_start_matches(',').trim()));
    }
    frase(&posologia(&Item { instrucao: String::new(), ..i.clone() }))
}

/// Dose, vezes e prazo numa frase. Receita de antes ainda junta `instrucao` a ela.
fn posologia(i: &Item) -> String {
    let mut t = String::new();
    if let Some(d) = i.dose {
        let quanto = decimal(d);
        let quanto = match (quanto.as_str(), feminina(&i.unidade)) {
            ("0,5", true) => "Meia",
            ("0,5", false) => "Meio",
            (q, _) => q,
        };
        t = format!("{quanto} {}", plural(&i.unidade, d));
    }
    // Os campos só sabem contar por dia. Em dias certos, quem diz quais são é a frase, que vai logo depois.
    let certos = tem_dias_certos(&i.instrucao);
    if let Some(v) = i.vezes {
        t += &match (v, i.se_precisar) {
            (1, _) if certos => " uma vez no dia".to_owned(),
            (1, _) => " uma vez por dia".to_owned(),
            (v, true) => format!(" até {v} vezes por dia"),
            (v, false) if 24 % v == 0 && v <= 12 => format!(" de {0} em {0} horas", 24 / v),
            (v, false) => format!(" {v} vezes por dia"),
        };
    }
    if i.se_precisar {
        t += ", se precisar";
    }
    if certos {
        t += ", só nos dias escritos a seguir";
    }
    if let Some(d) = i.dias {
        t += &format!(", por {d} {}", if d == 1 { "dia" } else { "dias" });
    } else if i.continuo {
        t += ", uso contínuo";
    }
    t
}

/// Que palavras são hora do relógio, e quantas horas são: "às 8h", "às 8 e 20h", "às 08:00", "às 8 horas".
fn relogio(p: &[String]) -> (Vec<bool>, usize) {
    let so_numero = |x: &str| !x.is_empty() && x.len() <= 2 && x.bytes().all(|c| c.is_ascii_digit());
    let colada = |x: &str| {
        x.split_once('h').is_some_and(|(h, m)| so_numero(h) && (m.is_empty() || m == "s" || so_numero(m)))
    };
    let mut e = vec![false; p.len()];
    let (mut quantas, mut n, mut depois_de_as) = (0, 0, false);
    while n < p.len() {
        let x = p[n].as_str();
        if colada(x) || (depois_de_as && so_numero(x)) {
            quantas += 1;
            e[n] = true;
            // Os minutos e a palavra que vêm junto.
            while p.get(n + 1).is_some_and(|m| {
                matches!(m.as_str(), "h" | "hora" | "horas") || (!colada(x) && m.len() == 2 && so_numero(m))
            }) {
                n += 1;
                e[n] = true;
            }
        } else if x != "e" {
            depois_de_as = x == "as";
        }
        n += 1;
    }
    (e, quantas)
}

/// Só da receita de antes, que continua a sair como saiu: o que a pessoa escreveu já diz a dose e até quando?
fn diz_tudo(i: &Item) -> bool {
    let p = palavras(&i.instrucao);
    let tem = |lista: &[&str]| p.iter().any(|x| lista.contains(&x.as_str()));
    // O que vem antes de "de 8 em 8" ou "por 7 dias" é a dose. Sem número ali, ninguém disse quanto.
    let corte = p.iter().position(|x| matches!(x.as_str(), "de" | "por" | "a" | "cada")).unwrap_or(p.len());
    let numero = |x: &String| {
        x.starts_with(|c: char| c.is_ascii_digit())
            || matches!(x.as_str(), "um" | "uma" | "dois" | "duas" | "tres" | "quatro" | "meio" | "meia")
    };
    let certos = tem_dias_certos(&i.instrucao);
    // Em "1 dia sim, 1 dia não" o número é do dia, e não da dose.
    let do_dia = |n: usize| p[n..].iter().find(|x| !numero(x)).is_some_and(|x| tempo(x));
    let (e_hora, horas) = relogio(&p);
    let dose = (0..corte).any(|n| numero(&p[n]) && !e_hora[n] && !(certos && do_dia(n)));
    let unica = p.windows(2).any(|x| x[0] == "dose" && x[1] == "unica");
    let uma_vez = i.vezes.is_none_or(|v| v == 1);
    let quando = i.se_precisar
        || (horas > 0 && i.vezes.is_none_or(|v| usize::try_from(v) == Ok(horas)))
        || (uma_vez && (unica || tem(&["cedo", "dormir"])))
        || (certos && i.vezes.is_none_or(|v| v == 1))
        || (0..p.len()).any(|n| !e_hora[n] && matches!(p[n].as_str(), "hora" | "horas"))
        || tem(&["vez", "vezes", "noite", "manha", "deitar", "almoco", "jantar", "semana"]);
    let ate = i.dias.is_none_or(|d| {
        // "7 dias" e "7 (sete) dias". O 7 de "7 gotas" não é prazo.
        let d_dias = |n: usize| p[n] == d.to_string() && p[n + 1..].iter().take(2).any(|x| tempo(x));
        (0..p.len()).any(d_dias)
            || (unica && d == 1)
            || tem(&["semana", "semanas", "mes", "meses", "quinzena"])
    });
    let sempre = !i.continuo || tem(&["continuo", "continua", "sempre"]);
    dose && quando && ate && sempre
}

pub(crate) fn frase(t: &str) -> String {
    let t = t.trim();
    let mut c = t.chars();
    let Some(p) = c.next() else { return String::new() };
    let fim = if t.ends_with(['.', '!', '?']) { "" } else { "." };
    format!("{}{}{fim}", p.to_uppercase(), c.as_str())
}

/// A frase que o papel leva em cada item de antes, que não guardou a sua: quem mostra não monta outra.
pub fn frases(itens: &mut [Item]) {
    for i in itens.iter_mut().filter(|i| i.jeito.is_none()) {
        i.no_papel = frase_de(i);
    }
}

/// O que o papel diz de como tomar, numa linha só.
pub fn frase_de(i: &Item) -> String {
    let p = item_no_papel(i, false);
    [Some(p.instrucao), p.nota].into_iter().flatten().collect::<Vec<_>>().join(" ").trim().into()
}

/// Um item por linha, o nome e o que o papel diz dele, para quem confere vários papéis de uma vez.
#[must_use]
pub fn linhas(itens: Value, cuidado: bool) -> Vec<String> {
    let l: Vec<Item> = serde_json::from_value(itens).unwrap_or_default();
    l.iter()
        .map(|i| format!("{}: {}", i.nome, if cuidado { i.instrucao.clone() } else { frase_de(i) }))
        .collect()
}

/// O mesmo, nos itens que vão do banco direto para a resposta. O trecho da evolução não sai da clínica com a receita.
pub fn frases_de(itens: &mut Value, para_fora: bool) {
    let Ok(mut l) = Vec::<Item>::deserialize(&*itens) else { return };
    frases(&mut l);
    if para_fora {
        for i in &mut l {
            (i.trecho, i.medicamento_id) = (String::new(), None);
        }
    }
    *itens = serde_json::to_value(l).unwrap_or_default();
}

pub fn item_no_papel(i: &Item, por_extenso: bool) -> ItemReceita {
    let (instrucao, nota) = if i.jeito == Some(Jeito::Texto) {
        (i.instrucao.clone(), None)
    } else if i.jeito == Some(Jeito::Campos) {
        (i.no_papel.clone(), (!i.instrucao.is_empty()).then(|| i.instrucao.clone()))
    } else if i.instrucao.is_empty() {
        (frase(&posologia(i)), None)
    } else if diz_tudo(i) {
        (frase(&i.instrucao), None)
    } else {
        // "Depois de comer" sozinho deixaria o papel sem a dose: vão os dois.
        (frase(&posologia(i)), Some(frase(&i.instrucao)))
    };
    ItemReceita { nome: i.nome.clone(), quantidade: quantidade(i, por_extenso), instrucao, nota }
}

/// Quem está no papel e quem assina.
pub struct Partes {
    pub casa: Casa,
    pub doente: Doente,
    pub medico: Medico,
}

impl Partes {
    /// # Errors
    /// Quando o banco recusa.
    pub async fn busca(
        tx: &mut Tx,
        app: &App,
        s: &Sessao,
        paciente: Uuid,
        profissional: Uuid,
    ) -> Resposta<Self> {
        let casa = Casa::busca(tx, app, s).await?;
        Ok(Self {
            doente: dados::paciente(tx, paciente, casa.hoje()).await?,
            medico: dados::profissional(tx, profissional).await?,
            casa,
        })
    }

    #[must_use]
    pub fn marcas(&self, d: Documento) -> Vec<(String, String)> {
        saude::marcas(d, &self.medico.conselho, &self.medico.numero, &self.medico.uf, "")
    }

    /// Uma peça por folha. `None` na que é de talonário. A que a farmácia só aceita no papel sai com a linha para a
    /// caneta, mesmo havendo certificado.
    fn receita(&self, itens: &[Item], cuidado: bool, tinta: &Assinatura) -> Vec<Option<Peca>> {
        let ajustes = self.casa.ajustes();
        let uma = |(t, n): (TipoFolha, Vec<usize>)| {
            let (tipo, civil) = match t {
                TipoFolha::Simples => (TipoReceita::Simples, false),
                TipoFolha::Antimicrobiano => (TipoReceita::Antimicrobiano, true),
                TipoFolha::Retida => (TipoReceita::Simples, true),
                TipoFolha::ControleEspecial => (TipoReceita::ControleEspecial, true),
                TipoFolha::Cuidado => (TipoReceita::Cuidado, false),
                TipoFolha::Notificacao => return None,
            };
            let obrigada = farmacia::so_no_papel(t, self.casa.hoje());
            let assinatura = if obrigada { Assinatura::AMao } else { tinta.clone() };
            let digital = matches!(assinatura, Assinatura::Digital { .. });
            let item = |n: &usize| match tipo {
                TipoReceita::Cuidado => cuidado::no_papel(&itens[*n]),
                _ => item_no_papel(&itens[*n], tipo == TipoReceita::ControleEspecial),
            };
            Some(Peca::Receita(papel::Receita {
                receita: tipo,
                paciente: if civil { self.doente.com_civil() } else { self.doente.papel.clone() },
                profissional: self.medico.papel.clone(),
                itens: n.iter().map(item).collect(),
                orientacao: None,
                validade: validade(t, ajustes),
                vias: vias(t, ajustes, digital, obrigada),
                assinatura,
            }))
        };
        separa(itens, cuidado).into_iter().map(uma).collect()
    }

    /// Os papéis da receita, prontos para desenhar: os que o certificado assina e os que ficam para a caneta.
    #[must_use]
    pub fn da_receita(
        &self,
        id: Uuid,
        itens: &[Item],
        cuidado: bool,
        caneta: &Caneta,
    ) -> (Vec<Rascunho>, Vec<Rascunho>) {
        let um = |(n, p): (usize, Option<Peca>)| {
            let peca = p?;
            let (tipo, titulo) = match &peca {
                Peca::Receita(r) if r.receita == TipoReceita::Antimicrobiano => {
                    ("antimicrobiano", "Receita de antimicrobiano")
                }
                Peca::Receita(r) if r.receita == TipoReceita::ControleEspecial => {
                    ("controle_especial", "Receita de controle especial")
                }
                Peca::Receita(r) if r.receita == TipoReceita::Cuidado => ("prescricao", "Prescrição"),
                _ => ("receita", "Receita"),
            };
            Some(Rascunho {
                tipo,
                titulo: titulo.into(),
                alvo: ("receita", id),
                ordem: i16::try_from(n).ok()?,
                clinico: true,
                paciente: Some(self.doente.papel.nome.clone()),
                emissor: self.medico.por_escrito(),
                // O validador do governo só conhece receita de remédio.
                marcas: if cuidado { vec![] } else { self.marcas(Documento::Receita) },
                peca,
            })
        };
        let folhas = self.receita(itens, cuidado, &caneta.assinatura(self.casa.agora));
        folhas.into_iter().enumerate().filter_map(um).partition(
            |r| matches!(&r.peca, Peca::Receita(r) if matches!(r.assinatura, Assinatura::Digital { .. })),
        )
    }
}

#[derive(Deserialize)]
pub struct Qual {
    /// Posição em `folhas`.
    #[serde(default)]
    folha: i16,
}

#[derive(sqlx::FromRow)]
struct Assinada {
    paciente_id: Uuid,
    profissional_id: Uuid,
    situacao: String,
    cuidado: bool,
    itens: Jsonb<Vec<Item>>,
}

/// `GET /receitas/{id}/papel?folha=0`: o que saiu, ou como sairia, com "rascunho" atravessado.
pub async fn receita(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Qual>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    let lida = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let l: Assinada = sqlx::query_as(
        "select paciente_id, profissional_id, situacao, itens, cuidado, \
             case when $2 then anota_leitura($3, paciente_id) end as anotou from receitas \
         where id = $1 and (profissional_id = any($4)) is not true",
    )
    .bind(id)
    .bind(lida.nova)
    .bind(s.usuario)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // O guardado de quando valia sai em `GET /papeis/{id}`: por aqui, cancelada não volta como se valesse.
    if l.situacao == "cancelada" {
        return Err(Erro::conflito("cancelada", "Esta receita foi cancelada."));
    }
    let pronto = papeis::bytes(&mut tx, "receita", id, q.folha).await?;
    let partes = Partes::busca(&mut tx, &app, &s, l.paciente_id, l.profissional_id).await?;
    lida.fecha(tx).await?;
    if let Some(b) = pronto {
        return Ok(papeis::resposta(b, "receita"));
    }
    let n = usize::try_from(q.folha).map_err(|_| Erro::NaoEncontrado)?;
    let peca = partes
        .receita(&l.itens, l.cuidado, &Assinatura::AMao)
        .into_iter()
        .nth(n)
        .ok_or(Erro::NaoEncontrado)?;
    let peca = peca.ok_or_else(|| {
        Erro::conflito(
            "de_talonario",
            "Esta folha sai no talonário oficial, à mão. O sistema só guarda o número da notificação.",
        )
    })?;
    // Assinada antes de o sistema guardar papel: sai agora, para assinar à mão, sem código de conferência.
    let b = if l.situacao == "rascunho" {
        partes.casa.rascunho(peca).await?
    } else {
        partes.casa.imprime(peca).await?
    };
    Ok(papeis::resposta(b, "receita"))
}

#[derive(sqlx::FromRow)]
struct Atendido {
    paciente_id: Uuid,
    profissional_id: Uuid,
    texto: String,
    marcas: Value,
    exame: Value,
    aberto: bool,
    quando: String,
    /// Título numa linha, texto nas outras.
    adendos: Vec<String>,
    /// Uma linha por conversa por vídeo que começou. O que os conselhos pedem que o registro diga.
    videos: Vec<String>,
    /// Uma linha por ajuda da IA que entrou no texto, e a de que quem foi atendido soube.
    ajuda: Vec<String>,
    /// Nome e registro de quem encerrou, como eram no dia. Registro antigo não tem.
    assinou: Option<Jsonb<Assinou>>,
    /// Escrito no prontuário errado: quem marcou, quando e por quê, numa frase.
    engano: Option<String>,
}

/// Os órgãos do corpo em 3D, com o nome que a tela mostra.
const ORGAOS: [(&str, &str); 13] = [
    ("cerebro", "Cérebro"),
    ("tireoide", "Tireoide"),
    ("pulmao", "Pulmões"),
    ("coracao", "Coração"),
    ("figado", "Fígado"),
    ("vesicula", "Vesícula"),
    ("estomago", "Estômago"),
    ("baco", "Baço"),
    ("pancreas", "Pâncreas"),
    ("rins", "Rins"),
    ("grosso", "Intestino grosso"),
    ("fino", "Intestino fino"),
    ("bexiga", "Bexiga"),
];

/// O que foi marcado no corpo, em palavras: "Lombar, lado direito: dor 7 de 10, aperta, desde ontem."
fn no_corpo(marcas: &Value, exame: &Value) -> Vec<String> {
    let diz = |v: &Value, k: &str| v[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_owned);
    let alta = |t: String| {
        let mut c = t.chars();
        c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
    };
    let marca = |m: &Value| {
        let onde = alta(diz(m, "regiao")?);
        let lado = diz(m, "lado").map_or_else(String::new, |l| format!(", lado {l}"));
        let resto: Vec<String> = [
            m["forca"].as_f64().map(|f| format!("dor {} de 10", f.to_string().replace('.', ","))),
            // A força já disse "dor": o achado do animal com esse nome não repete a palavra.
            diz(m, "tipo").map(|t| t.to_lowercase()).filter(|t| t != "dor" || m["forca"].is_null()),
            diz(m, "desde").map(|d| {
                if ["há ", "desde "].iter().any(|p| d.to_lowercase().starts_with(p)) {
                    d
                } else {
                    format!("desde {d}")
                }
            }),
            diz(m, "nota"),
        ]
        .into_iter()
        .flatten()
        .collect();
        Some(if resto.is_empty() {
            format!("{onde}{lado}")
        } else {
            format!("{onde}{lado}: {}", resto.join(", "))
        })
    };
    let orgao = |(k, x): (&String, &Value)| {
        let nome = ORGAOS.iter().find(|o| o.0 == k).map_or(k.as_str(), |o| o.1);
        let achados: Vec<&str> = x["t"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let estado = match x["e"].as_str() {
            Some("ok") => "sem alteração",
            Some("alt") => "alterado",
            _ => "acompanhar",
        };
        let que = if achados.is_empty() { estado.to_owned() } else { achados.join(", ").to_lowercase() };
        format!("{nome}: {que}")
    };
    let mut l: Vec<String> = marcas.as_array().into_iter().flatten().filter_map(marca).collect();
    l.extend(exame.as_object().into_iter().flatten().map(orgao));
    l
}

/// A evolução como está no prontuário, com os adendos, e quem está nela.
pub struct Registro {
    lido: Atendido,
    partes: Partes,
}

impl Registro {
    /// `anota` diz se esta leitura entra no histórico.
    pub async fn busca(tx: &mut Tx, app: &App, s: &Sessao, id: Uuid, anota: bool) -> Resposta<Self> {
        let outra = areas::de_outra(tx, s).await?;
        let lido: Atendido = sqlx::query_as(
        "select a.paciente_id, a.profissional_id, a.texto, a.marcas, a.exame, a.situacao = 'aberto' as aberto, \
             to_char(a.comecou_em at time zone $4, 'DD/MM/YYYY \"às\" HH24:MI') as quando, \
             array(select concat(coalesce(d.assinou, u.nome), ', ', to_char(d.criado_em at time zone $4, 'DD/MM/YYYY \"às\" HH24:MI'), E'\\n', d.texto) \
                 from adendos d left join usuarios u on u.id = d.usuario_id where d.atendimento_id = a.id order by d.id) as adendos, \
             array(select concat('Atendimento por vídeo, ', to_char(v.comecou_em at time zone $4, '\"das\" HH24:MI'), \
                     coalesce(to_char(v.encerrado_em at time zone $4, ' \"às\" HH24:MI'), ''), '. Quem foi atendido leu e aceitou o termo em ', \
                     to_char(v.aceito_em at time zone $4, 'DD/MM/YYYY \"às\" HH24:MI'), ' e disse estar em ', v.lugar, '.', \
                     ' Sem consulta presencial antes: ' || v.excecao) \
                 from videos v where v.atendimento_id = a.id and v.comecou_em is not null order by v.comecou_em, v.id) as videos, \
             array(select concat('Uma inteligência artificial organizou ', case when u.linhas = 1 then '1 linha' else u.linhas || ' linhas' end, \
                     ' deste texto, a partir ', case u.de when 'conversa' then 'da conversa ouvida' else 'das anotações' end, '. ', \
                     coalesce(a.assinou ->> 'nome', (select f.nome from profissionais f where f.id = a.profissional_id)), ' conferiu em ', \
                     to_char(u.em at time zone $4, 'DD/MM/YYYY \"às\" HH24:MI'), '.') \
                 from jsonb_to_recordset(a.ajuda_ia) as u(de text, linhas int, em timestamptz) order by u.em) \
             || case when a.ajuda_ia_contada_em is null then '{}'::text[] else array[to_char(a.ajuda_ia_contada_em at time zone $4, \
                     '\"A ajuda foi contada durante o atendimento, em \"DD/MM/YYYY \"às\" HH24:MI\".\"')] end as ajuda, \
             a.assinou, case when a.enganado_em is not null then concat('Registro feito no paciente errado. Marcado', \
                 ' por ' || (select u.nome from usuarios u where u.id = a.enganado_por), ' em ', \
                 to_char(a.enganado_em at time zone $4, 'DD/MM/YYYY \"às\" HH24:MI'), '. Motivo: ', rtrim(a.enganado_motivo, '. '), '.') end as engano, \
             case when $2 then anota_leitura($3, a.paciente_id) end as anotou from atendimentos a \
         where a.id = $1 and (a.profissional_id = any($5)) is not true",
    )
    .bind(id)
    .bind(anota)
    .bind(s.usuario)
    .bind(&s.clinica.fuso)
    .bind(outra.profissionais)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
        let mut partes = Partes::busca(tx, app, s, lido.paciente_id, lido.profissional_id).await?;
        if let Some(Jsonb(a)) = lido.assinou.clone() {
            a.no_papel(&mut partes.medico.papel);
        }
        Ok(Self { lido, partes })
    }

    /// Quem está assinando agora, para gravar no registro.
    #[must_use]
    pub fn assina(&self) -> Assinou {
        Assinou::de(&self.partes.medico.papel)
    }

    #[must_use]
    pub fn casa(&self) -> &Casa {
        &self.partes.casa
    }

    /// O papel que o certificado assina, junto com o encerramento.
    #[must_use]
    pub fn rascunho(self, id: Uuid, caneta: &Caneta) -> (Casa, Rascunho) {
        let assinatura = caneta.assinatura(self.partes.casa.agora);
        let r = Rascunho {
            tipo: "atendimento",
            titulo: "Registro de atendimento".into(),
            alvo: ("atendimento", id),
            ordem: 0,
            clinico: true,
            paciente: Some(self.partes.doente.papel.nome.clone()),
            emissor: self.partes.medico.por_escrito(),
            marcas: self.partes.marcas(Documento::RegistroDeAtendimento),
            peca: peca_do_registro(self.lido, &self.partes, assinatura, None),
        };
        (self.partes.casa, r)
    }
}

/// `GET /atendimentos/{id}/papel`. Com certificado e sem adendo, é o arquivo exato que foi assinado. Registro marcado como
/// do paciente errado diz isso no alto e em cada página.
pub async fn atendimento(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    let lida = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let Registro { lido, partes } = Registro::busca(&mut tx, &app, &s, id, lida.nova).await?;
    let digital = selo::digital(&mut tx, id).await?;
    let original = match &digital {
        Some(d) if lido.adendos.is_empty() && lido.engano.is_none() => {
            papeis::bytes(&mut tx, "atendimento", id, d.ordem).await?
        }
        _ => None,
    };
    lida.fecha(tx).await?;
    if let Some(b) = original {
        return Ok(papeis::resposta(b, "atendimento"));
    }
    let (aberto, engano) = (lido.aberto, lido.engano.clone());
    let peca = peca_do_registro(lido, &partes, Assinatura::AMao, digital);
    let b = match engano {
        Some(aviso) => partes.casa.imprime_com_aviso(aviso, peca).await?,
        None if aberto => partes.casa.rascunho(peca).await?,
        None => partes.casa.imprime(peca).await?,
    };
    Ok(papeis::resposta(b, "atendimento"))
}

fn peca_do_registro(
    l: Atendido,
    partes: &Partes,
    assinatura: Assinatura,
    digital: Option<selo::Digital>,
) -> Peca {
    let adendo = |a: String| {
        a.split_once('\n')
            .map(|(q, t)| Secao { titulo: format!("Complemento (adendo) de {q}"), texto: t.into() })
    };
    let (texto, evolucao) = em_partes(&l.texto);
    let corpo = no_corpo(&l.marcas, &l.exame);
    let secoes = evolucao
        .into_iter()
        .map(|(titulo, t)| Secao { titulo, texto: if t.is_empty() { "Em branco".into() } else { t } })
        .chain((!corpo.is_empty()).then(|| Secao { titulo: "No corpo".into(), texto: corpo.join("\n") }))
        .chain(
            (!l.videos.is_empty()).then(|| Secao { titulo: "Por vídeo".into(), texto: l.videos.join("\n") }),
        )
        .chain(
            (!l.ajuda.is_empty()).then(|| Secao {
                titulo: "Ajuda de inteligência artificial".into(),
                texto: l.ajuda.join("\n"),
            }),
        )
        .chain(digital.map(|d| Secao {
            titulo: "Assinatura digital".into(),
            texto: format!(
                "O registro original foi assinado com certificado digital em {}. Código {}. O que veio depois está aqui.",
                d.quando, d.codigo
            ),
        }))
        .chain(l.adendos.into_iter().filter_map(adendo))
        .collect();
    Peca::Texto(papel::Texto {
        titulo: "Registro de atendimento".into(),
        resumo: Some(format!("Atendimento de {}", l.quando)),
        paciente: Some(partes.doente.papel.clone()),
        profissional: Some(partes.medico.papel.clone()),
        texto,
        secoes,
        assinatura,
        assinam: vec![],
    })
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    fn item(folha: Folha, lista: Option<&str>) -> Item {
        Item {
            nome: "X".into(),
            unidade: "cápsula".into(),
            dose: Some(1.0),
            vezes: Some(3),
            dias: Some(7),
            quantidade: Some(21),
            folha,
            lista: lista.map(Into::into),
            ..Item::default()
        }
    }

    #[test]
    fn o_corpo_vira_palavras() {
        let m = json!([
            { "regiao": "lombar", "lado": "direito", "tipo": "Aperta", "forca": 7, "desde": "ontem", "nota": null },
            { "regiao": "nuca", "lado": null, "tipo": null, "forca": 3.5, "desde": "há 1 semana", "nota": "ao virar" }
        ]);
        let e = json!({ "coracao": { "e": "alt", "t": ["Sopro"] }, "rins": { "e": "ok", "t": [] } });
        let l = no_corpo(&m, &e);
        assert_eq!(
            l,
            [
                "Lombar, lado direito: dor 7 de 10, aperta, desde ontem",
                "Nuca: dor 3,5 de 10, há 1 semana, ao virar",
                "Coração: sopro",
                "Rins: sem alteração"
            ]
        );
        assert!(no_corpo(&json!([]), &json!({})).is_empty());
        let bicho = json!([
            { "regiao": "joelho", "lado": "esquerdo", "tipo": "Dor", "forca": 6 },
            { "regiao": "flanco", "lado": "direito", "tipo": "Nódulo de 2 cm", "forca": null }
        ]);
        assert_eq!(
            no_corpo(&bicho, &json!({})),
            ["Joelho, lado esquerdo: dor 6 de 10", "Flanco, lado direito: nódulo de 2 cm"]
        );
    }

    #[test]
    fn receita_misturada_sai_em_folhas() {
        let c = || item(Folha::Controlado, Some("C1"));
        let l = [
            c(),
            item(Folha::Simples, None),
            item(Folha::Antibiotico, None),
            c(),
            item(Folha::Controlado, Some("B1")),
            c(),
            c(),
            item(Folha::Controlado, None),
        ];
        assert_eq!(
            separa(&l, false),
            [
                (TipoFolha::Simples, vec![1]),
                (TipoFolha::Antimicrobiano, vec![2]),
                (TipoFolha::ControleEspecial, vec![0, 3, 5]),
                (TipoFolha::ControleEspecial, vec![6, 7]),
                (TipoFolha::Notificacao, vec![4]),
            ]
        );
        assert!(separa(&[], false).is_empty());
    }

    #[test]
    fn a_frase_sai_dos_campos() {
        let i = item(Folha::Simples, None);
        assert_eq!(item_no_papel(&i, false).instrucao, "1 cápsula de 8 em 8 horas, por 7 dias.");
        let i = Item { dose: Some(0.5), vezes: Some(1), dias: None, continuo: true, ..i };
        assert_eq!(item_no_papel(&i, false).instrucao, "Meia cápsula uma vez por dia, uso contínuo.");
        let i = Item {
            unidade: "mL".into(),
            dose: Some(2.5),
            vezes: Some(5),
            dias: Some(1),
            se_precisar: true,
            continuo: false,
            ..i
        };
        assert_eq!(item_no_papel(&i, false).instrucao, "2,5 mL até 5 vezes por dia, se precisar, por 1 dia.");
    }

    #[test]
    fn o_que_a_pessoa_escreveu_vale_se_diz_tudo() {
        let com = |t: &str| {
            let p = item_no_papel(&Item { instrucao: t.into(), ..item(Folha::Simples, None) }, false);
            (p.instrucao, p.nota)
        };
        let certo = "1 cápsula de 8 em 8 horas por 7 dias, depois de comer";
        assert_eq!(com(certo), (format!("{certo}."), None));
        assert_eq!(com("uma cápsula três vezes por dia por uma semana").1, None);
        for falta in ["depois de comer", "1 cápsula de 8 em 8 horas", "de 8 em 8 horas por 7 dias"] {
            let (i, n) = com(falta);
            assert_eq!(i, "1 cápsula de 8 em 8 horas, por 7 dias.", "{falta}");
            assert!(n.is_some());
        }
    }

    /// A hora é quando, e nunca a dose nem o prazo.
    #[test]
    fn a_hora_escrita_diz_quando() {
        let com = |t: &str, vezes, dias| {
            let i = Item {
                instrucao: t.into(),
                vezes: Some(vezes),
                dias: Some(dias),
                ..item(Folha::Simples, None)
            };
            item_no_papel(&i, false).nota.is_none()
        };
        for (t, vezes, dias) in [
            ("1 cápsula às 8h por 7 dias", 1, 7),
            ("1 cápsula às 8h e às 20h por 7 dias", 2, 7),
            ("1 cápsula às 8 e 20h por 7 dias", 2, 7),
            ("1 cápsula às 08:00 e às 20:30 por 7 dias", 2, 7),
            ("1 cápsula às 8h30 por 7 dias", 1, 7),
            ("2 cápsulas em dose única", 1, 1),
            ("1 cápsula cedo por 7 dias", 1, 7),
            ("1 cápsula antes de dormir por 7 (sete) dias", 1, 7),
        ] {
            assert!(com(t, vezes, dias), "{t}");
        }
        for (t, vezes, dias, falta) in [
            ("às 8h por 7 dias", 1, 7, "a dose"),
            ("às 8 horas por 7 dias", 1, 7, "a dose"),
            ("às 08:00 por 7 dias", 1, 7, "a dose"),
            ("1 cápsula às 8h por 7 dias", 2, 7, "a outra hora"),
            ("1 cápsula cedo por 7 dias", 2, 7, "a outra vez"),
            ("1 cápsula às 7 horas", 1, 7, "o prazo"),
            ("7 gotas 3 vezes ao dia", 3, 7, "o prazo"),
            ("dose única", 1, 1, "a dose"),
        ] {
            assert!(!com(t, vezes, dias), "{t}: falta {falta}");
        }
    }

    /// O papel dizia "uma vez por dia" em cima da frase que dizia dia sim, dia não.
    #[test]
    fn o_papel_nao_diz_todo_dia_quando_a_frase_da_os_dias() {
        let com = |t: &str, vezes| {
            let i = Item {
                instrucao: t.into(),
                vezes: Some(vezes),
                dias: None,
                continuo: true,
                ..item(Folha::Simples, None)
            };
            let p = item_no_papel(&i, false);
            (p.instrucao, p.nota)
        };
        for t in [
            "1 cápsula por dia, 1 dia sim, 1 dia não, uso contínuo",
            "1 cápsula 1 dia sim, 1 dia não, uso contínuo",
            "1 cápsula por dia, segunda, quarta e sexta, uso contínuo",
        ] {
            assert_eq!(com(t, 1), (format!("{t}."), None));
        }
        // Falta a dose ou quantas vezes: os campos completam, e mandam olhar os dias.
        assert_eq!(
            com("1 dia sim, 1 dia não, uso contínuo", 1),
            (
                "1 cápsula uma vez no dia, só nos dias escritos a seguir, uso contínuo.".into(),
                Some("1 dia sim, 1 dia não, uso contínuo.".into())
            )
        );
        assert_eq!(
            com("1 cápsula, dia sim, dia não, uso contínuo", 3).0,
            "1 cápsula de 8 em 8 horas, só nos dias escritos a seguir, uso contínuo."
        );
        // Todo dia continua todo dia.
        assert_eq!(com("com água", 1).0, "1 cápsula uma vez por dia, uso contínuo.");
    }

    #[test]
    fn quantidade_por_extenso_concorda() {
        let q = |n, un: &str| {
            quantidade(&Item { quantidade: Some(n), unidade: un.into(), ..Item::default() }, true).unwrap()
        };
        assert_eq!(q(60, "comprimido"), "60 (sessenta) comprimidos");
        assert_eq!(q(1, "cápsula"), "1 (uma) cápsula");
        assert_eq!(q(222, "cápsula"), "222 (duzentas e vinte e duas) cápsulas");
        assert_eq!(q(2, "aplicação"), "2 (duas) aplicações");
        assert_eq!(q(100, "mL"), "100 (cem) mL");
    }

    #[test]
    fn vias_e_validade_vem_do_ajuste() {
        let nada = json!({});
        assert_eq!(vias(TipoFolha::ControleEspecial, &nada, false, false)[0], "1ª via, farmácia");
        assert!(vias(TipoFolha::ControleEspecial, &nada, true, false).is_empty(), "digital é um arquivo só");
        let uma = json!({ "receita_vias_antibiotico": 1 });
        assert!(vias(TipoFolha::Antimicrobiano, &uma, false, false).is_empty());
        assert_eq!(
            vias(TipoFolha::Antimicrobiano, &uma, false, true).len(),
            2,
            "só no papel, são sempre duas"
        );
        assert_eq!(vias(TipoFolha::Retida, &uma, false, false), ["1ª via, paciente", "2ª via, farmácia"]);
        assert_eq!(validade(TipoFolha::Retida, &nada).unwrap(), "Vale por 90 dias, a contar de hoje");
        assert_eq!(validade(TipoFolha::Simples, &nada), None);
        assert_eq!(validade(TipoFolha::Antimicrobiano, &nada).unwrap(), "Vale por 10 dias, a contar de hoje");
    }
}
