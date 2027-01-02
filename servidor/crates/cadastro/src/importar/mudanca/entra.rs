//! A leva que entra. Cada linha termina dizendo o que foi feito dela: entrou, completou uma ficha, já estava, ou por que não
//! entrou.

use std::collections::{HashMap, HashSet};

use nucleo::{Erro, Resposta, banco::Tx, clinica::Clinica, novo_id};
use serde_json::{Map, Value, json};
use sqlx::{Connection as _, PgConnection};
use time::PrimitiveDateTime;
use uuid::Uuid;

use super::{
    super::entende::{campos, limpo, numeros},
    anda::{Mudanca, Parte},
    confere::LOTE_LETRAS,
    linha::{Escrito, Lista, anotacoes_da_ficha, limpa_codigo},
};

/// Cada paciente que entra também entra na busca, palavra por palavra: lote menor, transação curta.
const LOTE: i64 = 250;
const LOTE_TEXTO: i64 = 500;
/// Marcar passa pela fila da agenda, a mesma do balcão: lote menor para ninguém esperar.
const LOTE_AGENDA: i64 = 100;

#[derive(Clone, sqlx::FromRow)]
struct Linha {
    n: i32,
    situacao: String,
    porque: Option<String>,
    dados: Option<Value>,
    de_quem: Option<Uuid>,
    marca: Option<Uuid>,
    alvo_id: Option<Uuid>,
    #[sqlx(json(nullable))]
    celulas: Option<Vec<String>>,
}
impl Linha {
    fn dado(&self, c: &str) -> Option<&Value> {
        self.dados.as_ref()?.get(c)
    }
    fn passou(&self) -> bool {
        self.dado("passou").is_some()
    }
}

struct Fim {
    n: i32,
    situacao: &'static str,
    porque: Option<String>,
    alvo: Option<Uuid>,
    /// O que a volta precisa saber.
    dados: Option<Value>,
}
fn fim(n: i32, situacao: &'static str, porque: Option<String>, alvo: Option<Uuid>) -> Fim {
    Fim { n, situacao, porque, alvo, dados: None }
}

struct Leva<'a> {
    c: &'a Clinica,
    m: &'a Mudanca,
    p: &'a Parte,
}

pub async fn lote(tx: &mut Tx, c: &Clinica, m: &Mudanca, p: &Parte) -> Resposta<i64> {
    let l: Vec<Linha> = sqlx::query_as(
        "select n, situacao, porque, dados, de_quem, marca, alvo_id, celulas from ( \
             select x.*, sum(octet_length(coalesce(dados::text, '')) + octet_length(coalesce(celulas::text, ''))) \
                 over (order by n rows between unbounded preceding and 1 preceding) as antes \
             from (select n, situacao, porque, dados, de_quem, marca, alvo_id, case when $4 then celulas end as celulas from importacao_linhas \
                   where importacao_id = $1 and situacao in ('nova','completa') and n > $2 order by n limit $3) x) y \
         where coalesce(antes, 0) < $5 order by n",
    )
    .bind(p.id)
    .bind(p.passou)
    .bind(match p.tipo.as_str() {
        "evolucoes" | "anotacoes" => LOTE_TEXTO,
        "agenda" => LOTE_AGENDA,
        _ => LOTE,
    })
    .bind(matches!(p.tipo.as_str(), "evolucoes" | "anotacoes" | "remedios" | "agenda"))
    .bind(LOTE_LETRAS)
    .fetch_all(&mut **tx)
    .await?;
    let Some(ultima) = l.last().map(|l| l.n) else { return Ok(0) };
    let quantas = l.len() as i64;
    let leva = Leva { c, m, p };
    let escritos = leva.escritos(&l).await?;
    let mut ponto = tx.begin().await?;
    match leva.grava(&mut ponto, &l, &escritos, false).await {
        Ok(f) => {
            marca(&mut ponto, p.id, f).await?;
            ponto.commit().await?;
        }
        Err(e) if do_banco(&e).is_some() => {
            ponto.rollback().await?;
            // Uma linha derrubou a leva: vai uma por uma, e só ela fica.
            for l in &l {
                let l = std::slice::from_ref(l);
                leva.uma(tx, l, &escritos).await?;
            }
        }
        Err(e) => return Err(e),
    }
    sqlx::query("update importacoes set passou = $2 where id = $1")
        .bind(p.id)
        .bind(ultima)
        .execute(&mut **tx)
        .await?;
    Ok(quantas)
}

/// O que veio na planilha do primeiro dia além dos campos da ficha, pelo mesmo caminho do arquivo do outro sistema: a
/// alergia entra para conferir, e o remédio em uso vira anotação.
pub async fn junto_da_ficha(
    tx: &mut PgConnection,
    c: &Clinica,
    de: (Uuid, Uuid),
    l: &[(i32, Uuid, &Value)],
) -> Resposta<()> {
    let (m, p) = da_planilha(de);
    Leva { c, m: &m, p: &p }.junto(tx, l).await?;
    Ok(())
}

