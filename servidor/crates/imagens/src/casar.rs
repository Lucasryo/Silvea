//! De quem é a imagem. Só o número que nós demos casa sozinho, e mesmo ele perde se o nome ou o nascimento de dentro do
//! arquivo forem de outra pessoa: no aparelho, quem escolheu a linha errada da lista não percebe. Todo o resto vira
//! sugestão com o porquê, e quem diz é gente.

use nucleo::{Resposta, banco::Tx, clinica::Clinica};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::comum::{Dia, Hora};

/// Sem acento, minúsculo e só letras e números. "JOÃO-Paulo" vira "joao paulo".
pub fn simples(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        s.push(match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        });
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// As palavras que dizem quem é. Partícula e título não contam.
pub fn palavras(nome: &str) -> Vec<String> {
    const FORA: [&str; 14] = [
        "de",
        "da",
        "do",
        "das",
        "dos",
        "e",
        "sr",
        "sra",
        "dr",
        "dra",
        "srta",
        "exame",
        "paciente",
        "anonymous",
    ];
    let mut p: Vec<String> = simples(nome)
        .split(' ')
        .filter(|p| p.len() > 1 && !FORA.contains(p) && !p.bytes().all(|b| b.is_ascii_digit()))
        .map(Into::into)
        .collect();
    p.dedup();
    p
}

/// O aparelho corta nome comprido: "Conceic" é o começo de "Conceicao".
fn mesma(a: &str, b: &str) -> bool {
    a == b || (a.len() >= 4 && b.starts_with(a)) || (b.len() >= 4 && a.starts_with(b))
}
fn em_comum(a: &[String], b: &[String]) -> usize {
    a.iter().filter(|x| b.iter().any(|y| mesma(x, y))).count()
}

/// 0 nada a ver, 1 uma parte, 2 o nome inteiro.
pub fn parecido(dito: &str, nomes: [Option<&str>; 2]) -> u8 {
    let d = palavras(dito);
    if d.is_empty() {
        return 0;
    }
    nomes
        .into_iter()
        .flatten()
        .map(|n| {
            let n = palavras(n);
            let c = em_comum(&d, &n);
            let menor = d.len().min(n.len());
            match c {
                0 => 0,
                // "Ana" sozinho não diz qual Ana, a não ser que a ficha também só tenha isso, como a de um animal.
                c if c >= menor && (menor > 1 || n.len() == 1) => 2,
                _ => 1,
            }
        })
        .max()
        .unwrap_or(0)
}

/// O que o aparelho disse não bate com a ficha escolhida: a frase que a tela mostra antes de ligar.
pub fn outra_pessoa(
    dito: &Value,
    nomes: [Option<&str>; 2],
    nascimento: Option<time::Date>,
) -> Option<String> {
    let nome = dito["nome"].as_str().unwrap_or("");
    let ficha = nomes[1].or(nomes[0]).unwrap_or("");
    if !palavras(nome).is_empty() && parecido(nome, nomes) < 2 {
        return Some(format!("O aparelho disse {nome}, e esta ficha é de {ficha}. É a mesma pessoa?"));
    }
    match (dito["nascimento"].as_str(), nascimento.map(|d| d.to_string())) {
        (Some(a), Some(b)) if a != b => {
            Some(format!("O nascimento que o aparelho disse não é o da ficha de {ficha}. É a mesma pessoa?"))
        }
        _ => None,
    }
}

/// O que o arquivo diz da pessoa.
#[derive(Debug, Clone, Default)]
pub struct Dito {
    pub nome: Option<String>,
    pub codigo: Option<String>,
    pub nascimento: Option<time::Date>,
    pub sexo: Option<String>,
    pub acesso: Option<String>,
}
impl Dito {
    pub fn json(&self) -> Value {
        json!({ "nome": self.nome, "codigo": self.codigo, "nascimento": self.nascimento.map(Dia), "sexo": self.sexo, "acesso": self.acesso })
    }
    /// Uma linha que muda quando a pessoa muda.
    pub fn chave(&self) -> String {
        let t = format!(
            "{}|{}|{}",
            simples(self.nome.as_deref().unwrap_or("")),
            self.codigo.as_deref().unwrap_or(""),
            self.nascimento.map(|d| d.to_string()).unwrap_or_default()
        );
        t.chars().take(400).collect()
    }
}

