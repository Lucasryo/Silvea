//! Ficha do paciente, sem dado clínico.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    registros::{TELEFONE_PEDE, telefone_certo, telefone_guardado},
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{Date, Duration, Month, OffsetDateTime};
use uuid::Uuid;

use crate::tipos::{Dia, Lista, Mudanca, registra_e_avisa, texto, traduz, veio};

const PAGINA: u8 = 30;

#[derive(Serialize, FromRow)]
pub struct Curto {
    id: Uuid,
    nome: String,
    nome_social: Option<String>,
    nascimento: Option<Dia>,
    telefone: Option<String>,
    /// Com vínculo, o nome de agora do convênio. Sem vínculo, o texto que alguém escreveu e falta dizer qual é.
    convenio: Option<String>,
    convenio_id: Option<Uuid>,
    convenio_validade: Option<Dia>,
    falecido_em: Option<Dia>,
}

#[derive(Serialize, FromRow)]
pub struct Completo {
    #[serde(flatten)]
    #[sqlx(flatten)]
    curto: Curto,
    cpf: Option<String>,
    email: Option<String>,
    versao: i32,
    proximo: Option<Value>,
}

#[derive(Deserialize)]
pub struct Procura {
    #[serde(default)]
    busca: String,
    cursor: Option<Uuid>,
}

const TRATAMENTO: [&str; 14] = [
    "seu",
    "dona",
    "sr",
    "sra",
    "srta",
    "dr",
    "dra",
    "senhor",
    "senhora",
    "senhorita",
    "doutor",
    "doutora",
    "don",
    "dna",
];

/// Divide a busca em começos de palavra. Só número, com ponto, traço ou parêntese, é telefone ou CPF: vira
/// uma palavra só. A mais longa vem primeiro: é ela que percorre o índice, e costuma ser a mais rara.
fn palavras(busca: &str) -> Vec<String> {
    if !busca.chars().any(char::is_alphabetic) {
        let n: String = busca.chars().filter(char::is_ascii_digit).collect();
        return if n.is_empty() { vec![] } else { vec![n] };
    }
    let mut p: Vec<String> = busca
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .take(8)
        .map(str::to_lowercase)
        .collect();
    // "Seu Bruno", "dona Nair": é como se chama a pessoa, e não o nome dela. Sozinho, é começo de nome, como Donato.
    if p.len() > 1 && TRATAMENTO.contains(&p[0].as_str()) {
        p.remove(0);
    }
    p.sort_by_key(|p| std::cmp::Reverse(p.chars().count()));
    // Letra solta no meio, como em D'Ávila, não está no índice.
    if p.first().is_some_and(|p| p.chars().count() > 1) {
        p.retain(|p| p.chars().count() > 1);
    }
    p.dedup();
    p
}

/// A letra dobrada conta uma vez: "mattos" e "matos" são o mesmo som. O índice guarda as duas formas do nome.
fn sem_dobra(p: &str) -> String {
    let mut r = String::with_capacity(p.len());
    for c in p.chars() {
        if !(c.is_alphabetic() && r.ends_with(c)) {
            r.push(c);
        }
    }
    r
}

/// "10/05/1970", "10-5-70" ou "10051970": a data de nascimento, como a pessoa diz no balcão. O ano curto é do século
/// passado quando o deste ainda não chegou.
fn nascimento(busca: &str, hoje: Date) -> Option<Date> {
    let b = busca.trim();
    let sinal = |c: char| matches!(c, '/' | '-' | '.' | ' ');
    if !b.chars().all(|c| c.is_ascii_digit() || sinal(c)) {
        return None;
    }
    let p: Vec<&str> = b.split(sinal).collect();
    let (dia, mes, ano) = match p[..] {
        [junto] if junto.len() == 8 => (&junto[..2], &junto[2..4], &junto[4..]),
        [d, m, a] if d.len() <= 2 && m.len() <= 2 && matches!(a.len(), 2 | 4) => (d, m, a),
        _ => return None,
    };
    let mut a: i32 = ano.parse().ok()?;
    if ano.len() == 2 {
        a += if 2000 + a > hoje.year() { 1900 } else { 2000 };
    }
    let mes = Month::try_from(mes.parse::<u8>().ok()?).ok()?;
    Date::from_calendar_date(a, mes, dia.parse().ok()?).ok().filter(|d| d.year() >= 1900 && *d <= hoje)
}

/// Mais uma palavra que precisa bater. O banco junta uma vez quem tem a palavra e depois só confere: procurar
/// paciente por paciente custava quatro vezes mais quando a combinação é rara.
macro_rules! tambem {
    ($n:literal) => {
        concat!(
            " and ($",
            $n,
            " = '' or w.paciente_id in (select a.paciente_id from paciente_palavras a \
                where a.palavra >= sem_acento($",
            $n,
            ") and a.palavra < sem_acento($",
            $n,
            ") || chr(1114111)))"
        )
    };
}

