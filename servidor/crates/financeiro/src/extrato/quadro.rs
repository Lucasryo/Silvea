//! O extrato inteiro virando uma história: o mês, o que se repete, o que ainda não tem nome e o que já pode ir para o
//! caixa. Só conta, sem banco e sem relógio.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Serialize;
use time::Date;
use uuid::Uuid;

use super::{
    casa::{Conta, Jeito, Par},
    entende::{CARTAO, DISSE, ENTRE_CONTAS, GENTE, Mov, PALPITE, SEI},
};
use crate::tipos::{Dia, Mes};

/// Perguntas que vão para a tela de uma vez. Chegando ao fim, a próxima leitura traz mais.
const PERGUNTAS: usize = 40;
const LINHAS_DA_PERGUNTA: usize = 6;
const TOPO: usize = 5;

/// Para onde vai a linha quando a pessoa fecha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destino {
    /// Nasce um lançamento confirmado.
    Nasce,
    /// Paga esta conta, que estava prevista.
    Paga { id: Uuid, versao: i32, valor: i64 },
    /// Este lançamento já conta este dinheiro.
    Ja(Uuid),
    /// Só mudou de conta, ou é a soma de vendas que o caixa já tem: não vira lançamento.
    SoAnda,
}

pub struct Cena<'a> {
    pub movs: &'a [Mov],
    pub pares: &'a HashMap<Uuid, Par>,
    /// Contas que a pessoa escolheu para alguma linha, por id.
    pub escolhidas: &'a HashMap<Uuid, Conta>,
    /// Meses em que o caixa já tem as vendas de cartão que estes depósitos somam.
    pub vendidos: &'a HashSet<Mes>,
}

/// O depósito da maquininha soma vendas que o caixa pode já ter, uma a uma, deste mês ou do anterior. Se elas chegam à
/// metade do que caiu, o depósito não conta de novo; se são poucas, a clínica não lança cartão, e o depósito é que conta.
pub fn vendidos(movs: &[Mov], vendas: &HashMap<Mes, i64>) -> HashSet<Mes> {
    let mut caiu: HashMap<Mes, i64> = HashMap::new();
    for m in movs.iter().filter(|m| m.valor > 0 && m.categoria.as_deref() == Some(CARTAO)) {
        *caiu.entry(Mes::de(m.dia.0)).or_default() += m.valor;
    }
    let vendeu = |m: Mes| vendas.get(&m).copied().unwrap_or(0);
    caiu.into_iter()
        .filter(|(m, soma)| vendeu(*m).max(vendeu(m.antes())) * 2 >= *soma)
        .map(|(m, _)| m)
        .collect()
}

impl Cena<'_> {
    /// `None` é pergunta: falta alguém dizer.
    pub fn destino(&self, m: &Mov) -> Option<Destino> {
        if m.fechado {
            return None;
        }
        if let Some(id) = m.lancamento_id {
            // A conta escolhida mudou de valor ou já foi paga por outro caminho: volta a ser pergunta.
            let c = self.escolhidas.get(&id).filter(|c| c.espera && c.valor == m.valor)?;
            return Some(Destino::Paga { id, versao: c.versao, valor: c.valor });
        }
        match self.pares.get(&m.id).map(|p| (p.jeito, &p.opcoes[0])) {
            Some((Jeito::Certo, c)) => {
                return Some(Destino::Paga { id: c.id, versao: c.versao, valor: c.valor });
            }
            Some((Jeito::Ja, c)) => return Some(Destino::Ja(c.id)),
            Some((Jeito::Provavel | Jeito::Duvida, _)) if m.certeza < DISSE => return None,
            _ => {}
        }
        if m.certeza < SEI {
            return None;
        }
        let categoria = m.categoria.as_deref()?;
        let vendido = categoria == CARTAO && m.valor > 0 && self.vendidos.contains(&Mes::de(m.dia.0));
        if categoria == ENTRE_CONTAS || vendido {
            return Some(Destino::SoAnda);
        }
        Some(Destino::Nasce)
    }

    /// A categoria com que a linha aparece no mês. Palpite ainda não é nome.
    pub fn nome_de<'m>(&self, m: &'m Mov) -> Option<&'m str> {
        m.categoria.as_deref().filter(|c| self.explicada(m) || (*c == ENTRE_CONTAS && m.certeza >= SEI))
    }

    fn explicada(&self, m: &Mov) -> bool {
        m.fechado || self.destino(m).is_some()
    }
}

