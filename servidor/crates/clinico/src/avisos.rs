//! Avisos da receita. Regra pura: compara a receita com as alergias do paciente e com o que ele já usa.
//! O aviso diz o que viu, por quê e a certeza. Quem decide é a pessoa.
//!
//! As listas daqui são curtas de propósito e não substituem um banco de interações: o que não está nelas não
//! gera aviso. Precisam da conferência de um profissional antes de valer para paciente de verdade.

use std::collections::BTreeSet;

use nucleo::{Erro, Resposta};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    catalogo::{Catalogo, Folha},
    ritmo::barra,
    texto::{limpa, palavras},
};

/// Letras da justificativa para assinar com alergia registrada.
pub const JUSTIFICATIVA: usize = 10;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub medicamento_id: Option<Uuid>,
    pub nome: String,
    pub unidade: String,
    /// O que a pessoa disse. Com `medicamento_id`, vale o do catálogo.
    pub tipo: Folha,
    pub dose: Option<f64>,
    pub vezes: Option<i32>,
    pub se_precisar: bool,
    pub dias: Option<i32>,
    pub continuo: bool,
    pub instrucao: String,
    pub quantidade: Option<i32>,
    /// Quem decide é o servidor: o que vier no pedido é trocado.
    pub folha: Folha,
    /// Também do servidor. Vazio não vai para o banco: receita antiga continua com o mesmo resumo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lista: Option<String>,
    /// Número da notificação que a pessoa preencheu à mão, no talonário oficial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talonario: Option<String>,
}

impl Item {
    /// Lista que pede notificação em talonário: a receita impressa não serve.
    #[must_use]
    pub fn pede_notificacao(&self) -> bool {
        self.lista.as_deref().is_some_and(|l| !matches!(l, "C1" | "C5"))
    }

    /// Diz dias e também uso contínuo, nos campos ou na frase: cada papel mostraria um prazo, e só quem receita sabe qual vale.
    #[must_use]
    pub fn dois_prazos(&self) -> bool {
        let (dias, sempre) = prazos(&self.instrucao);
        // Sem a frase, os campos já não deixam os dois juntos.
        (dias || self.dias.is_some()) && (sempre || self.continuo) && (dias || sempre)
    }

    /// Diz quanto, quando, até quando e a quantidade.
    #[must_use]
    pub fn completo(&self) -> bool {
        self.dose.is_some()
            && self.quantidade.is_some()
            && (self.vezes.is_some() || self.se_precisar)
            && (self.dias.is_some() || self.continuo)
    }

    /// Para quantos dias o remédio dá.
    fn duracao(&self) -> Option<f64> {
        if let Some(d) = self.dias {
            return Some(f64::from(d));
        }
        let por_dia = self.dose? * f64::from(self.vezes?);
        (por_dia > 0.0).then(|| f64::from(self.quantidade.unwrap_or(0)) / por_dia)
    }
}

fn tempo(x: &str) -> bool {
    matches!(x, "dia" | "dias" | "semana" | "semanas" | "mes" | "meses")
}

const UNIDADES: [&str; 11] =
    ["um", "uma", "dois", "duas", "tres", "quatro", "cinco", "seis", "sete", "oito", "nove"];
const DEZ_A_DEZENOVE: [&str; 11] = [
    "dez",
    "onze",
    "doze",
    "treze",
    "quatorze",
    "catorze",
    "quinze",
    "dezesseis",
    "dezessete",
    "dezoito",
    "dezenove",
];
pub(crate) const DEZENAS: [&str; 8] =
    ["vinte", "trinta", "quarenta", "cinquenta", "sessenta", "setenta", "oitenta", "noventa"];
pub(crate) const CENTENAS: [&str; 4] = ["cem", "cento", "duzentos", "trezentos"];