/// Percorre o índice já em ordem de palavra e nome, e para na página cheia. Quem tem duas palavras que batem
/// (Maria Marta, busca `mar`) só entra na primeira. `sem_acento` do texto fixo vira constante no plano.
macro_rules! gente {
    ($quem:literal, $depois:literal) => {
        concat!(
            "(select w.morto, w.palavra, w.nome as ordem, w.paciente_id from paciente_palavras w \
             where ",
            $quem,
            " and w.palavra >= sem_acento($1) \
               and w.palavra < sem_acento($1) || chr(case when $1 = '' then 1 else 1114111 end) \
               and not exists (select 1 from paciente_palavras a \
                               where a.clinica_id = w.clinica_id and a.paciente_id = w.paciente_id \
                                 and $1 <> '' and a.palavra >= sem_acento($1) and a.palavra < w.palavra)",
            tambem!(4),
            tambem!(5),
            tambem!(6),
            tambem!(7),
            $depois,
            " order by w.palavra, w.nome, w.paciente_id limit $2)"
        )
    };
}
/// Os vivos primeiro. Quem morreu vem depois, por um índice só dele, que quase sempre está vazio.
macro_rules! busca {
    ($vivos:literal, $mortos:literal) => {
        concat!(
            "select c.id, c.nome, c.nome_social, c.nascimento, c.telefone, c.convenio, c.convenio_id, c.convenio_validade, \
                 case when q.morto then (select f.falecido_em from pacientes_ficha f \
                     where f.clinica_id = c.clinica_id and f.paciente_id = c.id) end as falecido_em \
             from (",
            gente!("not w.morto", $vivos),
            " union all ",
            gente!("w.morto", $mortos),
            ") q join pacientes c on c.clinica_id = clinica_atual() and c.id = q.paciente_id \
             order by q.morto, q.palavra, q.ordem, q.paciente_id limit $2"
        )
    };
}

async fn procura(tx: &mut Tx, sql: &'static str, p: &[String], cursor: Option<Uuid>) -> Resposta<Vec<Curto>> {
    // Palavra vazia é a lista inteira, na primeira, e não filtra nada, nas outras. Da sexta em diante sobram
    // as mais curtas, como "da" e "dos".
    let palavra = |i: usize| p.get(i).map_or("", String::as_str);
    Ok(sqlx::query_as(sql)
        .bind(palavra(0))
        .bind(i64::from(PAGINA) + 1)
        .bind(cursor)
        .bind(palavra(1))
        .bind(palavra(2))
        .bind(palavra(3))
        .bind(palavra(4))
        .fetch_all(&mut **tx)
        .await?)
}

/// As palavras a uma letra desta: uma a menos, uma a mais, duas vizinhas em ordem trocada e, de cinco letras em diante,
/// uma no lugar da outra. Nome curto trocado já é outro nome: Caio e Caia.
fn a_uma_letra(p: &str) -> Vec<String> {
    let l: Vec<char> = p.chars().collect();
    if l.len() < 4 || !l.iter().all(char::is_ascii_lowercase) {
        return vec![];
    }
    let junta =
        |i: usize, meio: &[char], j: usize| l[..i].iter().chain(meio).chain(&l[j..]).collect::<String>();
    let mut v = vec![];
    for i in 0..=l.len() {
        // Na frente, só o h que não se ouve: "elena". Outra letra ali faria do meio de um nome o começo dele.
        v.extend(('a'..='z').filter(|c| i > 0 || *c == 'h').map(|c| junta(i, &[c], i)));
        if i == l.len() {
            break;
        }
        v.push(junta(i, &[], i + 1));
        if i + 1 < l.len() {
            v.push(junta(i, &[l[i + 1], l[i]], i + 2));
        }
        if l.len() > 4 {
            v.extend(('a'..='z').map(|c| junta(i, &[c], i + 1)));
        }
    }
    v.retain(|x| x != p);
    v
}

/// Quem tem a palavra a uma letra da digitada, e as outras como foram escritas. Cada forma possível é uma ida ao índice.
const QUASE: &str = "select c.id, c.nome, c.nome_social, c.nascimento, c.telefone, c.convenio, c.convenio_id, c.convenio_validade, \
       f.falecido_em from ( \
         select w.paciente_id, bool_or(w.morto) as morto, min(w.nome) as ordem from paciente_palavras w \
         where w.palavra = any($1) and not exists (select from unnest($2::text[]) o where not exists ( \
             select from paciente_palavras a where a.clinica_id = w.clinica_id and a.paciente_id = w.paciente_id \
               and a.palavra >= o and a.palavra < o || chr(1114111))) \
         group by w.paciente_id order by 2, 3, 1 limit $3) q \
     join pacientes c on c.clinica_id = clinica_atual() and c.id = q.paciente_id \
     left join pacientes_ficha f on f.clinica_id = c.clinica_id and f.paciente_id = c.id order by q.morto, q.ordem, c.id";
