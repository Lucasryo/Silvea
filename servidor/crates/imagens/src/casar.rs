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

/// Até quatro pessoas, da mais provável para a menos, cada uma com o porquê. Nada aqui grava.
pub async fn sugestoes(tx: &mut Tx, c: &Clinica, p: &Procura<'_>) -> Resposta<Vec<Value>> {
    let nome = p.dito["nome"].as_str().unwrap_or("");
    let codigo = p.dito["codigo"].as_str().unwrap_or("").trim();
    let numeros: String = codigo.chars().filter(char::is_ascii_digit).collect();
    let nascimento = p.dito["nascimento"].as_str();
    let ps: Vec<String> = palavras(nome).into_iter().take(6).collect();
    let id: Option<Uuid> = codigo.parse().ok();
    // Quatro caminhos até uma pessoa: o código, o nome, o pedido aberto e o horário. Cada um traz poucas.
    let l: Vec<Candidato> = sqlx::query_as(
        "with por_nome as (select w.paciente_id as id, count(distinct w.palavra) as n from paciente_palavras w \
             where w.palavra = any($1) group by 1 order by 2 desc, 1 limit 30), \
         no_horario as (select c.paciente_id as id, min(c.inicio) as inicio, bool_or(a.sala_id is not null and c.sala_id = a.sala_id) as na_sala \
             from compromissos c left join imagem_aparelhos a on a.ae = $6 \
             where c.inicio between $5 - interval '90 minutes' and $5 + interval '30 minutes' and c.situacao not in ('cancelado','faltou') \
             group by 1 order by 3 desc, abs(extract(epoch from min(c.inicio) - $5)) limit 20), \
         pedidos as (select distinct on (p.paciente_id) p.paciente_id as id, p.id as pedido_id, p.descricao from imagem_pedidos p \
             where p.cancelado_em is null and p.comeca_em between $5 - interval '3 days' and $5 + interval '1 day' \
               and ($7::text is null or p.modalidade = $7) and not exists (select 1 from estudos e where e.clinica_id = p.clinica_id and e.pedido_id = p.id) \
             order by p.paciente_id, abs(extract(epoch from p.comeca_em - $5)) limit 30), \
         todos as (select id from por_nome union select id from no_horario union select id from pedidos \
             union select id from pacientes where id = $2 or (length($3) = 11 and cpf = $3) \
             union select p.paciente_id from imagem_pedidos p where p.acesso = $4) \
         select x.id, x.nome, x.nome_social, x.nascimento, (x.id = $2 or (length($3) = 11 and x.cpf = $3)) is true as mesmo_codigo, \
             p.pedido_id, p.descricao as pedido, h.inicio as horario, coalesce(h.na_sala, false) as na_sala \
         from todos t join pacientes x on x.id = t.id and x.junto_de is null left join pedidos p on p.id = x.id left join no_horario h on h.id = x.id limit 100",
    )
    .bind(&ps)
    .bind(id)
    .bind(&numeros)
    .bind(p.dito["acesso"].as_str().unwrap_or(""))
    .bind(p.feito_em)
    .bind(p.aparelho)
    .bind(p.modalidade)
    .fetch_all(&mut **tx)
    .await?;
    let fuso: i32 = sqlx::query_scalar(
        "select extract(epoch from ($2::timestamptz at time zone $1) - ($2::timestamptz at time zone 'UTC'))::int",
    )
    .bind(&c.fuso)
    .bind(p.feito_em)
    .fetch_one(&mut **tx)
    .await?;
    let mut com: Vec<(i32, Value)> =
        l.iter().filter_map(|x| pesa(x, nome, nascimento, p.duvida.is_some(), fuso)).collect();
    com.sort_by_key(|x| std::cmp::Reverse(x.0));
    Ok(com.into_iter().take(4).map(|x| x.1).collect())
}

fn pesa(
    x: &Candidato,
    nome: &str,
    nascimento: Option<&str>,
    duvida: bool,
    fuso: i32,
) -> Option<(i32, Value)> {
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
        let h = h + time::Duration::seconds(fuso.into());
        let hora = format!("{:02}:{:02}", h.hour(), h.minute());
        porque.push(if x.na_sala {
            format!("Estava nesta sala às {hora}")
        } else {
            format!("Tinha horário às {hora}")
        });
    }
    // Só o relógio não aponta ninguém quando o arquivo traz um nome que não é o dela.
    (peso > 1 || (peso == 1 && nome.is_empty())).then(|| {
        let certeza = if peso >= 7 && !duvida { "alta" } else if peso >= 4 { "media" } else { "baixa" };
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
