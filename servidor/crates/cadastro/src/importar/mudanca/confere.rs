//! A conferência de uma leva: entende cada linha, acha de quem é, vê se já está aqui e deixa tudo pronto para entrar. Nada
//! entra neste passo.

use std::collections::{BTreeSet, HashMap, HashSet};

use nucleo::{Erro, Resposta, banco::Tx, clinica::Clinica, novo_id};
use serde_json::{Map, Value, json};
use sqlx::types::Json as J;
use time::PrimitiveDateTime;
use uuid::Uuid;

use super::{
    super::{
        aberto::{Assunto, Volta, papel_de_balcao, tem_a_forma},
        entende::{Achada, limpo},
        trabalho::{convenios_da_casa, sem_titulo, so_de_animal},
    },
    anda::{Mudanca, Parte, contas},
    linha::{Lida, Liga, Lista},
    quem::{Achado, Pessoas, chaves_da_ficha, chaves_do_caminho},
    tipos,
};

const LOTE: i64 = 500;
/// Letras de uma leva. Linha comprida vem com menos companhia: quinhentas das maiores não cabem na memória.
pub const LOTE_LETRAS: i64 = 8 << 20;

/// Como a linha sai da conferência.
struct Sai {
    n: i32,
    situacao: &'static str,
    porque: Option<String>,
    dados: Value,
    de_quem: Option<Uuid>,
    valor: Option<i64>,
    marca: Option<Uuid>,
}
impl Sai {
    fn erro(n: i32, porque: impl Into<String>, valor: Option<i64>, nome: Option<&str>) -> Self {
        let dados = nome.map_or(json!({}), |n| json!({ "paciente": n }));
        Self { n, situacao: "erro", porque: Some(porque.into()), dados, de_quem: None, valor, marca: None }
    }
}

