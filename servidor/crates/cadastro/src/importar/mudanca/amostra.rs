//! Dez pessoas sorteadas: o que estava escrito no arquivo antigo ao lado do que está na ficha agora. Quem conhece os pacientes
//! diz se está certo. É a parte da prova que nenhuma conta faz.

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;
use time::PrimitiveDateTime;
use uuid::Uuid;

use super::{
    super::{
        aberto::{Volta, aberto, assunto_do_campo, so_o_nome, tem_a_forma},
        entende::Achada,
    },
    linha::Lista,
    rotas::pode,
    tipos,
};

const QUANTAS: i64 = 10;
/// Trecho do texto que se compara na tela.
const TRECHO: usize = 600;

/// Antes de entrar, porque depois a linha original some.
pub async fn sorteia(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<()> {
    type Sorteada = (Uuid, Uuid, J<Vec<Achada>>, J<Vec<String>>, Option<String>);
    let l: Vec<Sorteada> = sqlx::query_as(
        "select distinct on (l.de_quem) l.de_quem, i.id, i.colunas, l.celulas, l.dados->>'nome' from (select l.* from importacoes i \
             join importacao_linhas l on l.clinica_id = i.clinica_id and l.importacao_id = i.id \
             where i.mudanca_id = $1 and i.tipo = 'pacientes' and i.folha <> 'agenda' and l.situacao in ('nova','completa') order by random() limit $2) l \
         join importacoes i on i.clinica_id = l.clinica_id and i.id = l.importacao_id",
    )
    .bind(id)
    .bind(QUANTAS)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(());
    }
    let quem: Vec<Uuid> = l.iter().map(|l| l.0).collect();
    let contas: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "select l.de_quem, i.tipo, count(*) from importacoes i join importacao_linhas l on l.clinica_id = i.clinica_id and l.importacao_id = i.id \
         where i.mudanca_id = $1 and l.de_quem = any($2) and l.situacao in ('nova','completa') and i.tipo not in ('pacientes','indice') group by 1, 2",
    )
    .bind(id)
    .bind(&quem)
    .fetch_all(&mut **tx)
    .await?;
    // Um registro de cada pessoa, para comparar o texto e não só a contagem.
    type Texto = (Uuid, String, J<Vec<Achada>>, J<Vec<String>>, Uuid);
    let textos: Vec<Texto> = sqlx::query_as(
        "select distinct on (l.de_quem) l.de_quem, i.arquivo, i.colunas, l.celulas, l.marca from importacoes i \
         join importacao_linhas l on l.clinica_id = i.clinica_id and l.importacao_id = i.id \
         where i.mudanca_id = $1 and i.tipo = 'evolucoes' and l.de_quem = any($2) and l.situacao = 'nova' order by l.de_quem, l.n desc",
    )
    .bind(id)
    .bind(&quem)
    .fetch_all(&mut **tx)
    .await?;
    for (n, (q, _, J(colunas), J(celulas), nome)) in l.into_iter().enumerate() {
        let mut antes: Vec<(String, String, Option<String>)> = colunas
            .into_iter()
            .zip(celulas)
            .filter(|(_, v)| !v.trim().is_empty())
            .map(|(c, v)| (c.nome, v.chars().take(TRECHO).collect(), c.campo))
            .collect();
        if let Some((_, arquivo, J(colunas), J(celulas), marca)) = textos.iter().find(|t| t.0 == q)
            && let Some(e) =
                Lista::nova("evolucoes", colunas.clone(), arquivo).le(celulas, PrimitiveDateTime::MAX).escrito
        {
            let titulo = [e.quando_texto.as_deref(), e.autor.as_deref()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ");
            antes.push((
                format!("Evolução de {titulo}"),
                e.texto.chars().take(TRECHO).collect(),
                Some(format!("evolucao:{marca}")),
            ));
        }
        let numeros: Value =
            Value::Object(contas.iter().filter(|c| c.0 == q).map(|c| (c.1.clone(), json!(c.2))).collect());
        sqlx::query("insert into mudanca_amostra (clinica_id, mudanca_id, n, pessoa_id, nome, antes, numeros) values ($1, $2, $3, $4, $5, $6, $7)")
            .bind(s.clinica.id)
            .bind(id)
            .bind(i16::try_from(n + 1).unwrap_or(0))
            .bind(q)
            .bind(nome.unwrap_or_default())
            .bind(json!(antes))
            .bind(numeros)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Sorteado {
    n: i16,
    pessoa_id: Uuid,
    nome: String,
    #[sqlx(json)]
    antes: Vec<(String, String, Option<String>)>,
    numeros: Value,
    resposta: Option<String>,
    nota: Option<String>,
    /// A ficha de agora, com o cadastro e o resto dela. Nula, a pessoa não entrou.
    ficha: Option<Value>,
    agora: Value,
}

pub async fn mostra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    s.exige(Permissao::VerFichaPaciente)?;
    let ve = s.permissoes.tem(Permissao::VerProntuario);
    let mut tx = app.tx(&s).await?;
    sqlx::query("select 1 from mudancas where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let l: Vec<Sorteado> = sqlx::query_as(
        "select a.n, coalesce(p.junto_de, a.pessoa_id) as pessoa_id, a.nome, a.antes, a.numeros, a.resposta, a.nota, \
             case when p.id is not null then to_jsonb(p) || coalesce(to_jsonb(f), '{}') || jsonb_build_object('nomes_do_convenio', \
               (select v.tambem || v.nome from convenios v where v.id = p.convenio_id)) end as ficha, \
             jsonb_build_object( \
               'evolucoes', (select count(*) from trazidos t where t.paciente_id = q.id and t.tipo = 'evolucao'), \
               'anotacoes', (select count(*) from trazidos t where t.paciente_id = q.id and t.tipo in ('anotacao','cadastro')), \
               'remedios', (select count(*) from trazidos t where t.paciente_id = q.id and t.tipo = 'remedio'), \
               'agenda', (select count(*) from trazidos t where t.paciente_id = q.id and t.tipo = 'horario') + (select count(*) from compromissos c where c.paciente_id = q.id), \
               'alergias', (select count(*) from alergias t where t.paciente_id = q.id and t.retirada_em is null), \
               'financeiro', (select count(distinct (t.trazido_de, t.trazida_linha)) from lancamentos t where t.paciente_id = q.id and t.trazido_de is not null), \
               'arquivos', (select count(*) from anexos t where t.paciente_id = q.id and t.situacao = 'pronto'), \
               'alergia', (select string_agg(t.substancia, ', ') from alergias t where t.paciente_id = q.id and t.retirada_em is null), \
               'codigo', (select string_agg(k.codigo, ', ') from paciente_codigos k where k.paciente_id = q.id), \
               'sobra', (select string_agg(t.texto, E'\\n') from trazidos t where t.paciente_id = q.id and (t.tipo = 'cadastro' or ($2 and t.tipo in ('anotacao','remedio')))), \
               'textos', (select jsonb_object_agg(t.marca, left(t.texto, 600)) from trazidos t where t.paciente_id = q.id and $2 \
                   and t.marca::text in (select substr(x->>2, 10) from jsonb_array_elements(a.antes) x where x->>2 like 'evolucao:%'))) as agora \
         from mudanca_amostra a left join pacientes p on p.clinica_id = a.clinica_id and p.id = a.pessoa_id \
         left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = coalesce(p.junto_de, p.id) \
         cross join lateral (select coalesce(p.junto_de, a.pessoa_id) as id) q where a.mudanca_id = $1 order by a.n",
    )
    .bind(id)
    .bind(ve)
    .fetch_all(&mut *tx)
    .await?;
    if ve {
        let lidos: Vec<Uuid> = l.iter().filter(|a| a.ficha.is_some()).map(|a| a.pessoa_id).collect();
        sqlx::query("select anota_leitura($1, p) from unnest($2::uuid[]) p")
            .bind(s.usuario)
            .bind(lidos)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.iter().map(|a| compara(a, ve)).collect::<Vec<_>>() })))
}

