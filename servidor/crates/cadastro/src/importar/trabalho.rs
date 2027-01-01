//! O trabalho da importação, em lotes curtos. Cada lote é uma transação: se o servidor cair, o que entrou está
//! marcado e o próximo continua dali. Entre um lote e outro os pedidos comuns passam na frente.

use std::{collections::HashMap, sync::Arc, time::Duration};

use nucleo::{
    App, Erro, Resposta, areas, banco::Tx, clinica::Clinica, eventos::publica, novo_id,
    registros::telefone_certo,
};
use serde_json::{Value, json};
use sqlx::{Connection as _, types::Json as J};
use uuid::Uuid;

use super::{
    entende::{Achada, Linha, campos, entende, fala_de_alergia, limpo, numeros, sem_ddd},
    mudanca::{
        entra::junto_da_ficha,
        linha::{le_alergias, le_remedios, vazio},
    },
};

const LOTE: i64 = 500;
/// Cada paciente que entra também entra na busca, palavra por palavra: lote menor, transação curta.
const LOTE_ENTRA: i64 = 250;
/// Marcar passa pela fila da agenda, a mesma do balcão: lote menor para ninguém esperar.
const LOTE_AGENDA: i64 = 100;
const LOTE_DESFAZ: i32 = 200;
/// Linhas repetidas marcadas de cada vez.
const LOTE_REPETE: usize = 1000;
const RESPIRO: Duration = Duration::from_millis(15);

pub fn comeca(app: App, clinica: Arc<Clinica>, id: Uuid) {
    tokio::spawn(async move {
        let mut falhas = 0;
        loop {
            match passo(&app, &clinica, id).await {
                Ok(true) => falhas = 0,
                Ok(false) => return,
                Err(e) if falhas < 5 => {
                    falhas += 1;
                    tracing::warn!(importacao = %id, regra = e.regra(), "lote da importação falhou, tentando de novo");
                    tokio::time::sleep(Duration::from_millis(300 * falhas)).await;
                }
                Err(_) => {
                    // Quem abrir a importação põe para andar de novo.
                    tracing::error!(importacao = %id, "importação parou");
                    return;
                }
            }
            tokio::time::sleep(RESPIRO).await;
        }
    });
}