#[derive(FromRow)]
struct Nosso {
    id: Uuid,
    paciente_id: Uuid,
    nome: String,
    nome_social: Option<String>,
    nascimento: Option<Dia>,
}

pub enum Casou {
    Sim {
        paciente: Uuid,
        pedido: Uuid,
    },
    /// Havia um número nosso, mas algo não bate.
    Duvida(&'static str),
    Nao,
}

pub async fn sozinho(tx: &mut Tx, estudo_uid: &str, d: &Dito) -> Resposta<Casou> {
    let achou: Vec<Nosso> = sqlx::query_as(
        "select p.id, p.paciente_id, x.nome, x.nome_social, x.nascimento from imagem_pedidos p \
         join pacientes x on x.clinica_id = p.clinica_id and x.id = p.paciente_id \
         where p.acesso = $1 or p.estudo_uid = $2 limit 3",
    )
    .bind(d.acesso.as_deref().unwrap_or(""))
    .bind(estudo_uid)
    .fetch_all(&mut **tx)
    .await?;
    Ok(match &achou[..] {
        [] => Casou::Nao,
        [p] => match nao_bate(p, d) {
            Some(porque) => Casou::Duvida(porque),
            None => Casou::Sim { paciente: p.paciente_id, pedido: p.id },
        },
        _ => Casou::Duvida("Traz os números de dois pedidos diferentes."),
    })
}

fn nao_bate(p: &Nosso, d: &Dito) -> Option<&'static str> {
    if d.nome.as_ref().is_some_and(|n| {
        !palavras(n).is_empty() && parecido(n, [Some(&p.nome), p.nome_social.as_deref()]) == 0
    }) {
        return Some("Traz o número de um pedido, mas o nome é de outra pessoa.");
    }
    if let (Some(a), Some(Dia(b))) = (d.nascimento, p.nascimento)
        && a != b
    {
        return Some("Traz o número de um pedido, mas o nascimento é outro.");
    }
    None
}

#[derive(FromRow)]
struct Candidato {
    /// De qual exame da lista, a partir de 1, e quantos segundos o fuso da clínica muda naquele dia.
    qual: i32,
    fuso: i32,
    id: Uuid,
    nome: String,
    nome_social: Option<String>,
    nascimento: Option<Dia>,
    mesmo_codigo: bool,
    pedido_id: Option<Uuid>,
    pedido: Option<String>,
    horario: Option<Hora>,
    na_sala: bool,
}

/// O que se sabe de quem espera dono, para procurar.
pub struct Procura<'a> {
    pub dito: &'a Value,
    pub duvida: Option<&'a str>,
    pub modalidade: Option<&'a str>,
    pub aparelho: Option<&'a str>,
    pub feito_em: OffsetDateTime,
}