fn compara(a: &Sorteado, ve: bool) -> Value {
    let texto = |v: Option<&Value>| match v {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Null) | None => String::new(),
        Some(v) => v.to_string(),
    };
    let linhas: Vec<Value> = a
        .antes
        .iter()
        .filter_map(|(coluna, valor, campo)| {
            let c = campo.as_deref().unwrap_or("");
            let clinico = matches!(c, "alergias" | "remedios") || c.starts_with("evolucao:");
            // Quem não abre prontuário compara só o que se prova do cadastro.
            if !ve && (clinico || !no_balcao(coluna, c, valor)) {
                return None;
            }
            let sobra = texto(a.agora.get("sobra"));
            let (depois, onde) = match c {
                "" | "sobrenome" => (if sobra.contains(valor.trim()) { valor.trim().to_owned() } else { String::new() }, "anotacao"),
                "codigo" => (texto(a.agora.get("codigo")), "campo"),
                // "Nega" não é alergia: vira anotação, e é lá que a pessoa confere.
                "alergias" if texto(a.agora.get("alergia")).is_empty() && sobra.contains(valor.trim()) => {
                    (valor.trim().to_owned(), "anotacao")
                }
                "alergias" => (texto(a.agora.get("alergia")), "campo"),
                "remedios" => (if sobra.contains(valor.trim()) { valor.trim().to_owned() } else { String::new() }, "anotacao"),
                _ => match c.strip_prefix("evolucao:") {
                    Some(m) => (texto(a.agora.get("textos").and_then(|t| t.get(m))), "evolucao"),
                    None => (texto(a.ficha.as_ref().and_then(|f| f.get(c))), "campo"),
                },
            };
            // O valor já no formato da ficha: a data de lá e a de cá são a mesma, escritas de dois jeitos.
            let igual = match onde {
                "evolucao" | "anotacao" => !depois.is_empty(),
                _ if c == "alergias" => mesmas(valor, &depois),
                _ if c == "convenio" && atende(a.ficha.as_ref(), valor) => true,
                _ => super::linha::como_na_ficha("pacientes", c, valor).map(|v| texto(Some(&v))).is_some_and(|v| v == depois) || limpo_igual(valor, &depois),
            };
            let nome = tipos::campos("pacientes").iter().find(|x| x.campo.id == c).map(|x| x.campo.nome);
            Some(json!({ "coluna": coluna, "antes": valor, "campo": nome, "depois": como_se_le(c, &depois), "onde": onde, "igual": igual }))
        })
        .collect();
    json!({
        "n": a.n, "nome": a.nome, "paciente_id": a.ficha.as_ref().map(|_| a.pessoa_id), "linhas": linhas, "numeros": a.numeros,
        "agora": { "evolucoes": a.agora["evolucoes"], "anotacoes": a.agora["anotacoes"], "remedios": a.agora["remedios"], "agenda": a.agora["agenda"],
            "alergias": a.agora["alergias"], "financeiro": a.agora["financeiro"], "arquivos": a.agora["arquivos"] },
        "resposta": a.resposta, "nota": a.nota,
    })
}