pub async fn lote(tx: &mut Tx, c: &Clinica, m: &Mudanca, p: &Parte) -> Resposta<i64> {
    if p.tipo == "fora" {
        return Ok(0);
    }
    // Pela ordem, e não pela situação: conferir de novo passa por todas outra vez, sem ninguém ter de limpar antes.
    let l: Vec<(i32, J<Vec<String>>)> = sqlx::query_as(
        "select n, celulas from (select n, celulas, sum(octet_length(celulas::text)) over (order by n rows between unbounded preceding and 1 preceding) as antes \
             from (select n, celulas from importacao_linhas where importacao_id = $1 and n > $2 order by n limit $3) x) y \
         where coalesce(antes, 0) < $4 order by n",
    )
    .bind(p.id)
    .bind(p.passou)
    .bind(LOTE)
    .bind(LOTE_LETRAS)
    .fetch_all(&mut **tx)
    .await?;
    let Some(ultima) = l.last().map(|l| l.0) else { return Ok(0) };
    let quantas = l.len() as i64;
    let sai = if p.tipo == "arquivos" {
        arquivos(tx, m, l).await?
    } else {
        let agora: PrimitiveDateTime =
            sqlx::query_scalar("select now() at time zone $1").bind(&c.fuso).fetch_one(&mut **tx).await?;
        let (tipo, colunas, nome) = (p.tipo.clone(), p.colunas.clone(), p.arquivo.clone());
        let convenios = convenios_da_casa(tx).await?;
        let animais = so_de_animal(tx).await?;
        // Quinhentas evoluções compridas levam tempo de processador: fora das linhas que atendem pedidos.
        let lidas: Vec<(i32, Lida)> = tokio::task::spawn_blocking(move || {
            let lista = Lista::nova(&tipo, colunas, &nome).com_convenios(convenios).de_animais(animais);
            l.into_iter().map(|(n, J(celulas))| (n, lista.le(&celulas, agora))).collect()
        })
        .await
        .map_err(|e| Erro::Interno(e.to_string()))?;
        let todas: BTreeSet<String> = lidas.iter().flat_map(|l| chaves_da_ficha(&l.1.liga)).collect();
        let mut pessoas = Pessoas::busca(tx, m.id, &m.fonte, todas).await?;
        pessoas.animais = so_de_animal(tx).await?;
        match p.tipo.as_str() {
            "pacientes" => pacientes(tx, c, m, pessoas, lidas).await?,
            "procedimentos" => procedimentos(tx, lidas).await?,
            "agenda" => agenda(tx, c, m, pessoas, lidas).await?,
            "financeiro" => financeiro(&pessoas, lidas),
            _ => registros(tx, c, m, p, pessoas, lidas).await?,
        }
    };
    let mut v = (vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for s in sai {
        v.0.push(s.n);
        v.1.push(s.situacao);
        v.2.push(s.porque);
        v.3.push(s.dados);
        v.4.push(s.de_quem);
        v.5.push(s.valor);
        v.6.push(s.marca);
    }
    // A lista de linhas entra duas vezes para o banco ir direto nelas pelo índice.
    sqlx::query(
        "update importacao_linhas l set situacao = x.situacao, porque = x.porque, dados = x.dados, de_quem = x.de_quem, \
             valor = coalesce(x.valor, l.valor), marca = x.marca, alvo_id = null \
         from unnest($2::int[], $3::text[], $4::text[], $5::jsonb[], $6::uuid[], $7::bigint[], $8::uuid[]) \
              x(n, situacao, porque, dados, de_quem, valor, marca) \
         where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(p.id)
    .bind(v.0)
    .bind(v.1)
    .bind(v.2)
    .bind(v.3)
    .bind(v.4)
    .bind(v.5)
    .bind(v.6)
    .execute(&mut **tx)
    .await?;
    sqlx::query("update importacoes set passou = $2 where id = $1")
        .bind(p.id)
        .bind(ultima)
        .execute(&mut **tx)
        .await?;
    Ok(quantas)
}

fn frase(avisos: &[String]) -> Option<String> {
    (!avisos.is_empty()).then(|| avisos.join(" "))
}

async fn guarda_chaves(tx: &mut Tx, c: &Clinica, m: &Mudanca, novas: Vec<Achado>) -> Resposta<()> {
    if novas.is_empty() {
        return Ok(());
    }
    let mut v = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for a in novas {
        v.0.push(a.chave);
        v.1.push(a.pessoa_id);
        v.2.push(a.nome);
        v.3.push(a.nascimento);
        v.4.push(a.cpf);
        v.5.push(a.telefone);
    }
    sqlx::query(
        "insert into mudanca_pessoas (clinica_id, mudanca_id, chave, pessoa_id, nome, nascimento, cpf, telefone) \
         select $1, $2, * from unnest($3::text[], $4::uuid[], $5::text[], $6::date[], $7::text[], $8::text[]) on conflict do nothing",
    )
    .bind(c.id)
    .bind(m.id)
    .bind(v.0)
    .bind(v.1)
    .bind(v.2)
    .bind(v.3)
    .bind(v.4)
    .bind(v.5)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn achados(l: &Liga, id: Uuid, nome: &str) -> Vec<Achado> {
    chaves_da_ficha(l)
        .into_iter()
        .map(|chave| Achado {
            chave,
            pessoa_id: id,
            nome: nome.to_owned(),
            nascimento: l.nascimento,
            cpf: l.cpf.clone(),
            telefone: l.telefone.clone(),
        })
        .collect()
}

/// O que a ficha guarda além dos campos: o código antigo e a sobra, para a hora de entrar.
fn com_sobra(l: &mut Lida) -> Value {
    let mut d = std::mem::take(&mut l.dados);
    if let Some(c) = &l.liga.codigo {
        d.insert("codigo".into(), json!(c));
    }
    if !l.sobra.is_empty() {
        d.insert("sobra".into(), json!(l.sobra));
    }
    Value::Object(d)
}

async fn pacientes(
    tx: &mut Tx,
    c: &Clinica,
    m: &Mudanca,
    mut pessoas: Pessoas,
    lidas: Vec<(i32, Lida)>,
) -> Resposta<Vec<Sai>> {
    let (mut sai, mut novas) = (vec![], vec![]);
    for (n, mut l) in lidas {
        if let Some(e) = l.erro.take() {
            sai.push(Sai::erro(n, e, None, l.liga.nome.as_deref()));
            continue;
        }
        let nome = l.liga.nome.clone().unwrap_or_default();
        let ja = pessoas.mesma(&l.liga).map(|a| (a.pessoa_id, a.nome.clone()));
        let (id, situacao, mut avisos) = match ja {
            Some((id, quem)) => (
                id,
                "completa",
                vec![format!("É a mesma pessoa de {quem}. Só preenche o que falta na ficha.")],
            ),
            None => {
                // Sem prova, ninguém é juntado calado: a linha espera a resposta de quem traz os arquivos.
                let duvida =
                    pessoas.parecida(&l.liga).map(|(a, que)| (a.pessoa_id, format!("{que} de {}", a.nome)));
                let id = novo_id();
                match duvida {
                    Some((de, que)) => {
                        l.dados.insert("parece".into(), json!(de));
                        (id, "nova", vec![format!("Pode ser a mesma pessoa: {que}.")])
                    }
                    None => (id, "nova", vec![]),
                }
            }
        };
        if !pessoas.animais && situacao == "nova" && pessoas.cpf_de_outra(&l.liga, id) {
            // O número é de uma pessoa só: a segunda entra sem ele, e ele fica escrito nela.
            if let Some(c) = l.dados.remove("cpf").and_then(|c| c.as_str().map(str::to_owned)) {
                l.sobra.push(("CPF que é também de outra pessoa".into(), c));
            }
            avisos.push("O CPF é também de outra pessoa. Fica escrito na ficha, fora do campo.".into());
        }
        if let Some(outro) = pessoas.ja_tem_o_cpf(&l.liga, id) {
            l.dados.remove("cpf");
            avisos.push(format!("O CPF é do tutor e já está na ficha de {}.", outro.nome));
        }
        let a = achados(&l.liga, id, &nome);
        a.iter().for_each(|a| pessoas.poe(a.clone()));
        novas.extend(a);
        avisos.append(&mut l.avisos);
        sai.push(Sai {
            n,
            situacao,
            porque: frase(&avisos),
            dados: com_sobra(&mut l),
            de_quem: Some(id),
            valor: None,
            marca: None,
        });
    }
    guarda_chaves(tx, c, m, novas).await?;
    Ok(sai)
}

async fn procedimentos(tx: &mut Tx, lidas: Vec<(i32, Lida)>) -> Resposta<Vec<Sai>> {
    let nomes: Vec<String> =
        lidas.iter().filter_map(|l| l.1.dados.get("nome")?.as_str().map(str::to_owned)).collect();
    let ja: Vec<String> = sqlx::query_scalar(
        "select n from unnest($1::text[]) n where exists (select 1 from procedimentos p where sem_acento(p.nome) = sem_acento(n))",
    )
    .bind(nomes)
    .fetch_all(&mut **tx)
    .await?;
    let ja: HashSet<String> = ja.into_iter().collect();
    Ok(lidas
        .into_iter()
        .map(|(n, l)| match l.erro {
            Some(e) => Sai::erro(n, e, l.valor, None),
            None => {
                let repete = l.dados.get("nome").and_then(Value::as_str).is_some_and(|x| ja.contains(x));
                Sai {
                    n,
                    situacao: if repete { "repete" } else { "nova" },
                    porque: if repete {
                        Some("Este procedimento já está na tabela.".into())
                    } else {
                        frase(&l.avisos)
                    },
                    dados: Value::Object(l.dados),
                    de_quem: None,
                    valor: l.valor,
                    marca: None,
                }
            }
        })
        .collect())
}

/// Evolução, anotação, remédio, alergia, dado a mais e a lista de arquivos: todos são de alguém que já tem ficha.
async fn registros(
    tx: &mut Tx,
    c: &Clinica,
    m: &Mudanca,
    p: &Parte,
    pessoas: Pessoas,
    lidas: Vec<(i32, Lida)>,
) -> Resposta<Vec<Sai>> {
    let marcas: Vec<Uuid> =
        lidas.iter().filter_map(|l| l.1.escrito.as_ref().map(super::linha::Escrito::marca)).collect();
    let ja: Vec<(Uuid, Uuid)> =
        sqlx::query_as("select paciente_id, marca from trazidos where marca = any($1)")
            .bind(&marcas)
            .fetch_all(&mut **tx)
            .await?;
    let ja: HashSet<(Uuid, Uuid)> = ja.into_iter().collect();
    let (mut sai, mut novas) = (vec![], vec![]);
    for (n, mut l) in lidas {
        let nome = l.liga.nome.clone();
        if let Some(e) = l.erro.take() {
            sai.push(Sai::erro(n, e, None, nome.as_deref()));
            continue;
        }
        let quem = match pessoas.de(&l.liga) {
            Ok(q) => q,
            Err(e) => {
                sai.push(Sai::erro(n, e, None, nome.as_deref()));
                continue;
            }
        };
        let id = quem.pessoa_id;
        if let Some(a) = l.dados.get("arquivo").and_then(Value::as_str) {
            // O caminho inteiro e só o nome: a lista e a pasta nem sempre escrevem igual.
            let mut cam = vec![a.to_owned()];
            cam.extend(a.rsplit_once('/').map(|x| x.1.to_owned()));
            novas.extend(cam.into_iter().map(|a| Achado {
                chave: format!("a:{a}"),
                pessoa_id: id,
                nome: quem.nome.clone(),
                nascimento: None,
                cpf: None,
                telefone: None,
            }));
        }
        let marca = l.escrito.as_ref().map(super::linha::Escrito::marca);
        let (situacao, porque) = match p.tipo.as_str() {
            "indice" => ("repete", Some("Serviu para achar de quem é cada arquivo.".into())),
            "complemento" => ("completa", frase(&l.avisos)),
            _ if marca.is_some_and(|x| ja.contains(&(id, x))) => ("repete", Some("Já está na ficha.".into())),
            _ => ("nova", frase(&l.avisos)),
        };
        // O texto não se copia para cá: na hora de entrar ele sai de novo da linha original.
        let mut dados = if l.escrito.is_some() { json!({}) } else { com_sobra(&mut l) };
        dados["paciente"] = json!(quem.nome);
        sai.push(Sai { n, situacao, porque, dados, de_quem: Some(id), valor: None, marca });
    }
    guarda_chaves(tx, c, m, novas).await?;
    Ok(sai)
}

fn financeiro(pessoas: &Pessoas, lidas: Vec<(i32, Lida)>) -> Vec<Sai> {
    lidas
        .into_iter()
        .map(|(n, mut l)| {
            if let Some(e) = l.erro.take() {
                return Sai::erro(n, e, l.valor, l.liga.nome.as_deref());
            }
            let mut avisos = std::mem::take(&mut l.avisos);
            let quem = if l.liga.vazia() { None } else { Some(pessoas.de(&l.liga)) };
            let id = match &quem {
                Some(Ok(q)) => Some(q.pessoa_id),
                Some(Err(e)) => {
                    // Dinheiro sem dono ainda é dinheiro da clínica: entra, e diz de quem dizia ser.
                    avisos.push(format!("{e} Entrou no caixa sem ligar à ficha."));
                    if let (Some(nome), Some(d)) =
                        (&l.liga.nome, l.dados.get("descricao").and_then(Value::as_str))
                    {
                        let d: String = format!("{nome}: {d}").chars().take(200).collect();
                        l.dados.insert("descricao".into(), json!(d));
                    }
                    None
                }
                None => None,
            };
            if id.is_none() && !l.sobra.is_empty() {
                avisos.push(
                    "Parte do que estava escrito não vai para o caixa: a linha original fica nesta lista."
                        .into(),
                );
            }
            let marca = l.dados.remove("chave").and_then(|c| c.as_str().and_then(|c| c.parse().ok()));
            if let Some(n) = &l.liga.nome {
                l.dados.insert("paciente".into(), json!(n));
            }
            Sai {
                n,
                situacao: "nova",
                porque: frase(&avisos),
                valor: l.valor,
                dados: com_sobra(&mut l),
                de_quem: id,
                marca,
            }
        })
        .collect()
}

async fn arquivos(tx: &mut Tx, m: &Mudanca, l: Vec<(i32, J<Vec<String>>)>) -> Resposta<Vec<Sai>> {
    let cada: Vec<(i32, String, Vec<String>)> = l
        .into_iter()
        .map(|(n, J(c))| {
            let caminho = c.first().cloned().unwrap_or_default();
            let k = chaves_do_caminho(&caminho);
            (n, caminho, k)
        })
        .collect();
    let pessoas =
        Pessoas::busca(tx, m.id, &m.fonte, cada.iter().flat_map(|c| c.2.iter().cloned()).collect()).await?;
    Ok(cada
        .into_iter()
        .map(|(n, caminho, k)| match pessoas.do_arquivo(&k) {
            Ok((q, so_codigo)) => Sai {
                n,
                situacao: "nova",
                porque: so_codigo.then(|| "Achado só pelo código na pasta ou no nome. Confira.".into()),
                dados: json!({ "paciente": q.nome, "tipo": tipo_do_arquivo(&caminho) }),
                de_quem: Some(q.pessoa_id),
                valor: None,
                marca: None,
            },
            Err(e) => Sai::erro(n, e, None, None),
        })
        .collect())
}

/// Na dúvida o PDF é exame, que só abre quem vê o prontuário. Papel de balcão é o que diz que é.
fn tipo_do_arquivo(caminho: &str) -> &'static str {
    let l = limpo(caminho);
    // O título do arquivo vem do nome dele, e a recepção lê o dos papéis de balcão.
    let nome = caminho.rsplit(['/', '\\']).next().unwrap_or(caminho);
    let tem = |p: &[&str]| l.split(' ').any(|x| p.iter().any(|p| x.starts_with(p)));
    if tem(&["laudo"]) {
        "laudo"
    } else if papel_de_balcao(nome) {
        "documento"
    } else if l.ends_with("pdf") || tem(&["exame", "raio", "resultado"]) {
        "exame"
    } else {
        "foto"
    }
}

/// Quem atende e o que a clínica faz, com o que a pessoa já disse sobre os nomes antigos.
struct Casa {
    pessoas: Vec<(Uuid, String)>,
    tipos: Vec<(Uuid, String, i16)>,
    ditos: Map<String, Value>,
}
impl Casa {
    async fn le(tx: &mut Tx, m: &Mudanca) -> Resposta<Self> {
        let p: Vec<(Uuid, String, String)> = sqlx::query_as(
            "select id, nome, curto from profissionais where ativo order by ordem, id limit 2000",
        )
        .fetch_all(&mut **tx)
        .await?;
        let tipos: Vec<(Uuid, String, i16)> = sqlx::query_as(
            "select id, nome, duracao_min from tipos_atendimento where ativo order by ordem, id limit 2000",
        )
        .fetch_all(&mut **tx)
        .await?;
        Ok(Self {
            pessoas: p
                .into_iter()
                .flat_map(|(id, n, c)| [(id, sem_titulo(&n)), (id, sem_titulo(&c))])
                .collect(),
            tipos: tipos.into_iter().map(|(id, n, d)| (id, limpo(&n), d)).collect(),
            ditos: m.nomes.as_object().cloned().unwrap_or_default(),
        })
    }
    fn dito(&self, o_que: &str, nome: &str) -> Option<Uuid> {
        self.ditos.get(o_que)?.get(limpo(nome))?.as_str()?.parse().ok()
    }
    /// Quem atende. `Err` leva o nome que ninguém reconheceu.
    fn quem(&self, nome: Option<&str>) -> Result<(Uuid, bool), String> {
        let mut todos: Vec<Uuid> = self.pessoas.iter().map(|p| p.0).collect();
        todos.dedup();
        let so_um = || if let [p] = todos.as_slice() { Some(*p) } else { None };
        let Some(nome) = nome else { return so_um().map(|p| (p, true)).ok_or_else(String::new) };
        if let Some(p) = self.dito("profissional", nome) {
            return Ok((p, true));
        }
        let procura = sem_titulo(nome);
        let unico = |f: &dyn Fn(&str) -> bool| {
            let mut l: Vec<Uuid> = self.pessoas.iter().filter(|p| f(&p.1)).map(|p| p.0).collect();
            l.sort_unstable();
            l.dedup();
            if let [p] = l.as_slice() { Some(*p) } else { None }
        };
        unico(&|p| p == procura)
            .or_else(|| {
                unico(&|p| {
                    !procura.is_empty()
                        && (p.starts_with(&format!("{procura} ")) || procura.starts_with(&format!("{p} ")))
                })
            })
            .map(|p| (p, true))
            .or_else(|| so_um().map(|p| (p, false)))
            .ok_or_else(|| nome.to_owned())
    }
    /// O tipo de atendimento. O segundo diz se é mesmo aquele, ou só o mais comum da casa.
    fn tipo(&self, nome: Option<&str>) -> Option<(Uuid, i16, bool)> {
        let acha = |id: Uuid| self.tipos.iter().find(|t| t.0 == id).map(|t| (t.0, t.2, true));
        if let Some(n) = nome {
            let l = limpo(n);
            let certo =
                self.dito("tipo", n)
                    .and_then(acha)
                    .or_else(|| self.tipos.iter().find(|t| t.1 == l).map(|t| (t.0, t.2, true)))
                    .or_else(|| {
                        let mut a = self.tipos.iter().filter(|t| {
                            t.1.starts_with(&format!("{l} ")) || l.starts_with(&format!("{} ", t.1))
                        });
                        a.next().filter(|_| a.next().is_none()).map(|t| (t.0, t.2, true))
                    });
            if certo.is_some() {
                return certo;
            }
        }
        self.tipos
            .iter()
            .find(|t| t.1.starts_with("consulta") || t.1.starts_with("sessao"))
            .or(self.tipos.first())
            .map(|t| (t.0, t.2, nome.is_none()))
    }
}

async fn agenda(
    tx: &mut Tx,
    c: &Clinica,
    m: &Mudanca,
    mut pessoas: Pessoas,
    lidas: Vec<(i32, Lida)>,
) -> Resposta<Vec<Sai>> {
    let casa = Casa::le(tx, m).await?;
    let marcas: Vec<Uuid> =
        lidas.iter().filter_map(|l| l.1.escrito.as_ref().map(super::linha::Escrito::marca)).collect();
    let ja: Vec<(Uuid, Uuid)> =
        sqlx::query_as("select paciente_id, marca from trazidos where marca = any($1)")
            .bind(&marcas)
            .fetch_all(&mut **tx)
            .await?;
    let ja: HashSet<(Uuid, Uuid)> = ja.into_iter().collect();
    let (mut sai, mut novas, mut criadas) = (Vec::<Sai>::new(), vec![], Vec::<(Uuid, Value)>::new());
    for (n, mut l) in lidas {
        let nome = l.liga.nome.clone();
        if let Some(e) = l.erro.take() {
            sai.push(Sai::erro(n, e, None, nome.as_deref()));
            continue;
        }
        let quem = match pessoas.de(&l.liga) {
            Ok(q) => (q.pessoa_id, q.nome.clone()),
            Err(e) => {
                // Quem só existe na agenda ganha ficha, se há nome inteiro e algo que diga que é paciente.
                let marcado = l.liga.telefone.is_some()
                    || l.liga.codigo.is_some()
                    || l.dados.contains_key("tipo")
                    || l.escrito.as_ref().is_some_and(|x| x.titulo.is_some());
                let inteiro = nome
                    .as_deref()
                    .filter(|x| limpo(x).split(' ').count() >= 2 && !super::formas::nao_e_gente(x));
                let ninguem = e.starts_with("Não achei");
                match inteiro.filter(|_| marcado && ninguem) {
                    Some(x) => {
                        let id = novo_id();
                        let cpf = l.liga.cpf.clone().filter(|_| pessoas.ja_tem_o_cpf(&l.liga, id).is_none());
                        let a = achados(&l.liga, id, x);
                        a.iter().for_each(|a| pessoas.poe(a.clone()));
                        novas.extend(a);
                        criadas.push((id, json!({ "nome": x, "telefone": l.liga.telefone, "cpf": cpf, "codigo": l.liga.codigo })));
                        (id, x.to_owned())
                    }
                    None => {
                        sai.push(Sai::erro(n, e, None, nome.as_deref()));
                        continue;
                    }
                }
            }
        };
        if let Some(x) = &l.escrito {
            let marca = x.marca();
            let repete = ja.contains(&(quem.0, marca));
            sai.push(Sai {
                n,
                situacao: if repete { "repete" } else { "nova" },
                porque: Some(
                    if repete {
                        "Já está na ficha."
                    } else {
                        "Já passou: vai para a história da pessoa."
                    }
                    .into(),
                ),
                dados: json!({ "paciente": quem.1, "passou": true }),
                de_quem: Some(quem.0),
                valor: None,
                marca: Some(marca),
            });
            continue;
        }
        let texto = |c: &str| l.dados.get(c).and_then(Value::as_str).map(str::to_owned);
        let (antigo_quem, antigo_tipo) = (texto("profissional"), texto("tipo"));
        let mut avisos = std::mem::take(&mut l.avisos);
        let (prof, certo) = match casa.quem(antigo_quem.as_deref()) {
            Ok(p) => p,
            Err(x) => {
                let mut s = Sai::erro(
                    n,
                    if x.is_empty() {
                        "Não diz quem atende.".to_owned()
                    } else {
                        "Diga quem é, na equipe, quem atendia este horário.".to_owned()
                    },
                    None,
                    nome.as_deref(),
                );
                s.dados["sem_profissional"] = json!(x);
                sai.push(s);
                continue;
            }
        };
        let Some((tipo, dura, mesmo)) = casa.tipo(antigo_tipo.as_deref()) else {
            sai.push(Sai::erro(n, "A clínica ainda não tem tipo de atendimento.", None, nome.as_deref()));
            continue;
        };
        let mut nota = texto("nota").unwrap_or_default();
        let mut acrescenta = |t: String| nota = if nota.is_empty() { t } else { format!("{nota}\n{t}") };
        if let Some(a) = antigo_quem.filter(|_| !certo) {
            // A nota do horário é lida no balcão: só vai para ela o que se prova nome de gente ou de serviço.
            if tem_a_forma(Assunto::Gente, &a, &Volta::default()) {
                avisos.push(format!("Era de {a} no sistema antigo."));
                acrescenta(format!("No sistema antigo era de {a}."));
            } else {
                avisos.push("Quem atendia no sistema antigo não está na equipe.".into());
                l.sobra.push(("Quem atendia".into(), a));
            }
        }
        if let Some(a) = antigo_tipo.filter(|_| !mesmo) {
            if tem_a_forma(Assunto::Servico, &a, &Volta::default()) {
                avisos.push(format!("\"{a}\" não está nos tipos da clínica."));
                acrescenta(format!("No sistema antigo: {a}."));
            } else {
                avisos.push("O tipo de atendimento não está entre os da clínica.".into());
                l.sobra.push(("Tipo de atendimento".into(), a.clone()));
            }
            l.dados.insert("sem_tipo".into(), json!(a));
        }
        if !nota.is_empty() {
            l.dados.insert("nota".into(), json!(nota.chars().take(500).collect::<String>()));
            if nota.chars().count() > 500 {
                l.sobra.push(("Observação".into(), nota));
            }
        }
        l.dados.entry("duracao").or_insert(json!(dura));
        l.dados.insert("paciente".into(), json!(quem.1));
        l.dados.insert("profissional_id".into(), json!(prof));
        l.dados.insert("tipo_id".into(), json!(tipo));
        sai.push(Sai {
            n,
            situacao: "nova",
            porque: frase(&avisos),
            dados: com_sobra(&mut l),
            de_quem: Some(quem.0),
            valor: None,
            marca: None,
        });
    }
    guarda_chaves(tx, c, m, novas).await?;
    da_agenda(tx, c, m, criadas).await?;
    choques(tx, c, &mut sai).await?;
    Ok(sai)
}

/// Quem só estava na agenda vira uma lista de pacientes à parte: entra, conta na prova e volta como as outras.
async fn da_agenda(tx: &mut Tx, c: &Clinica, m: &Mudanca, criadas: Vec<(Uuid, Value)>) -> Resposta<()> {
    if criadas.is_empty() {
        return Ok(());
    }
    let ja: Option<(Uuid, i32)> =
        sqlx::query_as("select id, total from importacoes where mudanca_id = $1 and tipo = 'pacientes' and folha = 'agenda' and origem is null")
            .bind(m.id)
            .fetch_optional(&mut **tx)
            .await?;
    let (id, total) = match ja {
        Some(x) => x,
        None => {
            let id = novo_id();
            sqlx::query(
                "insert into importacoes (clinica_id, id, tipo, arquivo, folha, situacao, colunas, total, criada_por, mudanca_id, ordem) \
                 values ($1, $2, 'pacientes', 'Quem só estava na agenda', 'agenda', 'conferida', '[]', 0, $3, $4, $5)",
            )
            .bind(c.id)
            .bind(id)
            .bind(m.quem)
            .bind(m.id)
            .bind(tipos::ordem("pacientes"))
            .execute(&mut **tx)
            .await?;
            (id, 0)
        }
    };
    let k = i32::try_from(criadas.len()).unwrap_or(0);
    let n: Vec<i32> = (total + 1..=total + k).collect();
    let (ids, dados): (Vec<Uuid>, Vec<Value>) = criadas
        .into_iter()
        .map(|(id, d)| {
            let m: Map<String, Value> =
                d.as_object().cloned().unwrap_or_default().into_iter().filter(|x| !x.1.is_null()).collect();
            (id, Value::Object(m))
        })
        .unzip();
    let celulas: Vec<Value> = dados.iter().map(|d| json!([d["nome"]])).collect();
    sqlx::query(
        "insert into importacao_linhas (clinica_id, importacao_id, n, situacao, celulas, dados, de_quem) \
         select $1, $2, x.n, 'nova', x.c, x.d, x.q from unnest($3::int[], $4::jsonb[], $5::jsonb[], $6::uuid[]) x(n, c, d, q)",
    )
    .bind(c.id)
    .bind(id)
    .bind(n)
    .bind(celulas)
    .bind(dados)
    .bind(ids)
    .execute(&mut **tx)
    .await?;
    sqlx::query("update importacoes set total = $2, andou = $2 where id = $1")
        .bind(id)
        .bind(total + k)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Um horário tem no máximo 12 horas: quem começou antes de `h.de` já acabou. O `offset 0` é a regra 10 do banco em
/// `docs/OTIMIZACAO.md`: sem ele, cada linha lê a agenda inteira da clínica, e a grande nunca passa da conferência.
const CHOQUES: &str = "select x.n, h.inicio, h.fim, h.inicio > now() + interval '3 years', o.mesmo, \
         exists (select 1 from bloqueios b where b.fim > h.inicio and b.inicio < h.fim \
                 and (b.profissional_id = (x.d->>'profissional_id')::uuid or (b.profissional_id is null and b.sala_id is null))) \
     from unnest($1::int[], $2::jsonb[], $3::uuid[]) x(n, d, q) \
     cross join lateral (select i as inicio, i + make_interval(mins => (x.d->>'duracao')::int) as fim, i - interval '12 hours' as de \
         from (select ((x.d->>'dia') || ' ' || (x.d->>'hora'))::timestamp at time zone $4 as i) i offset 0) h \
     left join lateral (select c.paciente_id = x.q and c.inicio = h.inicio as mesmo from compromissos c \
         where c.profissional_id = (x.d->>'profissional_id')::uuid and tstzrange(c.inicio, c.fim) && tstzrange(h.inicio, h.fim) \
           and c.inicio > h.de and c.inicio < h.fim \
           and c.situacao not in ('cancelado','faltou') order by 1 desc nulls last limit 1) o on true";

/// O horário já está ocupado, bloqueado ou é o mesmo que já está aqui?
async fn choques(tx: &mut Tx, c: &Clinica, sai: &mut [Sai]) -> Resposta<()> {
    let (mut n, mut d, mut q) = (vec![], vec![], vec![]);
    for s in sai.iter().filter(|s| s.situacao == "nova" && s.dados.get("dia").is_some()) {
        n.push(s.n);
        d.push(s.dados.clone());
        q.push(s.de_quem);
    }
    if n.is_empty() {
        return Ok(());
    }
    type Choque = (i32, time::OffsetDateTime, time::OffsetDateTime, bool, Option<bool>, bool);
    let r: Vec<Choque> =
        sqlx::query_as(CHOQUES).bind(n).bind(d).bind(q).bind(&c.fuso).fetch_all(&mut **tx).await?;
    let r: HashMap<i32, Choque> = r.into_iter().map(|x| (x.0, x)).collect();
    for s in sai {
        let Some((_, inicio, fim, longe, mesmo, bloqueado)) = r.get(&s.n) else { continue };
        let fala = |t: &str| Some(s.porque.as_deref().map_or_else(|| t.to_owned(), |p| format!("{p} {t}")));
        if *mesmo == Some(true) {
            (s.situacao, s.porque) = ("repete", Some("Este horário já está na agenda.".into()));
        } else if *longe {
            (s.situacao, s.porque) = ("erro", Some("Este dia está longe demais. Confira o ano.".into()));
        } else if *bloqueado {
            (s.situacao, s.porque) = ("erro", Some("Este horário está bloqueado na agenda.".into()));
        } else {
            if *mesmo == Some(false) {
                // O sistema antigo tinha dois no mesmo horário. Perder um seria pior do que mostrar os dois.
                s.porque = fala("Entra como encaixe: já há alguém neste horário.");
                s.dados["encaixe"] = json!(true);
            }
            let f = |h: &time::OffsetDateTime| {
                h.format(&time::format_description::well_known::Rfc3339).unwrap_or_default()
            };
            s.dados["inicio"] = json!(f(inicio));
            s.dados["fim"] = json!(f(fim));
        }
    }
    Ok(())
}

/// Com a lista inteira conferida: o que se repete dentro dela mesma e o que já está aqui.
pub async fn fecha(tx: &mut Tx, p: &Parte) -> Resposta<()> {
    // Só mexe nas linhas desta lista, que mais ninguém usa. Uma lista de 200 mil passa dos cinco segundos comuns.
    // As linhas acabaram de entrar e o banco ainda acha que são poucas: sem a segunda ordem, compara cada uma com todas.
    sqlx::raw_sql("set local statement_timeout = '120s'; set local enable_nestloop = off")
        .execute(&mut **tx)
        .await?;
    if matches!(p.tipo.as_str(), "evolucoes" | "anotacoes" | "remedios" | "agenda") {
        sqlx::query(
            "update importacao_linhas l set situacao = 'repete', porque = 'Igual à linha ' || x.primeira || ' da mesma lista.' \
             from (select n, first_value(n) over (partition by de_quem, marca order by n) as primeira from importacao_linhas \
                   where importacao_id = $1 and situacao = 'nova' and marca is not null) x \
             where l.importacao_id = $1 and l.n = x.n and x.n <> x.primeira",
        )
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
    }
    if p.tipo == "procedimentos" {
        sqlx::query(
            "update importacao_linhas l set situacao = 'repete', porque = 'Repete a linha ' || x.primeira || '.' \
             from (select n, first_value(n) over (partition by sem_acento(dados->>'nome') order by n) as primeira from importacao_linhas \
                   where importacao_id = $1 and situacao = 'nova') x \
             where l.importacao_id = $1 and l.n = x.n and x.n <> x.primeira",
        )
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
    }
    if p.tipo == "financeiro" {
        // Duas consultas do mesmo preço no mesmo dia são duas: a ordem entre as iguais entra na marca. No arquivo de
        // amanhã a segunda continua sendo a segunda.
        sqlx::query(
            "update importacao_linhas l set marca = md5(l.marca::text || '#' || x.vez)::uuid \
             from (select n, row_number() over (partition by marca order by n) as vez from importacao_linhas \
                   where importacao_id = $1 and situacao = 'nova' and marca is not null) x \
             where l.importacao_id = $1 and l.n = x.n",
        )
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "update importacao_linhas l set \
                 situacao = case when x.situacao = 'previsto' and l.dados->'partes'->0->>'situacao' = 'confirmado' \
                                  and jsonb_array_length(l.dados->'partes') = 1 then 'completa' else 'repete' end, \
                 porque = case when x.situacao = 'previsto' and l.dados->'partes'->0->>'situacao' = 'confirmado' \
                                and jsonb_array_length(l.dados->'partes') = 1 then 'A conta já estava aqui em aberto, e o arquivo diz que foi paga.' \
                               else 'Esta conta já está aqui.' end, \
                 alvo_id = x.id \
             from (select distinct on (a.marca_trazida) a.marca_trazida, a.id, a.situacao from importacao_linhas i \
                   join lancamentos a on a.clinica_id = i.clinica_id and a.marca_trazida = i.marca where i.importacao_id = $1 \
                   order by a.marca_trazida, a.situacao = 'previsto' desc) x \
             where l.importacao_id = $1 and l.situacao = 'nova' and x.marca_trazida = l.marca",
        )
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
    }
    // Os nomes do sistema antigo que ninguém reconheceu, com quantas linhas esperam por eles.
    let nomes: Value = sqlx::query_scalar(
        "select jsonb_build_object( \
             'sem_profissional', (select jsonb_object_agg(k, n) from (select dados->>'sem_profissional' k, count(*) n from importacao_linhas \
                 where importacao_id = $1 and dados->>'sem_profissional' <> '' group by 1 order by 2 desc limit 60) x), \
             'sem_tipo', (select jsonb_object_agg(k, n) from (select dados->>'sem_tipo' k, count(*) n from importacao_linhas \
                 where importacao_id = $1 and dados ? 'sem_tipo' group by 1 order by 2 desc limit 60) x))",
    )
    .bind(p.id)
    .fetch_one(&mut **tx)
    .await?;
    let contas = contas(tx, p.id).await?;
    sqlx::query(
        "update importacoes set prova = prova || $2 || jsonb_build_object('contas', $3::jsonb) where id = $1",
    )
    .bind(p.id)
    .bind(if p.tipo == "agenda" { nomes } else { json!({}) })
    .bind(contas)
    .execute(&mut **tx)
    .await?;
    if p.tipo == "agenda" {
        // Quem só estava na agenda não passa por aqui sozinho: a lista nasceu desta.
        sqlx::query(
            "update importacoes i set prova = i.prova || jsonb_build_object('contas', jsonb_build_object('nova', i.total, 'com_aviso', 0)) \
             from importacoes a where a.id = $1 and i.mudanca_id = a.mudanca_id and i.origem is null and i.folha = 'agenda' \
               and i.tipo = 'pacientes' and i.situacao = 'conferida'",
        )
        .bind(p.id)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::raw_sql("set local statement_timeout = '5s'; set local enable_nestloop = on")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Serve à tela: as colunas de agora, sem ler as linhas de novo.
pub fn faltam(tipo: &str, colunas: &[Achada]) -> Vec<&'static str> {
    // A lista que a Silvea montou com a agenda não veio de arquivo: não tem coluna para faltar.
    if colunas.is_empty() {
        return vec![];
    }
    tipos::campos(tipo)
        .into_iter()
        .filter(|c| {
            tipos::obrigatorio(tipo, c) && !colunas.iter().any(|a| a.campo.as_deref() == Some(c.campo.id))
        })
        .map(|c| c.campo.nome)
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// A hora tem de entrar na busca do índice. Se virar filtro, cada linha do arquivo lê a agenda inteira.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn o_choque_procura_pela_hora(dono: sqlx::PgPool) {
        let mut tx = dono.begin().await.unwrap();
        sqlx::raw_sql(
            "set local role silvea_app; set local enable_seqscan = off; set local enable_bitmapscan = off",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let plano: Vec<String> =
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("explain (costs off) {CHOQUES}")))
                .bind(vec![1])
                .bind(vec![json!({})])
                .bind(vec![novo_id()])
                .bind("America/Sao_Paulo")
                .fetch_all(&mut *tx)
                .await
                .unwrap();
        let busca =
            |l: &String| l.contains("Index Cond") && l.contains("inicio > ") && l.contains("inicio < ");
        assert!(plano.iter().any(busca), "{}", plano.join("\n"));
    }
}