/// As linhas da planilha que são de quem já tem ficha: cada uma só dá à ficha o que ela não tinha.
pub async fn completa_fichas(
    tx: &mut PgConnection,
    c: &Clinica,
    de: (Uuid, Uuid),
    l: Vec<(i32, Uuid, Option<String>, Value)>,
) -> Resposta<()> {
    let (m, p) = da_planilha(de);
    let l: Vec<Linha> = l
        .into_iter()
        .map(|(n, quem, porque, dados)| Linha {
            n,
            situacao: "completa".into(),
            porque,
            dados: Some(dados),
            de_quem: Some(quem),
            marca: None,
            alvo_id: None,
            celulas: None,
        })
        .collect();
    let f = Leva { c, m: &m, p: &p }.fichas(tx, &l).await?;
    marca(tx, p.id, f).await
}

fn da_planilha((importacao, quem): (Uuid, Uuid)) -> (Mudanca, Parte) {
    let m = Mudanca {
        id: importacao,
        fonte: "Planilha".into(),
        situacao: String::new(),
        nomes: Value::Null,
        quem,
    };
    let p = Parte {
        id: importacao,
        tipo: "pacientes".into(),
        arquivo: String::new(),
        situacao: String::new(),
        colunas: vec![],
        passou: 0,
        total: 0,
    };
    (m, p)
}

/// O que a linha diz diferente da ficha, e a ficha não troca: vai escrito, com o nome do campo.
fn difere(dados: &Value, era: &Value, entrou: &Value) -> Vec<(String, String)> {
    let texto = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let igual = |a: &str, b: &str| {
        let so = |t: &str| limpo(t).replace(' ', "");
        so(a) == so(b)
    };
    campos("pacientes")
        .iter()
        // O nome escrito de outro jeito também fica: "Rosângela P. Melo".
        .filter(|c| !matches!(c.campo.id, "codigo" | "sobrenome" | "alergias" | "remedios"))
        .filter_map(|c| {
            let id = c.campo.id;
            let v = dados.get(id).filter(|v| !v.is_null()).map(texto)?;
            (entrou.get(id).is_none() && !igual(&v, &texto(era.get(id).unwrap_or(&Value::Null))))
                .then(|| (c.campo.nome.to_owned(), v))
        })
        .collect()
}

/// A regra do banco que não aceitou a linha. Banco fora do ar não é culpa da linha: tenta de novo depois.
fn do_banco(e: &Erro) -> Option<String> {
    let Erro::Banco(sqlx::Error::Database(d)) = e else { return None };
    let do_dado = d.code().is_some_and(|c| c.starts_with("23") || c.starts_with("22") || c.starts_with("P0"));
    do_dado.then(|| d.constraint().unwrap_or("").to_owned())
}

