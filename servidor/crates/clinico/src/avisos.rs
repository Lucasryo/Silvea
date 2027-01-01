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
    bate,
    catalogo::{Catalogo, Folha},
    marcas,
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
    /// O que a pessoa disse. Com `medicamento_id`, vale o do catálogo. Vazio é ninguém disse, e não vai para o banco.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<Folha>,
    /// Foi a pessoa quem tocou no tipo, porque o nome não é conhecido. Só vale assim: `simples` sozinho pode ser o começo da tela.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tipo_dito: bool,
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

    /// Ninguém sabe em que folha ele sai: o nome não é conhecido e a pessoa ainda não disse. Nunca se assume que é simples.
    #[must_use]
    pub fn falta_tipo(&self, c: &Catalogo) -> bool {
        let disse = self.tipo.is_some_and(|t| self.tipo_dito || t != Folha::Simples);
        self.medicamento_id.is_none() && !disse && !marcas::sabe(&self.nome, c).conhecido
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
            (i.nome, i.unidade, i.tipo) = (r.nome.clone(), r.unidade.clone(), Some(r.tipo));
            i.tipo_dito = false;
            i.folha = r.tipo;
            i.lista.clone_from(&r.lista);
        } else {
            i.nome = i.nome.trim().to_owned();
            i.unidade = i.unidade.trim().to_owned();
            // O que a pessoa diz só sobe a folha. Nome conhecido manda, e "foi ela quem disse" não cabe nele.
            let sabe = marcas::sabe(&i.nome, catalogo);
            i.tipo_dito = i.tipo_dito && i.tipo.is_some() && !sabe.conhecido;
            i.folha = sabe.regra.folha.max(i.tipo.unwrap_or_default());
            i.lista = sabe.regra.lista.map(str::to_owned);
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

/// O dia em que a pessoa disse que não tem alergia, ou nada se ninguém perguntou. `$1` é o fuso. A regra é a de `perguntou_de`.
macro_rules! negou_em {
    () => {
        "(select to_char(p.alergia_perguntada_em at time zone $1, 'DD/MM/YYYY') where not exists (select from alergias y \
            where y.paciente_id = p.id and (y.retirada_em is null or y.retirada_em > p.alergia_perguntada_em)))"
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
pub(crate) use {alergias_de, contadas_de, negou_em, perguntou_de, por_registrar, usos_de};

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
    /// O que está escrito pede outra olhada: gotas depressa demais na infusão, conta que não parece possível e nome a uma
    /// letra de outro.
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
pub(crate) struct Familia {
    /// Como se escreve a família inteira na ficha.
    pub nomes: &'static [&'static str],
    pub membros: &'static [&'static str],
    /// Quem reage a um reage aos outros, até prova em contrário.
    certa: bool,
}
// Lista fechada, e não "começa com cef": cefaleia é queixa, não remédio.
/// As sete primeiras são as de sempre. Das outras, o que a fonte diz, lida em 01/01/2027. Pede leitura de profissional:
/// - Aminoglicosídeo, tetraciclina, anestésico amida e inibidor da ECA: as bulas de tobramicina, doxiciclina, lidocaína e
///   enalapril contraindicam em quem reagiu a outro do grupo. <https://dailymed.nlm.nih.gov>
/// - Anticonvulsivante aromático: a bula da carbamazepina conta reação em quem reagiu a fenitoína, primidona e
///   fenobarbital, e em quem trocou por oxcarbazepina.
/// - Opioide com a peça da morfina: a reação cruzada é mais provável entre eles que com fentanila, metadona e tramadol, que
///   por isso só entram quando a ficha diz o grupo inteiro. <https://www.pharmacytimes.com/view/opioid-allergy-pseudo-allergy-or-adverse-effect>
/// - Corticoide: a reação cruzada é descrita na alergia tardia e não está provada na imediata.
///   <https://smw.ch/index.php/smw/article/view/3296>
/// - Pirazolona: <https://pmc.ncbi.nlm.nih.gov/articles/PMC6004000>
/// - Nitroimidazólico: a bula do tinidazol contraindica em quem reagiu a outro do grupo.
#[rustfmt::skip]
pub(crate) const FAMILIAS: [Familia; 16] = [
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
    Familia {
        nomes: &["aminoglicosideo", "aminoglicosidio"],
        membros: &["gentamicina", "tobramicina", "amicacina", "neomicina", "estreptomicina", "netilmicina", "canamicina"],
        certa: false,
    },
    Familia {
        nomes: &["ciclina"],
        membros: &["tetraciclina", "doxiciclina", "minociclina", "limeciclina", "oxitetraciclina", "tigeciclina"],
        certa: false,
    },
    Familia {
        nomes: &["nitroimidazolico", "imidazolico"],
        membros: &["metronidazol", "secnidazol", "tinidazol", "ornidazol", "nimorazol", "benznidazol"],
        certa: false,
    },
    Familia {
        nomes: &["pirazolona"],
        membros: &["dipirona", "propifenazona", "fenazona", "aminofenazona"],
        certa: false,
    },
    Familia {
        nomes: &["morfinico"],
        membros: &["morfina", "codeina", "oxicodona", "hidromorfona", "hidrocodona", "diidrocodeina", "etilmorfina",
            "buprenorfina", "nalbufina"],
        certa: false,
    },
    Familia {
        nomes: &["anticonvulsivante"],
        membros: &["carbamazepina", "oxcarbazepina", "fenitoina", "fenobarbital", "primidona"],
        certa: false,
    },
    Familia {
        nomes: &["ieca"],
        membros: &["captopril", "enalapril", "lisinopril", "ramipril", "perindopril", "benazepril", "fosinopril", "quinapril",
            "trandolapril", "cilazapril", "delapril"],
        certa: false,
    },
    Familia {
        nomes: &["corticoide", "corticosteroide", "glicocorticoide", "cortisona"],
        membros: &["prednisona", "prednisolona", "metilprednisolona", "dexametasona", "betametasona", "hidrocortisona",
            "triancinolona", "deflazacorte", "budesonida", "fluticasona", "mometasona", "beclometasona", "clobetasol",
            "fludrocortisona", "desonida", "ciclesonida"],
        certa: false,
    },
    Familia {
        nomes: &["anestesico"],
        membros: &["lidocaina", "bupivacaina", "levobupivacaina", "ropivacaina", "mepivacaina", "prilocaina", "articaina"],
        certa: false,
    },
];
/// Grupo que só conta quando a ficha diz o nome dele: entre os membros, a troca de um por outro é o que se faz.
const OPIOIDES: &[&str] = &[
    "morfina",
    "codeina",
    "oxicodona",
    "hidromorfona",
    "hidrocodona",
    "buprenorfina",
    "nalbufina",
    "tramadol",
    "fentanila",
    "metadona",
    "petidina",
    "tapentadol",
    "remifentanila",
    "sufentanila",
    "alfentanila",
    "dextropropoxifeno",
];
/// As três primeiras têm a mesma peça, e quem tem alergia ao grupo inteiro escreve assim.
const BETALACTAMICOS: &[Familia] = {
    let (b, _) = FAMILIAS.split_at(3);
    b
};
/// Nome de rua e de marca, e o que ele leva. Marca de duas palavras fica com as duas.
#[rustfmt::skip]
pub(crate) const APELIDOS: &[(&str, &[&str])] = &[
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
    ("xilocain", &["lidocaina"]), ("xylocain", &["lidocaina"]), ("bezetacil", &["benzilpenicilina"]), ("opiaceo", &["opioide"]), ("opiacea", &["opioide"]),
];
/// Abreviação de todo dia, de quem escreve com pressa. Serve à conferência, e nunca à busca: ali "pred" ainda é começo de
/// palavra. A que pode ser dois remédios sem parentesco (levo, fluo, metro) fica de fora. Pede leitura de profissional.
#[rustfmt::skip]
pub(crate) const ABREVIADOS: &[(&str, &[&str])] = &[
    ("amoxi", &["amoxicilina"]), ("amox", &["amoxicilina"]), ("amoxiclav", &["amoxicilina", "clavulanato"]),
    ("clav", &["clavulanato"]), ("clavulanato", &["clavulanato"]), ("clavulanico", &["clavulanato"]), ("azitro", &["azitromicina"]), ("claritro", &["claritromicina"]), ("eritro", &["eritromicina"]),
    ("clinda", &["clindamicina"]), ("doxi", &["doxiciclina"]), ("cefa", &["cefalexina"]), ("cefalex", &["cefalexina"]),
    ("ceftri", &["ceftriaxona"]), ("benza", &["benzilpenicilina"]), ("norflox", &["norfloxacino"]),
    ("dipi", &["dipirona"]), ("dipir", &["dipirona"]), ("parac", &["paracetamol"]), ("paracet", &["paracetamol"]),
    ("ibupro", &["ibuprofeno"]), ("diclo", &["diclofenaco"]), ("nimes", &["nimesulida"]), ("nimesu", &["nimesulida"]),
    ("cetopro", &["cetoprofeno"]), ("dexa", &["dexametasona"]), ("predni", &["prednisona", "prednisolona"]), ("pred", &["prednisona", "prednisolona"]),
    ("clona", &["clonazepam"]), ("clonaz", &["clonazepam"]), ("alpra", &["alprazolam"]), ("diaze", &["diazepam"]),
    ("sertra", &["sertralina"]), ("escita", &["escitalopram"]), ("amitrip", &["amitriptilina"]), ("trama", &["tramadol"]),
    ("losar", &["losartana"]), ("enala", &["enalapril"]), ("hctz", &["hidroclorotiazida"]), ("metfor", &["metformina"]),
    ("sinva", &["sinvastatina"]), ("omepra", &["omeprazol"]), ("panto", &["pantoprazol"]),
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
pub(crate) const COMUNS: &[&str] = &[
    "acido", "sodico", "sodica", "potassico", "potassica", "calcico", "calcica", "magnesico", "magnesica",
    "cloridrato", "bromidrato", "sulfato", "fosfato", "acetato", "maleato", "succinato", "tartarato", "mesilato",
    "besilato", "nitrato", "citrato", "carbonato", "cloreto", "hidroxido", "sodio", "potassio", "calcio", "magnesio",
    "vitamina", "complexo", "composto", "anti", "com", "sem", "para", "por", "dos", "das", "uso", "oral", "dose",
    "comprimido", "capsula", "gota", "xarope", "creme", "pomada", "gel", "solucao", "suspensao", "injetavel",
    "colirio", "spray", "sache", "alergia", "alergico", "alergica", "reacao", "medicamento", "remedio", "generico",
    "todas", "todos", "tipo", "forte", "infantil", "adulto", "mcg", "trometamol", "trometamina", "extrato", "seco",
    "humana", "humano", "heterologa", "virus", "fator", "alfa", "beta", "inativada", "recombinante",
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
        for (_, leva) in
            APELIDOS.iter().chain(ABREVIADOS).filter(|(a, _)| *a == p1 || Some(*a) == duas.as_deref())
        {
            s.extend(leva.iter().map(ToString::to_string));
        }
        if p1.len() < 3 || p1.starts_with(|c: char| c.is_ascii_digit()) || COMUNS.contains(&p1) {
            continue;
        }
        s.insert(p1.to_owned());
    }
    s
}

/// O que a marca leva, palavra por palavra.
fn da_tabela(m: &marcas::Marca) -> BTreeSet<String> {
    m.leva.iter().flat_map(|s| sentido(&palavras(s))).collect()
}

/// Uma alergia da ficha, lida.
struct Lida {
    diz: BTreeSet<String>,
    /// Escrita errado: o que parece ser, com todos os que empataram.
    parece: Option<(BTreeSet<String>, String, bool)>,
    /// Alguma coisa nela é nome de remédio ou de grupo.
    conhecida: bool,
}

/// Alergia que não é de remédio, ou que diz que não há: não há o que comparar, e perguntar cansaria à toa.
#[rustfmt::skip]
const NAO_E_REMEDIO: &[&str] = &[
    "nega", "nenhuma", "nenhum", "nao", "latex", "borracha", "camarao", "marisco", "crustaceo", "fruto", "mar", "peixe", "poeira",
    "acaro", "mofo", "fungo", "polen", "graminea", "leite", "lactose", "caseina", "proteina", "ovo", "amendoim", "castanha", "noz",
    "nozes", "soja", "trigo", "gluten", "milho", "corante", "conservante", "chocolate", "cacau", "morango", "kiwi", "abacaxi",
    "banana", "mamao", "tomate", "frango", "carne", "porco", "abelha", "vespa", "formiga", "inseto", "mosquito", "picada", "gato",
    "cachorro", "pelo", "animal", "animais", "niquel", "bijuteria", "metal", "esmalte", "perfume", "cosmetico", "sabao",
    "detergente", "sol", "frio", "calor", "esparadrapo", "micropore", "adesivo", "curativo", "fumaca", "cigarro", "contraste",
    "iodo", "iodado", "tinta", "cabelo", "cloro", "mel",
];

/// A palavra é de um remédio, de uma família ou de um apelido?
fn e_nome(w: &str, c: &Catalogo) -> bool {
    FAMILIAS.iter().any(|f| f.nomes.contains(&w) || f.membros.contains(&w))
        || matches!(w, "lactamico" | "betalactamico" | "opioide")
        || de_marca(w)
        || c.e_substancia(w)
        || marcas::registrado(w)
}

/// Lê a ficha pedaço por pedaço: "Dipirona, Keflex e camarão" são três alergias.
fn le(substancia: &str, c: &Catalogo) -> Lida {
    let mut l = Lida { diz: BTreeSet::new(), parece: None, conhecida: false };
    let inteira = palavras(substancia);
    l.diz = sentido(&inteira);
    l.conhecida = l.diz.iter().any(|w| e_nome(w, c));
    for pedaco in substancia.split([',', ';', '/', '+', '(', ')', '.', '\n']) {
        let p = palavras(pedaco);
        for p in p.split(|w| w == "e" || w == "ou") {
            if let Some((_, m)) = marcas::na_frente(p).filter(|(n, _)| !marcas::de_todo_dia(n)) {
                l.diz.extend(da_tabela(m));
                l.conhecida = true;
            }
            for (w, s) in p.iter().map(|w| (w, singular(w))) {
                if e_nome(s, c)
                    || e_nome(w, c)
                    || NAO_E_REMEDIO.contains(&s)
                    || NAO_E_REMEDIO.contains(&w.as_str())
                {
                    continue;
                }
                let Some(nomes) = marcas::parece(s).or_else(|| marcas::parece(w)) else { continue };
                l.conhecida = true;
                let leva = nomes.iter().flat_map(|n| sentido_de(n));
                let (junto, qual, um_so) =
                    l.parece.get_or_insert_with(|| (BTreeSet::new(), nomes[0].to_owned(), true));
                junto.extend(leva);
                *um_so &= nomes.len() == 1;
                if !qual.contains(nomes[0]) {
                    qual.push_str(" e ");
                    qual.push_str(nomes[0]);
                }
            }
        }
    }
    l
}

/// Um nome do vocabulário, com o que ele leva se for marca.
fn sentido_de(nome: &str) -> BTreeSet<String> {
    let mut s = sentido(&[nome.to_owned()]);
    if let Some((_, m)) = marcas::na_frente(&[nome.to_owned()]) {
        s.extend(da_tabela(m));
    }
    s
}

/// É nome de família, e não de remédio.
pub(crate) fn e_familia(nome: &str) -> bool {
    FAMILIAS.iter().any(|f| f.dita(&sentido(&palavras(nome))))
}

/// O nome inteiro é de um grupo: "penicilina", "anti-inflamatório".
pub(crate) fn so_familia(nome: &str) -> bool {
    FAMILIAS.iter().any(|f| f.nomes.contains(&nome))
        || matches!(nome, "lactamico" | "betalactamico" | "opioide")
}

/// Tudo o que um item leva, para saber se dois nomes são do mesmo remédio. O mal escrito leva o que ele parece.
pub(crate) fn leva_de(i: &Item, c: &Catalogo) -> BTreeSet<String> {
    let r = conhece(i, c, false);
    let parece = r.parece.iter().flat_map(|n| sentido_de(n));
    r.leva.into_iter().chain(r.principal).chain(parece).collect()
}

/// A alergia dita no texto já está coberta por esta da ficha? Registrada a família, qualquer uma dela já trava.
pub(crate) fn mesma_alergia(dita: &str, ficha: &str, c: &Catalogo) -> bool {
    let (d, f) = (le(dita, c).diz, le(ficha, c).diz);
    !d.is_disjoint(&f) || FAMILIAS.iter().any(|x| x.dita(&f) && x.tem(&d))
}

/// Nada nela é de remédio: comida, bicho, poeira, ou "nega alergias".
pub(crate) fn nao_e_remedio(substancia: &str) -> bool {
    palavras(substancia)
        .iter()
        .any(|w| NAO_E_REMEDIO.contains(&singular(w)) || NAO_E_REMEDIO.contains(&w.as_str()))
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
    /// A marca por que se chegou nele, e o que ela leva, para o aviso explicar.
    marca: Option<String>,
    /// Não se conhece o nome, e é com isto que ele se parece.
    parece: Vec<&'static str>,
    conhecido: bool,
    insulina: Option<&'static str>,
}

/// `livre` é frase de gente, e não nome de remédio: ali a marca da tabela seria palavra comum, e ficam só os apelidos.
fn conhece(i: &Item, c: &Catalogo, livre: bool) -> Remedio {
    let nome = palavras(&i.nome);
    let mut leva = sentido(&nome);
    let mut principal = BTreeSet::new();
    let mut marca = None;
    let conhecido = livre || i.medicamento_id.is_some() || marcas::sabe(&i.nome, c).conhecido;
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
    if !livre
        && i.medicamento_id.is_none()
        && let Some((n, m)) = marcas::na_frente(&nome)
    {
        let tem = da_tabela(m);
        if !tem.is_subset(&leva) {
            marca = Some(format!("{} leva {}", com_maiuscula(n), em_lista(&m.leva)));
        }
        if principal.is_empty() {
            principal.extend(m.leva.first().map(|s| sentido(&palavras(s))).unwrap_or_default());
        }
        leva.extend(tem);
    }
    let parece =
        if conhecido { vec![] } else { nome.iter().find_map(|w| marcas::parece(w)).unwrap_or_default() };
    if principal.is_empty() {
        // Fora do catálogo: a primeira palavra com sentido é o remédio.
        principal.extend(
            nome.iter().map(|p| sentido(std::slice::from_ref(p))).find(|s| !s.is_empty()).unwrap_or_default(),
        );
    }
    let chave = i.medicamento_id.map_or_else(|| nome.join("-"), |id| id.to_string());
    let insulina = nome.iter().find_map(|w| INSULINAS.iter().find(|(n, _)| n == w)).map(|(_, tipo)| *tipo);
    Remedio { chave, principal, leva, marca, parece, conhecido, insulina }
}

pub(crate) fn com_maiuscula(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or_else(String::new, |p| p.to_uppercase().chain(c).collect())
}
/// NPH e regular são a mesma substância no registro, e dois remédios na vida de quem usa as duas.
fn insulinas_diferentes(a: &Remedio, b: &Remedio) -> bool {
    let tipo = |r: &Remedio| r.insulina;
    a.principal.contains("insulina") && matches!((tipo(a), tipo(b)), (Some(x), Some(y)) if x != y)
}
/// O tipo de insulina dito no nome, pela letra da marca ou por extenso: "Novolin N", "insulina regular".
#[rustfmt::skip]
const INSULINAS: [(&str, &str); 11] = [
    ("nph", "nph"), ("n", "nph"), ("regular", "regular"), ("r", "regular"), ("asparte", "asparte"), ("lispro", "lispro"),
    ("glargina", "glargina"), ("degludeca", "degludeca"), ("detemir", "detemir"), ("glulisina", "glulisina"), ("icodeca", "icodeca"),
];

/// "cafeina, dipirona e orfenadrina".
fn em_lista(l: &[&str]) -> String {
    match l {
        [antes @ .., ultimo] if !antes.is_empty() => format!("{} e {ultimo}", antes.join(", ")),
        _ => l.concat(),
    }
}

/// Alergia registrada contra um remédio.
fn cruza(alergia: &BTreeSet<String>, r: &Remedio) -> Option<(Certeza, &'static str)> {
    let dos_dois = |f: &&Familia| f.tem(alergia) && f.tem(&r.leva);
    let betalactamico = |s: &BTreeSet<String>| BETALACTAMICOS.iter().any(|f| f.tem(s));
    let grupo = ["lactamico", "betalactamico"].iter().any(|n| alergia.contains(*n));
    if !alergia.is_disjoint(&r.leva)
        || FAMILIAS.iter().filter(dos_dois).any(|f| f.certa || f.dita(alergia))
        || (grupo && betalactamico(&r.leva))
        || (alergia.contains("opioide") && OPIOIDES.iter().any(|o| r.leva.contains(*o)))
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
    compara(onde, alergias, usos, itens, catalogo, repeticao, false)
}

/// Quais destas alergias um texto livre encosta. Ali marca é só a dos apelidos: as outras são também palavra comum.
pub(crate) fn encosta(alergia: &Alergia, texto: &str, catalogo: &Catalogo) -> bool {
    let item = [Item { nome: texto.to_owned(), ..Item::default() }];
    !compara("receita", std::slice::from_ref(alergia), &[], &item, catalogo, false, true).is_empty()
}

fn compara(
    onde: &str,
    alergias: &[Alergia],
    usos: &[Uso],
    itens: &[Item],
    catalogo: &Catalogo,
    repeticao: bool,
    livre: bool,
) -> Vec<Aviso> {
    let remedios: Vec<Remedio> = itens.iter().map(|i| conhece(i, catalogo, livre)).collect();
    let alergias: Vec<_> = alergias.iter().map(|a| (a, le(&a.substancia, catalogo))).collect();
    let mut lista = Vec::new();
    for (n, (item, r)) in itens.iter().zip(&remedios).enumerate() {
        // O nome escrito errado se compara pelo que parece ser. Com mais de um candidato, avisa sem travar.
        let pelo_parecido = Remedio {
            leva: r.parece.iter().flat_map(|n| sentido_de(n)).collect(),
            principal: BTreeSet::new(),
            chave: String::new(),
            marca: None,
            parece: vec![],
            conhecido: false,
            insulina: None,
        };
        for (a, s) in &alergias {
            let certo = cruza(&s.diz, r).map(|(c, p)| (c, p, String::new()));
            let da_ficha = || {
                let (leva, qual, um_so) = s.parece.as_ref()?;
                let (c, p) = cruza(leva, r).or_else(|| cruza(leva, &pelo_parecido))?;
                Some((
                    if *um_so { c } else { Certeza::Media },
                    p,
                    format!(" {} parece {qual}.", a.substancia),
                ))
            };
            let do_item = || {
                let (c, p) = cruza(&s.diz, &pelo_parecido)?;
                let c = if r.parece.len() == 1 { c } else { Certeza::Media };
                Some((c, p, format!(" O nome escrito parece {}.", em_lista(&r.parece[..1]))))
            };
            if let Some((certeza, porque, mais)) = certo.or_else(da_ficha).or_else(do_item) {
                let leva = r.marca.as_ref().map(|m| format!(" {m}.")).unwrap_or_default();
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
                    texto: format!("{}: {origem} a {}. {porque}.{mais}{leva}", item.nome, a.substancia),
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
        a.chave == b.chave
            || (!a.principal.is_empty() && a.principal == b.principal && !insulinas_diferentes(a, b))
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
            u.itens.iter().filter(|i| em_uso(i, u.idade)).map(|i| conhece(i, catalogo, livre)).collect();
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

pub(crate) fn olhada(id: String, item: usize, tipo: Tipo, texto: String, geral: bool) -> Aviso {
    Aviso { id, item, tipo, texto, certeza: Certeza::Media, trava: false, geral, justificativa: None }
}

/// A alergia da ficha que não é de remédio nenhum da lista, nem de coisa que não é remédio: a tela diz para a pessoa conferir.
#[must_use]
pub fn alergia_desconhecida(substancia: &str, catalogo: &Catalogo) -> bool {
    !palavras(substancia).is_empty() && !nao_e_remedio(substancia) && !le(substancia, catalogo).conhecida
}

/// Põe `conhecida: false` em cada alergia da lista que não se reconhece. As outras ficam como vieram.
pub fn marca_desconhecidas(itens: &mut serde_json::Value, catalogo: &Catalogo) {
    for a in itens.as_array_mut().into_iter().flatten() {
        if a["substancia"].as_str().is_some_and(|s| alergia_desconhecida(s, catalogo)) {
            a["conhecida"] = false.into();
        }
    }
}

/// O que a Silvea não conhece, dito em vez de calado: a alergia da ficha que não é de remédio nenhum da lista, o remédio que
/// ela não consegue comparar com as alergias, e o nome a uma ou duas letras de outro que fica na farmácia. Nunca trava.
#[must_use]
pub fn nao_reconhecidos(alergias: &[Alergia], itens: &[Item], catalogo: &Catalogo) -> Vec<Aviso> {
    let mut lista = vec![];
    let mut ditas = BTreeSet::new();
    let da_ficha: Vec<_> = alergias.iter().filter(|a| !nao_e_remedio(&a.substancia)).collect();
    for a in da_ficha.iter().filter(|a| !a.informada && !le(&a.substancia, catalogo).conhecida) {
        let nome = palavras(&a.substancia).join("-");
        if !nome.is_empty() && ditas.insert(nome.clone()) {
            let texto = format!(
                "Alergia registrada a {}: não reconheço este nome e não consigo comparar com o que está aqui. Confira antes de assinar.",
                a.substancia
            );
            lista.push(olhada(format!("nao_conheco:{nome}"), 0, Tipo::Alergia, texto, true));
        }
    }
    for (n, i) in itens.iter().enumerate() {
        let r = conhece(i, catalogo, false);
        if r.conhecido || i.nome.is_empty() {
            continue;
        }
        let de_quem = |p: &&'static str| {
            let regra = marcas::regra_de(p);
            let e = match regra.folha {
                _ if !regra.cuidadosa() => return None,
                Folha::Controlado => "controlado",
                Folha::Antibiotico => "antibiótico",
                Folha::Simples => "de receita retida",
            };
            Some(format!("{p}, que é {e}"))
        };
        let parece: Vec<String> = r.parece.iter().filter_map(de_quem).take(2).collect();
        if !parece.is_empty() {
            let texto =
                format!("{}: o nome parece {}. Confira se está escrito certo.", i.nome, parece.join(", ou "));
            lista.push(olhada(format!("nome:{}", r.chave), n, Tipo::Ritmo, texto, false));
        }
        if !da_ficha.is_empty() && r.parece.is_empty() {
            let texto = format!(
                "{}: não reconheço este nome e não consigo comparar com as alergias da ficha.",
                i.nome
            );
            lista.push(olhada(format!("nao_comparo:{}", r.chave), n, Tipo::Alergia, texto, false));
        }
    }
    lista
}

/// Até onde uma tomada ainda parece de gente, pela unidade. Não é limite de dose, que depende do remédio e é de quem
/// receita: é onde um zero a mais ou o campo trocado deixam de ser dúvida.
fn cabe_por_vez(unidade: &str) -> f64 {
    let u = limpa(unidade);
    match u.trim_end_matches('s') {
        "comprimido" | "capsula" | "dragea" => 20.0,
        "ampola" | "frasco" | "seringa" | "caneta" | "adesivo" | "supositorio" | "ovulo" | "sache"
        | "jato" | "aplicacao" => 12.0,
        "gota" | "ml" => 150.0,
        _ => 300.0,
    }
}
/// Mais vezes que isto é de hora em hora ou quase: acontece em colírio, e pede a confirmação de quem escreveu.
const VEZES_DEMAIS: i32 = 12;
/// O que se engole ou se aplica inteiro não se usa de duas em duas horas o dia todo. Gota, spray, ampola e goma podem. Sem
/// unidade dita, só escapa o que se reconhece pelo nome ou pelo texto.
fn de_hora_em_hora_nao(i: &Item) -> bool {
    let u = limpa(&i.unidade);
    match u.trim_end_matches('s') {
        "comprimido" | "capsula" | "dragea" | "sache" | "supositorio" | "ovulo" | "adesivo" => true,
        "" => {
            !["gota", "colirio", "oftalm", "spray", "jato", "ampola", "goma", "pastilha", "inala", "nebuliz"]
                .iter()
                .any(|p| limpa(&format!("{} {}", i.nome, i.instrucao)).contains(p))
        }
        _ => false,
    }
}
/// O que o papel mandaria comprar, em unidades da própria receita, dividido pelo que foi pedido.
const FOLGA: f64 = 10.0;

fn escreve(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

fn no_plural(unidade: &str, v: f64) -> String {
    let pede = unidade.ends_with(|c: char| c.is_ascii_lowercase() && c != 's' && c != 'l');
    format!("{unidade}{}", if v > 1.0 && pede { "s" } else { "" })
}

/// O texto diz um número e o campo diz outro. O papel leva os dois.
fn nao_bate(n: usize, i: &Item, dito: &bate::Dito, chave: impl Fn() -> String) -> Option<Aviso> {
    let difere = |a: f64, b: f64| (a - b).abs() > 0.01;
    let un = |v: f64| format!("{} {} por vez", escreve(v), no_plural(&i.unidade, v));
    let pares = [
        dito.dose.zip(i.dose).filter(|(a, b)| difere(*a, *b)).map(|(a, b)| (un(a), un(b))),
        dito.vezes
            .zip(i.vezes)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (format!("{a} por dia"), format!("{b} por dia"))),
        dito.dias
            .zip(i.dias)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (format!("{a} dias"), format!("{b} dias"))),
    ];
    let (texto, campos): (Vec<_>, Vec<_>) = pares.into_iter().flatten().unzip();
    if texto.is_empty() {
        return None;
    }
    let (texto, campos) = (texto.join(", "), campos.join(", "));
    let so = |t: &str| palavras(t).join("-");
    let id = format!("nao_bate:{}:{}:{}", chave(), so(&texto), so(&campos));
    let m = format!("{}: o texto diz {texto}, e os campos dizem {campos}. Confira qual vale.", i.nome);
    Some(olhada(id, n, Tipo::Ritmo, m, false))
}

/// A conta que não parece possível: mil comprimidos por vez, a cada hora, ou quantidade muito longe do que se escreveu.
/// Repete o que leu e pede confirmação. O ritmo que não existe pede o porquê escrito, como a alergia forte: um toque não
/// basta para mandar tomar um comprimido por hora. O texto que diz um número e o campo que diz outro também perguntam.
/// Nunca diz quanto seria o certo.
#[must_use]
pub fn posologia(itens: &[Item], catalogo: &Catalogo) -> Vec<Aviso> {
    let mut lista = vec![];
    for (n, i) in itens.iter().enumerate() {
        let (dose, vezes) = (i.dose.unwrap_or(0.0), i.vezes.unwrap_or(0));
        let conta = dose * f64::from(vezes) * f64::from(i.dias.unwrap_or(0));
        let pedida = f64::from(i.quantidade.unwrap_or(0));
        let un = |v: f64| no_plural(&i.unidade, v);
        let cabe = cabe_por_vez(&i.unidade);
        let mut estranho = vec![];
        if dose > cabe {
            estranho.push(format!("{} {} por vez", escreve(dose), un(dose)));
        }
        let mut dito = bate::le(&i.instrucao, &i.unidade);
        let inteiro = de_hora_em_hora_nao(i);
        let ao_dia = i.vezes.or(dito.vezes).unwrap_or(0);
        let mut trava = inteiro && ao_dia >= VEZES_DEMAIS;
        if trava || ao_dia > VEZES_DEMAIS {
            estranho.push(format!("{ao_dia} vezes por dia"));
        }
        trava |= dito.impossivel.is_some();
        let mut quanto = "Não parece possível.";
        if estranho.is_empty() && dito.impossivel.is_none() {
            quanto = "Dá para ler de mais de um jeito.";
        }
        estranho.extend(dito.impossivel.iter().chain(&dito.dubio).map(|t| format!("“{t}”")));
        // Só para o que se conta inteiro: um frasco rende muitas gotas.
        if cabe <= 20.0 && conta > 0.0 && pedida > conta * FOLGA {
            estranho.push(format!(
                "{} {} para {} dias",
                i.quantidade.unwrap_or(0),
                un(pedida),
                i.dias.unwrap_or(0)
            ));
        }
        let chave = || conhece(i, catalogo, false).chave;
        if !estranho.is_empty() {
            // Mudou a conta, é outro aviso.
            let ditos: String = dito
                .impossivel
                .iter()
                .chain(&dito.dubio)
                .map(|t| format!(":{}", palavras(t).join("-")))
                .collect();
            let id = format!("dose:{}:{dose}x{vezes}x{}x{pedida}{ditos}", chave(), i.dias.unwrap_or(0));
            let fim =
                if trava { "Corrija, ou escreva por que vai manter." } else { "Confira o que escreveu." };
            let texto = format!("{}: está escrito {}. {quanto} {fim}", i.nome, estranho.join(", "));
            lista.push(Aviso { trava, ..olhada(id, n, Tipo::Ritmo, texto, false) });
        }
        // O que já foi dito acima não se pergunta de novo.
        if ao_dia >= VEZES_DEMAIS || dito.impossivel.is_some() {
            dito.vezes = None;
        }
        lista.extend(nao_bate(n, i, &dito, chave));
    }
    lista
}

/// O que se sabe que faz mal à espécie. Nunca trava e nunca diz dose: quem decide é quem assina.
#[must_use]
pub fn da_especie(especie: Option<&str>, itens: &[Item], catalogo: &Catalogo) -> Vec<Aviso> {
    let Some(especie) = especie else { return vec![] };
    let mut lista = Vec::new();
    for (n, item) in itens.iter().enumerate() {
        let r = conhece(item, catalogo, false);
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
            let m = if a.tipo == Tipo::Alergia {
                "O paciente tem alergia registrada. Troque o remédio ou escreva por que vai manter."
            } else {
                "Há um ritmo que não parece possível. Corrija, ou escreva por que vai manter."
            };
            return Err(Erro::conflito("falta_justificativa", m));
        }
        a.justificativa = j.map(str::to_owned);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod testes {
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
    pub(crate) fn de_verdade() -> Catalogo {
        let tsv = include_str!("../../../../banco/catalogo/medicamentos.tsv");
        let um = |(n, l): (usize, &str)| {
            let c: Vec<&str> = l.split('\t').collect();
            let substancias: Vec<&str> = c[4].split('|').collect();
            let tipo = match c[2] {
                "controlado" => Folha::Controlado,
                "antibiotico" => Folha::Antibiotico,
                _ => Folha::Simples,
            };
            let lista = Some(c[3].to_owned()).filter(|l| !l.is_empty());
            let mut r = crate::catalogo::testes::remedio(n as u128, c[0], tipo, &substancias);
            r.lista = lista;
            r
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
        assert_eq!(folha(Item { tipo: Some(Folha::Controlado), ..mao("Fórmula") }), Folha::Controlado);
        let mentira =
            Item { medicamento_id: Some(Uuid::from_u128(5)), folha: Folha::Simples, ..mao("Outro nome") };
        assert_eq!(folha(mentira), Folha::Antibiotico);
    }

    /// As marcas e os nomes que a análise achou na folha errada, com a folha e a lista que a norma pede.
    #[test]
    fn marca_cai_na_folha_da_substancia() {
        let c = de_verdade();
        let (a, k, s) = (Folha::Antibiotico, Folha::Controlado, Folha::Simples);
        for (nome, folha, lista) in [
            ("Rivotril 2 mg", k, "B1"),
            ("Ritalina 10 mg", k, "A3"),
            ("Ritalina LA 20 mg", k, "A3"),
            ("Stilnox 10 mg", k, "B1"),
            ("Lyrica 75 mg", k, "C1"),
            ("Venvanse 30 mg", k, "A3"),
            ("Zoloft 50 mg", k, "C1"),
            ("Lexapro 10 mg", k, "C1"),
            ("Frontal 0,5 mg", k, "B1"),
            ("Roacutan 20 mg", k, "C2"),
            ("Tramal 50 mg", k, ""),
            ("Tylex 30 mg", k, ""),
            ("Gardenal 100 mg", k, ""),
            ("Keflex 500 mg", a, ""),
            ("Astro 500 mg", a, ""),
            ("Clavulin 875 mg", a, ""),
            ("Bactrim F", a, ""),
            ("Macrodantina 100 mg", a, ""),
            ("Nitrofurantoína 100 mg", a, ""),
            ("Cloranfenicol colírio", a, ""),
            ("Doxiciclina 100 mg", a, ""),
            ("Norfloxacino 400 mg", a, ""),
            ("Monuril", a, ""),
            ("Flagyl 250 mg", a, ""),
            ("Canabidiol 200 mg/ml", k, "C1"),
            ("Oxandrolona 5 mg", k, "C5"),
            ("Anfepramona 50 mg", k, "B2"),
            ("Dissulfiram 250 mg", k, "C1"),
            ("Brexpiprazol 1 mg", k, "C1"),
            ("Escetamina", k, "B1"),
            ("Clonazepam 2 mg", k, "B1"),
            ("Zolpidem 10 mg", k, "B1"),
            ("Codeína 30 mg", k, ""),
            ("Deposteron", k, "C5"),
            ("Durateston 250 mg", k, "C5"),
            ("Comprimido de Rivotril", k, "B1"),
            ("Trocar por Rivotril 2 mg", k, "B1"),
            ("Oxycontin 10 mg", k, ""),
            // O adendo tira a retenção do carisoprodol, e Nebacetin se vende sem receita.
            ("Torsilax", s, ""),
            ("Mioflex A", s, ""),
            ("Nebacetin pomada", s, ""),
            ("Losartana 50 mg", s, ""),
        ] {
            let mut i = [mao(nome)];
            arruma(&mut i, &c).unwrap();
            assert_eq!((i[0].folha, i[0].lista.as_deref().unwrap_or("")), (folha, lista), "{nome}");
            assert!(!i[0].falta_tipo(&c), "{nome} é conhecido");
        }
        for nome in [
            "Ozempic",
            "Olire",
            "Lirux",
            "Poviztra",
            "Extensior",
            "Mounjaro 5 mg, caneta",
            "Semaglutida 1 mg",
        ] {
            let mut i = [mao(nome)];
            arruma(&mut i, &c).unwrap();
            assert!(crate::farmacia::retido(nome) && i[0].folha == s && !i[0].falta_tipo(&c), "{nome}");
        }
        for nome in ["Metformina 850 mg", "Glifage XR", "Torsilax", "Insulina glargina"] {
            assert!(!crate::farmacia::retido(nome), "{nome}");
        }
    }

    #[test]
    fn nome_a_uma_letra_de_controlado_pede_outra_olhada() {
        let c = de_verdade();
        for (nome, parece) in [
            ("Clonazepan 2 mg", "clonazepam"),
            ("Rivotrill", "rivotril"),
            ("Amoxilina 500 mg", "amoxicilina"),
            ("Duraston", "durateston"),
            ("Sertralinna 50 mg", "sertralina"),
            ("Ozempik", "ozempic"),
        ] {
            let i = [mao(nome)];
            let l = nao_reconhecidos(&[], &i, &c);
            assert_eq!(l.len(), 1, "{nome}");
            assert!(l[0].id.starts_with("nome:") && !l[0].trava && l[0].texto.contains(parece), "{:?}", l[0]);
            assert!(i[0].falta_tipo(&c), "{nome} não é conhecido: a pessoa diz o tipo");
        }
        for nome in [
            "Chá de camomila",
            "Losartana",
            "Rivotril",
            "Dipirona gotas",
            "Creme hidratante",
            "Compressa morna",
        ] {
            assert!(nao_reconhecidos(&[], &[mao(nome)], &c).is_empty(), "{nome}");
        }
    }

    #[test]
    fn nome_desconhecido_espera_a_pessoa_dizer_o_tipo() {
        let c = de_verdade();
        let arrumado = |i: Item| {
            let mut l = [i];
            arruma(&mut l, &c).unwrap();
            l[0].clone()
        };
        let dito = |tipo, tipo_dito, nome: &str| arrumado(Item { tipo, tipo_dito, ..mao(nome) });
        for nome in ["Fórmula manipulada com melatonina", "Xilaroba 10 mg", "Chá de camomila"] {
            assert!(dito(None, false, nome).falta_tipo(&c), "{nome}");
            assert!(
                dito(Some(Folha::Simples), false, nome).falta_tipo(&c),
                "o começo da tela não é resposta"
            );
            let i = dito(Some(Folha::Simples), true, nome);
            assert!(!i.falta_tipo(&c) && i.tipo_dito && i.folha == Folha::Simples);
            assert_eq!(dito(Some(Folha::Controlado), true, nome).folha, Folha::Controlado);
        }
        // Conhecido: a pessoa só sobe, e a marca de quem disse não fica.
        let i = dito(Some(Folha::Simples), true, "Rivotril 2 mg");
        assert!(i.folha == Folha::Controlado && !i.tipo_dito && !i.falta_tipo(&c));
        assert_eq!(dito(Some(Folha::Antibiotico), true, "Losartana 50 mg").folha, Folha::Antibiotico);
        // Sem resposta, o campo não vai para o banco: o programa de antes lê a falta, e não lê nulo.
        let v = serde_json::to_value(dito(None, false, "Xilaroba")).unwrap();
        assert!(v.get("tipo").is_none() && v.get("tipo_dito").is_none(), "{v}");
    }

    /// As 38 combinações da análise: a alergia da ficha e o remédio da receita.
    #[test]
    fn as_trinta_e_oito_combinacoes_de_alergia_avisam() {
        let c = de_verdade();
        let mut mudas = vec![];
        for (a, nome) in [
            ("Penicilina", "Amoxicilina"),
            ("Penicilina", "Clavulin 875 mg"),
            ("Bezetacil", "Amoxicilina"),
            ("Benzetacil", "Ampicilina"),
            ("penicelina", "Amoxicilina"),
            ("Amoxilina", "Amoxicilina"),
            ("Dipirina", "Dipirona"),
            ("Novalgina", "Dipirona"),
            ("Dipirona", "Buscopan Composto"),
            ("Dipirona", "Dorflex"),
            ("AAS", "Ibuprofeno"),
            ("Anti-inflamatórios", "Nimesulida"),
            ("Diclofenaco", "Torsilax"),
            ("Voltarem", "Diclofenaco"),
            ("Anti-inflamatório", "Tandrilax"),
            ("Ibuprofeno", "Buscofem"),
            ("Sulfa", "Bactrim F"),
            ("Sulfa", "Sulfametoxazol com trimetoprima"),
            ("Cipro", "Levofloxacino"),
            ("Ciprofloxacina", "Ciprofloxacino"),
            ("Azitromicina", "Astro 500 mg"),
            ("Cefalexina", "Ceftriaxona"),
            ("Penicilina", "Cefalexina"),
            ("Tetraciclina", "Doxiciclina"),
            ("Codeína", "Tylex 30 mg"),
            ("Codeína", "Paracetamol com codeína"),
            ("Morfina", "Codeína"),
            ("Tramadol", "Tramal 50 mg"),
            ("Carbamazepina", "Oxcarbazepina"),
            ("Tegretol", "Carbamazepina"),
            ("Plasil", "Metoclopramida"),
            ("Gentamicina", "Tobramicina"),
            ("Flagyl", "Metronidazol"),
            ("Corticoide", "Prednisona"),
            ("Xilocaína", "Lidocaína"),
            ("Captopril", "Enalapril"),
            ("Mioflex", "Paracetamol"),
            ("Paracetamol", "Mioflex A"),
        ] {
            let l = avisos(&[alergia(a)], &[], &[mao(nome)], &c, false);
            match l.first() {
                Some(v) if l.len() == 1 && v.tipo == Tipo::Alergia => {}
                _ => mudas.push(format!("{a} com {nome}: {l:?}")),
            }
        }
        assert!(mudas.is_empty(), "{}", mudas.join("\n"));
    }

    /// Trinta pares sem parentesco. Aviso à toa ensina a pessoa a passar por cima do aviso de verdade.
    #[test]
    fn trinta_pares_sem_parentesco_ficam_quietos() {
        let c = de_verdade();
        let mut falsos = vec![];
        for (a, nome) in [
            ("Penicilina", "Dipirona 500 mg"),
            ("Penicilina", "Azitromicina 500 mg"),
            ("Penicilina", "Losartana 50 mg"),
            ("Penicilina", "Penicilamina"),
            ("Dipirona", "Paracetamol 750 mg"),
            ("Dipirona", "Ibuprofeno 600 mg"),
            ("Dipirona", "Buscopan"),
            ("Sulfa", "Furosemida 40 mg"),
            ("Sulfa", "Hidroclorotiazida 25 mg"),
            ("Sulfa", "Sulfato ferroso"),
            ("Sulfa", "Glibenclamida 5 mg"),
            ("AAS", "Paracetamol 500 mg"),
            ("Ibuprofeno", "Tylenol 750 mg"),
            ("Anti-inflamatório", "Prednisona 20 mg"),
            ("Captopril", "Losartana 50 mg"),
            ("Enalapril", "Anlodipino 5 mg"),
            ("Azitromicina", "Clindamicina 300 mg"),
            ("Cefalexina", "Ciprofloxacino 500 mg"),
            ("Cipro", "Nitrofurantoína 100 mg"),
            ("Morfina", "Tramal 50 mg"),
            ("Codeína", "Fentanila"),
            ("Carbamazepina", "Valproato de sódio"),
            ("Metoclopramida", "Ondansetrona 8 mg"),
            ("Metronidazol", "Omeprazol 20 mg"),
            ("Lidocaína", "Loratadina 10 mg"),
            ("Corticoide", "Loratadina 10 mg"),
            ("Camarão", "Amoxicilina 500 mg"),
            ("Látex", "Rivotril 2 mg"),
            ("Poeira e mofo", "Alenia"),
            ("Nega alergias", "Amoxicilina 500 mg"),
        ] {
            let i = [mao(nome)];
            let a = [alergia(a)];
            let mut l = avisos(&a, &[], &i, &c, false);
            l.extend(nao_reconhecidos(&a, &i, &c));
            if !l.is_empty() {
                falsos.push(format!("{:?}", l));
            }
        }
        assert!(falsos.is_empty(), "{}", falsos.join("\n"));
    }

    #[test]
    fn a_ficha_diz_qual_alergia_nao_se_conhece() {
        let mut l = serde_json::json!([
            {"substancia": "Xaropada da vó"}, {"substancia": "Penicilina"}, {"substancia": "Camarão"}, {"substancia": "Dipirona e camarão"}
        ]);
        marca_desconhecidas(&mut l, &de_verdade());
        let v: Vec<bool> = l.as_array().unwrap().iter().map(|a| a["conhecida"] == false).collect();
        assert_eq!(v, [true, false, false, false]);
    }

    #[test]
    fn o_que_nao_se_conhece_volta_dito() {
        let c = de_verdade();
        let ve = |a: &str, nome: &str| nao_reconhecidos(&[alergia(a)], &[mao(nome)], &c);
        let l = ve("Xaropada da vó", "Losartana 50 mg");
        assert_eq!(l.len(), 1);
        assert!(
            l[0].id == "nao_conheco:xaropada-da-vo"
                && l[0].geral
                && !l[0].trava
                && l[0].texto.contains("não reconheço")
        );
        let l = ve("Dipirona", "Xilaroba 10 mg");
        assert_eq!(l.len(), 1);
        assert!(
            l[0].id.starts_with("nao_comparo:") && !l[0].geral && l[0].texto.contains("não consigo comparar")
        );
        assert!(ve("Dipirona", "Losartana 50 mg").is_empty() && ve("Camarão", "Xilaroba 10 mg").is_empty());
        // A ficha com várias numa linha só: cada uma vale.
        let l = avisos(
            &[alergia("camarão, Keflex e Plasil")],
            &[],
            &[mao("Cefadroxila"), mao("Metoclopramida")],
            &c,
            false,
        );
        assert_eq!(l.len(), 2, "{l:?}");
        // A palavra escrita errado diz o que pareceu, e a marca diz o que leva.
        let l = avisos(&[alergia("penicelina")], &[], &[mao("Amoxicilina")], &c, false);
        assert!(l[0].trava && l[0].texto.contains("penicelina parece penicilina"), "{}", l[0].texto);
        let l = avisos(&[alergia("Azitromicina")], &[], &[mao("Astro 500 mg")], &c, false);
        assert!(l[0].texto.contains("Astro leva azitromicina"), "{}", l[0].texto);
    }

    #[test]
    fn opioide_de_grupo_avisa_em_todos_e_entre_membros_so_os_da_morfina() {
        let c = de_verdade();
        let ve =
            |a: &str, n: &str| avisos(&[alergia(a)], &[], &[mao(n)], &c, false).first().map(|a| a.certeza);
        assert_eq!(ve("Opioides", "Tramal"), Some(Certeza::Alta));
        assert_eq!(ve("opiáceos", "Fentanila"), Some(Certeza::Alta));
        assert_eq!(ve("Morfina", "Codeína"), Some(Certeza::Media));
        assert_eq!(ve("Morfina", "Metadona"), None);
    }

    #[test]
    fn conta_que_nao_parece_possivel_pede_confirmacao_e_nao_diz_o_certo() {
        let c = de_verdade();
        let i = |dose: f64, vezes: i32, dias: i32, quantidade: i32, unidade: &str| {
            let i = Item {
                dose: Some(dose),
                vezes: Some(vezes),
                dias: Some(dias),
                quantidade: Some(quantidade),
                unidade: unidade.into(),
                ..mao("Dipirona 500 mg")
            };
            posologia(&[i], &c)
        };
        let l = i(1000.0, 24, 365, 2000, "comprimido");
        assert_eq!(l.len(), 1);
        assert!(l[0].id.starts_with("dose:") && l[0].trava && l[0].tipo == Tipo::Ritmo);
        assert!(l[0].texto.contains("1000 comprimidos por vez, 24 vezes por dia"), "{}", l[0].texto);
        for (d, v, di, q, u) in [
            (1.0, 24, 7, 20, "comprimido"),
            (21.0, 1, 7, 150, "comprimido"),
            (1.0, 1, 3, 600, "comprimido"),
            (50.0, 2, 7, 10, "ampola"),
        ] {
            assert_eq!(i(d, v, di, q, u).len(), 1, "{d} {v} {di} {q} {u}");
        }
        for (d, v, di, q, u) in [
            (1.0, 3, 7, 21, "comprimido"),
            (8.0, 1, 7, 56, "comprimido"),
            (35.0, 4, 5, 1, "gota"),
            (20.0, 3, 10, 1, "ml"),
            (1.0, 12, 5, 1, "gota"),
            (60.0, 2, 30, 5, "unidade"),
            (2.0, 2, 365, 1460, "cápsula"),
            (1.0, 1, 7, 30, "comprimido"),
        ] {
            assert!(i(d, v, di, q, u).is_empty(), "{d} {v} {di} {q} {u}");
        }
        assert_ne!(i(1000.0, 1, 7, 7, "comprimido")[0].id, i(900.0, 1, 7, 7, "comprimido")[0].id);
    }

    /// Comprimido o dia todo pede o porquê escrito. Colírio de hora em hora existe, e só pergunta.
    #[test]
    fn ritmo_impossivel_trava_e_numero_que_nao_bate_pergunta() {
        let c = de_verdade();
        let v = |unidade: &str, dose: f64, vezes: i32, dias: i32, instrucao: &str| {
            let i = Item {
                dose: Some(dose),
                vezes: Some(vezes),
                dias: Some(dias),
                quantidade: Some(10),
                unidade: unidade.into(),
                instrucao: instrucao.into(),
                ..mao("Dipirona 500 mg")
            };
            posologia(&[i], &c)
                .into_iter()
                .map(|a| (a.id.split(':').next().unwrap().to_owned(), a.trava))
                .collect::<Vec<_>>()
        };
        let um = |t: &str, trava: bool| vec![(t.to_owned(), trava)];
        assert_eq!(v("comprimido", 1.0, 24, 5, ""), um("dose", true));
        assert_eq!(v("cápsula", 1.0, 12, 5, "de 2 em 2 horas"), um("dose", true));
        assert_eq!(v("comprimido", 1.0, 8, 5, "A partir de 03 em 01 horas"), um("dose", true));
        assert_eq!(v("gota", 1.0, 24, 5, "de hora em hora"), um("dose", false));
        assert_eq!(v("gota", 1.0, 12, 5, "de 2 em 2 horas"), []);
        assert_eq!(v("", 1.0, 24, 5, ""), um("dose", true), "sem unidade não é colírio");
        assert_eq!(v("", 1.0, 24, 5, "1 gota de hora em hora"), um("dose", false));
        assert_eq!(v("comprimido", 1.0, 4, 5, "4/6h se dor"), um("dose", false));
        assert_eq!(v("comprimido", 1.0, 8, 5, "2 vezes ao dia"), um("nao_bate", false));
        assert_eq!(v("comprimido", 1.0, 2, 5, "2 comprimidos de 12 em 12 horas"), um("nao_bate", false));
        assert_eq!(v("comprimido", 1.0, 2, 10, "de 12 em 12 horas por 7 dias"), um("nao_bate", false));
        assert_eq!(v("comprimido", 1.0, 2, 7, "1 comprimido de 12 em 12 horas por 7 dias"), []);
        assert_eq!(v("comprimido", 1.0, 3, 7, "Com um copo de água"), []);
    }
}