/// Esta linha da comparação tem só dado de cadastro?
fn no_balcao(coluna: &str, campo: &str, valor: &str) -> bool {
    match campo {
        "" => aberto(coluna, valor),
        "nome" => !so_o_nome(valor).1,
        c => assunto_do_campo(c).is_some_and(|a| tem_a_forma(a, valor, &Volta::default())),
    }
}

/// A data e o CPF como a pessoa escreve, e não como o banco guarda.
fn como_se_le(campo: &str, v: &str) -> String {
    let p: Vec<&str> = v.split('-').collect();
    if let [a, m, d] = p.as_slice()
        && (a.len(), m.len(), d.len()) == (4, 2, 2)
        && v.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        return format!("{d}/{m}/{a}");
    }
    if campo.ends_with("cpf") && v.len() == 11 && v.bytes().all(|b| b.is_ascii_digit()) {
        return format!("{}.{}.{}-{}", &v[..3], &v[3..6], &v[6..9], &v[9..]);
    }
    v.to_owned()
}

/// As mesmas alergias, em qualquer ordem. A reação escrita ao lado tem campo próprio, e não conta como diferença.
fn mesmas(antes: &str, depois: &str) -> bool {
    let l = |t: &str| super::super::entende::limpo(t);
    let la = l(antes);
    let de: Vec<&str> = antes.split([',', ';', '\n']).filter(|x| !x.trim().is_empty()).collect();
    let aqui: Vec<&str> = depois.split(", ").filter(|x| !x.is_empty()).collect();
    !aqui.is_empty() && aqui.len() >= de.len() && aqui.iter().all(|x| la.contains(&l(x)))
}