/// Parecido é palpite: poucos, para a pessoa bater o olho.
const PARECIDOS: i64 = 8;

/// Ninguém se escreve assim. Uma letra a mais, a menos ou trocada, numa palavra só: "coelo" acha Coelho, "bandera", Bandeira.
async fn quase(tx: &mut Tx, p: &[String]) -> Resposta<Vec<Curto>> {
    let p: Vec<String> =
        sqlx::query_scalar("select sem_acento(x) from unnest($1::text[]) with ordinality u(x, i) order by i")
            .bind(p)
            .fetch_all(&mut **tx)
            .await?;
    for (i, errada) in p.iter().enumerate() {
        let formas = a_uma_letra(errada);
        if formas.is_empty() {
            continue;
        }
        let outras: Vec<&String> = p.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x).collect();
        let v: Vec<Curto> =
            sqlx::query_as(QUASE).bind(&formas).bind(&outras).bind(PARECIDOS).fetch_all(&mut **tx).await?;
        if !v.is_empty() {
            return Ok(v);
        }
    }
    Ok(vec![])
}

/// Quem nasceu neste dia, os vivos primeiro.
const NASCEU: &str = "select c.id, c.nome, c.nome_social, c.nascimento, c.telefone, c.convenio, c.convenio_id, c.convenio_validade, \
       f.falecido_em from pacientes c left join pacientes_ficha f on f.clinica_id = c.clinica_id and f.paciente_id = c.id \
     where c.nascimento = $1 and c.junto_de is null order by f.falecido_em is not null, sem_acento(c.nome), c.id limit $2";

pub async fn lista(
    State(app): State<App>,
    Quem(s): Quem,
    Busca(q): Busca<Procura>,
) -> Resposta<Json<Lista<Curto>>> {
    s.exige(Permissao::VerFichaPaciente)?;
    if q.busca.len() > 200 {
        return Err(Erro::invalido("busca_longa", "Use menos palavras na busca."));
    }
    let p = palavras(&q.busca);
    if p.is_empty() && !q.busca.trim().is_empty() {
        return Ok(Json(Lista { itens: vec![], cursor: None }));
    }
    // O cursor é só o id: nome de paciente não vai parar no endereço. O lugar na lista sai do banco.
    let sql = if q.cursor.is_some() {
        busca!(
            " and (w.palavra, w.nome, w.paciente_id) > \
                 (select x.palavra, x.nome, x.paciente_id from paciente_palavras x \
                  where x.paciente_id = $3 and not x.morto and x.palavra >= sem_acento($1) order by x.palavra limit 1)",
            // Parou num vivo: os mortos começam do começo.
            " and (w.palavra, w.nome, w.paciente_id) > \
                 (select case when x.morto then x.palavra else '' end, case when x.morto then x.nome else '' end, \
                      case when x.morto then x.paciente_id else '00000000-0000-0000-0000-000000000000' end \
                  from paciente_palavras x where x.paciente_id = $3 and x.palavra >= sem_acento($1) order by x.palavra limit 1)"
        )
    } else {
        busca!(" and $3::uuid is null", " and $3::uuid is null")
    };
    let mut tx = app.tx(&s).await?;
    let mut itens = procura(&mut tx, sql, &p, q.cursor).await?;
    // Sobrou lugar na primeira página: entra quem se escreve com a letra dobrada de outro jeito, e quem nasceu no dia
    // que a pessoa digitou. Como vêm de outra conta, não abrem página nova.
    if q.cursor.is_none() && itens.len() < usize::from(PAGINA) {
        let mut mais = vec![];
        let soltas: Vec<String> = p.iter().map(|x| sem_dobra(x)).collect();
        if soltas != p {
            mais = procura(&mut tx, sql, &soltas, None).await?;
        }
        if let Some(d) = nascimento(&q.busca, OffsetDateTime::now_utc().date()) {
            mais.extend(
                sqlx::query_as::<_, Curto>(NASCEU)
                    .bind(d)
                    .bind(i64::from(PAGINA))
                    .fetch_all(&mut *tx)
                    .await?,
            );
        }
        for c in mais {
            if itens.len() < usize::from(PAGINA) && !itens.iter().any(|x| x.id == c.id) {
                itens.push(c);
            }
        }
        if itens.is_empty() {
            itens = quase(&mut tx, &p).await?;
        }
    }
    tx.commit().await?;
    Ok(Json(Lista::corta(itens, PAGINA.into(), |c| c.id)))
}