#[derive(Debug, Serialize)]
pub struct Fatia {
    /// `None` é o que ainda não tem nome.
    pub categoria: Option<String>,
    pub entrou: bool,
    pub valor: i64,
    pub quantas: usize,
}

#[derive(Debug, Serialize)]
pub struct Alguem {
    pub grupo: String,
    pub quem: String,
    pub valor: i64,
    pub quantas: usize,
}

#[derive(Debug, Default, Serialize)]
pub struct Prontas {
    pub quantas: usize,
    pub entrou: i64,
    pub saiu: i64,
    /// Viram lançamento novo.
    pub novas: usize,
    /// Pagam uma conta que estava prevista.
    pub pagam: usize,
    /// Já estavam no caixa.
    pub ja: usize,
}

#[derive(Debug, Serialize)]
pub struct DoMes {
    pub mes: Mes,
    pub entrou: i64,
    pub saiu: i64,
    /// O que só mudou de conta: não entra em nenhum dos dois.
    pub andou: i64,
    pub linhas: usize,
    pub fechadas: usize,
    pub sem_nome: i64,
    pub quantas_sem_nome: usize,
    pub prontas: Prontas,
    pub fatias: Vec<Fatia>,
    pub de_quem: Vec<Alguem>,
    pub para_quem: Vec<Alguem>,
}

pub fn meses(c: &Cena) -> Vec<DoMes> {
    let mut m: BTreeMap<Mes, Vec<&Mov>> = BTreeMap::new();
    for x in c.movs {
        m.entry(Mes::de(x.dia.0)).or_default().push(x);
    }
    m.into_iter().map(|(mes, v)| do_mes(c, mes, &v)).collect()
}

fn do_mes(c: &Cena, mes: Mes, v: &[&Mov]) -> DoMes {
    let mut r = DoMes {
        mes,
        entrou: 0,
        saiu: 0,
        andou: 0,
        linhas: v.len(),
        fechadas: 0,
        sem_nome: 0,
        quantas_sem_nome: 0,
        prontas: Prontas::default(),
        fatias: vec![],
        de_quem: vec![],
        para_quem: vec![],
    };
    let mut fatias: BTreeMap<(bool, Option<&str>), (i64, usize)> = BTreeMap::new();
    let mut gente: HashMap<(bool, &str), (&str, i64, usize)> = HashMap::new();
    for m in v {
        let (entrou, valor) = (m.valor > 0, m.valor.abs());
        let destino = c.destino(m);
        r.fechadas += usize::from(m.fechado);
        if let Some(d) = &destino {
            let p = &mut r.prontas;
            p.quantas += 1;
            if *d != Destino::SoAnda {
                *(if entrou { &mut p.entrou } else { &mut p.saiu }) += valor;
            }
            match d {
                Destino::Nasce => p.novas += 1,
                Destino::Paga { .. } => p.pagam += 1,
                Destino::Ja(_) | Destino::SoAnda => p.ja += 1,
            }
        }
        if m.categoria.as_deref() == Some(ENTRE_CONTAS) && m.certeza >= SEI {
            r.andou += if entrou { 0 } else { valor };
            continue;
        }
        *(if entrou { &mut r.entrou } else { &mut r.saiu }) += valor;
        if !c.explicada(m) {
            r.sem_nome += valor;
            r.quantas_sem_nome += 1;
        }
        let f = fatias.entry((entrou, c.nome_de(m))).or_default();
        (f.0, f.1) = (f.0 + valor, f.1 + 1);
        // O depósito da maquininha é de muita gente, e de ninguém em especial.
        if m.categoria.as_deref() != Some(CARTAO) {
            let g = gente.entry((entrou, &m.grupo)).or_insert((&m.quem, 0, 0));
            (g.1, g.2) = (g.1 + valor, g.2 + 1);
        }
    }
    r.fatias = fatias
        .into_iter()
        .map(|((entrou, cat), (valor, quantas))| Fatia {
            categoria: cat.map(str::to_owned),
            entrou,
            valor,
            quantas,
        })
        .collect();
    r.fatias.sort_by_key(|f| (std::cmp::Reverse(f.valor), f.categoria.clone()));
    let topo = |lado: bool| {
        let mut t: Vec<Alguem> = gente
            .iter()
            .filter(|((e, _), _)| *e == lado)
            .map(|((_, g), (quem, valor, quantas))| Alguem {
                grupo: (*g).to_owned(),
                quem: (*quem).to_owned(),
                valor: *valor,
                quantas: *quantas,
            })
            .collect();
        t.sort_by_key(|a| (std::cmp::Reverse(a.valor), a.grupo.clone()));
        t.truncate(TOPO);
        t
    };
    (r.de_quem, r.para_quem) = (topo(true), topo(false));
    r
}