/// O arquivo escreve "Cedro" e a ficha mostra o nome do cadastro, "Cedro Saúde": é o mesmo convênio, se ele atende
/// pelos dois.
fn atende(ficha: Option<&Value>, escrito: &str) -> bool {
    let l = |t: &str| {
        let t = super::super::entende::limpo(t);
        t.strip_prefix("convenio ").or(t.strip_prefix("plano ")).map_or(t.clone(), str::to_owned)
    };
    let nomes = ficha.and_then(|f| f.get("nomes_do_convenio")).and_then(Value::as_array);
    nomes.is_some_and(|n| n.iter().filter_map(Value::as_str).any(|n| l(n) == l(escrito)))
}

fn limpo_igual(a: &str, b: &str) -> bool {
    let l = |t: &str| super::super::entende::limpo(t);
    !b.is_empty() && l(a) == l(b)
}

#[derive(Deserialize)]
pub struct Resposta_ {
    n: i16,
    /// Nula apaga a resposta.
    resposta: Option<String>,
    nota: Option<String>,
}

pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(r): Corpo<Resposta_>,
) -> Resposta<Json<Value>> {
    pode(&s)?;
    if r.resposta.as_deref().is_some_and(|r| !matches!(r, "certo" | "errado")) {
        return Err(Erro::invalido("resposta_desconhecida", "Responda certo ou errado."));
    }
    let nota: Option<String> =
        r.nota.map(|n| n.trim().chars().take(500).collect()).filter(|n: &String| !n.is_empty());
    let mut tx = app.tx(&s).await?;
    let m = sqlx::query(
        "update mudanca_amostra set resposta = $3, nota = $4, respondida_por = case when $3::text is not null then $5::uuid end, \
             respondida_em = case when $3::text is not null then now() end where mudanca_id = $1 and n = $2",
    )
    .bind(id)
    .bind(r.n)
    .bind(&r.resposta)
    .bind(nota)
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    if m.rows_affected() == 0 {
        return Err(Erro::NaoEncontrado);
    }
    tx.commit().await?;
    Ok(Json(json!({ "resposta": r.resposta })))
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::{atende, como_se_le, mesmas};

    #[test]
    fn a_comparacao_nao_acusa_o_que_e_igual() {
        let f = json!({ "convenio": "Cedro Saúde", "nomes_do_convenio": ["Cedro", "Cedro Saúde"] });
        assert!(atende(Some(&f), "Convênio CEDRO") && atende(Some(&f), "cedro saude"));
        assert!(
            !atende(Some(&f), "Lavanda") && !atende(Some(&json!({ "nomes_do_convenio": null })), "Cedro")
        );
        assert!(mesmas("Penicilina, Iodo", "Iodo, Penicilina"));
        assert!(mesmas("Amoxicilina (vermelhidão)", "Amoxicilina"));
        assert!(!mesmas("Penicilina, Iodo", "Iodo"));
        assert!(!mesmas("Látex", ""));
        assert_eq!(como_se_le("nascimento", "1959-11-05"), "05/11/1959");
        assert_eq!(como_se_le("cpf", "12345678909"), "123.456.789-09");
        assert_eq!(como_se_le("nome", "Ana-Lu"), "Ana-Lu");
    }
}