async fn marca(tx: &mut PgConnection, parte: Uuid, l: Vec<Fim>) -> Resposta<()> {
    let mut v = (vec![], vec![], vec![], vec![], vec![]);
    for f in l {
        v.0.push(f.n);
        v.1.push(f.situacao);
        v.2.push(f.porque);
        v.3.push(f.alvo);
        v.4.push(f.dados);
    }
    // O que entrou não fica copiado. O que ficou de fora fica, para a pessoa ler, e também o que não coube no lançamento de
    // quem não tem ficha: não há outro lugar para ele.
    sqlx::query(
        "update importacao_linhas l set situacao = x.situacao, porque = x.porque, alvo_id = x.alvo, \
             celulas = case when x.situacao = 'erro' or (l.de_quem is null and l.dados ? 'sobra') then l.celulas end, \
             dados = case when x.situacao = 'erro' then jsonb_build_object('paciente', coalesce(l.dados->'paciente', l.dados->'nome')) else x.dados end \
         from unnest($2::int[], $3::text[], $4::text[], $5::uuid[], $6::jsonb[]) x(n, situacao, porque, alvo, dados) \
         where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(parte)
    .bind(v.0)
    .bind(v.1)
    .bind(v.2)
    .bind(v.3)
    .bind(v.4)
    .execute(tx)
    .await?;
    Ok(())
}

impl Leva<'_> {
    /// O texto sai de novo da linha original, igual ao que foi conferido.
    async fn escritos(&self, l: &[Linha]) -> Resposta<HashMap<i32, Escrito>> {
        let quais: Vec<(i32, Vec<String>)> = l
            .iter()
            .filter(|l| self.p.tipo != "agenda" || l.passou())
            .filter_map(|l| Some((l.n, l.celulas.clone()?)))
            .collect();
        if quais.is_empty() {
            return Ok(HashMap::new());
        }
        let (tipo, colunas, nome) = (self.p.tipo.clone(), self.p.colunas.clone(), self.p.arquivo.clone());
        tokio::task::spawn_blocking(move || {
            let lista = Lista::nova(&tipo, colunas, &nome);
            quais
                .into_iter()
                .filter_map(|(n, c)| Some((n, lista.le(&c, PrimitiveDateTime::MAX).escrito?)))
                .collect()
        })
        .await
        .map_err(|e| Erro::Interno(e.to_string()))
    }

    async fn uma(&self, tx: &mut Tx, l: &[Linha], escritos: &HashMap<i32, Escrito>) -> Resposta<()> {
        let mut encaixe = false;
        loop {
            let mut ponto = tx.begin().await?;
            let r = match self.grava(&mut ponto, l, escritos, encaixe).await {
                Ok(f) => marca(&mut ponto, self.p.id, f).await,
                Err(e) => Err(e),
            };
            let Err(e) = r else {
                ponto.commit().await?;
                return Ok(());
            };
            ponto.rollback().await?;
            let Some(regra) = do_banco(&e) else { return Err(e) };
            if regra.starts_with("sem_choque") && !encaixe {
                // Alguém marcou neste horário enquanto a mudança entrava. Mostrar os dois é melhor do que perder um.
                encaixe = true;
                continue;
            }
            let porque = match regra.as_str() {
                "bloqueado" => "Este horário está bloqueado na agenda.",
                "paciente_faleceu" => "A ficha desta pessoa diz que ela faleceu.",
                "caixa_fechado" | "mes_fechado" => {
                    "O mês deste pagamento já foi fechado no caixa. Reabra o mês e traga a linha de novo."
                }
                "paciente_cpf" => "Este CPF já está em outra ficha.",
                _ => "O sistema não aceitou esta linha. Cadastre pela tela.",
            };
            return marca(
                tx,
                self.p.id,
                l.iter().map(|l| fim(l.n, "erro", Some(porque.into()), None)).collect(),
            )
            .await;
        }
    }

    async fn grava(
        &self,
        tx: &mut PgConnection,
        l: &[Linha],
        escritos: &HashMap<i32, Escrito>,
        encaixe: bool,
    ) -> Resposta<Vec<Fim>> {
        match self.p.tipo.as_str() {
            "pacientes" | "complemento" => self.fichas(tx, l).await,
            "procedimentos" => self.procedimentos(tx, l).await,
            "alergias" => self.alergias(tx, l).await,
            "evolucoes" | "anotacoes" | "remedios" => {
                let e: Vec<(i32, Uuid, &Escrito)> =
                    l.iter().filter_map(|l| Some((l.n, l.de_quem?, escritos.get(&l.n)?))).collect();
                let foram = self.trazidos(tx, &e, true).await?;
                Ok(l.iter().map(|l| fim_do_trazido(l, &foram)).collect())
            }
            "agenda" => self.agenda(tx, l, escritos, encaixe).await,
            "financeiro" => self.dinheiro(tx, l).await,
            _ => Ok(l.iter().map(|l| fim(l.n, "repete", l.porque.clone(), None)).collect()),
        }
    }

    /// Guarda os textos e diz com que id cada linha ficou. Linha que não volta é de quem não tem ficha.
    async fn trazidos(
        &self,
        tx: &mut PgConnection,
        l: &[(i32, Uuid, &Escrito)],
        sempre: bool,
    ) -> Resposta<HashMap<i32, Uuid>> {
        if l.is_empty() {
            return Ok(HashMap::new());
        }
        let mut v = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        for (n, quem, e) in l {
            v.0.push(*n);
            v.1.push(novo_id());
            v.2.push(*quem);
            v.3.push(e.tipo);
            v.4.push(e.quando);
            v.5.push(e.quando_texto.as_deref());
            v.6.push(e.autor.as_deref());
            v.7.push(e.titulo.as_deref());
            v.8.push(e.texto.as_str());
            v.9.push(e.marca());
        }
        let r: Vec<(i32, Uuid)> = sqlx::query_as(
            "insert into trazidos (clinica_id, id, paciente_id, tipo, quando, quando_texto, autor, titulo, texto, fonte, marca, importacao_id, linha) \
             select $1, x.id, coalesce(p.junto_de, p.id), x.tipo, coalesce(x.quando at time zone $2, now()), x.qt, x.autor, x.titulo, x.texto, $3, x.marca, $4, x.n \
             from unnest($5::int[], $6::uuid[], $7::uuid[], $8::text[], $9::timestamp[], $10::text[], $11::text[], $12::text[], $13::text[], $14::uuid[]) \
               x(n, id, quem, tipo, quando, qt, autor, titulo, texto, marca) \
             join pacientes p on p.id = x.quem \
             where $15 or not exists (select 1 from trazidos t where t.marca = x.marca and t.paciente_id = coalesce(p.junto_de, p.id)) \
             returning linha, id",
        )
        .bind(self.c.id)
        .bind(&self.c.fuso)
        .bind(&self.m.fonte)
        .bind(self.p.id)
        .bind(v.0)
        .bind(v.1)
        .bind(v.2)
        .bind(v.3)
        .bind(v.4)
        .bind(v.5)
        .bind(v.6)
        .bind(v.7)
        .bind(v.8)
        .bind(v.9)
        .bind(sempre)
        .fetch_all(tx)
        .await?;
        Ok(r.into_iter().collect())
    }

    /// O que veio na linha além dos campos: o código antigo, a alergia, o remédio em uso e a sobra. Devolve em que linhas
    /// algo novo entrou.
    async fn junto(&self, tx: &mut PgConnection, l: &[(i32, Uuid, &Value)]) -> Resposta<HashSet<i32>> {
        let mut novas = HashSet::new();
        let mut a_mais = self.nao_esta_na_ficha(tx, l).await?;
        let (mut cn, mut cq, mut cc) = (vec![], vec![], vec![]);
        for (n, quem, d) in l {
            if let Some(c) = d.get("codigo").and_then(Value::as_str) {
                cn.push(*n);
                cq.push(*quem);
                cc.push(c.to_owned());
            }
        }
        if !cn.is_empty() {
            let ids: Vec<Uuid> = cn.iter().map(|_| novo_id()).collect();
            // Código não conta como novidade da ficha: ele é o fio, não o que veio.
            sqlx::query(
                "insert into paciente_codigos (clinica_id, id, paciente_id, fonte, codigo, importacao_id, linha) \
                 select $1, x.id, x.q, $2, x.c, $3, x.n from unnest($4::int[], $5::uuid[], $6::uuid[], $7::text[]) x(n, id, q, c) on conflict do nothing",
            )
            .bind(self.c.id)
            .bind(&self.m.fonte)
            .bind(self.p.id)
            .bind(&cn)
            .bind(ids)
            .bind(&cq)
            .bind(&cc)
            .execute(&mut *tx)
            .await?;
            // O número que já é de outra pessoa, de outra planilha ou de outra linha, fica escrito na ficha desta.
            let de_outra: Vec<(i32, String)> = sqlx::query_as(
                "select x.n, x.c from unnest($1::int[], $2::uuid[], $3::text[]) x(n, q, c) join pacientes p on p.id = x.q \
                 where not exists (select 1 from paciente_codigos k where k.fonte = $4 and k.codigo = x.c and k.paciente_id in (x.q, p.junto_de))",
            )
            .bind(&cn)
            .bind(&cq)
            .bind(&cc)
            .bind(&self.m.fonte)
            .fetch_all(&mut *tx)
            .await?;
            for (n, c) in de_outra {
                a_mais.entry(n).or_default().push(("Código".into(), c));
            }
        }
        novas.extend(self.poe_alergias(tx, l).await?.into_keys());
        let mut textos: Vec<(i32, Uuid, Escrito)> = vec![];
        for (n, quem, d) in l {
            if let Some(r) = d.get("remedios").and_then(Value::as_str) {
                textos.push((
                    *n,
                    *quem,
                    solto("remedio", "Remédios em uso no cadastro antigo", r.to_owned()),
                ));
            }
            let pares = |k: &str| -> Vec<(String, String)> {
                d.get(k).and_then(|s| serde_json::from_value(s.clone()).ok()).unwrap_or_default()
            };
            let mut sobra = pares("sobra");
            if let Some(mais) = a_mais.remove(n) {
                if sobra.is_empty() && d.get("dia").is_some() {
                    let t = |c: &str| d.get(c).and_then(Value::as_str).unwrap_or("").to_owned();
                    sobra.push((
                        "Escrito no horário de".into(),
                        format!("{} {}", t("dia"), t("hora")).trim().to_owned(),
                    ));
                }
                sobra.extend(mais);
            }
            if sobra.is_empty() && d.get("abertas").is_none() && d.get("saude").is_none() {
                continue;
            }
            let junta = || sobra.iter().map(|(c, v)| format!("{c}: {v}")).collect::<Vec<_>>().join("\n");
            match self.p.tipo.as_str() {
                "agenda" => {
                    textos.push((*n, *quem, solto("anotacao", "Da agenda do sistema antigo", junta())))
                }
                "financeiro" => {
                    textos.push((*n, *quem, solto("anotacao", "Do financeiro do sistema antigo", junta())))
                }
                "alergias" => {
                    textos.push((*n, *quem, solto("anotacao", "Alergias no sistema antigo", junta())))
                }
                _ => textos.extend(
                    anotacoes_da_ficha(&sobra, &pares("abertas"), &pares("saude"))
                        .into_iter()
                        .map(|e| (*n, *quem, e)),
                ),
            }
        }
        let t: Vec<(i32, Uuid, &Escrito)> = textos.iter().map(|(n, q, e)| (*n, *q, e)).collect();
        novas.extend(self.trazidos(tx, &t, false).await?.into_keys());
        Ok(novas)
    }

    /// O telefone, o CPF e o nome que vieram num horário e que a ficha não tem: ficam escritos nela.
    async fn nao_esta_na_ficha(
        &self,
        tx: &mut PgConnection,
        l: &[(i32, Uuid, &Value)],
    ) -> Resposta<HashMap<i32, Vec<(String, String)>>> {
        type Ditos = Vec<(String, String, String)>;
        let l: Vec<(i32, Uuid, Ditos)> = l
            .iter()
            .filter_map(|(n, q, d)| Some((*n, *q, serde_json::from_value(d.get("confere")?.clone()).ok()?)))
            .collect();
        if l.is_empty() {
            return Ok(HashMap::new());
        }
        let tem: HashMap<Uuid, (String, String, String, Vec<String>)> = sqlx::query_as::<_, (Uuid, String, String, String, Vec<String>)>(
            "select q.id, p.nome, coalesce(p.cpf, ''), concat_ws(' ', p.telefone, f.responsavel_telefone, f.emergencia_telefone), \
               array(select k.codigo from paciente_codigos k where k.paciente_id = p.id) \
             from pacientes q join pacientes p on p.id = coalesce(q.junto_de, q.id) left join pacientes_ficha f on f.paciente_id = p.id where q.id = any($1)",
        )
        .bind(l.iter().map(|x| x.1).collect::<Vec<_>>())
        .fetch_all(tx)
        .await?
        .into_iter()
        .map(|(id, nome, cpf, fones, c)| (id, (nome, cpf, fones, c)))
        .collect();
        let mut sai: HashMap<i32, Vec<(String, String)>> = HashMap::new();
        for (n, q, ditos) in l {
            let Some((nome, cpf, fones, codigos)) = tem.get(&q) else { continue };
            for (id, coluna, v) in ditos {
                let so = numeros(&v);
                let fim = &so[so.len().saturating_sub(8)..];
                let esta = match id.as_str() {
                    "telefone" => {
                        so.len() >= 8 && numeros(fones).contains(fim) && !v.chars().any(char::is_alphabetic)
                    }
                    "cpf" => {
                        !so.is_empty() && numeros(cpf).trim_start_matches('0') == so.trim_start_matches('0')
                    }
                    "paciente" => limpo(nome) == limpo(&v),
                    _ => codigos.contains(&limpa_codigo(&v)),
                };
                if !esta {
                    sai.entry(n).or_default().push((coluna, v));
                }
            }
        }
        Ok(sai)
    }

    async fn poe_alergias(
        &self,
        tx: &mut PgConnection,
        l: &[(i32, Uuid, &Value)],
    ) -> Resposta<HashMap<i32, Uuid>> {
        let mut v = (vec![], vec![], vec![], vec![], vec![], vec![]);
        for (n, quem, d) in l {
            for a in
                d.get("alergias").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str)
            {
                v.0.push(*n);
                v.1.push(novo_id());
                v.2.push(*quem);
                v.3.push(a.to_owned());
                v.4.push(d.get("reacao").and_then(Value::as_str).map(str::to_owned));
                v.5.push(d.get("gravidade").and_then(Value::as_str).unwrap_or("desconhecida").to_owned());
            }
            // O que pode ser alergia entra para conferir como as outras, e diz de onde saiu.
            for t in d.get("talvez").and_then(Value::as_array).into_iter().flatten() {
                let Some(a) = t.get("substancia").and_then(Value::as_str) else { continue };
                v.0.push(*n);
                v.1.push(novo_id());
                v.2.push(*quem);
                v.3.push(a.to_owned());
                v.4.push(t.get("reacao").and_then(Value::as_str).map(str::to_owned));
                v.5.push("desconhecida".to_owned());
            }
        }
        if v.0.is_empty() {
            return Ok(HashMap::new());
        }
        let r: Vec<(i32, Uuid)> = sqlx::query_as(
            "insert into alergias (clinica_id, id, paciente_id, substancia, reacao, gravidade, registrada_por, trazida_de, trazida_linha) \
             select $1, x.id, coalesce(p.junto_de, p.id), x.a, x.r, x.g, $2, $3, x.n \
             from unnest($4::int[], $5::uuid[], $6::uuid[], $7::text[], $8::text[], $9::text[]) x(n, id, q, a, r, g) \
             join pacientes p on p.id = x.q on conflict do nothing returning trazida_linha, id",
        )
        .bind(self.c.id)
        .bind(self.m.quem)
        .bind(self.p.id)
        .bind(v.0)
        .bind(v.1)
        .bind(v.2)
        .bind(v.3)
        .bind(v.4)
        .bind(v.5)
        .fetch_all(tx)
        .await?;
        Ok(r.into_iter().collect())
    }

    async fn fichas(&self, tx: &mut PgConnection, l: &[Linha]) -> Resposta<Vec<Fim>> {
        let mut sai = vec![];
        let vazio = Value::Object(Map::new());
        let par = |l: &Linha| Some((l.n, l.de_quem?, l.dados.clone().unwrap_or_else(|| vazio.clone())));
        let novas: Vec<_> = l.iter().filter(|l| l.situacao == "nova").filter_map(par).collect();
        let velhas: Vec<_> = l.iter().filter(|l| l.situacao == "completa").filter_map(par).collect();
        let porque: HashMap<i32, Option<String>> = l.iter().map(|l| (l.n, l.porque.clone())).collect();
        let porque = |n: i32| porque.get(&n).cloned().flatten();
        if !novas.is_empty() {
            let foram: Vec<Uuid> = sqlx::query_scalar(ENTRA_PACIENTES)
                .bind(self.c.id)
                .bind(novas.iter().map(|x| x.1).collect::<Vec<_>>())
                .bind(novas.iter().map(|x| &x.2).collect::<Vec<_>>())
                .fetch_all(&mut *tx)
                .await?;
            let foram: HashSet<Uuid> = foram.into_iter().collect();
            let (dentro, fora): (Vec<_>, Vec<_>) = novas.iter().partition(|x| foram.contains(&x.1));
            self.junto(tx, &dentro.iter().map(|x| (x.0, x.1, &x.2)).collect::<Vec<_>>()).await?;
            sai.extend(dentro.iter().map(|x| fim(x.0, "entrou", porque(x.0), Some(x.1))));
            sai.extend(fora.iter().map(|x| {
                fim(x.0, "erro", Some("Este CPF entrou em outra ficha enquanto isso.".into()), None)
            }));
        }
        if !velhas.is_empty() {
            let era: HashMap<Uuid, Value> = sqlx::query_as(
                "select p.id, to_jsonb(p) || coalesce(to_jsonb(f), '{}') from pacientes q join pacientes p on p.id = coalesce(q.junto_de, q.id) \
                 left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.id where q.id = any($1)",
            )
            .bind(velhas.iter().map(|x| x.1).collect::<Vec<_>>())
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();
            // Uma pessoa pode aparecer duas vezes na mesma leva: a primeira linha preenche antes.
            let r: Vec<(i32, Uuid, Option<Value>)> = sqlx::query_as(
                "select x.n, coalesce(p.junto_de, p.id), completa_trazido(coalesce(p.junto_de, p.id), x.d) \
                 from (select * from unnest($1::int[], $2::uuid[], $3::jsonb[]) x(n, q, d) order by n) x join pacientes p on p.id = x.q",
            )
            .bind(velhas.iter().map(|x| x.0).collect::<Vec<_>>())
            .bind(velhas.iter().map(|x| x.1).collect::<Vec<_>>())
            .bind(velhas.iter().map(|x| &x.2).collect::<Vec<_>>())
            .fetch_all(&mut *tx)
            .await?;
            let r: HashMap<i32, (Uuid, Value)> =
                r.into_iter().filter_map(|(n, q, d)| Some((n, (q, d?)))).collect();
            let velhas: Vec<(i32, Uuid, Value)> = velhas
                .into_iter()
                .map(|(n, q, mut d)| {
                    let mais = r.get(&n).map_or_else(Vec::new, |(quem, entrou)| {
                        difere(&d, era.get(quem).unwrap_or(&Value::Null), entrou)
                    });
                    if !mais.is_empty() {
                        let mut sobra: Vec<(String, String)> = d
                            .get("sobra")
                            .and_then(|s| serde_json::from_value(s.clone()).ok())
                            .unwrap_or_default();
                        sobra.extend(mais);
                        d["sobra"] = json!(sobra);
                    }
                    (n, q, d)
                })
                .collect();
            let com: Vec<(i32, Uuid, &Value)> =
                velhas.iter().filter_map(|x| Some((x.0, r.get(&x.0)?.0, &x.2))).collect();
            let novidade = self.junto(tx, &com).await?;
            for (n, _, _) in &velhas {
                sai.push(match r.get(n) {
                    None => fim(*n, "erro", Some(SEM_FICHA.into()), None),
                    Some((quem, d))
                        if d.as_object().is_some_and(|d| !d.is_empty()) || novidade.contains(n) =>
                    {
                        Fim { dados: Some(d.clone()), ..fim(*n, "completou", porque(*n), Some(*quem)) }
                    }
                    Some((quem, _)) => {
                        fim(*n, "repete", Some("Já está na ficha, sem nada novo.".into()), Some(*quem))
                    }
                });
            }
        }
        Ok(sai)
    }

    async fn procedimentos(&self, tx: &mut PgConnection, l: &[Linha]) -> Resposta<Vec<Fim>> {
        let ids: Vec<Uuid> = l.iter().map(|_| novo_id()).collect();
        let foram: Vec<Uuid> = sqlx::query_scalar(
            "insert into procedimentos (clinica_id, id, nome, preco) select $1, x.id, x.d->>'nome', (x.d->>'preco')::bigint \
             from unnest($2::uuid[], $3::jsonb[]) x(id, d) on conflict do nothing returning id",
        )
        .bind(self.c.id)
        .bind(&ids)
        .bind(l.iter().map(|l| l.dados.clone()).collect::<Vec<_>>())
        .fetch_all(tx)
        .await?;
        Ok(l.iter()
            .zip(ids)
            .map(|(l, id)| {
                if foram.contains(&id) {
                    fim(l.n, "entrou", l.porque.clone(), Some(id))
                } else {
                    fim(l.n, "repete", Some("Este procedimento já está na tabela.".into()), None)
                }
            })
            .collect())
    }

    async fn alergias(&self, tx: &mut PgConnection, l: &[Linha]) -> Resposta<Vec<Fim>> {
        let com: Vec<(i32, Uuid, &Value)> =
            l.iter().filter_map(|l| Some((l.n, l.de_quem?, l.dados.as_ref()?))).collect();
        let com_ficha = self.com_ficha(tx, &com.iter().map(|c| c.1).collect::<Vec<_>>()).await?;
        let foram = self.junto(tx, &com).await?;
        Ok(l.iter()
            .map(|l| {
                if foram.contains(&l.n) {
                    fim(l.n, "entrou", l.porque.clone(), None)
                } else if l.de_quem.is_some_and(|q| com_ficha.contains(&q)) {
                    fim(l.n, "repete", Some("Esta alergia já está na ficha.".into()), None)
                } else {
                    fim(l.n, "erro", Some(SEM_FICHA.into()), None)
                }
            })
            .collect())
    }

    async fn com_ficha(&self, tx: &mut PgConnection, l: &[Uuid]) -> Resposta<HashSet<Uuid>> {
        let l: Vec<Uuid> =
            sqlx::query_scalar("select id from pacientes where id = any($1)").bind(l).fetch_all(tx).await?;
        Ok(l.into_iter().collect())
    }

    async fn agenda(
        &self,
        tx: &mut PgConnection,
        l: &[Linha],
        escritos: &HashMap<i32, Escrito>,
        encaixe: bool,
    ) -> Resposta<Vec<Fim>> {
        let (passados, vem): (Vec<&Linha>, Vec<&Linha>) = l.iter().partition(|l| l.passou());
        let e: Vec<(i32, Uuid, &Escrito)> =
            passados.iter().filter_map(|l| Some((l.n, l.de_quem?, escritos.get(&l.n)?))).collect();
        let foram = self.trazidos(tx, &e, true).await?;
        let mut sai: Vec<Fim> = passados.iter().map(|l| fim_do_trazido(l, &foram)).collect();
        if vem.is_empty() {
            return Ok(sai);
        }
        let com: Vec<(i32, Uuid, &Value)> =
            vem.iter().filter_map(|l| Some((l.n, l.de_quem?, l.dados.as_ref()?))).collect();
        self.junto(
            tx,
            &com.iter()
                .filter(|c| c.2.get("sobra").is_some() || c.2.get("confere").is_some())
                .copied()
                .collect::<Vec<_>>(),
        )
        .await?;
        let ids: Vec<Uuid> = vem.iter().map(|_| novo_id()).collect();
        // Horário trazido de outro sistema já foi combinado com a pessoa: marcar aqui não vira e-mail.
        sqlx::query("select set_config('app.sem_aviso', 'sim', true)").execute(&mut *tx).await?;
        let foram: Vec<Uuid> = sqlx::query_scalar(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, nota, encaixe, criado_por) \
             select $1, x.id, coalesce(p.junto_de, p.id), d.id, d.sala_id, r.tipo_id, r.inicio, r.fim, r.nota, $5 or coalesce(r.encaixe, false), $6 \
             from unnest($2::uuid[], $3::uuid[], $4::jsonb[]) x(id, q, d) cross join lateral jsonb_populate_record(null::compromissos, x.d) r \
             join pacientes p on p.id = x.q join profissionais d on d.id = r.profissional_id and d.ativo returning id",
        )
        .bind(self.c.id)
        .bind(&ids)
        .bind(vem.iter().map(|l| l.de_quem).collect::<Vec<_>>())
        .bind(vem.iter().map(|l| l.dados.clone()).collect::<Vec<_>>())
        .bind(encaixe)
        .bind(self.m.quem)
        .fetch_all(tx)
        .await?;
        sai.extend(vem.iter().zip(ids).map(|(l, id)| {
            if !foram.contains(&id) {
                fim(l.n, "erro", Some("A ficha da pessoa ou quem atende não está mais aqui.".into()), None)
            } else if encaixe {
                fim(
                    l.n,
                    "entrou",
                    Some("Entrou como encaixe: já havia alguém neste horário.".into()),
                    Some(id),
                )
            } else {
                fim(l.n, "entrou", l.porque.clone(), Some(id))
            }
        }));
        Ok(sai)
    }

    async fn dinheiro(&self, tx: &mut PgConnection, l: &[Linha]) -> Resposta<Vec<Fim>> {
        let mut sai = vec![];
        let (novas, pagas): (Vec<&Linha>, Vec<&Linha>) = l.iter().partition(|l| l.situacao == "nova");
        let com: Vec<(i32, Uuid, &Value)> = l
            .iter()
            .filter_map(|l| Some((l.n, l.de_quem?, l.dados.as_ref().filter(|d| d.get("sobra").is_some())?)))
            .collect();
        let com_ficha = self.com_ficha(tx, &com.iter().map(|c| c.1).collect::<Vec<_>>()).await?;
        self.junto(tx, &com.into_iter().filter(|c| com_ficha.contains(&c.1)).collect::<Vec<_>>()).await?;
        if !novas.is_empty() {
            let r: Vec<(i32, Uuid)> = sqlx::query_as(
                "with x as (select x.n, x.q, x.m, x.d, p.p, p.i from unnest($2::int[], $3::uuid[], $4::uuid[], $5::jsonb[]) x(n, q, m, d) \
                     cross join lateral jsonb_array_elements(x.d->'partes') with ordinality p(p, i)) \
                 insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, \
                     paciente_id, criado_por, trazido_de, trazida_linha, marca_trazida) \
                 select $1, id_em_ordem(), x.d->>'tipo', x.p->>'situacao', x.d->>'descricao', x.d->>'categoria', (x.p->>'valor')::bigint, x.p->>'forma', \
                     (x.p->>'vence')::date, (x.p->>'dia')::date, \
                     case when x.p->>'situacao' = 'confirmado' then ((x.p->>'dia')::date + time '12:00') at time zone $6 end, \
                     case when x.p->>'situacao' = 'confirmado' then $7::uuid end, coalesce(p.junto_de, p.id), $7, $8, x.n, x.m \
                 from x left join pacientes p on p.id = x.q order by x.n, x.i returning trazida_linha, id",
            )
            .bind(self.c.id)
            .bind(novas.iter().map(|l| l.n).collect::<Vec<_>>())
            .bind(novas.iter().map(|l| l.de_quem).collect::<Vec<_>>())
            .bind(novas.iter().map(|l| l.marca).collect::<Vec<_>>())
            .bind(novas.iter().map(|l| l.dados.clone()).collect::<Vec<_>>())
            .bind(&self.c.fuso)
            .bind(self.m.quem)
            .bind(self.p.id)
            .fetch_all(&mut *tx)
            .await?;
            let mut primeira: HashMap<i32, Uuid> = HashMap::new();
            for (n, id) in r {
                primeira.entry(n).or_insert(id);
            }
            sai.extend(
                novas.iter().map(|l| fim(l.n, "entrou", l.porque.clone(), primeira.get(&l.n).copied())),
            );
        }
        if !pagas.is_empty() {
            let r: Vec<(i32, i32)> = sqlx::query_as(
                "with s as (select set_config('app.corrige', 'sim', true)), \
                   u as (update lancamentos a set situacao = 'confirmado', forma = x.p->>'forma', dia = (x.p->>'dia')::date, \
                       confirmado_em = ((x.p->>'dia')::date + time '12:00') at time zone $4, confirmado_por = $5, versao = a.versao + 1, \
                       trazido_de = coalesce(a.trazido_de, $6), trazida_linha = coalesce(a.trazida_linha, x.n) \
                     from (select n, id, d->'partes'->0 as p from unnest($1::int[], $2::uuid[], $3::jsonb[]) y(n, id, d), s) x \
                     where a.id = x.id and a.situacao = 'previsto' returning x.n, a.versao) select * from u",
            )
            .bind(pagas.iter().map(|l| l.n).collect::<Vec<_>>())
            .bind(pagas.iter().map(|l| l.alvo_id).collect::<Vec<_>>())
            .bind(pagas.iter().map(|l| l.dados.clone()).collect::<Vec<_>>())
            .bind(&self.c.fuso)
            .bind(self.m.quem)
            .bind(self.p.id)
            .fetch_all(&mut *tx)
            .await?;
            sqlx::query("select set_config('app.corrige', '', true)").execute(&mut *tx).await?;
            let r: HashMap<i32, i32> = r.into_iter().collect();
            sai.extend(pagas.iter().map(|l| match r.get(&l.n) {
                Some(v) => Fim {
                    dados: Some(json!({ "versao": v })),
                    ..fim(l.n, "completou", l.porque.clone(), l.alvo_id)
                },
                None => fim(l.n, "repete", Some("Esta conta já está aqui.".into()), l.alvo_id),
            }));
        }
        Ok(sai)
    }
}