/// Faz um lote. Devolve se ainda há o que fazer.
async fn passo(app: &App, c: &Clinica, id: Uuid) -> Resposta<bool> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    // Se outro servidor está neste lote agora, ele cuida.
    let i: Option<(String, String, J<Vec<Achada>>, Uuid)> = sqlx::query_as(
        "select tipo, situacao, colunas, criada_por from importacoes where id = $1 for update skip locked",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((tipo, situacao, J(colunas), quem)) = i else { return Ok(false) };
    let feitas = match situacao.as_str() {
        "conferindo" => confere(&mut tx, c, id, &tipo, &colunas).await?,
        "entrando" => {
            // O banco guarda na conexão o plano com que confere cada chave estrangeira. Na primeira importação de uma
            // instalação ele nasce com as tabelas quase vazias, varrendo tudo, e cada lote sairia mais lento que o outro.
            sqlx::raw_sql("discard plans").execute(&mut *tx).await?;
            entra(&mut tx, c, id, &tipo, quem).await?
        }
        "desfazendo" => {
            let n: i32 = sqlx::query_scalar("select tira_importados($1, $2)")
                .bind(id)
                .bind(LOTE_DESFAZ)
                .fetch_one(&mut *tx)
                .await?;
            i64::from(n)
        }
        _ => return Ok(false),
    };
    if feitas == 0 {
        if situacao == "conferindo" {
            repetidas_no_arquivo(&mut tx, id, &tipo).await?;
        }
        let fim = match situacao.as_str() {
            "conferindo" => "conferida",
            "entrando" => "pronta",
            _ => "desfeita",
        };
        sqlx::query(
            "update importacoes set situacao = $2, versao = versao + 1, desfeita_em = case when $2 = 'desfeita' then now() end \
             where id = $1",
        )
        .bind(id)
        .bind(fim)
        .execute(&mut *tx)
        .await?;
        if situacao != "conferindo" {
            // Um aviso só, no fim: as telas abertas buscam de novo uma vez, e não vinte mil.
            let aviso = match tipo.as_str() {
                "agenda" => "bloqueio",
                "procedimentos" => "procedimento",
                _ => "paciente",
            };
            publica(&mut tx, c.id, aviso, id, 0).await?;
        }
        tx.commit().await?;
        return Ok(false);
    }
    sqlx::query("update importacoes set andou = andou + $2, vivo_em = now() where id = $1")
        .bind(id)
        .bind(i32::try_from(feitas).unwrap_or(0))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// O DDD do telefone da clínica, quando ela já disse o dela.
async fn ddd_da_casa(tx: &mut Tx) -> Resposta<Option<String>> {
    let t: Option<String> =
        sqlx::query_scalar("select telefone from clinica_ficha where telefone is not null limit 1")
            .fetch_optional(&mut **tx)
            .await?;
    Ok(t.filter(|t| telefone_certo(t)).and_then(|t| {
        let n = numeros(&t);
        let n = if n.len() > 11 { n.strip_prefix("55").unwrap_or(&n) } else { &n };
        n.trim_start_matches('0').get(..2).map(str::to_owned)
    }))
}

/// Telefone sem DDD não liga nem recebe mensagem. Entra com o da clínica, e a linha diz isso: quem confere é gente.
fn completa_ddd(l: &mut Linha, ddd: Option<&str>) {
    let Some(t) = l.dados.get("telefone").and_then(Value::as_str).filter(|t| sem_ddd(t)).map(str::to_owned)
    else {
        return;
    };
    if let Some(ddd) = ddd {
        l.avisos.push(format!("O telefone veio sem DDD e entra com o da clínica, {ddd}. Confira."));
        l.dados.insert("telefone".into(), format!("({ddd}) {t}").into());
    } else {
        l.avisos.push("O telefone veio sem DDD. Complete na ficha, ou ponha o telefone da clínica em Dados da clínica e confira de novo.".into());
    }
}

/// A alergia e o remédio em uso escritos na linha. Célula vazia é pergunta que ninguém fez: não vira "sem alergia".
fn poe_de_saude(l: &mut Linha, quais: &[(usize, &str)], celulas: &[String]) {
    let mut sobra = vec![];
    // Duas colunas do mesmo assunto são uma resposta só.
    let tudo = |campo: &str| {
        let v: Vec<&str> = quais
            .iter()
            .filter(|(_, c)| *c == campo)
            .filter_map(|(i, _)| celulas.get(*i).map(String::as_str).filter(|v| !vazio(v)))
            .collect();
        (!v.is_empty()).then(|| v.join("; "))
    };
    if let Some(v) = tudo("alergias") {
        le_alergias(&v, &mut l.dados, &mut sobra);
    }
    if let Some(v) = tudo("remedios") {
        le_remedios(&v, &mut l.dados, &mut sobra);
    }
    if !sobra.is_empty() {
        l.dados.insert("sobra".into(), json!(sobra));
    }
    let obs = l.dados.get("observacao").and_then(Value::as_str).unwrap_or_default();
    if !l.dados.contains_key("alergias") && fala_de_alergia(obs) {
        l.avisos.push(
            "A observação fala de alergia, e entra só como recado. Registre a alergia na ficha.".into(),
        );
    }
}

/// O que vai em três listas para o banco: número da linha, dados, erro e aviso.
#[derive(Default)]
struct Lote {
    n: Vec<i32>,
    dados: Vec<Value>,
    erros: Vec<Option<String>>,
    avisos: Vec<Option<String>>,
}

/// Na clínica só de animal o CPF da lista é do tutor.
pub async fn so_de_animal(tx: &mut Tx) -> Resposta<bool> {
    Ok(areas::da_casa(tx).await? == ["veterinaria"])
}

async fn confere(tx: &mut Tx, c: &Clinica, id: Uuid, tipo: &str, colunas: &[Achada]) -> Resposta<i64> {
    let l: Vec<(i32, J<Vec<String>>)> = sqlx::query_as(
        "select n, celulas from importacao_linhas where importacao_id = $1 and situacao = 'lida' order by n limit $2",
    )
    .bind(id)
    .bind(LOTE)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(0);
    }
    let casa = if tipo == "agenda" { Some(Casa::le(tx).await?) } else { None };
    let ddd = if tipo == "pacientes" { ddd_da_casa(tx).await? } else { None };
    let tipo_ = tipo.to_owned();
    let colunas: Vec<Option<String>> = colunas.iter().map(|a| a.campo.clone()).collect();
    // Quinhentas linhas de texto levam alguns milissegundos: fora das linhas que atendem pedidos.
    let lote = tokio::task::spawn_blocking(move || {
        let lista = campos(&tipo_);
        let mapa: Vec<_> = colunas
            .iter()
            .map(|c| c.as_deref().and_then(|c| lista.iter().find(|x| x.campo.id == c).copied()))
            .collect();
        // O de saúde não é campo da ficha: tem leitura própria, e nunca se perde por ser comprido.
        let de_saude: Vec<(usize, &str)> = mapa
            .iter()
            .enumerate()
            .filter_map(|(i, c)| c.map(|c| (i, c.campo.id)))
            .filter(|(_, c)| matches!(*c, "alergias" | "remedios"))
            .collect();
        let mapa: Vec<_> =
            mapa.into_iter().map(|c| c.filter(|c| !matches!(c.campo.id, "alergias" | "remedios"))).collect();
        let mut lote = Lote::default();
        for (n, J(celulas)) in l {
            let mut linha = entende(&tipo_, &mapa, &celulas);
            if let Some(casa) = casa.as_ref().filter(|_| linha.erro.is_none()) {
                casa.acha(&mut linha);
            }
            if tipo_ == "pacientes" {
                completa_ddd(&mut linha, ddd.as_deref());
                poe_de_saude(&mut linha, &de_saude, &celulas);
            }
            lote.n.push(n);
            lote.dados.push(Value::Object(linha.dados));
            lote.erros.push(linha.erro);
            lote.avisos.push((!linha.avisos.is_empty()).then(|| linha.avisos.join(" ")));
        }
        lote
    })
    .await
    .map_err(|e| Erro::Interno(e.to_string()))?;
    let quantas = lote.n.len() as i64;
    let sql = match tipo {
        "agenda" => CONFERE_AGENDA,
        "procedimentos" => CONFERE_PROCEDIMENTOS,
        _ => CONFERE_PACIENTES,
    };
    let mut q = sqlx::query(sql).bind(id).bind(lote.n).bind(lote.dados).bind(lote.erros).bind(lote.avisos);
    if tipo == "agenda" {
        q = q.bind(&c.fuso);
    }
    if tipo != "procedimentos" {
        q = q.bind(so_de_animal(tx).await?);
    }
    if tipo == "pacientes" {
        q = q.bind(&c.fuso);
    }
    q.execute(&mut **tx).await?;
    Ok(quantas)
}