/// Para cada exame, até quatro pessoas, da mais provável para a menos, cada uma com o porquê. Nada aqui grava.
/// A lista toda vai numa ida só ao banco, e a resposta sai na ordem dela.
pub async fn sugestoes(tx: &mut Tx, c: &Clinica, exames: &[Procura<'_>]) -> Resposta<Vec<Vec<Value>>> {
    let codigos: Vec<&str> = exames.iter().map(|p| p.dito["codigo"].as_str().unwrap_or("").trim()).collect();
    let cpfs: Vec<Option<String>> = codigos
        .iter()
        .map(|c| c.chars().filter(char::is_ascii_digit).collect::<String>())
        .map(|n| (n.len() == 11).then_some(n))
        .collect();
    let nomes: Vec<String> = exames
        .iter()
        .map(|p| {
            palavras(p.dito["nome"].as_str().unwrap_or("")).into_iter().take(6).collect::<Vec<_>>().join(" ")
        })
        .collect();
    // Quatro caminhos até uma pessoa: o código, o nome, o pedido aberto e o horário. Cada um traz poucas.
    // As contas de cada exame ficam prontas em `q`: função no meio do filtro desliga o índice, por causa da segurança
    // por linha. E o código e o CPF são dois caminhos, porque um `or` entre eles lê todas as fichas da clínica.
    let l: Vec<Candidato> = sqlx::query_as(
        "with q as materialized (select u.n::int as qual, string_to_array(u.nome, ' ') as palavras, u.codigo, u.cpf, u.acesso, u.feito_em, u.aparelho, u.modalidade, \
             u.feito_em - interval '90 minutes' as horario_de, u.feito_em + interval '30 minutes' as horario_ate, \
             u.feito_em - interval '3 days' as pedido_de, u.feito_em + interval '1 day' as pedido_ate, \
             extract(epoch from (u.feito_em at time zone $8) - (u.feito_em at time zone 'UTC'))::int as fuso \
             from unnest($1::text[], $2::uuid[], $3::text[], $4::text[], $5::timestamptz[], $6::text[], $7::text[]) \
                 with ordinality as u(nome, codigo, cpf, acesso, feito_em, aparelho, modalidade, n)) \
         select q.qual, q.fuso, l.* from q cross join lateral ( \
         with por_nome as (select w.paciente_id as id, count(distinct w.palavra) as n from paciente_palavras w \
             where w.palavra = any(q.palavras) group by 1 order by 2 desc, 1 limit 30), \
         no_horario as (select c.paciente_id as id, min(c.inicio) as inicio, bool_or(a.sala_id is not null and c.sala_id = a.sala_id) as na_sala \
             from compromissos c left join imagem_aparelhos a on a.ae = q.aparelho \
             where c.inicio between q.horario_de and q.horario_ate and c.situacao not in ('cancelado','faltou') \
             group by 1 order by 3 desc, abs(extract(epoch from min(c.inicio) - q.feito_em)) limit 20), \
         pedidos as (select distinct on (p.paciente_id) p.paciente_id as id, p.id as pedido_id, p.descricao from imagem_pedidos p \
             where p.cancelado_em is null and p.comeca_em between q.pedido_de and q.pedido_ate \
               and (q.modalidade is null or p.modalidade = q.modalidade) and not exists (select 1 from estudos e where e.clinica_id = p.clinica_id and e.pedido_id = p.id) \
             order by p.paciente_id, abs(extract(epoch from p.comeca_em - q.feito_em)) limit 30), \
         todos as (select id from por_nome union select id from no_horario union select id from pedidos \
             union select id from pacientes where id = q.codigo union select id from pacientes where cpf = q.cpf and junto_de is null \
             union select p.paciente_id from imagem_pedidos p where p.acesso = q.acesso) \
         select x.id, x.nome, x.nome_social, x.nascimento, (x.id = q.codigo or x.cpf = q.cpf) is true as mesmo_codigo, \
             p.pedido_id, p.descricao as pedido, h.inicio as horario, coalesce(h.na_sala, false) as na_sala \
         from todos t join pacientes x on x.id = t.id and x.junto_de is null left join pedidos p on p.id = x.id left join no_horario h on h.id = x.id limit 100) l",
    )
    .bind(&nomes)
    .bind(codigos.iter().map(|c| c.parse().ok()).collect::<Vec<Option<Uuid>>>())
    .bind(&cpfs)
    .bind(exames.iter().map(|p| p.dito["acesso"].as_str().unwrap_or("")).collect::<Vec<_>>())
    .bind(exames.iter().map(|p| p.feito_em).collect::<Vec<_>>())
    .bind(exames.iter().map(|p| p.aparelho).collect::<Vec<_>>())
    .bind(exames.iter().map(|p| p.modalidade).collect::<Vec<_>>())
    .bind(&c.fuso)
    .fetch_all(&mut **tx)
    .await?;
    Ok(exames
        .iter()
        .zip(1..)
        .map(|(p, qual)| {
            let mut com: Vec<(i32, Uuid, Value)> = l
                .iter()
                .filter(|x| x.qual == qual)
                .filter_map(|x| pesa(x, p).map(|(peso, v)| (peso, x.id, v)))
                .collect();
            // No empate vale a ficha mais antiga, para a lista não mudar de ordem de uma vez para outra.
            com.sort_by_key(|x| (std::cmp::Reverse(x.0), x.1));
            com.into_iter().take(4).map(|x| x.2).collect()
        })
        .collect())
}

fn pesa(x: &Candidato, p: &Procura<'_>) -> Option<(i32, Value)> {
    let nome = p.dito["nome"].as_str().unwrap_or("");
    let nascimento = p.dito["nascimento"].as_str();
    let mut porque: Vec<String> = vec![];
    let mut peso = 0;
    if x.mesmo_codigo {
        peso += 5;
        porque.push("O código é o desta ficha".into());
    }
    match parecido(nome, [Some(&x.nome), x.nome_social.as_deref()]) {
        2 => {
            peso += 4;
            porque.push("O nome é o mesmo".into());
        }
        1 => {
            peso += 1;
            porque.push("Parte do nome é igual".into());
        }
        _ => {}
    }
    let dela = x.nascimento.map(|d| d.0.to_string());
    match (nascimento, dela.as_deref()) {
        (Some(a), Some(b)) if a == b => {
            peso += 3;
            porque.push("Nasceu no mesmo dia".into());
        }
        (Some(_), Some(_)) => {
            peso -= 3;
            porque.push("O nascimento é outro".into());
        }
        _ => {}
    }
    if x.pedido_id.is_some() {
        peso += 2;
        porque.push(format!("Espera este exame: {}", x.pedido.as_deref().unwrap_or("")));
    }
    if let Some(Hora(h)) = x.horario {
        peso += if x.na_sala { 2 } else { 1 };
        let h = h + time::Duration::seconds(x.fuso.into());
        let hora = format!("{:02}:{:02}", h.hour(), h.minute());
        porque.push(if x.na_sala {
            format!("Estava nesta sala às {hora}")
        } else {
            format!("Tinha horário às {hora}")
        });
    }
    // Só o relógio não aponta ninguém quando o arquivo traz um nome que não é o dela.
    (peso > 1 || (peso == 1 && nome.is_empty())).then(|| {
        let certeza = if peso >= 7 && p.duvida.is_none() { "alta" } else if peso >= 4 { "media" } else { "baixa" };
        let v = json!({
            "paciente": { "id": x.id, "nome": x.nome_social.as_deref().unwrap_or(&x.nome), "nascimento": x.nascimento },
            "pedido_id": x.pedido_id, "porque": porque, "certeza": certeza,
        });
        (peso, v)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use time::macros::date;

    use super::*;

    #[test]
    fn nome_do_aparelho_e_nome_da_ficha() {
        let p = |a: &str, b: &str| parecido(a, [Some(b), None]);
        assert_eq!(p("NAIR COELHO", "Nair Coelho"), 2);
        assert_eq!(p("COELHO NAIR", "Nair de Souza Coelho"), 2);
        assert_eq!(p("JOAO CONCEIC", "João da Conceição"), 2, "o aparelho corta nome comprido");
        assert_eq!(p("ANA", "Ana Paula Reis"), 1, "um nome só não diz qual");
        assert_eq!(p("THOR", "Thor"), 2);
        assert_eq!(p("NAIR SOUZA", "Nair Coelho"), 1);
        assert_eq!(p("PEDRO LIMA", "Nair Coelho"), 0);
        assert_eq!(p("", "Nair Coelho"), 0);
        assert_eq!(p("exame 123", "Nair Coelho"), 0);
    }

    #[test]
    fn numero_do_pedido_perde_para_nome_ou_nascimento_de_outra_pessoa() {
        let p = Nosso {
            id: Uuid::nil(),
            paciente_id: Uuid::nil(),
            nome: "Nair Coelho".into(),
            nome_social: None,
            nascimento: Some(Dia(date!(1968 - 03 - 12))),
        };
        let d = |nome: &str, dia| Dito { nome: Some(nome.into()), nascimento: Some(dia), ..Dito::default() };
        assert!(nao_bate(&p, &d("NAIR COELHO", date!(1968 - 03 - 12))).is_none());
        assert!(nao_bate(&p, &Dito::default()).is_none());
        assert!(nao_bate(&p, &d("PEDRO LIMA", date!(1968 - 03 - 12))).unwrap().contains("nome"));
        assert!(nao_bate(&p, &d("NAIR COELHO", date!(1970 - 03 - 12))).unwrap().contains("nascimento"));
    }
}