const SEM_FICHA: &str = "A ficha desta pessoa não entrou.";

fn fim_do_trazido(l: &Linha, foram: &HashMap<i32, Uuid>) -> Fim {
    match foram.get(&l.n) {
        Some(id) => fim(l.n, "entrou", l.porque.clone(), Some(*id)),
        None => fim(l.n, "erro", Some(SEM_FICHA.into()), None),
    }
}

fn solto(tipo: &'static str, titulo: &str, texto: String) -> Escrito {
    Escrito { tipo, quando: None, quando_texto: None, autor: None, titulo: Some(titulo.into()), texto }
}

const ENTRA_PACIENTES: &str = "with x as (select * from unnest($2::uuid[], $3::jsonb[]) x(id, dados)), \
     p as (insert into pacientes (clinica_id, id, nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) \
       select $1, x.id, r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade \
       from x cross join lateral jsonb_populate_record(null::pacientes, x.dados) r on conflict do nothing returning id), \
     f as (insert into pacientes_ficha (clinica_id, paciente_id, cep, rua, numero, complemento, bairro, cidade, uf, mae, sexo, \
             responsavel_nome, responsavel_cpf, responsavel_parentesco, responsavel_telefone, \
             emergencia_nome, emergencia_telefone, carteirinha, conheceu, observacao) \
       select $1, x.id, r.cep, r.rua, r.numero, r.complemento, r.bairro, r.cidade, r.uf, r.mae, r.sexo, r.responsavel_nome, \
         r.responsavel_cpf, r.responsavel_parentesco, r.responsavel_telefone, r.emergencia_nome, r.emergencia_telefone, r.carteirinha, r.conheceu, r.observacao \
       from x cross join lateral jsonb_populate_record(null::pacientes_ficha, x.dados) r \
       where x.id in (select id from p) and x.dados - '{nome,nome_social,nascimento,cpf,telefone,email,convenio,convenio_validade,codigo,alergias,remedios,talvez,sobra,abertas,saude}'::text[] <> '{}') \
     select id from p";