/// O `any` repete a lista de linhas para o banco ir direto nelas pelo índice, e não passar por todas a cada lote. O
/// `offset 0` é a regra 10 do banco em `docs/OTIMIZACAO.md`: sem ele, cada linha lê o nome de todos os pacientes.
///
/// Só o nome igual não diz quem é: a linha continua `nova`, com `alvo_id` na ficha que já existe, e quem traz a planilha
/// responde antes de entrar. Dois CPF ou dois nascimentos diferentes já respondem que são duas pessoas.
const CONFERE_PACIENTES: &str = "update importacao_linhas l set dados = x.dados, alvo_id = r.id, \
       porque = coalesce(x.erro, case when r.duvida then concat_ws(' ', r.porque, x.aviso) \
         when r.id is not null and x.dados ? 'alergias' then r.porque || ' A alergia desta linha não entra: confira na ficha.' else coalesce(r.porque, x.aviso) end), \
       situacao = case when x.erro is not null then 'erro' when r.id is not null and not r.duvida then 'repete' else 'nova' end \
     from unnest($2::int[], $3::jsonb[], $4::text[], $5::text[]) x(n, dados, erro, aviso) \
     cross join lateral (select x.dados->>'cpf' as cpf, sem_acento(x.dados->>'nome') collate \"C\" as nome offset 0) k \
     left join lateral ( \
       (select p.id, 'Já existe ficha com este CPF: ' || p.nome || '.' as porque, false as duvida from pacientes p \
         where p.cpf = k.cpf and p.junto_de is null and (not $6 or sem_acento(p.nome) = sem_acento(x.dados->>'nome'))) \
       union all \
       (select p.id, case when i.nasc then 'Já existe ficha com este nome e nascimento.' \
                          when i.tel then 'Já existe ficha com este nome e telefone.' \
                          else 'Já existe ficha com este nome: ' || concat_ws(', ', coalesce('nascimento ' || to_char(p.nascimento, 'DD/MM/YYYY'), 'sem nascimento'), \
                            coalesce('telefone com final ' || right(regexp_replace(p.telefone, '\\D', '', 'g'), 4), 'sem telefone'), \
                            coalesce('última visita em ' || to_char(v.dia, 'DD/MM/YYYY'), 'nunca veio')) || '.' end, not i.nasc and not i.tel \
        from paciente_palavras w join pacientes p on p.clinica_id = w.clinica_id and p.id = w.paciente_id and p.junto_de is null \
        cross join lateral (select coalesce(p.nascimento = (x.dados->>'nascimento')::date, false) as nasc, \
          coalesce(right(regexp_replace(p.telefone, '\\D', '', 'g'), 8) = right(regexp_replace(x.dados->>'telefone', '\\D', '', 'g'), 8), false) as tel) i \
        left join lateral (select max(c.inicio) at time zone $7 as dia from compromissos c where not i.nasc and not i.tel and c.clinica_id = p.clinica_id \
          and c.paciente_id = p.id and c.inicio < now() and c.situacao in ('chegou','atendimento','finalizado')) v on true \
        where w.palavra = '' and w.nome = k.nome \
          and (p.cpf is null or not x.dados ? 'cpf') \
          and (i.nasc or i.tel or not $6 and coalesce(p.nascimento = (x.dados->>'nascimento')::date, true) \
            and not exists (select 1 from animais a where a.clinica_id = p.clinica_id and a.paciente_id = p.id)) \
        order by i.nasc desc, i.tel desc, p.criado_em limit 1) \
       limit 1) r on x.erro is null \
     where l.importacao_id = $1 and l.n = any($2) and l.n = x.n";