/// Colunas do `Completo`. O próximo horário vem junto: uma ida só ao banco.
macro_rules! completo {
    () => {
        "c.id, c.nome, c.nome_social, c.nascimento, c.telefone, c.convenio, c.convenio_id, c.convenio_validade, \
         (select f.falecido_em from pacientes_ficha f where f.clinica_id = c.clinica_id and f.paciente_id = c.id) as falecido_em, c.cpf, c.email, \
         c.versao, (select jsonb_build_object('id', a.id, 'paciente', \
               jsonb_build_object('id', c.id, 'nome', coalesce(c.nome_social, c.nome)), \
               'profissional_id', a.profissional_id, 'sala_id', a.sala_id, 'tipo_id', a.tipo_id, \
               'inicio', a.inicio, 'fim', a.fim, 'situacao', a.situacao, 'encaixe', a.encaixe, 'nota', a.nota, \
               'chegou_em', a.chegou_em, 'comecou_em', a.comecou_em, 'terminou_em', a.terminou_em, \
               'versao', a.versao) \
             from compromissos a where a.clinica_id = c.clinica_id and a.paciente_id = c.id \
               and a.inicio > now() - interval '12 hours' and a.fim > now() \
               and a.situacao in ('marcado','confirmado','chegou','atendimento') \
             order by a.inicio limit 1) as proximo"
    };
}

impl Completo {
    /// Quem não vê a agenda não fica sabendo do horário pela ficha.
    fn para(mut self, s: &Sessao) -> Json<Self> {
        if s.exige(Permissao::VerAgenda).is_err() {
            self.proximo = None;
        }
        Json(self)
    }
}