/// Número de dias como se escreve em receita, em algarismo ou por extenso. "Meio dia" é hora.
pub(crate) fn numero(x: &str) -> bool {
    [&UNIDADES[..], &DEZ_A_DEZENOVE, &DEZENAS, &CENTENAS].iter().any(|l| l.contains(&x))
        || (!x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
}

/// "Vinte e um" é um número só: fica a última parte, porque aqui só importa que ali há um número.
fn junta_numeros(p: Vec<String>) -> Vec<String> {
    let continua = |a: &str, b: &str| {
        let (unidade, dezena) = (UNIDADES.contains(&b), DEZ_A_DEZENOVE.contains(&b) || DEZENAS.contains(&b));
        DEZENAS.contains(&a) && unidade || CENTENAS.contains(&a) && (unidade || dezena)
    };
    let mut saida: Vec<String> = Vec::with_capacity(p.len());
    let mut p = p.into_iter().peekable();
    while let Some(x) = p.next() {
        if x == "e"
            && let Some(ultima) = saida.last_mut()
            && let Some(parte) = p.next_if(|b| continua(ultima, b))
        {
            *ultima = parte;
        } else {
            saida.push(x);
        }
    }
    saida
}

/// `7 (sete) dias` vira `7 dias`: o número repetido entre parênteses não é outro número.
fn sem_repetir(frase: &str) -> String {
    let limpo = limpa(frase);
    let (mut saida, mut resto) = (String::with_capacity(limpo.len()), limpo.as_str());
    let fora = |c: char| !c.is_alphanumeric();
    while let Some((antes, dentro_e_depois)) = resto.split_once('(') {
        let Some((dentro, depois)) = dentro_e_depois.split_once(')') else { break };
        let repete = numero(antes.trim_end().rsplit(fora).next().unwrap_or(""))
            && tempo(depois.trim_start().split(fora).next().unwrap_or(""));
        saida.push_str(antes);
        saida.push(' ');
        if !repete {
            saida.push_str(dentro);
            saida.push(' ');
        }
        resto = depois;
    }
    saida.push_str(resto);
    saida
}

/// O que a frase diz de até quando: dias e uso contínuo. Fica de fora o que tem dias e não é prazo ("a cada 3 dias",
/// "retorno em 30 dias", "5 dias por semana", "1 dia sim, 1 dia não", "nos primeiros 7 dias", "receita válida por
/// 6 meses", "caixa para 30 dias") e o tratamento em etapas ou com pausa, em que os dois cabem. A tela tem a mesma
/// leitura, em `web/src/receita/prazos.ts`: mudou uma, muda a outra.
fn prazos(frase: &str) -> (bool, bool) {
    let p = junta_numeros(palavras(&sem_repetir(&barra(&limpa(frase)))));
    let em = |n: usize| p.get(n).map_or("", String::as_str);
    let antes = |n: usize, k: usize| n.checked_sub(k).map_or("", em);
    let etapas = (0..p.len()).any(|n| match em(n) {
        "depois" => !matches!(em(n + 1), "de" | "da" | "das" | "do" | "dos"),
        "em" => em(n + 1) == "seguida",
        "intervalo" | "ciclo" | "ciclos" => true,
        x => x.starts_with("pausa"),
    });
    if etapas {
        return (false, false);
    }
    let alterna = p.iter().any(|x| x == "sim");
    let embalagem = |x: &str| {
        matches!(
            x,
            "caixa"
                | "caixas"
                | "frasco"
                | "frascos"
                | "cartela"
                | "cartelas"
                | "embalagem"
                | "embalagens"
                | "quantidade"
                | "suficiente"
        )
    };
    let dias = (0..p.len()).any(|n| {
        // `7 dias` ou `7dias`: onde começa o número e onde acaba o tempo.
        let colado = em(n).trim_start_matches(|c: char| c.is_ascii_digit());
        let fim = if numero(em(n)) && tempo(em(n + 1)) {
            n + 1
        } else if colado.len() < em(n).len() && tempo(colado) {
            n
        } else {
            return false;
        };
        let liga = antes(n, 1);
        let vale = |x: &str| x.starts_with("valid") || x == "vale";
        let fora_antes = matches!(liga, "em" | "cada" | "apos" | "ha" | "primeiros" | "primeiras")
            || matches!((antes(n, 2), liga), ("daqui", "a") | ("dentro", "de"))
            || vale(liga)
            || matches!(liga, "por" | "de" | "para" | "ate") && vale(antes(n, 2))
            // `caixa para 30 dias` e `caixa com 30 comprimidos para 30 dias`.
            || liga == "para"
                && (embalagem(antes(n, 2)) || matches!(antes(n, 4), "com" | "de") && embalagem(antes(n, 5)));
        let fora_depois = match em(fim + 1) {
            "por" | "na" | "da" | "ao" | "no" | "do" => matches!(em(fim + 2), "semana" | "mes"),
            "sim" => true,
            "nao" => alterna,
            _ => false,
        };
        !fora_antes && !fora_depois
    });
    (dias, p.iter().any(|x| x == "continuo"))
}

/// Confere as faixas e completa com o catálogo: nome, unidade e folha.
///
/// # Errors
/// `item_invalido` com o número do item e o campo, sem repetir o que foi escrito.
pub fn arruma(itens: &mut [Item], catalogo: &Catalogo) -> Resposta<()> {
    let recusa = |n: usize, oque: &str| {
        Err(Erro::invalido("item_invalido", format!("Item {}: confira {oque}.", n + 1)))
    };
    if itens.len() > 30 {
        return Err(Erro::invalido("item_invalido", "A receita tem no máximo 30 itens."));
    }
    for (n, i) in itens.iter_mut().enumerate() {
        if [&i.nome, &i.unidade, &i.instrucao].into_iter().any(|t| t.contains('\0')) {
            return recusa(n, "o texto");
        }
        if let Some(id) = i.medicamento_id {
            let Some(r) = catalogo.acha(id) else { return recusa(n, "o medicamento") };
            (i.nome, i.unidade, i.tipo) = (r.nome.clone(), r.unidade.clone(), r.tipo);
            i.folha = r.tipo;
            i.lista.clone_from(&r.lista);
        } else {
            i.nome = i.nome.trim().to_owned();
            i.unidade = i.unidade.trim().to_owned();
            if i.unidade.is_empty() {
                i.unidade = "unidade".into();
            }
            let p = palavras(&i.nome);
            i.folha = catalogo.citados(&p).map(|r| r.tipo).max().unwrap_or_default().max(i.tipo);
            i.lista = catalogo.citados(&p).find_map(|r| r.lista.clone());
        }
        i.talonario =
            i.talonario.take().map(|t| t.trim().to_owned()).filter(|t| !t.is_empty() && i.pede_notificacao());
        if i.talonario.as_ref().is_some_and(|t| t.contains('\0') || t.chars().count() > 40) {
            return recusa(n, "o número da notificação");
        }
        i.instrucao = i.instrucao.trim().to_owned();
        if !(2..=160).contains(&i.nome.chars().count()) {
            return recusa(n, "o nome");
        }
        if i.unidade.chars().count() > 30 {
            return recusa(n, "a unidade");
        }
        if i.instrucao.chars().count() > 500 {
            return recusa(n, "a instrução, que passou de 500 letras");
        }
        if i.dose.is_some_and(|d| !(d > 0.0 && d <= 1000.0)) {
            return recusa(n, "a dose");
        }
        if i.vezes.is_some_and(|v| !(1..=24).contains(&v)) {
            return recusa(n, "quantas vezes por dia");
        }
        if i.dias.is_some_and(|d| !(1..=365).contains(&d)) {
            return recusa(n, "por quantos dias");
        }
        if i.dias.is_some() && i.continuo {
            return recusa(n, "até quando: ou dias, ou uso contínuo");
        }
        if i.quantidade.is_some_and(|q| !(1..=2000).contains(&q)) {
            return recusa(n, "a quantidade");
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
pub struct Alergia {
    pub id: Uuid,
    pub substancia: String,
    /// O paciente disse pelo celular e ainda não está na ficha: avisa, mas não trava.
    #[serde(default)]
    pub informada: bool,
}

/// Quem perguntou e ouviu que não tem alergia, em JSON. Some se uma alergia foi registrada depois, mesmo que já retirada.
macro_rules! perguntou_de {
    () => {
        "(select jsonb_build_object('em', p.alergia_perguntada_em, 'por', u.nome) from usuarios u \
            where u.id = p.alergia_perguntada_por and not exists (select from alergias y where y.paciente_id = p.id \
                and (y.retirada_em is null or y.retirada_em > p.alergia_perguntada_em)))"
    };
}

/// O aviso `v` é de alergia que a pessoa contou e que ainda não está na ficha. Dizer que registrou não basta: sem o registro
/// com esse nome, continua valendo. Param de valer a que não se aplica, a que a pessoa retirou, a que está na ficha e a que
/// já saiu dela depois de contada.
macro_rules! por_registrar {
    () => {
        "v.tipo = 'alergia' and v.dados ? 'substancia' and not v.dados ? 'retirada' \
             and (v.conferido_em is null or (v.resultado <> 'descartado' and not exists ( \
                 select from alergias y where y.paciente_id = v.paciente_id \
                     and (y.retirada_em is null or y.retirada_em > v.criado_em) \
                     and position(' ' || sem_acento(btrim(v.dados ->> 'substancia')) || ' ' \
                         in ' ' || sem_acento(y.substancia) || ' ') > 0)))"
    };
}

/// Alergias do paciente em JSON: as registradas e as que ele informou e ainda não estão nela.
macro_rules! alergias_de {
    ($paciente:literal) => {
        concat!(
            "(select jsonb_agg(jsonb_build_object('id', l.id, 'substancia', l.substancia, 'informada', l.informada) \
                 order by l.informada, l.q, l.id) from ( \
                 select a.id, a.substancia, a.registrada_em as q, false as informada from alergias a \
                 where a.paciente_id = ",
            $paciente,
            " and a.retirada_em is null union all \
                 select v.id, v.dados ->> 'substancia', v.criado_em, true from avisos_paciente v \
                 where ",
            crate::avisos::por_registrar!(),
            " and v.paciente_id = ",
            $paciente,
            ") l)"
        )
    };
}
/// O que a pessoa contou pelo celular e não está na ficha, em JSON: aparece ao lado da ficha, onde quer que ela se abra.
macro_rules! contadas_de {
    ($paciente:literal) => {
        concat!(
            "(select coalesce(jsonb_agg(jsonb_build_object('id', v.id, 'substancia', v.dados ->> 'substancia', \
                 'reacao', v.dados ->> 'reacao', 'em', v.criado_em) order by v.criado_em, v.id), '[]') from avisos_paciente v \
                 where ",
            crate::avisos::por_registrar!(),
            " and v.paciente_id = ",
            $paciente,
            ")"
        )
    };
}
/// Receitas assinadas do último ano em JSON, para achar o que já está em uso. `$1` é o fuso.
macro_rules! usos_de {
    ($paciente:literal) => {
        concat!(
            "(select jsonb_agg(jsonb_build_object('id', u.id, 'de', u.profissional_id, 'itens', u.itens, \
                 'dia', to_char(u.assinada_em at time zone $1, 'DD/MM'), \
                 'idade', extract(epoch from now() - u.assinada_em) / 86400) order by u.assinada_em desc) \
             from (select o.id, o.profissional_id, o.itens, o.assinada_em, o.situacao from receitas o where not o.cuidado and o.paciente_id = ",
            $paciente,
            " and o.criada_em > now() - interval '1 year' order by o.criada_em desc, o.id desc limit 40) u \
             where u.situacao = 'assinada')"
        )
    };
}
pub(crate) use {alergias_de, contadas_de, perguntou_de, por_registrar, usos_de};

/// Receita assinada do mesmo paciente.
#[derive(Debug, Clone, Deserialize)]
pub struct Uso {
    pub id: Uuid,
    /// Quem receitou. O aviso ao assinar olha todos, porque só repete o remédio que a pessoa acabou de escrever; a lista
    /// do que está em uso é só da profissão de quem lê.
    #[serde(default)]
    pub de: Option<Uuid>,
    /// Dia da assinatura para mostrar, já no fuso da clínica: `28/09`.
    pub dia: String,
    /// Dias desde a assinatura.
    pub idade: f64,
    pub itens: Vec<Item>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Alergia,
    Repetido,
    /// Só em animal: o remédio é conhecido por fazer mal àquela espécie.
    Especie,
    /// Só na infusão: gotas depressa demais para contar.
    Ritmo,
    /// Só na infusão: remédio e via que não combinam. Por enquanto só se lê; quem avisa vem na versão seguinte.
    Via,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Certeza {
    Media,
    Alta,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aviso {
    /// Sai do motivo e do remédio, não da posição: mudar a ordem não pede ciência de novo.
    pub id: String,
    pub item: usize,
    pub tipo: Tipo,
    pub texto: String,
    pub certeza: Certeza,
    /// Só assina com justificativa escrita.
    pub trava: bool,
    /// É da pessoa, e não de um item: `item` não aponta nada. Falso não vai para o banco: papel antigo continua com o mesmo resumo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub geral: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justificativa: Option<String>,
}

/// Remédios parentes. O catálogo também diz a família, mas só do que está nele: quem decide o parentesco é esta lista.
struct Familia {
    /// Como se escreve a família inteira na ficha.
    nomes: &'static [&'static str],
    membros: &'static [&'static str],
    /// Quem reage a um reage aos outros, até prova em contrário.
    certa: bool,
}
// Lista fechada, e não "começa com cef": cefaleia é queixa, não remédio.
#[rustfmt::skip]
const FAMILIAS: [Familia; 7] = [
    Familia {
        nomes: &["penicilina"],
        membros: &["amoxicilina", "ampicilina", "benzilpenicilina", "fenoximetilpenicilina", "oxacilina", "cloxacilina",
            "dicloxacilina", "flucloxacilina", "meticilina", "piperacilina", "ticarcilina", "carbenicilina"],
        certa: true,
    },
    Familia {
        nomes: &["cefalosporina"],
        membros: &["cefalexina", "cefadroxila", "cefazolina", "cefalotina", "cefoxitina", "cefuroxima", "axetilcefuroxima",
            "cefaclor", "cefprozila", "cefixima", "cefpodoxima", "cefdinir", "cefditoreno", "ceftriaxona", "cefotaxima",
            "ceftazidima", "cefoperazona", "cefepima", "ceftarolina", "ceftobiprol", "ceftolozana", "cefiderocol",
            "cefovecina", "ceftiofur"],
        certa: true,
    },
    Familia { nomes: &["carbapenem", "carbapenemico"], membros: &["meropenem", "imipenem", "ertapenem"], certa: true },
    Familia {
        nomes: &["macrolideo"],
        membros: &["azitromicina", "claritromicina", "eritromicina", "roxitromicina", "espiramicina", "tilosina", "tulatromicina"],
        certa: false,
    },
    Familia {
        nomes: &["quinolona", "fluoroquinolona", "fluorquinolona"],
        membros: &["ciprofloxacino", "levofloxacino", "moxifloxacino", "norfloxacino", "ofloxacino", "gatifloxacino",
            "besifloxacino", "gemifloxacino", "delafloxacino", "enrofloxacino", "marbofloxacino", "orbifloxacino"],
        certa: false,
    },
    Familia {
        nomes: &["sulfa", "sulfonamida"],
        membros: &["sulfametoxazol", "sulfadiazina", "sulfadoxina", "sulfacetamida", "sulfassalazina", "sulfadimetoxina"],
        certa: true,
    },
    Familia {
        nomes: &["inflamatorio", "antiinflamatorio", "aine", "salicilato"],
        membros: &["acetilsalicilico", "aceclofenaco", "mefenamico", "celecoxibe", "etoricoxibe", "parecoxibe", "cetoprofeno",
            "dexcetoprofeno", "loxoprofeno", "flurbiprofeno", "ibuprofeno", "dexibuprofeno", "naproxeno", "cetorolaco",
            "diclofenaco", "etodolaco", "indometacina", "meloxicam", "piroxicam", "tenoxicam", "lornoxicam", "nimesulida",
            "benzidamina", "fenilbutazona", "carprofeno", "firocoxibe", "robenacoxibe", "deracoxibe", "mavacoxibe",
            "cimicoxibe", "flunixina"],
        certa: false,
    },
];
/// As três primeiras têm a mesma peça, e quem tem alergia ao grupo inteiro escreve assim.
const BETALACTAMICOS: &[Familia] = {
    let (b, _) = FAMILIAS.split_at(3);
    b
};
/// Nome de rua e de marca, e o que ele leva. Marca de duas palavras fica com as duas.
#[rustfmt::skip]
const APELIDOS: &[(&str, &[&str])] = &[
    ("aas", &["acetilsalicilico"]), ("aspirina", &["acetilsalicilico"]), ("melhoral", &["acetilsalicilico", "cafeina"]),
    ("somalgin", &["acetilsalicilico"]), ("ecasil", &["acetilsalicilico"]), ("salicilato", &["acetilsalicilico"]),
    ("novalgina", &["dipirona"]), ("anador", &["dipirona"]), ("magnopyrol", &["dipirona"]), ("metamizol", &["dipirona"]),
    ("neosaldina", &["dipirona", "isometepteno", "cafeina"]), ("dorflex", &["dipirona", "orfenadrina", "cafeina"]),
    ("lisador", &["dipirona", "prometazina", "adifenina"]), ("buscopan", &["escopolamina"]),
    ("buscopan composto", &["escopolamina", "dipirona"]),
    ("tylenol", &["paracetamol"]), ("acetaminofeno", &["paracetamol"]),
    ("advil", &["ibuprofeno"]), ("alivium", &["ibuprofeno"]), ("motrin", &["ibuprofeno"]),
    ("cataflam", &["diclofenaco"]), ("voltaren", &["diclofenaco"]), ("nisulid", &["nimesulida"]),
    ("profenid", &["cetoprofeno"]), ("toragesic", &["cetorolaco"]), ("feldene", &["piroxicam"]),
    ("flanax", &["naproxeno"]), ("ponstan", &["mefenamico"]), ("arcoxia", &["etoricoxibe"]), ("celebra", &["celecoxibe"]),
    ("benzetacil", &["benzilpenicilina"]), ("amoxil", &["amoxicilina"]),
    ("clavulin", &["amoxicilina", "clavulanato"]), ("novamox", &["amoxicilina", "clavulanato"]),
    ("clavulanico", &["clavulanato"]), ("tazocin", &["piperacilina", "tazobactam"]),
    ("keflex", &["cefalexina"]), ("rocefin", &["ceftriaxona"]), ("zinnat", &["cefuroxima"]), ("convenia", &["cefovecina"]),
    ("zitromax", &["azitromicina"]), ("klaricid", &["claritromicina"]), ("dalacin", &["clindamicina"]),
    ("cipro", &["ciprofloxacino"]), ("levaquin", &["levofloxacino"]), ("tavanic", &["levofloxacino"]),
    ("baytril", &["enrofloxacino"]),
    ("bactrim", &["sulfametoxazol", "trimetoprima"]), ("azulfin", &["sulfassalazina"]),
];
/// É nome de marca que se conhece?
pub fn de_marca(palavra: &str) -> bool {
    APELIDOS.iter().any(|(a, _)| *a == palavra)
}
/// O que a marca leva, com o principal na frente. A de duas palavras vale antes da de uma.
pub fn da_marca(nome: &[String]) -> Option<&'static [&'static str]> {
    let duas = nome.get(..2).map(|d| d.join(" "));
    [duas.as_deref(), nome.first().map(String::as_str)]
        .into_iter()
        .flatten()
        .find_map(|n| APELIDOS.iter().find(|(a, _)| *a == n).map(|(_, leva)| *leva))
}
/// Palavras que aparecem em remédios sem parentesco: sozinhas não dizem nada.
#[rustfmt::skip]
const COMUNS: &[&str] = &[
    "acido", "sodico", "sodica", "potassico", "potassica", "calcico", "calcica", "magnesico", "magnesica",
    "cloridrato", "bromidrato", "sulfato", "fosfato", "acetato", "maleato", "succinato", "tartarato", "mesilato",
    "besilato", "nitrato", "citrato", "carbonato", "cloreto", "hidroxido", "sodio", "potassio", "calcio", "magnesio",
    "vitamina", "complexo", "composto", "anti", "com", "sem", "para", "por", "dos", "das", "uso", "oral", "dose",
    "comprimido", "capsula", "gota", "xarope", "creme", "pomada", "gel", "solucao", "suspensao", "injetavel",
    "colirio", "spray", "sache", "alergia", "alergico", "alergica", "reacao", "medicamento", "remedio", "generico",
    "todas", "todos", "tipo", "forte", "infantil", "adulto", "mcg", "trometamol", "trometamina", "extrato", "seco",
];

fn singular(p: &str) -> &str {
    if p.len() > 4 { p.strip_suffix('s').unwrap_or(p) } else { p }
}

/// Palavras que dizem alguma coisa, no singular e com os apelidos abertos.
fn sentido(p: &[String]) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for (n, p1) in p.iter().enumerate() {
        let duas = p.get(n + 1).map(|p2| format!("{p1} {p2}"));
        let p1 = singular(p1);
        for (_, leva) in APELIDOS.iter().filter(|(a, _)| *a == p1 || Some(*a) == duas.as_deref()) {
            s.extend(leva.iter().map(ToString::to_string));
        }
        if p1.len() < 3 || p1.starts_with(|c: char| c.is_ascii_digit()) || COMUNS.contains(&p1) {
            continue;
        }
        s.insert(p1.to_owned());
    }
    s
}

impl Familia {
    fn dita(&self, s: &BTreeSet<String>) -> bool {
        self.nomes.iter().any(|n| s.contains(*n))
    }
    fn tem(&self, s: &BTreeSet<String>) -> bool {
        self.dita(s) || self.membros.iter().any(|m| s.contains(*m))
    }
}

/// O que se sabe de um item: catálogo quando veio de lá, ou as substâncias citadas no nome escrito à mão.
struct Remedio {
    /// Para o id do aviso.
    chave: String,
    /// O remédio em si. Dois itens com isto igual são o mesmo remédio.
    principal: BTreeSet<String>,
    /// Tudo o que ele leva, com a família.
    leva: BTreeSet<String>,
}

fn conhece(i: &Item, c: &Catalogo) -> Remedio {
    let nome = palavras(&i.nome);
    let mut leva = sentido(&nome);
    let mut principal = BTreeSet::new();
    let do_catalogo = i.medicamento_id.and_then(|id| c.acha(id));
    let citados: Vec<_> = match do_catalogo {
        Some(r) => vec![r],
        None => c.citados(&nome).collect(),
    };
    for r in citados {
        for (n, s) in r.substancias.iter().enumerate() {
            let s = sentido(&palavras(s));
            if n == 0 {
                principal.extend(s.iter().cloned());
            } else if FAMILIAS.iter().any(|f| f.dita(&s)) {
                continue;
            }
            leva.extend(s);
        }
    }
    if principal.is_empty() {
        // Fora do catálogo: a primeira palavra com sentido é o remédio.
        principal.extend(
            nome.iter().map(|p| sentido(std::slice::from_ref(p))).find(|s| !s.is_empty()).unwrap_or_default(),
        );
    }
    let chave = i.medicamento_id.map_or_else(|| nome.join("-"), |id| id.to_string());
    Remedio { chave, principal, leva }
}

/// Alergia registrada contra um remédio.
fn cruza(alergia: &BTreeSet<String>, r: &Remedio) -> Option<(Certeza, &'static str)> {
    let dos_dois = |f: &&Familia| f.tem(alergia) && f.tem(&r.leva);
    let betalactamico = |s: &BTreeSet<String>| BETALACTAMICOS.iter().any(|f| f.tem(s));
    let grupo = ["lactamico", "betalactamico"].iter().any(|n| alergia.contains(*n));
    if !alergia.is_disjoint(&r.leva)
        || FAMILIAS.iter().filter(dos_dois).any(|f| f.certa || f.dita(alergia))
        || (grupo && betalactamico(&r.leva))
    {
        return Some((Certeza::Alta, "É o mesmo remédio ou da mesma família"));
    }
    if betalactamico(alergia) && betalactamico(&r.leva) {
        return Some((Certeza::Media, "As famílias são próximas: a reação cruzada é possível, não certa"));
    }
    // Alergia a azitromicina, receita com claritromicina.
    FAMILIAS
        .iter()
        .any(|f| dos_dois(&f))
        .then_some((Certeza::Media, "É da mesma família: a reação é possível, não certa"))
}

/// Uso contínuo com menos que isto pela frente é renovação, não repetição.
const RENOVA: f64 = 7.0;

fn em_uso(i: &Item, idade: f64) -> bool {
    i.duracao().is_some_and(|d| d - idade > if i.continuo { RENOVA } else { 0.0 })
}

/// O que foi receitado aqui e ainda corre, do mais novo ao mais velho, com o dia da receita. Uso contínuo vale até a
/// receita sair do ano: quem para de tomar avisa na consulta.
#[must_use]
pub fn correndo(usos: &[Uso]) -> Vec<(&Item, &str)> {
    let mut vistos = BTreeSet::new();
    usos.iter()
        .flat_map(|u| u.itens.iter().map(move |i| (u, i)))
        .filter(|(u, i)| i.continuo || i.duracao().is_some_and(|d| d > u.idade))
        .filter(|(_, i)| vistos.insert(palavras(&i.nome).join(" ")))
        .map(|(u, i)| (i, &*u.dia))
        .collect()
}

/// `repeticao` segue o módulo `alergia_interacao`. O aviso de alergia registrada aparece sempre.
#[must_use]
pub fn avisos(
    alergias: &[Alergia],
    usos: &[Uso],
    itens: &[Item],
    catalogo: &Catalogo,
    repeticao: bool,
) -> Vec<Aviso> {
    avisos_em("receita", alergias, usos, itens, catalogo, repeticao)
}

/// A mesma regra para a receita e para a folha de infusão. `onde` é como a tela chama o papel.
#[must_use]
pub fn avisos_em(
    onde: &str,
    alergias: &[Alergia],
    usos: &[Uso],
    itens: &[Item],
    catalogo: &Catalogo,
    repeticao: bool,
) -> Vec<Aviso> {
    let remedios: Vec<Remedio> = itens.iter().map(|i| conhece(i, catalogo)).collect();
    let alergias: Vec<_> = alergias.iter().map(|a| (a, sentido(&palavras(&a.substancia)))).collect();
    let mut lista = Vec::new();
    for (n, (item, r)) in itens.iter().zip(&remedios).enumerate() {
        for (a, s) in &alergias {
            if let Some((certeza, porque)) = cruza(s, r) {
                // O que o paciente informou ainda pode ser engano: aparece, e quem trava é o registro.
                let certeza = if a.informada { Certeza::Media } else { certeza };
                let origem = if a.informada {
                    "o paciente informou alergia, ainda sem conferir,"
                } else {
                    "alergia registrada"
                };
                lista.push(Aviso {
                    id: format!("alergia:{}:{}", a.id, r.chave),
                    item: n,
                    tipo: Tipo::Alergia,
                    texto: format!("{}: {origem} a {}. {porque}.", item.nome, a.substancia),
                    certeza,
                    trava: certeza == Certeza::Alta,
                    geral: false,
                    justificativa: None,
                });
            }
        }
    }
    if !repeticao {
        return lista;
    }
    let repete = |a: &Remedio, b: &Remedio| {
        a.chave == b.chave || (!a.principal.is_empty() && a.principal == b.principal)
    };
    let aviso = |id: String, item: usize, texto: String, certeza: Certeza| Aviso {
        id,
        item,
        tipo: Tipo::Repetido,
        texto,
        certeza,
        trava: false,
        geral: false,
        justificativa: None,
    };
    for (n, r) in remedios.iter().enumerate() {
        if let Some(antes) = remedios[..n].iter().find(|a| repete(a, r)) {
            let certeza = if antes.chave == r.chave { Certeza::Alta } else { Certeza::Media };
            let texto = format!("{} aparece duas vezes nesta {onde}.", itens[n].nome);
            lista.push(aviso(format!("repetido:{}", r.chave), n, texto, certeza));
        }
    }
    for u in usos {
        let ativos: Vec<Remedio> =
            u.itens.iter().filter(|i| em_uso(i, u.idade)).map(|i| conhece(i, catalogo)).collect();
        for (n, r) in remedios.iter().enumerate() {
            if ativos.iter().any(|a| repete(a, r)) {
                let texto = format!("{} já está em uso pela receita de {}.", itens[n].nome, u.dia);
                lista.push(aviso(format!("em_uso:{}:{}", u.id, r.chave), n, texto, Certeza::Media));
            }
        }
    }
    lista
}

/// Remédio que as referências publicadas dizem para não dar, ou que intoxica fácil, naquela espécie.
struct Toxico {
    especie: &'static str,
    remedios: &'static [&'static str],
    /// O que a referência diz, sem dose.
    porque: &'static str,
    fonte: &'static str,
}
const MSD: &str = "Manual Veterinário MSD";
/// Só o que é consenso publicado, com a fonte em cada linha. Curta de propósito: o que não está aqui não gera aviso.
/// - Paracetamol, ibuprofeno e naproxeno: <https://www.merckvetmanual.com/toxicology/toxicoses-from-human-analgesics>
/// - Permetrina: Sutton, Bates e Campbell, J Feline Med Surg 2007, <https://pmc.ncbi.nlm.nih.gov/articles/pmid/17627861>
/// - Coelho: <https://www.merckvetmanual.com/exotic-and-laboratory-animals/rabbits/management-of-rabbits>
#[rustfmt::skip]
const TOXICOS: [Toxico; 6] = [
    Toxico { especie: "gato", remedios: &["paracetamol"],
        porque: "o gato se intoxica com muito menos que o cão", fonte: MSD },
    Toxico { especie: "gato", remedios: &["ibuprofeno", "naproxeno"],
        porque: "o gato é ainda mais sensível que o cão", fonte: MSD },
    Toxico { especie: "gato", remedios: &["permetrina"],
        porque: "na pele, é contraindicada em gato pelo risco de intoxicação", fonte: "Journal of Feline Medicine and Surgery, 2007" },
    Toxico { especie: "cao", remedios: &["ibuprofeno", "naproxeno"],
        porque: "em cão, a margem de segurança é estreita, com úlcera e lesão do rim", fonte: MSD },
    Toxico { especie: "coelho", remedios: &["clindamicina", "lincomicina", "eritromicina", "ampicilina", "amoxicilina", "cefalexina",
            "cefadroxila"],
        porque: "por boca, é contraindicado em coelho pelo efeito no intestino", fonte: MSD },
    Toxico { especie: "coelho", remedios: &["fipronil"],
        porque: "é contraindicado em coelho pelo risco de reação grave", fonte: MSD },
];

/// Alergia contada que não achou parente em `vistos`. As listas daqui são curtas: não achar não é dizer que pode, e quem
/// assina precisa saber que a pessoa contou. Uma vez por nome, e nunca trava.
#[must_use]
pub fn contadas(alergias: &[Alergia], vistos: &[Aviso]) -> Vec<Aviso> {
    let nome = |a: &Alergia| palavras(&a.substancia).join("-");
    let mut ditas: BTreeSet<String> = alergias
        .iter()
        .filter(|a| !a.informada || vistos.iter().any(|v| v.id.starts_with(&format!("alergia:{}:", a.id))))
        .map(nome)
        .collect();
    alergias
        .iter()
        .filter(|a| ditas.insert(nome(a)))
        .map(|a| Aviso {
            id: format!("contada:{}", nome(a)),
            item: 0,
            tipo: Tipo::Alergia,
            texto: format!(
                "Contou alergia a {}, e ela ainda não está na ficha. Não achei parentesco com o que está aqui: confirme antes de assinar.",
                a.substancia
            ),
            certeza: Certeza::Media,
            trava: false,
            geral: true,
            justificativa: None,
        })
        .collect()
}

/// O que se sabe que faz mal à espécie. Nunca trava e nunca diz dose: quem decide é quem assina.
#[must_use]
pub fn da_especie(especie: Option<&str>, itens: &[Item], catalogo: &Catalogo) -> Vec<Aviso> {
    let Some(especie) = especie else { return vec![] };
    let mut lista = Vec::new();
    for (n, item) in itens.iter().enumerate() {
        let r = conhece(item, catalogo);
        for t in TOXICOS.iter().filter(|t| t.especie == especie) {
            let Some(qual) = t.remedios.iter().find(|m| r.leva.contains(**m)) else { continue };
            lista.push(Aviso {
                id: format!("especie:{qual}:{}", r.chave),
                item: n,
                tipo: Tipo::Especie,
                texto: format!("{}: {}. Fonte: {}.", item.nome, t.porque, t.fonte),
                certeza: Certeza::Alta,
                trava: false,
                geral: false,
                justificativa: None,
            });
        }
    }
    lista
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ciente {
    pub id: String,
    #[serde(default)]
    pub justificativa: Option<String>,
}

/// Confere a ciência de cada aviso e guarda a justificativa dentro dele.
///
/// # Errors
/// `aviso_sem_ciencia` ou `falta_justificativa`.
pub fn confere(avisos: &mut [Aviso], cientes: &[Ciente]) -> Resposta<()> {
    for a in avisos.iter_mut() {
        let Some(c) = cientes.iter().find(|c| c.id == a.id) else {
            return Err(Erro::conflito("aviso_sem_ciencia", "Há um aviso que você ainda não viu. Confira."));
        };
        let j = c.justificativa.as_deref().map(str::trim).filter(|j| !j.is_empty());
        if j.is_some_and(|j| j.contains('\0') || j.chars().count() > 500) {
            return Err(Erro::invalido("texto_longo", "A justificativa passou de 500 letras."));
        }
        if a.trava && j.map_or(0, |j| j.chars().filter(|c| c.is_alphanumeric()).count()) < JUSTIFICATIVA {
            return Err(Erro::conflito(
                "falta_justificativa",
                "O paciente tem alergia registrada. Troque o remédio ou escreva por que vai manter.",
            ));
        }
        a.justificativa = j.map(str::to_owned);
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::catalogo::testes::exemplo;

    fn mao(nome: &str) -> Item {
        Item { nome: nome.into(), ..Item::default() }
    }
    fn cat(n: u128) -> Item {
        let mut i = [Item { medicamento_id: Some(Uuid::from_u128(n)), ..Item::default() }];
        arruma(&mut i, &exemplo()).unwrap();
        i[0].clone()
    }
    fn alergia(s: &str) -> Alergia {
        Alergia { id: Uuid::from_u128(77), substancia: s.into(), informada: false }
    }
    fn certeza(a: &str, i: Item) -> Option<Certeza> {
        avisos(&[alergia(a)], &[], &[i], &exemplo(), true).first().map(|a| a.certeza)
    }

    #[test]
    fn penicilina_com_amoxicilina_e_alta_e_trava() {
        for i in [cat(5), cat(4), mao("AMOXICILINA suspensão"), mao("Ampicilina 500"), mao("Benzetacil")] {
            let l = avisos(&[alergia("Penicilina")], &[], std::slice::from_ref(&i), &exemplo(), false);
            assert_eq!(l.len(), 1, "{}", i.nome);
            assert!(l[0].certeza == Certeza::Alta && l[0].trava && l[0].tipo == Tipo::Alergia);
        }
    }

    #[test]
    fn penicilina_com_cefalosporina_e_media_e_nao_trava() {
        let l = avisos(&[alergia("Penicilinas")], &[], &[mao("Cefalexina 500 mg")], &exemplo(), true);
        assert_eq!((l[0].certeza, l[0].trava), (Certeza::Media, false));
        assert!(l[0].texto.contains("possível, não certa"));
        assert_eq!(certeza("cefalosporina", cat(5)), Some(Certeza::Media));
        assert_eq!(certeza("Cefalexina", mao("Ceftriaxona 1 g")), Some(Certeza::Alta));
    }

    #[test]
    fn o_que_faz_mal_a_especie_avisa_e_nao_trava() {
        let l = |e: &str, nome: &str| da_especie(Some(e), &[mao(nome)], &exemplo());
        for (e, nome) in [
            ("gato", "Tylenol 750 mg"),
            ("gato", "Paracetamol gotas"),
            ("gato", "Permetrina loção"),
            ("gato", "Flanax"),
            ("cao", "Advil"),
            ("cao", "naproxeno 250"),
            ("coelho", "Clavulin"),
            ("coelho", "Fipronil spray"),
        ] {
            let l = l(e, nome);
            assert_eq!(l.len(), 1, "{nome} em {e}");
            assert!(!l[0].trava && l[0].tipo == Tipo::Especie && l[0].texto.contains("Fonte: "));
            assert!(!l[0].texto.contains(" mg/") && !l[0].texto.to_lowercase().contains("dose"));
        }
        for (e, nome) in [
            ("cao", "Paracetamol"),
            ("cao", "Permetrina"),
            ("gato", "Meloxicam"),
            ("cavalo", "Ibuprofeno"),
            ("coelho", "Enrofloxacino"),
            ("outro", "Ibuprofeno"),
        ] {
            assert!(l(e, nome).is_empty(), "{nome} em {e}");
        }
        assert!(da_especie(None, &[mao("Ibuprofeno")], &exemplo()).is_empty(), "gente não tem espécie");
    }

    #[test]
    fn compara_sem_acento_apelido_e_plural() {
        assert_eq!(certeza("Anti-inflamatórios", cat(3)), Some(Certeza::Alta));
        assert_eq!(certeza("anti-inflamatorio", mao("IBUPROFENO gotas")), Some(Certeza::Alta));
        assert_eq!(certeza("Novalgina", cat(10)), Some(Certeza::Alta));
        assert_eq!(certeza("AAS", mao("Aspirina 100 mg")), Some(Certeza::Alta));
        assert_eq!(certeza("Sulfa", mao("Bactrim F")), Some(Certeza::Alta));
        assert_eq!(certeza("ácido clavulânico", cat(4)), Some(Certeza::Alta));
        assert_eq!(certeza("Azitromicina", cat(7)), Some(Certeza::Media), "mesma família no catálogo");
    }

    /// O catálogo que vai para o banco, e não o de exemplo.
    fn de_verdade() -> Catalogo {
        let tsv = include_str!("../../../../banco/catalogo/medicamentos.tsv");
        let um = |(n, l): (usize, &str)| {
            let c: Vec<&str> = l.split('\t').collect();
            let substancias: Vec<&str> = c[4].split('|').collect();
            crate::catalogo::testes::remedio(n as u128, c[0], Folha::Simples, &substancias)
        };
        Catalogo::novo(tsv.lines().enumerate().map(um).collect())
    }

    #[test]
    fn familia_do_catalogo_esta_na_lista() {
        let tsv = include_str!("../../../../banco/catalogo/medicamentos.tsv");
        for l in tsv.lines() {
            let mut s = l.split('\t').nth(4).unwrap().split('|').map(|s| sentido(&palavras(s)));
            let remedio = s.next().unwrap();
            for f in s.filter_map(|s| FAMILIAS.iter().find(|f| f.dita(&s))) {
                // A clindamicina não é macrolídeo: o catálogo diz que é, e aqui não se repete o engano.
                assert!(
                    f.tem(&remedio) || remedio.contains("clindamicina") || remedio.contains("paracetamol"),
                    "{l}"
                );
            }
        }
    }

    #[test]
    fn avisa_por_familia_marca_e_jeito_de_escrever() {
        let c = de_verdade();
        let ve = |a: &str, nome: &str| {
            let da_lista = c.do_nome(nome).map(|r| Item { medicamento_id: Some(r.id), ..mao(nome) });
            let l = avisos(&[alergia(a)], &[], &[da_lista.unwrap_or_else(|| mao(nome))], &c, false);
            l.first().map(|a| a.certeza)
        };
        let (alta, media) = (Some(Certeza::Alta), Some(Certeza::Media));
        for (a, nome, espera) in [
            ("AINES", "Ibuprofeno 600 mg", alta),
            ("AINE", "Cetoprofeno 50 mg", alta),
            ("Antiinflamatório", "Nimesulida 100 mg", alta),
            ("Betalactâmicos", "Amoxicilina 500 mg", alta),
            ("beta-lactâmico", "Ceftriaxona 500 mg, injetável", alta),
            ("Penicilina", "Dicloxacilina", alta),
            ("Penicilina", "Clavulin BD", alta),
            ("Penicilina", "Meropeném 1.000 mg, injetável", media),
            ("Cefalosporinas", "Cefovecina", alta),
            ("Ácido clavulânico", "Amoxicilina com clavulanato 875 mg + 125 mg", alta),
            ("Dipirona", "Neosaldina", alta),
            ("Dipirona", "Buscopan composto", alta),
            ("Dorflex", "Dipirona 500 mg", alta),
            ("Voltaren", "Diclofenaco 50 mg", alta),
            ("AAS", "Ibuprofeno 600 mg", media),
            ("Ácido acetilsalicílico", "Naproxeno 500 mg", media),
            ("Cetorolaco", "Diclofenaco 50 mg", media),
            ("Quinolonas", "Ofloxacino 3 mg/ml, colírio", alta),
            ("Ciprofloxacino", "Gatifloxacino 3 mg/ml, colírio", media),
            ("Sulfa", "Sulfassalazina 500 mg, liberação prolongada", alta),
            ("Azitromicina", "Claritromicina 25 mg/ml, suspensão", media),
            ("Azitromicina", "Clindamicina 300 mg", None),
            ("Buscopan", "Dipirona 500 mg", None),
            ("Fosfomicina trometamol", "Cetorolaco trometamina 10 mg", None),
            ("Penicilina", "Dipirona 500 mg", None),
            ("Dipirona", "Ibuprofeno 600 mg", None),
        ] {
            assert_eq!(ve(a, nome), espera, "{a} com {nome}");
        }
    }

    #[test]
    fn nao_avisa_a_toa() {
        for (a, i) in [
            ("Penicilina", cat(1)),
            ("Penicilina", cat(6)),
            ("Vitamina B12", cat(9)),
            ("Ácido acetilsalicílico", cat(4)),
            ("Dipirona sódica", mao("Diclofenaco sódico 50 mg")),
            ("Penicilina", mao("Remédio para cefaleia")),
            ("Látex", cat(5)),
            ("Sulfa", mao("Sulfato ferroso")),
            ("", cat(5)),
        ] {
            assert_eq!(certeza(a, i.clone()), None, "{a} com {}", i.nome);
        }
    }

    #[test]
    fn repetido_na_receita_e_com_o_que_ja_usa() {
        let c = exemplo();
        let l = avisos(&[], &[], &[cat(1), cat(2), cat(1), mao("paracetamol 750")], &c, true);
        assert_eq!(
            l.iter().map(|a| (a.item, a.certeza)).collect::<Vec<_>>(),
            [(2, Certeza::Alta), (3, Certeza::Media)]
        );
        let uso = |i: Item, idade| Uso {
            id: Uuid::from_u128(5),
            de: None,
            dia: "28/09".into(),
            idade,
            itens: vec![i],
        };
        let cinco = Item { dias: Some(5), ..cat(1) };
        let sempre = Item { continuo: true, dose: Some(1.0), vezes: Some(1), quantidade: Some(30), ..cat(2) };
        let conta = |u: Uso| avisos(&[], &[u], &[cat(1), cat(2)], &c, true).len();
        assert_eq!(conta(uso(cinco.clone(), 3.0)), 1);
        assert_eq!(conta(uso(cinco, 6.0)), 0, "já acabou");
        assert_eq!(conta(uso(sempre.clone(), 10.0)), 1);
        assert_eq!(conta(uso(sempre, 25.0)), 0, "renovar no fim não é repetir");
        assert_eq!(avisos(&[], &[], &[mao("Vitamina C"), mao("Vitamina D")], &c, true).len(), 0);
    }

    #[test]
    fn modulo_desligado_tira_repeticao_e_deixa_alergia() {
        let l = avisos(&[alergia("Penicilina")], &[], &[cat(5), cat(5)], &exemplo(), false);
        assert!(l.len() == 2 && l.iter().all(|a| a.tipo == Tipo::Alergia));
    }

    #[test]
    fn id_nao_depende_da_ordem_nem_da_dose() {
        let ids = |i: &[Item]| -> BTreeSet<String> {
            avisos(&[alergia("Penicilina")], &[], i, &exemplo(), true).into_iter().map(|a| a.id).collect()
        };
        let forte = Item { dose: Some(2.0), ..cat(5) };
        assert_eq!(ids(&[cat(1), cat(5)]), ids(&[forte, cat(1)]));
        assert_ne!(ids(&[cat(5)]), ids(&[cat(4)]), "outro remédio pede outra ciência");
        assert_eq!(ids(&[mao("Amoxicilina 250")]), ids(&[mao(" AMOXICILINA  250")]));
    }

    #[test]
    fn ciencia_e_justificativa() {
        let base = avisos(&[alergia("Penicilina")], &[], &[cat(5), mao("Cefalexina")], &exemplo(), true);
        let tenta = |js: &[Option<&str>]| {
            let c: Vec<Ciente> = base
                .iter()
                .zip(js)
                .map(|(a, j)| Ciente { id: a.id.clone(), justificativa: j.map(str::to_owned) })
                .collect();
            let mut a = base.clone();
            confere(&mut a, &c).map(|()| a).map_err(|e| match e {
                Erro::Conflito { codigo, .. } | Erro::Invalido { codigo, .. } => codigo,
                _ => "outro",
            })
        };
        assert_eq!(tenta(&[]), Err("aviso_sem_ciencia"));
        assert_eq!(tenta(&[None, None]), Err("falta_justificativa"));
        assert_eq!(tenta(&[Some(". . . . . . ."), None]), Err("falta_justificativa"));
        assert_eq!(
            tenta(&[Some("Teste negativo em 2025"), None]).unwrap()[0].justificativa.as_deref(),
            Some("Teste negativo em 2025")
        );
        assert_eq!(tenta(&[Some("Teste negativo em 2025")]), Err("aviso_sem_ciencia"));
    }

    #[test]
    fn faixas_do_item() {
        let c = exemplo();
        let ok = |i: Item| arruma(&mut [i], &c).is_ok();
        assert!(ok(mao("Chá de camomila")) && !ok(mao(" x ")));
        for d in [0.0, -1.0, 1000.5, f64::NAN, f64::INFINITY] {
            assert!(!ok(Item { dose: Some(d), ..mao("Remédio X") }), "{d}");
        }
        assert!(ok(Item {
            dose: Some(0.5),
            vezes: Some(24),
            dias: Some(365),
            quantidade: Some(2000),
            ..mao("Xis")
        }));
        assert!(!ok(Item { vezes: Some(0), ..mao("Xis") }) && !ok(Item { vezes: Some(25), ..mao("Xis") }));
        assert!(
            !ok(Item { dias: Some(366), ..mao("Xis") }) && !ok(Item { quantidade: Some(0), ..mao("Xis") })
        );
        assert!(!ok(Item { dias: Some(7), continuo: true, ..mao("Xis") }));
        assert!(!ok(Item { medicamento_id: Some(Uuid::from_u128(999)), ..mao("Xis") }));
    }

    #[test]
    fn dias_e_uso_continuo_sao_dois_prazos() {
        let dois = |dias: Option<i32>, continuo: bool, t: &str| {
            Item { dias, continuo, instrucao: t.into(), ..Item::default() }.dois_prazos()
        };
        for t in [
            "1 comprimido de 8 em 8 horas por 7 dias uso contínuo",
            "Uso contínuo, durante duas semanas",
            "1 comprimido à noite, 7dias, contínuo",
            "por 1 mês, depois de comer, uso contínuo",
            "1 comprimido à noite por 7 (sete) dias, uso contínuo",
            "1 comprimido à noite por 40 (quarenta) dias, uso contínuo",
            "1 comprimido à noite para 7 dias, uso contínuo",
            "1 comprimido à noite (por 7 dias), uso contínuo",
            "1 comprimido à noite por 7 dias, não tomar com leite, uso contínuo",
            // Número por extenso se lê inteiro.
            "1 comprimido à noite por onze dias, uso contínuo",
            "1 comprimido à noite por dezenove dias, uso contínuo",
            "1 comprimido à noite por vinte e um dias, uso contínuo",
            "1 comprimido à noite por quarenta dias, uso contínuo",
            "1 comprimido à noite por cento e vinte dias, uso contínuo",
            "1 comprimido à noite por 21 (vinte e um) dias, uso contínuo",
            "1 comprimido à noite por vinte e um (21) dias, uso contínuo",
            // O que não é prazo não esconde o prazo de verdade.
            "1 comprimido à noite por 7 dias, uso contínuo. Caixa para 30 dias",
            "1 comprimido à noite, 1 dia sim, 1 dia não, por 30 dias, uso contínuo",
        ] {
            assert!(dois(None, true, t) && dois(Some(7), false, t) && dois(None, false, t), "{t}");
        }
        // Um no campo e o outro na frase também.
        assert!(dois(Some(7), false, "1 comprimido à noite, uso contínuo"));
        assert!(dois(None, true, "1 comprimido à noite por 7 dias"));
        assert!(dois(None, true, "1 comprimido à noite por dezesseis dias"));
        for t in [
            "",
            "1 comprimido de 8 em 8 horas, uso contínuo",
            "uso contínuo, retorno em 30 dias",
            "1 comprimido a cada 3 dias, uso contínuo",
            "uma vez por dia, 5 dias por semana, uso contínuo",
            "1 comprimido à noite, 5 dias/semana, uso contínuo",
            "1 comprimido à noite, 5 dias/sem, uso contínuo",
            "1 comprimido à noite de 15/15 dias, uso contínuo",
            "por 21 dias, pausa de 7 dias, uso contínuo",
            "2 por 7 dias, depois 1 comprimido, uso contínuo",
            "1 comprimido 1 dia sim, 1 dia não, uso contínuo",
            "1 comprimido à noite, 1 (um) dia sim e 1 (um) dia não, uso contínuo",
            "1 comprimido à noite nos primeiros 7 dias e 2 a seguir, uso contínuo",
            "1 comprimido à noite, uso contínuo. Caixa para 30 dias",
            "1 comprimido à noite, uso contínuo. 1 caixa com 30 comprimidos para 30 dias",
            "1 comprimido à noite, uso contínuo, receita válida por 6 meses",
            "1 comprimido à noite, uso contínuo. Validade: 6 meses",
            "1 comprimido à noite, uso contínuo, retorno em 30 (trinta) dias",
            "1 comprimido ao meio dia, uso contínuo",
            "1 comprimido a cada vinte e um dias, uso contínuo",
            "1 comprimido à noite, uso contínuo, retorno em quarenta e cinco dias",
            "1 comprimido à noite, uso contínuo. Cartela com vinte e um comprimidos para vinte e um dias",
        ] {
            assert!(!dois(None, true, t), "{t}");
        }
        assert!(!dois(Some(7), false, "1 comprimido de 8 em 8 horas por 7 dias"));
    }

    #[test]
    fn folha_e_a_mais_cuidadosa() {
        let c = exemplo();
        let folha = |i: Item| {
            let mut l = [i];
            arruma(&mut l, &c).unwrap();
            l[0].folha
        };
        assert_eq!(folha(mao("Sertralina 25 mg")), Folha::Controlado);
        assert_eq!(folha(mao("Chá")), Folha::Simples);
        assert_eq!(folha(Item { tipo: Folha::Controlado, ..mao("Fórmula") }), Folha::Controlado);
        let mentira =
            Item { medicamento_id: Some(Uuid::from_u128(5)), folha: Folha::Simples, ..mao("Outro nome") };
        assert_eq!(folha(mentira), Folha::Antibiotico);
    }
}