const CONFERE_PROCEDIMENTOS: &str = "update importacao_linhas l set dados = x.dados, alvo_id = r.id, \
       porque = coalesce(x.erro, case when r.id is not null then 'Este procedimento já está na tabela.' end, x.aviso), \
       situacao = case when x.erro is not null then 'erro' when r.id is not null then 'repete' else 'nova' end \
     from unnest($2::int[], $3::jsonb[], $4::text[], $5::text[]) x(n, dados, erro, aviso) \
     left join lateral (select p.id from procedimentos p where sem_acento(p.nome) = sem_acento(x.dados->>'nome') limit 1) r on true \
     where l.importacao_id = $1 and l.n = any($2) and l.n = x.n";

/// Acha a pessoa pelo CPF; sem ele, pelo nome, e o telefone desempata. Um horário tem no máximo 12 horas: quem começou
/// antes de `h.de` já acabou. O `offset 0` é a regra 10 do banco em `docs/OTIMIZACAO.md`: sem ele, cada linha lê a agenda
/// inteira e o nome de todos os pacientes, e a clínica grande não importa nada.
const CONFERE_AGENDA: &str = "update importacao_linhas l set \
       dados = x.dados || jsonb_build_object('paciente_id', p.id, 'inicio', h.inicio, 'fim', h.fim), porque = coalesce(v.erro, v.repete, x.aviso), \
       situacao = case when v.erro is not null then 'erro' when v.repete is not null then 'repete' else 'nova' end \
     from unnest($2::int[], $3::jsonb[], $4::text[], $5::text[]) x(n, dados, erro, aviso) \
     cross join lateral (select x.dados->>'cpf' as cpf, sem_acento(x.dados->>'paciente') collate \"C\" as nome offset 0) k \
     left join lateral ( \
       select count(*) as quantos, coalesce((array_agg(id) filter (where pelo_cpf))[1], case when count(*) = 1 then (array_agg(id))[1] \
                when count(*) filter (where pelo_tel) = 1 then (array_agg(id) filter (where pelo_tel))[1] end) as id \
       from (select p.id, true as pelo_cpf, false as pelo_tel from pacientes p where p.cpf = k.cpf and p.junto_de is null \
               and (not $7 or sem_acento(p.nome) = sem_acento(x.dados->>'paciente')) \
             union all \
             select p.id, false, coalesce(right(regexp_replace(p.telefone, '\\D', '', 'g'), 8) \
                                          = right(regexp_replace(x.dados->>'telefone', '\\D', '', 'g'), 8), false) \
             from paciente_palavras w join pacientes p on p.clinica_id = w.clinica_id and p.id = w.paciente_id \
             where w.palavra = '' and w.nome = k.nome \
               and (p.cpf is null or not x.dados ? 'cpf')) c) p on x.erro is null \
     left join lateral (select i as inicio, i + make_interval(mins => coalesce((x.dados->>'duracao')::int, pt.duracao_min, t.duracao_min)) as fim, \
         i - interval '12 hours' as de \
       from (select ((x.dados->>'dia') || ' ' || (x.dados->>'hora'))::timestamp at time zone $6 as i) i \
       join tipos_atendimento t on t.id = (x.dados->>'tipo_id')::uuid \
       left join profissional_tipos pt on pt.tipo_id = t.id and pt.profissional_id = (x.dados->>'profissional_id')::uuid offset 0) h on x.erro is null \
     left join lateral (select c.paciente_id = p.id and c.inicio = h.inicio as mesmo from compromissos c \
       where c.profissional_id = (x.dados->>'profissional_id')::uuid and tstzrange(c.inicio, c.fim) && tstzrange(h.inicio, h.fim) \
         and c.inicio > h.de and c.inicio < h.fim and c.situacao not in ('cancelado','faltou') order by 1 desc nulls last limit 1) o on x.erro is null \
     left join lateral (select case when x.erro is not null then x.erro \
         when p.quantos = 0 then 'Não achei este paciente. Importe os pacientes antes.' \
         when p.id is null then 'Há mais de uma pessoa com este nome. Ponha o CPF na planilha.' \
         when h.inicio <= now() then 'Já passou. Só entra horário daqui para frente.' \
         when h.inicio > now() + interval '3 years' then 'Este dia está longe demais. Confira o ano.' \
         when not o.mesmo then 'Já há alguém neste horário com este profissional.' \
         when o.mesmo is null and exists (select 1 from bloqueios b where b.fim > h.inicio and b.inicio < h.fim \
              and (b.profissional_id = (x.dados->>'profissional_id')::uuid or (b.profissional_id is null and b.sala_id is null))) \
           then 'Este horário está bloqueado na agenda.' end as erro, \
       case when o.mesmo then 'Este horário já está na agenda.' end as repete) v on true \
     where l.importacao_id = $1 and l.n = any($2) and l.n = x.n";