#[derive(Debug, Serialize)]
pub struct LinhaCurta {
    pub id: Uuid,
    pub dia: Dia,
    pub valor: i64,
    pub quem: String,
    pub texto: String,
}

#[derive(Debug, Serialize)]
pub struct Pergunta {
    /// `conta`: que conta do caixa esta linha paga. `palpite`: a Silvea acha que é isto. `aberta`: ninguém sabe.
    pub tipo: &'static str,
    /// O que mandar de volta para responder. Em `conta` é o id da linha.
    pub chave: String,
    pub entrou: bool,
    pub quem: String,
    pub categoria: Option<String>,
    pub porque: Option<String>,
    pub quantas: usize,
    pub meses: usize,
    pub soma: i64,
    pub linhas: Vec<LinhaCurta>,
    pub opcoes: Vec<Conta>,
}

/// As perguntas, da que move mais dinheiro para a que move menos. Uma resposta serve ao grupo inteiro.
pub fn perguntas(c: &Cena) -> Vec<Pergunta> {
    let mut grupos: BTreeMap<String, Vec<&Mov>> = BTreeMap::new();
    let mut r = vec![];
    for m in c.movs.iter().filter(|m| !c.explicada(m)) {
        match c.pares.get(&m.id) {
            Some(p) if matches!(p.jeito, Jeito::Provavel | Jeito::Duvida) => {
                r.push(uma("conta", m.id.to_string(), &[m], Some(p)));
            }
            _ => {
                let gente =
                    m.valor > 0 && m.certeza == PALPITE && m.categoria.as_deref() == Some("atendimentos");
                grupos.entry(if gente { GENTE.into() } else { m.grupo.clone() }).or_default().push(m);
            }
        }
    }
    for (g, v) in grupos {
        let tipo = if v.iter().all(|m| m.certeza == PALPITE) { "palpite" } else { "aberta" };
        r.push(uma(tipo, g, &v, None));
    }
    r.sort_by_key(|p| (std::cmp::Reverse(p.soma), p.chave.clone()));
    r
}

pub fn corta(mut v: Vec<Pergunta>) -> (usize, Vec<Pergunta>) {
    let n = v.len();
    v.truncate(PERGUNTAS);
    (n, v)
}

fn uma(tipo: &'static str, chave: String, v: &[&Mov], par: Option<&Par>) -> Pergunta {
    let mut linhas: Vec<&&Mov> = v.iter().collect();
    linhas.sort_by_key(|m| (std::cmp::Reverse(m.dia), m.id));
    let m = linhas[0];
    Pergunta {
        tipo,
        entrou: m.valor > 0,
        quem: m.quem.clone(),
        categoria: m.categoria.clone().filter(|_| tipo == "palpite"),
        porque: par.map_or_else(|| m.porque.clone(), |p| Some(p.porque.clone())),
        quantas: v.len(),
        meses: v.iter().map(|m| Mes::de(m.dia.0)).collect::<HashSet<_>>().len(),
        soma: v.iter().map(|m| m.valor.abs()).sum(),
        linhas: linhas
            .iter()
            .take(LINHAS_DA_PERGUNTA)
            .map(|m| LinhaCurta {
                id: m.id,
                dia: m.dia,
                valor: m.valor,
                quem: m.quem.clone(),
                texto: m.texto.clone(),
            })
            .collect(),
        opcoes: par.map(|p| p.opcoes.clone()).unwrap_or_default(),
        chave,
    }
}