async fn le(tx: &mut Tx, id: Uuid) -> Resposta<Option<Completo>> {
    Ok(sqlx::query_as(concat!("select ", completo!(), " from pacientes c where c.id = $1"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

pub async fn um(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Completo>> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    let c = le(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(c.para(&s))
}

/// Os campos que a pessoa pode mudar. O que não veio não vai para o banco e fica como está.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::option_option)]
pub struct Ficha {
    #[serde(skip_serializing_if = "Option::is_none")]
    nome: Option<String>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    nome_social: Option<Option<String>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    nascimento: Option<Option<Dia>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    cpf: Option<Option<String>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    telefone: Option<Option<String>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    email: Option<Option<String>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    convenio: Option<Option<String>>,
    /// Nulo é particular. Vindo os dois, vale este: o nome é o banco que põe.
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    convenio_id: Option<Option<Uuid>>,
    #[serde(deserialize_with = "veio", skip_serializing_if = "Option::is_none")]
    convenio_validade: Option<Option<Dia>>,
}

/// Confere os dois últimos números do CPF. Todos iguais passam na conta, mas não existem.
fn cpf_certo(cpf: &str) -> bool {
    let n: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    if n.len() != 11 || n.iter().all(|d| *d == n[0]) {
        return false;
    }
    [9usize, 10].into_iter().all(|k| {
        let soma: u32 = n[..k].iter().zip((2..=11).rev().skip(10 - k)).map(|(d, peso)| d * peso).sum();
        soma * 10 % 11 % 10 == n[k]
    })
}

impl Ficha {
    fn arruma(&mut self) -> Resposta<()> {
        if let Some(id) = self.convenio_id {
            self.convenio = id.is_none().then_some(None);
        }
        if let Some(n) = self.nome.take() {
            let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
            if !(2..=160).contains(&n.chars().count()) {
                return Err(Erro::invalido("nome_invalido", "Escreva o nome completo."));
            }
            self.nome = Some(n);
        }
        for (campo, limite, nome) in [
            (&mut self.nome_social, 160, "Nome social"),
            (&mut self.telefone, 30, "Telefone"),
            (&mut self.email, 160, "E-mail"),
            (&mut self.convenio, 80, "Convênio"),
        ] {
            if let Some(t) = campo.take() {
                *campo = Some(texto(t, limite, nome)?);
            }
        }
        self.telefone = self.telefone.take().map(|t| t.map(telefone_guardado));
        if let Some(Some(e)) = &mut self.email {
            *e = e.to_lowercase();
            if !e.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.')) {
                return Err(Erro::invalido("email_invalido", "Confira o e-mail."));
            }
        }
        if let Some(Some(c)) = &mut self.cpf {
            c.retain(|c| !matches!(c, '.' | '-' | ' '));
            if c.is_empty() {
                self.cpf = Some(None);
            } else if c.len() != 11 || !cpf_certo(c) {
                return Err(Erro::invalido("cpf_invalido", "Este CPF não existe. Confira os números."));
            }
        }
        if let Some(Some(Dia(d))) = self.nascimento {
            // Um dia de folga: o servidor está em outro fuso.
            let amanha = OffsetDateTime::now_utc().date().saturating_add(Duration::DAY);
            if d > amanha || Date::from_calendar_date(1900, Month::January, 1).is_ok_and(|a| d < a) {
                return Err(Erro::invalido("nascimento_invalido", "Confira a data de nascimento."));
            }
        }
        Ok(())
    }

    /// O telefone que veio e não dá para discar.
    fn fone_errado(&self) -> Option<&str> {
        self.telefone.as_ref().and_then(Option::as_deref).filter(|t| !telefone_certo(t))
    }

    /// Nome dos campos que vieram, para o histórico. O valor não vai: seria dado pessoal copiado.
    fn campos(&self) -> Resposta<(Value, Vec<String>)> {
        let v = serde_json::to_value(self).map_err(|e| Erro::Interno(e.to_string()))?;
        // O vínculo e o nome são o mesmo campo para quem lê.
        let nome = |k: &String| if k == "convenio_id" { "convenio".to_owned() } else { k.clone() };
        let mut nomes: Vec<String> = v.as_object().map(|o| o.keys().map(nome).collect()).unwrap_or_default();
        nomes.sort_unstable();
        nomes.dedup();
        Ok((v, nomes))
    }
}

/// Só se liga a convênio desta clínica e em uso. O que a ficha já tinha pode ficar: parar de aceitar um convênio não
/// impede de corrigir o telefone de quem é dele.
async fn confere_convenio(tx: &mut Tx, f: &Ficha, paciente: Uuid) -> Resposta<()> {
    let Some(Some(id)) = f.convenio_id else { return Ok(()) };
    let serve: Option<bool> = sqlx::query_scalar(
        "select v.ativo or exists (select 1 from pacientes p where p.id = $2 and p.convenio_id = v.id) \
         from convenios v where v.id = $1",
    )
    .bind(id)
    .bind(paciente)
    .fetch_optional(&mut **tx)
    .await?;
    match serve {
        None => Err(Erro::NaoEncontrado),
        Some(true) => Ok(()),
        Some(false) => Err(Erro::invalido(
            "convenio_desativado",
            "A clínica não aceita mais este convênio. Escolha outro ou particular.",
        )),
    }
}

fn telefone_invalido() -> Erro {
    Erro::invalido("telefone_invalido", format!("Telefone: {TELEFONE_PEDE}"))
}

#[derive(Deserialize)]
pub struct Novo {
    id: Option<Uuid>,
    #[serde(flatten)]
    ficha: Ficha,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut n): Corpo<Novo>,
) -> Resposta<(StatusCode, Json<Completo>)> {
    s.exige(Permissao::EditarPaciente)?;
    n.ficha.arruma()?;
    if n.ficha.nome.is_none() {
        return Err(Erro::invalido("nome_invalido", "Escreva o nome completo."));
    }
    if n.ficha.fone_errado().is_some() {
        return Err(telefone_invalido());
    }
    let id = n.id.unwrap_or_else(novo_id);
    let (valores, campos) = n.ficha.campos()?;
    let mut tx = app.tx(&s).await?;
    confere_convenio(&mut tx, &n.ficha, id).await?;
    let novo = sqlx::query_as::<_, Completo>(
        "insert into pacientes as c (clinica_id, id, nome, nome_social, nascimento, cpf, telefone, email, convenio, \
                                     convenio_id, convenio_validade) \
         select $1, $2, r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, \
                r.convenio_id, r.convenio_validade \
         from jsonb_populate_record(null::pacientes, $3) r \
         on conflict (clinica_id, id) do nothing \
         returning id, nome, nome_social, nascimento, telefone, convenio, convenio_id, convenio_validade, null::date as falecido_em, cpf, email, versao, \
                   null::jsonb as proximo",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(valores)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let c = if let Some(c) = novo {
        let detalhe = json!({ "campos": campos });
        // Ninguém está vendo este paciente ainda: não há tela para avisar.
        let m = Mudanca { acao: "criou", alvo: "paciente", id, versao: 1, detalhe, avisa: false };
        registra_e_avisa(&mut tx, &s, m).await?;
        c
    } else {
        le(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, c.para(&s)))
}

/// O que já se sabe de quem está sendo cadastrado.
#[derive(Deserialize)]
pub struct Quase {
    nome: String,
    telefone: Option<String>,
    nascimento: Option<Dia>,
    cpf: Option<String>,
}

#[derive(FromRow)]
struct Candidata {
    #[sqlx(flatten)]
    curto: Curto,
    nome_sem: String,
    social_sem: Option<String>,
    pelo_cpf: bool,
    pelo_telefone: bool,
    pelo_nascimento: bool,
    /// Os dois têm, e não é o mesmo.
    outro_cpf: bool,
    outro_nascimento: bool,
    ultima_visita: Option<Dia>,
}

/// Uma ficha que pode ser da mesma pessoa, e no que ela bate.
#[derive(Serialize)]
pub struct Parecida {
    #[serde(flatten)]
    curto: Curto,
    /// `cpf`, `telefone` e `nascimento`: o que é igual, além do nome. Só o nome, inteiro ou quase: `nome`.
    por: Vec<&'static str>,
    /// Só para quem vê a agenda.
    ultima_visita: Option<Dia>,
}

/// As palavras do nome que dizem quem é. `da`, `de` e `dos` cada um escreve de um jeito.
fn partes(t: &str) -> Vec<String> {
    t.replace(['\'', '`', '´', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| p.chars().count() > 1 && !matches!(*p, "da" | "de" | "di" | "do" | "das" | "dos"))
        .map(str::to_owned)
        .collect()
}

/// O nome inteiro, ou quase: as mesmas palavras na mesma ordem, com no máximo uma delas a uma letra de distância, ou um
/// nome comprido que só deixou de fora um do meio. Um nome só não diz quem é.
fn nome_quase_igual(a: &str, b: &str) -> bool {
    let (a, b) = (partes(a), partes(b));
    let (menor, maior) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    if menor.len() < 2 {
        return a == b && !a.is_empty();
    }
    if menor.len() == maior.len() {
        let trocadas = menor.iter().zip(maior).filter(|(x, y)| x != y).count();
        return trocadas == 0 || trocadas == 1 && menor.iter().zip(maior).all(|(x, y)| uma_letra(x, y));
    }
    let mut resto = maior.iter();
    menor.len() >= 3
        && menor.first() == maior.first()
        && menor.last() == maior.last()
        && menor.iter().all(|p| resto.any(|q| q == p))
}

/// Nomes de uma pessoa só: o primeiro é o mesmo, ou um é o começo do outro. Mãe e filha
/// no mesmo telefone têm o primeiro nome diferente, e não são perguntadas.
fn nome_parecido(a: &str, b: &str) -> bool {
    let (a, b) = (partes(a), partes(b));
    let (Some(x), Some(y)) = (a.first(), b.first()) else { return false };
    uma_letra(x, y)
        || (x.len() > 2 && y.starts_with(x.as_str()))
        || (y.len() > 2 && x.starts_with(y.as_str()))
}

/// A mesma palavra, com no máximo uma letra trocada, a mais ou a menos. Nome curto precisa ser igual.
fn uma_letra(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().min(b.len()) < 4 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let comeco = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let resto = a.len().min(b.len()) - comeco;
    let fim = a.iter().rev().zip(b.iter().rev()).take(resto).take_while(|(x, y)| x == y).count();
    a.len().max(b.len()) - comeco - fim <= 1
}

/// Antes de criar: já existe ficha desta pessoa? Só pergunta, nunca impede. O pedido vai no corpo, para nome e CPF não
/// irem parar no endereço.
pub async fn parecidas(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(q): Corpo<Quase>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarPaciente)?;
    s.exige(Permissao::VerFichaPaciente)?;
    if q.nome.len() > 400 || q.telefone.as_ref().is_some_and(|t| t.len() > 60) {
        return Err(Erro::invalido("texto_longo", "O nome é grande demais."));
    }
    let cpf =
        q.cpf.map(|c| c.chars().filter(char::is_ascii_digit).collect::<String>()).filter(|c| c.len() == 11);
    let fone = q.telefone.filter(|t| t.chars().filter(char::is_ascii_digit).count() >= 8);
    let mut tx = app.tx(&s).await?;
    let nome: String = sqlx::query_scalar("select sem_acento($1)").bind(&q.nome).fetch_one(&mut *tx).await?;
    // Quem divide com este nome o começo ou o fim: por eles passa o nome inteiro com uma letra trocada.
    let ditas = partes(&nome);
    let (primeira, ultima) = if ditas.len() > 1 {
        (ditas.first().map_or("", String::as_str), ditas.last().map_or("", String::as_str))
    } else {
        ("", "")
    };
    let letra = |p: &str| p.chars().take(1).collect::<String>();
    // Cinco perguntas, cada uma no seu índice. O nome se compara depois, em quem sobrou.
    let l: Vec<Candidata> = sqlx::query_as(
        "select p.id, p.nome, p.nome_social, p.nascimento, p.telefone, p.convenio, p.convenio_id, p.convenio_validade, \
                (select f.falecido_em from pacientes_ficha f where f.clinica_id = p.clinica_id and f.paciente_id = p.id) as falecido_em, \
                sem_acento(p.nome) as nome_sem, sem_acento(p.nome_social) as social_sem, \
                coalesce(p.cpf = $1, false) as pelo_cpf, \
                coalesce(fim_do_telefone(p.telefone) = fim_do_telefone($2), false) as pelo_telefone, \
                coalesce(p.nascimento = $3, false) as pelo_nascimento, \
                coalesce(p.cpf <> $1, false) as outro_cpf, coalesce(p.nascimento <> $3, false) as outro_nascimento, \
                case when $8 then (select (max(c.inicio) at time zone $9)::date from compromissos c where c.clinica_id = p.clinica_id \
                     and c.paciente_id = p.id and c.inicio < now() and c.situacao in ('chegou','atendimento','finalizado')) end as ultima_visita \
         from pacientes p where p.junto_de is null and p.id in ( \
              select id from pacientes where junto_de is null and cpf = $1 \
              union (select id from pacientes where junto_de is null and telefone is not null \
                       and fim_do_telefone(telefone) = fim_do_telefone($2) limit 40) \
              union (select id from pacientes where junto_de is null and nascimento = $3 limit 200) \
              union (select w.paciente_id from paciente_palavras w where w.palavra = '' and w.nome = $4 limit 40) \
              union (select w.paciente_id from paciente_palavras w where $5 <> '' and w.palavra = $5 \
                       and w.nome ~ (' ' || $7 || '[^ ]*$') limit 300) \
              union (select w.paciente_id from paciente_palavras w where $6 <> '' and w.palavra = $6 \
                       and w.nome >= left($5, 1) and w.nome < left($5, 1) || chr(1114111) limit 2000)) \
           and not exists (select 1 from animais a where a.clinica_id = p.clinica_id and a.paciente_id = p.id)",
    )
    .bind(&cpf)
    .bind(&fone)
    .bind(q.nascimento)
    .bind(&nome)
    .bind(primeira)
    .bind(ultima)
    .bind(letra(ultima))
    .bind(s.permissoes.tem(Permissao::VerAgenda))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut itens: Vec<Parecida> = l
        .into_iter()
        .filter_map(|c| {
            let nomes = [Some(c.nome_sem.as_str()), c.social_sem.as_deref()];
            let bate = |f: fn(&str, &str) -> bool| nomes.iter().flatten().any(|n| f(&nome, n));
            let algo = c.pelo_telefone || c.pelo_nascimento;
            // Só o nome igual pergunta; dois CPF ou dois nascimentos diferentes já respondem que são duas pessoas.
            let so_o_nome = !algo && !c.outro_cpf && !c.outro_nascimento && bate(nome_quase_igual);
            (c.pelo_cpf || algo && bate(nome_parecido) || so_o_nome).then(|| Parecida {
                por: [
                    ("cpf", c.pelo_cpf),
                    ("telefone", c.pelo_telefone),
                    ("nascimento", c.pelo_nascimento),
                    ("nome", so_o_nome && !c.pelo_cpf),
                ]
                .into_iter()
                .filter_map(|(n, sim)| sim.then_some(n))
                .collect(),
                ultima_visita: c.ultima_visita,
                curto: c.curto,
            })
        })
        .collect();
    itens.sort_by_key(|p| {
        (
            std::cmp::Reverse(p.por.contains(&"cpf")),
            p.por.contains(&"nome"),
            std::cmp::Reverse(p.por.len()),
            std::cmp::Reverse(p.ultima_visita.map(|d| d.0)),
            p.curto.id,
        )
    });
    itens.truncate(3);
    Ok(Json(json!({ "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    #[serde(flatten)]
    ficha: Ficha,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut m): Corpo<Mudar>,
) -> Resposta<Json<Completo>> {
    s.exige(Permissao::EditarPaciente)?;
    m.ficha.arruma()?;
    // Só o nome aparece na agenda. Mudou outra coisa, nenhuma tela precisa buscar de novo.
    let avisa = m.ficha.nome.is_some() || m.ficha.nome_social.is_some();
    let (valores, campos) = m.ficha.campos()?;
    let mut tx = app.tx(&s).await?;
    // O número que a ficha já tinha, escrito de qualquer jeito, não trava quem corrige outra coisa.
    if let Some(t) = m.ficha.fone_errado() {
        let ja: bool =
            sqlx::query_scalar("select exists (select 1 from pacientes where id = $1 and telefone = $2)")
                .bind(id)
                .bind(t)
                .fetch_one(&mut *tx)
                .await?;
        if !ja {
            return Err(telefone_invalido());
        }
    }
    confere_convenio(&mut tx, &m.ficha, id).await?;
    // O registro começa igual ao que está no banco e só troca o que veio.
    let mudado = sqlx::query_as::<_, Completo>(concat!(
        "update pacientes c set (nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_id, convenio_validade) = \
             (select r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_id, r.convenio_validade \
              from jsonb_populate_record(c, $3) r), versao = c.versao + 1 \
         where c.id = $1 and c.versao = $2 returning ",
        completo!()
    ))
    .bind(id)
    .bind(m.versao)
    .bind(valores)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| traduz(e.into()))?;
    let Some(c) = mudado else {
        let existe =
            sqlx::query("select 1 from pacientes where id = $1").bind(id).fetch_optional(&mut *tx).await?;
        return Err(if existe.is_some() { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    let detalhe = json!({ "campos": campos });
    let m = Mudanca { acao: "mudou", alvo: "paciente", id, versao: c.versao, detalhe, avisa };
    registra_e_avisa(&mut tx, &s, m).await?;
    tx.commit().await?;
    Ok(c.para(&s))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cpf_confere_o_digito() {
        for certo in ["52998224725", "11144477735", "00000000191"] {
            assert!(cpf_certo(certo), "{certo}");
        }
        for errado in ["52998224724", "11111111111", "5299822472", ""] {
            assert!(!cpf_certo(errado), "{errado}");
        }
    }

    #[test]
    fn nome_da_mesma_pessoa() {
        for (a, b) in [
            ("marta reis", "marta reis"),
            ("marta reis", "marta souza reis"),
            ("tereza lima", "teresa lima"),
            ("ana", "ana paula prado"),
            ("fran dias", "francisca dias"),
            ("joao d'avila", "joao davila"),
        ] {
            assert!(nome_parecido(a, b) && nome_parecido(b, a), "{a} e {b}");
        }
        for (a, b) in
            [("marta reis", "clara reis"), ("ana lima", "eva lima"), ("bia", "beatriz"), ("", "ana")]
        {
            assert!(!nome_parecido(a, b) && !nome_parecido(b, a), "{a} e {b}");
        }
    }

    #[test]
    fn nome_inteiro_igual_ou_quase() {
        for (a, b) in [
            ("nair coelho", "nair coelho"),
            ("nair coelho", "nair coelo"),
            ("tereza lima", "teresa lima"),
            ("ana de souza lima", "ana souza lima"),
            ("ana paula souza lima", "ana souza lima"),
            ("joao d'avila", "joao davila"),
        ] {
            assert!(nome_quase_igual(a, b) && nome_quase_igual(b, a), "{a} e {b}");
        }
        for (a, b) in [
            // Duas Marias, com e sem o nome do meio, são gente demais para perguntar.
            ("maria silva", "maria aparecida silva"),
            ("tereza lina", "teresa lima"),
            ("ana lima", "eva lima"),
            ("nair coelho", "coelho nair"),
            ("nair", "nair coelho"),
            ("", ""),
        ] {
            assert!(!nome_quase_igual(a, b) && !nome_quase_igual(b, a), "{a} e {b}");
        }
    }

    #[test]
    fn busca_vira_palavras() {
        assert_eq!(palavras("mar silva"), ["silva", "mar"]);
        assert_eq!(palavras("D'Ávila"), ["ávila"]);
        assert_eq!(palavras("(11) 90000-0001"), ["11900000001"]);
        assert_eq!(palavras("529.982"), ["529982"]);
        assert_eq!(palavras("a"), ["a"]);
        assert!(palavras(" %_ ").is_empty());
    }

    #[test]
    fn campo_ausente_fica_e_nulo_limpa() {
        let mut f: Ficha =
            serde_json::from_value(json!({ "telefone": null, "email": "  ", "nome": " Nair  Coelho " }))
                .unwrap();
        f.arruma().unwrap();
        let (v, campos) = f.campos().unwrap();
        assert_eq!(v, json!({ "telefone": null, "email": null, "nome": "Nair Coelho" }));
        assert_eq!(campos.len(), 3);
    }

    #[test]
    fn o_vinculo_manda_no_nome_escrito() {
        let id = novo_id();
        for (corpo, certo) in [
            (json!({ "convenio": "Outro", "convenio_id": id }), json!({ "convenio_id": id })),
            (
                json!({ "convenio": "Outro", "convenio_id": null }),
                json!({ "convenio": null, "convenio_id": null }),
            ),
            (json!({ "convenio": "Outro" }), json!({ "convenio": "Outro" })),
        ] {
            let mut f: Ficha = serde_json::from_value(corpo).unwrap();
            f.arruma().unwrap();
            assert_eq!(f.campos().unwrap(), (certo, vec!["convenio".to_owned()]));
        }
    }
}