/// Quem atende e o que a clínica faz. São poucos: cabem na memória do lote.
struct Casa {
    pessoas: Vec<(Uuid, String)>,
    tipos: Vec<(Uuid, String)>,
}

/// `Dra. Marina Falcão` e `marina falcao` são a mesma pessoa.
pub fn sem_titulo(t: &str) -> String {
    let t = limpo(t);
    let p = t
        .split_once(' ')
        .filter(|(a, _)| matches!(*a, "dr" | "dra" | "doutor" | "doutora" | "enf" | "sr" | "sra"));
    p.map_or_else(|| t.clone(), |(_, r)| r.to_owned())
}

impl Casa {
    async fn le(tx: &mut Tx) -> Resposta<Self> {
        let pessoas: Vec<(Uuid, String, String)> = sqlx::query_as(
            "select id, nome, curto from profissionais where ativo order by ordem, id limit 2000",
        )
        .fetch_all(&mut **tx)
        .await?;
        let tipos: Vec<(Uuid, String)> = sqlx::query_as(
            "select id, nome from tipos_atendimento where ativo order by ordem, id limit 2000",
        )
        .fetch_all(&mut **tx)
        .await?;
        Ok(Self {
            pessoas: pessoas
                .into_iter()
                .flat_map(|(id, n, c)| [(id, sem_titulo(&n)), (id, sem_titulo(&c))])
                .collect(),
            tipos: tipos.into_iter().map(|(id, n)| (id, limpo(&n))).collect(),
        })
    }
    fn acha(&self, l: &mut Linha) {
        let texto = |c: &str| l.dados.get(c).and_then(Value::as_str).unwrap_or("").to_owned();
        let (quem, que) = (texto("profissional"), texto("tipo"));
        let mut pessoas: Vec<Uuid> =
            self.pessoas.iter().filter(|p| p.1 == sem_titulo(&quem)).map(|p| p.0).collect();
        pessoas.dedup();
        let tipo = self.tipos.iter().find(|t| t.1 == limpo(&que)).map(|t| t.0);
        match (pessoas.as_slice(), tipo) {
            ([p], Some(t)) => {
                l.dados.insert("profissional_id".into(), json!(p));
                l.dados.insert("tipo_id".into(), json!(t));
            }
            ([_], None) => l.erro = Some(format!("A clínica não tem o tipo de atendimento \"{que}\".")),
            ([], _) => l.erro = Some(format!("Não achei \"{quem}\" entre quem atende.")),
            _ => l.erro = Some(format!("Há mais de uma pessoa chamada \"{quem}\". Use o nome inteiro.")),
        }
    }
}