/// Quanto costuma entrar daqui até o fim do mês: a média dos três últimos meses inteiros, contando só os dias que ainda
/// faltam. Sem um mês inteiro antes, não se diz nada.
pub fn de_costume(movs: &[Mov], hoje: Date) -> Option<i64> {
    let este = Mes::de(hoje);
    let primeiro = movs.iter().map(|m| m.dia.0).min()?;
    let mut soma: BTreeMap<Mes, i64> = BTreeMap::new();
    for m in movs {
        let mes = Mes::de(m.dia.0);
        // O mês em que o extrato começa só conta se veio do primeiro dia.
        if mes >= este || (mes == Mes::de(primeiro) && primeiro.day() > 3) {
            continue;
        }
        let e = soma.entry(mes).or_default();
        if m.valor > 0 && m.dia.0.day() > hoje.day() && m.categoria.as_deref() != Some(ENTRE_CONTAS) {
            *e += m.valor;
        }
    }
    let ultimos: Vec<i64> = soma.into_values().rev().take(3).collect();
    (!ultimos.is_empty()).then(|| ultimos.iter().sum::<i64>() / i64::try_from(ultimos.len()).unwrap_or(1))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    fn mov(dia: Date, valor: i64, grupo: &str, categoria: Option<&str>, certeza: i16) -> Mov {
        Mov {
            id: Uuid::now_v7(),
            conta_id: Uuid::nil(),
            dia: Dia(dia),
            valor,
            texto: grupo.into(),
            grupo: grupo.into(),
            quem: grupo[1..].into(),
            forma: "pix".into(),
            categoria: categoria.map(Into::into),
            certeza,
            porque: None,
            par_id: None,
            lancamento_id: None,
            fechado: false,
        }
    }
    fn cena<'a>(movs: &'a [Mov], pares: &'a HashMap<Uuid, Par>, vendidos: &'a HashSet<Mes>) -> Cena<'a> {
        static NADA: std::sync::LazyLock<HashMap<Uuid, Conta>> = std::sync::LazyLock::new(HashMap::new);
        Cena { movs, pares, escolhidas: &NADA, vendidos }
    }

    #[test]
    fn o_mes_soma_so_o_que_entrou_e_saiu_de_verdade() {
        let d = date!(2026 - 11 - 10);
        let movs = [
            mov(d, 40_000, "+ana lima", Some("atendimentos"), 2),
            mov(d, 10_000, "+bia", Some("atendimentos"), 1),
            mov(d, 5_000, "+caio", Some("atendimentos"), 1),
            mov(d, -30_000, "-jardim", Some("aluguel"), 3),
            mov(d, -7_000, "-xis", None, 0),
            mov(d, -99_000, "-pix", Some(ENTRE_CONTAS), 2),
        ];
        let nada = HashMap::new();
        let vazio = HashSet::new();
        let c = cena(&movs, &nada, &vazio);
        let m = &meses(&c)[0];
        assert_eq!((m.entrou, m.saiu, m.andou), (55_000, 37_000, 99_000));
        assert_eq!((m.sem_nome, m.quantas_sem_nome), (22_000, 3));
        assert_eq!(
            (m.prontas.quantas, m.prontas.novas, m.prontas.entrou, m.prontas.saiu),
            (3, 2, 40_000, 30_000)
        );
        assert_eq!(m.fatias.iter().map(|f| f.valor).sum::<i64>(), 92_000);
        let p = perguntas(&c);
        assert_eq!(
            p.iter().map(|p| (p.tipo, p.chave.as_str(), p.soma, p.quantas)).collect::<Vec<_>>(),
            [("palpite", GENTE, 15_000, 2), ("aberta", "-xis", 7_000, 1)]
        );
    }

    #[test]
    fn deposito_da_maquininha_nao_conta_a_venda_duas_vezes() {
        let movs = [mov(date!(2026 - 11 - 10), 98_000, "+vendas", Some(CARTAO), 2)];
        let nada = HashMap::new();
        let vai = |mes: Date, soma: i64| {
            let v = vendidos(&movs, &HashMap::from([(Mes::de(mes), soma)]));
            cena(&movs, &nada, &v).destino(&movs[0])
        };
        assert_eq!(vai(date!(2026 - 10 - 1), 100_000), Some(Destino::SoAnda), "o crédito é do mês anterior");
        assert_eq!(vai(date!(2026 - 11 - 1), 100_000), Some(Destino::SoAnda));
        assert_eq!(vai(date!(2026 - 12 - 1), 100_000), Some(Destino::Nasce), "a venda é de depois");
        assert_eq!(
            vai(date!(2026 - 11 - 1), 9_000),
            Some(Destino::Nasce),
            "uma venda solta não explica o depósito"
        );
    }

    #[test]
    fn o_que_costuma_entrar_ate_o_fim_do_mes() {
        let v = [
            mov(date!(2026 - 9 - 20), 1_000_000, "+a", None, 0),
            mov(date!(2026 - 10 - 25), 30_000, "+a", None, 0),
            mov(date!(2026 - 10 - 5), 70_000, "+a", None, 0),
            mov(date!(2026 - 11 - 28), 10_000, "+a", None, 0),
        ];
        assert_eq!(de_costume(&v, date!(2026 - 12 - 21)), Some(20_000), "setembro começou no dia 20");
        assert_eq!(de_costume(&v[..1], date!(2026 - 12 - 21)), None);
    }
}