/// A mesma pessoa duas vezes na planilha: fica a primeira linha.
async fn repetidas_no_arquivo(tx: &mut Tx, id: Uuid, tipo: &str) -> Resposta<()> {
    let animais = tipo == "pacientes" && so_de_animal(tx).await?;
    let chaves: &[&str] = match tipo {
        "agenda" => &["(dados->>'paciente_id') || (dados->>'profissional_id') || (dados->>'inicio')"],
        "procedimentos" => &["sem_acento(dados->>'nome')"],
        _ if animais => &[
            "(dados->>'cpf') || sem_acento(dados->>'nome')",
            "sem_acento(dados->>'nome') || (dados->>'nascimento')",
        ],
        _ => &[
            "dados->>'cpf'",
            "sem_acento(dados->>'nome') || (dados->>'nascimento')",
            "sem_acento(dados->>'nome') || right(regexp_replace(dados->>'telefone', '\\D', '', 'g'), 8)",
        ],
    };
    for chave in chaves {
        // Uma passada só, sem juntar a tabela com ela mesma: vinte mil linhas acabaram de chegar, o banco ainda não
        // tem estatística delas, e a junção saía com um plano que não terminava.
        // Texto fixo: as chaves são as três listas acima. Com CPF diferente, não é a mesma pessoa.
        let (n, primeira): (Vec<i32>, Vec<i32>) = sqlx::query_as::<_, (i32, i32)>(sqlx::AssertSqlSafe(format!(
            "select n, primeira from (select n, first_value(n) over w as primeira, dados->>'cpf' as cpf, first_value(dados->>'cpf') over w as dela \
                   from importacao_linhas where importacao_id = $1 and situacao = 'nova' and {chave} is not null \
                   window w as (partition by {chave} order by n)) x \
             where n <> primeira and coalesce(cpf, '') in ('', coalesce(dela, cpf, '')) order by n"
        )))
        .bind(id)
        .fetch_all(&mut **tx)
        .await?
        .into_iter()
        .unzip();
        for (n, primeira) in n.chunks(LOTE_REPETE).zip(primeira.chunks(LOTE_REPETE)) {
            sqlx::query(
                "update importacao_linhas l set situacao = 'repete', porque = 'Repete a linha ' || x.primeira || '.' \
                   || case when l.dados ? 'alergias' then ' A alergia desta linha não entra: confira na ficha.' else '' end \
                 from unnest($2::int[], $3::int[]) x(n, primeira) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
            )
            .bind(id)
            .bind(n)
            .bind(primeira)
            .execute(&mut **tx)
            .await?;
        }
    }
    if animais {
        // O CPF é do tutor, e na ficha ele entra uma vez só: os outros animais dele entram sem.
        sqlx::query(
            "update importacao_linhas l set dados = l.dados - 'cpf', porque = concat_ws(' ', l.porque, 'O CPF é do tutor e já está na ficha de outro animal dele.') \
             from (select n, n <> first_value(n) over (partition by dados->>'cpf' order by n) as repete, dados->>'cpf' as cpf \
                   from importacao_linhas where importacao_id = $1 and situacao = 'nova' and dados ? 'cpf') x \
             where l.importacao_id = $1 and l.n = x.n and (x.repete or exists (select 1 from pacientes p where p.cpf = x.cpf and p.junto_de is null))",
        )
        .bind(id)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

const ENTRA_PACIENTES: &str = "with x as (select * from unnest($3::int[], $4::uuid[], $5::jsonb[]) x(n, id, dados)), \
     p as (insert into pacientes (clinica_id, id, nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) \
       select $1, x.id, r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade \
       from x cross join lateral jsonb_populate_record(null::pacientes, x.dados) r on conflict do nothing returning id), \
     f as (insert into pacientes_ficha (clinica_id, paciente_id, cep, rua, numero, complemento, bairro, cidade, uf, mae, sexo, \
             responsavel_nome, responsavel_cpf, emergencia_nome, emergencia_telefone, carteirinha, conheceu, observacao) \
       select $1, x.id, r.cep, r.rua, r.numero, r.complemento, r.bairro, r.cidade, r.uf, r.mae, r.sexo, r.responsavel_nome, \
         r.responsavel_cpf, r.emergencia_nome, r.emergencia_telefone, r.carteirinha, r.conheceu, r.observacao \
       from x cross join lateral jsonb_populate_record(null::pacientes_ficha, x.dados) r \
       where x.id in (select id from p) and x.dados - '{nome,nome_social,nascimento,cpf,telefone,email,convenio,convenio_validade,alergias,remedios,sobra}'::text[] <> '{}') \
     update importacao_linhas l set alvo_id = case when x.entrou then x.id end, celulas = case when not x.entrou then l.celulas end, dados = null, \
       situacao = case when x.entrou then 'entrou' else 'erro' end, \
       porque = case when not x.entrou then 'Este CPF entrou em outra ficha enquanto isso.' else l.porque end \
     from (select n, id, id in (select id from p) as entrou from x) x where l.importacao_id = $2 and l.n = any($3) and l.n = x.n";

const ENTRA_PROCEDIMENTOS: &str = "with x as (select * from unnest($3::int[], $4::uuid[], $5::jsonb[]) x(n, id, dados)), \
     p as (insert into procedimentos (clinica_id, id, nome, preco) select $1, x.id, x.dados->>'nome', (x.dados->>'preco')::bigint \
       from x on conflict do nothing returning id) \
     update importacao_linhas l set alvo_id = case when x.entrou then x.id end, celulas = case when not x.entrou then l.celulas end, dados = null, \
       situacao = case when x.entrou then 'entrou' else 'erro' end, \
       porque = case when not x.entrou then 'Este procedimento já está na tabela.' else l.porque end \
     from (select n, id, id in (select id from p) as entrou from x) x where l.importacao_id = $2 and l.n = any($3) and l.n = x.n";

const ENTRA_AGENDA: &str = "with x as (select * from unnest($3::int[], $4::uuid[], $5::jsonb[]) x(n, id, dados)), \
     p as (insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, nota, criado_por) \
       select $1, x.id, r.paciente_id, d.id, d.sala_id, r.tipo_id, r.inicio, r.fim, r.nota, $6 \
       from x cross join lateral jsonb_populate_record(null::compromissos, x.dados) r \
       join profissionais d on d.id = r.profissional_id and d.ativo returning id) \
     update importacao_linhas l set alvo_id = case when x.entrou then x.id end, celulas = case when not x.entrou then l.celulas end, dados = null, \
       situacao = case when x.entrou then 'entrou' else 'erro' end, \
       porque = case when not x.entrou then 'Já há alguém neste horário, com este profissional ou nesta sala.' else l.porque end \
     from (select n, id, id in (select id from p) as entrou from x) x where l.importacao_id = $2 and l.n = any($3) and l.n = x.n";

async fn entra(tx: &mut Tx, c: &Clinica, id: Uuid, tipo: &str, quem: Uuid) -> Resposta<i64> {
    let l: Vec<(i32, Value)> = sqlx::query_as(
        "select n, dados from importacao_linhas where importacao_id = $1 and situacao = 'nova' order by n limit $2",
    )
    .bind(id)
    .bind(if tipo == "agenda" { LOTE_AGENDA } else { LOTE_ENTRA })
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(0);
    }
    let quantas = l.len() as i64;
    let (n, dados): (Vec<i32>, Vec<Value>) = l.into_iter().unzip();
    let ids: Vec<Uuid> = n.iter().map(|_| novo_id()).collect();
    let grava = async |tx: &mut sqlx::PgConnection, n: &[i32], ids: &[Uuid], dados: &[Value]| {
        let q = sqlx::query(match tipo {
            "agenda" => ENTRA_AGENDA,
            "procedimentos" => ENTRA_PROCEDIMENTOS,
            _ => ENTRA_PACIENTES,
        });
        let q = q.bind(c.id).bind(id).bind(n).bind(ids).bind(dados);
        let q = if tipo == "agenda" { q.bind(quem) } else { q };
        q.execute(&mut *tx).await?;
        if tipo != "pacientes" {
            return Ok(());
        }
        let extras: Vec<(i32, &Value)> = n
            .iter()
            .copied()
            .zip(dados)
            .filter(|(_, d)| ["alergias", "remedios", "sobra"].iter().any(|k| d.get(*k).is_some()))
            .collect();
        if extras.is_empty() {
            return Ok(());
        }
        let foram: HashMap<i32, Uuid> = sqlx::query_as::<_, (i32, Uuid)>(
            "select n, alvo_id from importacao_linhas where importacao_id = $1 and n = any($2) and situacao = 'entrou'",
        )
        .bind(id)
        .bind(extras.iter().map(|x| x.0).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await?
        .into_iter()
        .collect();
        let l: Vec<(i32, Uuid, &Value)> =
            extras.into_iter().filter_map(|(n, d)| Some((n, *foram.get(&n)?, d))).collect();
        junto_da_ficha(tx, c, (id, quem), &l).await
    };
    // Horário trazido de outro sistema já foi combinado com a pessoa: marcar aqui não vira e-mail.
    sqlx::query("select set_config('app.sem_aviso', 'sim', true)").execute(&mut **tx).await?;
    let mut ponto = tx.begin().await?;
    if grava(&mut ponto, &n, &ids, &dados).await.is_ok() {
        ponto.commit().await?;
        return Ok(quantas);
    }
    ponto.rollback().await?;
    // Uma linha derrubou o lote, como horário bloqueado agora há pouco: vai uma por uma, e só ela fica.
    for i in 0..n.len() {
        let mut ponto = tx.begin().await?;
        match grava(&mut ponto, &n[i..=i], &ids[i..=i], &dados[i..=i]).await {
            Ok(_) => ponto.commit().await?,
            Err(Erro::Banco(sqlx::Error::Database(e))) => {
                ponto.rollback().await?;
                let porque = match e.constraint() {
                    Some("bloqueado") => "Este horário está bloqueado na agenda.",
                    Some("sem_choque_profissional" | "sem_choque_sala") => {
                        "Já há alguém neste horário, com este profissional ou nesta sala."
                    }
                    _ => "O sistema não aceitou esta linha. Cadastre pela tela.",
                };
                sqlx::query("update importacao_linhas set situacao = 'erro', porque = $3 where importacao_id = $1 and n = $2")
                    .bind(id)
                    .bind(n[i])
                    .bind(porque)
                    .execute(&mut **tx)
                    .await?;
            }
            Err(e) => return Err(e),
        }
    }
    Ok(quantas)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Hora, nome e CPF têm de entrar na busca do índice. Se virarem filtro, cada linha do arquivo lê a clínica inteira.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn cada_linha_vai_direto_ao_indice(dono: sqlx::PgPool) {
        let mut tx = dono.begin().await.unwrap();
        sqlx::raw_sql(
            "set local role silvea_app; set local enable_seqscan = off; set local enable_bitmapscan = off",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        for (sql, agenda) in [(CONFERE_AGENDA, true), (CONFERE_PACIENTES, false)] {
            let q = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("explain (costs off) {sql}")))
                .bind(novo_id())
                .bind(vec![1])
                .bind(vec![json!({})])
                .bind(vec![None::<String>])
                .bind(vec![None::<String>]);
            let q = if agenda { q.bind("America/Sao_Paulo") } else { q };
            let q = q.bind(false);
            let q = if agenda { q } else { q.bind("America/Sao_Paulo") };
            let plano: Vec<String> = q.fetch_all(&mut *tx).await.unwrap();
            let busca = |pede: &[&str]| {
                plano.iter().any(|l| l.contains("Index Cond") && pede.iter().all(|p| l.contains(p)))
            };
            assert!(busca(&["nome = "]) && busca(&["cpf = "]), "{}", plano.join("\n"));
            assert!(!agenda || busca(&["inicio > ", "inicio < "]), "{}", plano.join("\n"));
        }
    }
}
