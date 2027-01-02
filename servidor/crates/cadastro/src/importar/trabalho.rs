//! O trabalho da importação, em lotes curtos. Cada lote é uma transação: se o servidor cair, o que entrou está
//! marcado e o próximo continua dali. Entre um lote e outro os pedidos comuns passam na frente.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};

use nucleo::{
    App, Erro, Resposta, areas, banco::Tx, clinica::Clinica, eventos::publica, novo_id,
    registros::telefone_certo,
};
use serde_json::{Map, Value, json};
use sqlx::{Connection as _, types::Json as J};
use time::PrimitiveDateTime;
use uuid::Uuid;

use super::{
    abas::{DaAba, onde},
    aberto::{Assunto, Volta, aberto, fecha, so_o_nome, tem_a_forma},
    entende::{
        Achada, CADASTRO, Coluna, FORA, Linha, campos, dia_e_hora, entende, limpo, mapa, numeros, sem_ddd,
    },
    mudanca::{
        entra::{completa_fichas, junto_da_ficha},
        linha::{Lista, vazio},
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
            if tipo == "agenda" {
                batem_no_arquivo(&mut tx, id).await?;
            }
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

/// Uma linha da lista de gente, pela mesma leitura do arquivo do outro sistema: o que não coube em campo nenhum vai junto,
/// com o nome da coluna.
fn pessoa(lista: &Lista, celulas: &[String], ddd: Option<&str>) -> Linha {
    let cheias = celulas.iter().filter(|c| !c.is_empty()).count();
    let comeco = celulas.iter().find(|c| !c.is_empty()).map(|c| limpo(c)).unwrap_or_default();
    // "Total: 312 pacientes" no fim do relatório não é gente.
    if cheias <= 2 && ["total", "pagina", "quantidade de"].iter().any(|p| comeco.starts_with(p)) {
        let erro = Some("É o rodapé da planilha, e não uma pessoa.".into());
        return Linha { erro, ..Linha::default() };
    }
    let lida = lista.le(celulas, PrimitiveDateTime::MAX);
    let mut l = Linha { dados: lida.dados, avisos: lida.avisos, erro: lida.erro, sobra: vec![] };
    completa_ddd(&mut l, ddd);
    if let Some(c) = lida.liga.codigo {
        l.dados.insert("codigo".into(), json!(c));
    }
    if !lida.sobra.is_empty() {
        l.dados.insert("sobra".into(), json!(lida.sobra));
    }
    l
}

/// Uma linha da agenda. A recepção lê a nota do horário: o que não se prova do balcão vai para a ficha de quem vem, fechado.
fn horario(lista: &Lista, mapa: &[Option<&'static Coluna>], colunas: &[Achada], celulas: &[String]) -> Linha {
    let mut l = entende("agenda", mapa, celulas);
    let mut sobra: Vec<(String, String)> = l
        .sobra
        .drain(..)
        .filter_map(|i| Some((colunas.get(i)?.nome.clone(), celulas.get(i)?.clone())))
        .collect();
    let texto = |l: &Linha, c: &str| l.dados.get(c).and_then(Value::as_str).unwrap_or("").to_owned();
    let (nome, tirou) = so_o_nome(&texto(&l, "paciente"));
    if tirou {
        sobra.push(("Paciente".into(), texto(&l, "paciente")));
        l.dados.insert("paciente".into(), json!(nome));
    }
    if fecha(&texto(&l, "nota")) {
        sobra.push(("Observação".into(), texto(&l, "nota")));
        l.dados.remove("nota");
    }
    let mut nota: Vec<String> = Some(texto(&l, "nota")).filter(|t| !t.is_empty()).into_iter().collect();
    for ((c, v), _) in colunas
        .iter()
        .zip(celulas)
        .zip(mapa)
        .filter(|((c, v), m)| m.is_none() && c.campo.as_deref() != Some(FORA) && !vazio(v))
    {
        let dita = c.campo.as_deref();
        if dita.is_none() && aberto(&c.nome, v) || dita == Some(CADASTRO) && !fecha(v) {
            nota.push(format!("{}: {}", c.nome, v.trim()));
        } else {
            sobra.push((c.nome.clone(), v.trim().to_owned()));
        }
    }
    let nota = nota.join("\n");
    if nota.chars().count() > 500 {
        sobra.push(("Observação".into(), nota.clone()));
    }
    if !nota.is_empty() {
        l.dados.insert("nota".into(), json!(nota.chars().take(500).collect::<String>()));
    }
    let coluna =
        |id: &str| mapa.iter().position(|c| c.is_some_and(|c| c.campo.id == id)).and_then(|i| celulas.get(i));
    // A hora da coluna manda. A que veio junto da data, se é outra, fica escrita.
    if let Some(d) = coluna("dia")
        && let Some((_, Some((h, m)))) = dia_e_hora(d)
        && (h, m) != (0, 0)
        && format!("{h:02}:{m:02}") != texto(&l, "hora")
    {
        sobra.push(("Data".into(), d.clone()));
    }
    let confere = lista.a_conferir(celulas);
    if !confere.is_empty() {
        l.dados.insert("confere".into(), json!(confere));
    }
    if !sobra.is_empty() {
        let quando = format!("{} {}", texto(&l, "dia"), texto(&l, "hora"));
        sobra.insert(0, ("Escrito no horário de".into(), quando.trim().to_owned()));
        l.dados.insert("sobra".into(), json!(sobra));
    }
    l
}

/// Os nomes pelos quais a clínica chama os convênios que já tem.
pub async fn convenios_da_casa(tx: &mut Tx) -> Resposta<Vec<String>> {
    Ok(sqlx::query_scalar("select distinct unnest(tambem || nome) from convenios limit 2000")
        .fetch_all(&mut **tx)
        .await?)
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
    let convenios = if tipo == "pacientes" { convenios_da_casa(tx).await? } else { vec![] };
    let animais = tipo == "pacientes" && so_de_animal(tx).await?;
    let tipo_ = tipo.to_owned();
    let colunas = colunas.to_vec();
    // Quinhentas linhas de texto levam alguns milissegundos: fora das linhas que atendem pedidos.
    let lote = tokio::task::spawn_blocking(move || {
        let lista = campos(&tipo_);
        let mapa = mapa(&lista, &colunas);
        let gente = (tipo_ == "pacientes").then(|| {
            Lista::nova("pacientes", colunas.clone(), "").com_convenios(convenios).de_animais(animais)
        });
        let da_agenda = Lista::nova("agenda", colunas.clone(), "");
        let mut lote = Lote::default();
        for (n, J(celulas)) in l {
            let mut linha = match &gente {
                Some(g) => pessoa(g, &celulas, ddd.as_deref()),
                None if tipo_ == "agenda" => horario(&da_agenda, &mapa, &colunas, &celulas),
                None => entende(&tipo_, &mapa, &celulas),
            };
            if let Some(casa) = casa.as_ref().filter(|_| linha.erro.is_none()) {
                casa.acha(&mut linha);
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
/// responde antes de entrar. Dois CPF ou dois nascimentos diferentes já respondem que são duas pessoas. O mesmo CPF com
/// outro primeiro nome também pergunta, se o nascimento não responder: é o da mãe na linha do filho. A linha de quem já tem ficha e traz algo que ela não
/// tem é `completa`.
const CONFERE_PACIENTES: &str = "update importacao_linhas l set dados = x.dados, alvo_id = r.id, \
       porque = coalesce(x.erro, case when r.duvida then concat_ws(' ', r.porque, x.aviso) \
         when m.mais then r.porque || ' O que esta linha tem a mais vai para ela.' else coalesce(r.porque, x.aviso) end), \
       situacao = case when x.erro is not null then 'erro' when r.id is null or r.duvida then 'nova' when m.mais then 'completa' else 'repete' end \
     from unnest($2::int[], $3::jsonb[], $4::text[], $5::text[]) x(n, dados, erro, aviso) \
     cross join lateral (select x.dados->>'cpf' as cpf, sem_acento(x.dados->>'nome') collate \"C\" as nome offset 0) k \
     left join lateral ( \
       (select p.id, 'Já existe ficha com este CPF' || case when i.outro then ', de outro nome: ' else ': ' end || p.nome || case when i.nasc and not i.outro then ', com outro nascimento.' else '.' end as porque, i.outro or i.nasc as duvida \
         from pacientes p cross join lateral (select split_part(sem_acento(p.nome), ' ', 1) <> split_part(k.nome, ' ', 1) as outro, \
             coalesce(p.nascimento <> (x.dados->>'nascimento')::date, false) as nasc) i \
         where p.cpf = k.cpf and p.junto_de is null and (not $6 or sem_acento(p.nome) = sem_acento(x.dados->>'nome')) \
           and not (i.outro and i.nasc)) \
       union all \
       (select p.id, case when i.nasc then 'Já existe ficha com este nome e nascimento.' \
                          when i.tel then 'Já existe ficha com este nome e este telefone, mas falta o nascimento para saber se é a mesma pessoa.' \
                          else 'Já existe ficha com este nome: ' || concat_ws(', ', coalesce('nascimento ' || to_char(p.nascimento, 'DD/MM/YYYY'), 'sem nascimento'), \
                            coalesce('telefone com final ' || right(regexp_replace(p.telefone, '\\D', '', 'g'), 4), 'sem telefone'), \
                            coalesce('última visita em ' || to_char(v.dia, 'DD/MM/YYYY'), 'nunca veio')) || '.' end, not i.nasc and not (i.tel and $6) \
        from paciente_palavras w join pacientes p on p.clinica_id = w.clinica_id and p.id = w.paciente_id and p.junto_de is null \
        cross join lateral (select coalesce(p.nascimento = (x.dados->>'nascimento')::date, false) as nasc, \
          coalesce(right(regexp_replace(p.telefone, '\\D', '', 'g'), 8) = right(regexp_replace(x.dados->>'telefone', '\\D', '', 'g'), 8), false) as tel) i \
        left join lateral (select max(c.inicio) at time zone $7 as dia from compromissos c where not i.nasc and not i.tel and c.clinica_id = p.clinica_id \
          and c.paciente_id = p.id and c.inicio < now() and c.situacao in ('chegou','atendimento','finalizado')) v on true \
        where w.palavra = '' and w.nome = k.nome \
          and (p.cpf is null or not x.dados ? 'cpf') \
          and (i.nasc or coalesce(p.nascimento = (x.dados->>'nascimento')::date, true) and (i.tel or not $6) \
            and not exists (select 1 from animais a where a.clinica_id = p.clinica_id and a.paciente_id = p.id)) \
        order by i.nasc desc, i.tel desc, p.criado_em limit 1) \
       limit 1) r on x.erro is null \
     left join lateral (select x.dados ?| '{alergias,remedios,talvez,sobra,abertas,saude}' or exists ( \
         select 1 from pacientes p left join pacientes_ficha f on f.clinica_id = p.clinica_id and f.paciente_id = p.id \
         cross join lateral jsonb_each_text(x.dados - '{nome,codigo}'::text[]) e(campo, dito) where p.id = r.id \
           and so_letras(e.dito) is distinct from so_letras((to_jsonb(p) || coalesce(to_jsonb(f), '{}'))->>e.campo)) as mais) m on r.id is not null \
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
    let p = t.split_once(' ').filter(|(a, _)| {
        matches!(
            *a,
            "dr" | "dra" | "doutor" | "doutora" | "enf" | "sr" | "sra" | "dona" | "senhor" | "senhora"
        )
    });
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
            // A célula só se repete na mensagem quando se prova nome de serviço ou de gente: o resto quem lê é quem vê prontuário.
            ([_], None) if tem_a_forma(Assunto::Servico, &que, &Volta::default()) => {
                l.erro = Some(format!("A clínica não tem o tipo de atendimento \"{que}\"."));
            }
            ([_], None) => l.erro = Some("A clínica não tem este tipo de atendimento.".into()),
            ([], _) if tem_a_forma(Assunto::Gente, &quem, &Volta::default()) => {
                l.erro = Some(format!("Não achei \"{quem}\" entre quem atende."));
            }
            ([], _) => l.erro = Some("Não achei quem atende este horário na equipe.".into()),
            _ => l.erro = Some(format!("Há mais de uma pessoa chamada \"{quem}\". Use o nome inteiro.")),
        }
    }
}

/// A mesma pessoa duas vezes na planilha: fica a primeira linha, com o que a outra tem a mais.
async fn repetidas_no_arquivo(tx: &mut Tx, id: Uuid, tipo: &str) -> Resposta<()> {
    let abas = abas_de(tx, id).await?;
    let animais = tipo == "pacientes" && so_de_animal(tx).await?;
    let chaves: &[&str] = match tipo {
        "agenda" => &["(dados->>'paciente_id') || (dados->>'profissional_id') || (dados->>'inicio')"],
        "procedimentos" => &["sem_acento(dados->>'nome')"],
        _ if animais => &[
            "(dados->>'cpf') || sem_acento(dados->>'nome')",
            "sem_acento(dados->>'nome') || (dados->>'nascimento')",
        ],
        _ => &["dados->>'cpf'", "sem_acento(dados->>'nome') || (dados->>'nascimento')"],
    };
    for chave in chaves {
        // O CPF da mãe, ou do pai de mesmo nome, na linha do filho: o primeiro nome ou o nascimento diz que são duas
        // pessoas, e quem traz a planilha responde.
        let mesmo_nome = if *chave == "dados->>'cpf'" {
            "split_part(sem_acento(dados->>'nome'), ' ', 1) = first_value(split_part(sem_acento(dados->>'nome'), ' ', 1)) over w \
               and coalesce(dados->>'nascimento' = first_value(dados->>'nascimento') over w, true)"
        } else {
            "true"
        };
        // Uma passada só, sem juntar a tabela com ela mesma: vinte mil linhas acabaram de chegar, o banco ainda não
        // tem estatística delas, e a junção saía com um plano que não terminava.
        // Texto fixo: as chaves são as três listas acima. Com CPF diferente, não é a mesma pessoa.
        let (n, primeira): (Vec<i32>, Vec<i32>) = sqlx::query_as::<_, (i32, i32)>(sqlx::AssertSqlSafe(format!(
            "select n, primeira from (select n, first_value(n) over w as primeira, dados->>'cpf' as cpf, first_value(dados->>'cpf') over w as dela, \
                     {mesmo_nome} as mesmo \
                   from importacao_linhas where importacao_id = $1 and situacao = 'nova' and {chave} is not null \
                   window w as (partition by {chave} order by n)) x \
             where n <> primeira and mesmo and coalesce(cpf, '') in ('', coalesce(dela, cpf, '')) order by n"
        )))
        .bind(id)
        .fetch_all(&mut **tx)
        .await?
        .into_iter()
        .unzip();
        for (n, primeira) in n.chunks(LOTE_REPETE).zip(primeira.chunks(LOTE_REPETE)) {
            if tipo == "pacientes" {
                soma_linhas(tx, id, n.iter().copied().zip(primeira.iter().copied()).collect()).await?;
            }
            let porque: Vec<String> = primeira
                .iter()
                .map(|p| {
                    let mais = if tipo == "pacientes" { " O que ela tem a mais vai junto." } else { "" };
                    format!("Repete a {}.{mais}", onde(&abas, *p))
                })
                .collect();
            sqlx::query(
                "update importacao_linhas l set situacao = 'repete', porque = x.porque, alvo_id = null \
                 from unnest($2::int[], $3::text[]) x(n, porque) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
            )
            .bind(id)
            .bind(n)
            .bind(porque)
            .execute(&mut **tx)
            .await?;
        }
    }
    if tipo == "pacientes" && !animais {
        parecidas_no_arquivo(tx, id, &abas).await?;
        cpf_de_um_so(tx, id).await?;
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

/// Dois horários do arquivo que não cabem juntos na agenda de quem atende: entra o que vem antes no arquivo, e a prévia já
/// diz isso do outro. Sem esta conta, ela promete horário que a agenda não aceita.
async fn batem_no_arquivo(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    let abas = abas_de(tx, id).await?;
    let l: Vec<(i32, String, Option<Uuid>, time::OffsetDateTime, time::OffsetDateTime)> = sqlx::query_as(
        "select l.n, l.dados->>'profissional_id', d.sala_id, (l.dados->>'inicio')::timestamptz, (l.dados->>'fim')::timestamptz \
         from importacao_linhas l join profissionais d on d.id = (l.dados->>'profissional_id')::uuid \
         where l.importacao_id = $1 and l.situacao = 'nova' order by l.n",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    // De cada pessoa e de cada sala, os horários que já ficaram, pelo começo. Os que ficaram não se sobrepõem.
    type Ficou = BTreeMap<time::OffsetDateTime, (time::OffsetDateTime, i32)>;
    let mut ficou: HashMap<String, Ficou> = HashMap::new();
    let (mut n, mut porque) = (vec![], vec![]);
    for (linha, quem, sala, inicio, fim) in l {
        let chaves: Vec<String> = [Some(quem), sala.map(|s| s.to_string())].into_iter().flatten().collect();
        let bate = chaves.iter().find_map(|k| {
            let (_, (ate, qual)) = ficou.get(k)?.range(..fim).next_back()?;
            (*ate > inicio).then_some(*qual)
        });
        if let Some(qual) = bate {
            n.push(linha);
            porque.push(format!("Não cabe: começa antes de acabar o horário da {}, com o mesmo profissional ou na mesma sala.", onde(&abas, qual)));
            continue;
        }
        for k in chaves {
            ficou.entry(k).or_default().insert(inicio, (fim, linha));
        }
    }
    sqlx::query(
        "update importacao_linhas l set situacao = 'erro', porque = x.porque from unnest($2::int[], $3::text[]) x(n, porque) \
         where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(id)
    .bind(n)
    .bind(porque)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn abas_de(tx: &mut Tx, id: Uuid) -> Resposta<Vec<DaAba>> {
    let J(a): J<Vec<DaAba>> = sqlx::query_scalar("select abas from importacoes where id = $1")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    Ok(a)
}

/// O que a segunda linha da mesma pessoa diz e a primeira não diz. O que as duas dizem diferente fica escrito: escolher
/// entre dois telefones é de quem conhece a pessoa.
fn soma(a: &mut Map<String, Value>, b: Map<String, Value>) {
    let mut mais: Vec<Value> = vec![];
    for (k, v) in b {
        let Some(tem) = a.get_mut(&k) else {
            a.insert(k, v);
            continue;
        };
        match (k.as_str(), tem, v) {
            (_, Value::Array(x), Value::Array(y)) => {
                for v in y {
                    let quem = |v: &Value| {
                        limpo(
                            &v.get("substancia")
                                .unwrap_or(v)
                                .as_str()
                                .map_or_else(|| v.to_string(), str::to_owned),
                        )
                    };
                    if !x.iter().any(|x| quem(x) == quem(&v)) {
                        x.push(v);
                    }
                }
            }
            ("remedios", Value::String(x), Value::String(y)) if limpo(x) != limpo(&y) => {
                x.push_str("; ");
                x.push_str(&y);
            }
            ("parece", ..) => {}
            (k, Value::String(x), Value::String(y))
                if limpo(x).replace(' ', "") != limpo(&y).replace(' ', "") =>
            {
                let nome = campos("pacientes").iter().find(|c| c.campo.id == k).map_or(k, |c| c.campo.nome);
                mais.push(json!([format!("{nome} em outra linha"), y]));
            }
            _ => {}
        }
    }
    if !mais.is_empty()
        && let Value::Array(s) = a.entry("sobra").or_insert_with(|| json!([]))
    {
        s.extend(mais);
    }
}

/// Junta cada linha na primeira da mesma pessoa, na ordem do arquivo.
async fn soma_linhas(tx: &mut Tx, id: Uuid, pares: Vec<(i32, i32)>) -> Resposta<()> {
    let todas: Vec<i32> = pares.iter().flat_map(|p| [p.0, p.1]).collect();
    let mut dados: HashMap<i32, Map<String, Value>> = sqlx::query_as::<_, (i32, J<Map<String, Value>>)>(
        "select n, dados from importacao_linhas where importacao_id = $1 and n = any($2) and dados is not null",
    )
    .bind(id)
    .bind(todas)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|(n, J(d))| (n, d))
    .collect();
    let mut mudaram = BTreeSet::new();
    for (n, primeira) in pares {
        let Some(b) = dados.remove(&n) else { continue };
        if let Some(a) = dados.get_mut(&primeira) {
            soma(a, b);
            mudaram.insert(primeira);
        }
    }
    let n: Vec<i32> = mudaram.into_iter().collect();
    let d: Vec<Value> = n.iter().map(|n| Value::Object(dados.remove(n).unwrap_or_default())).collect();
    sqlx::query(
        "update importacao_linhas l set dados = x.dados from unnest($2::int[], $3::jsonb[]) x(n, dados) \
         where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(id)
    .bind(n)
    .bind(d)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// O que se compara de duas linhas. Vazio é o que a planilha não disse.
#[derive(sqlx::FromRow)]
struct Quem {
    n: i32,
    nome: String,
    cpf: String,
    nascimento: String,
    fone: String,
    /// Já se sabe que é de uma ficha daqui, ou a pergunta já está feita.
    ja: bool,
}

impl Quem {
    fn outra(&self, x: &Self, pelo_cpf: bool) -> bool {
        let difere = |a: &str, b: &str| !a.is_empty() && !b.is_empty() && a != b;
        let primeiro = |t: &str| t.split(' ').next().unwrap_or("").to_owned();
        let nasceu = difere(&self.nascimento, &x.nascimento);
        // O mesmo CPF com o mesmo primeiro nome e outro nascimento pode ser o filho com o CPF do pai: pergunta.
        difere(&self.cpf, &x.cpf) || nasceu && (!pelo_cpf || primeiro(&self.nome) != primeiro(&x.nome))
    }
}

/// Duas linhas que podem ser a mesma pessoa, sem prova: o mesmo nome, o mesmo CPF com outro nome, ou o mesmo celular com o
/// mesmo primeiro nome. Ninguém é juntado: quem traz a planilha diz, antes de entrar. Dois CPF ou dois nascimentos
/// diferentes já dizem que são duas pessoas.
async fn parecidas_no_arquivo(tx: &mut Tx, id: Uuid, abas: &[DaAba]) -> Resposta<()> {
    let linhas: Vec<Quem> = sqlx::query_as(
        "select n, coalesce(sem_acento(dados->>'nome'), '') as nome, coalesce(dados->>'cpf', '') as cpf, \
           coalesce(dados->>'nascimento', '') as nascimento, \
           coalesce(right(nullif(regexp_replace(dados->>'telefone', '\\D', '', 'g'), ''), 8), '') as fone, \
           alvo_id is not null or dados ? 'parece' as ja \
         from importacao_linhas where importacao_id = $1 and situacao = 'nova' order by n",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    type Chave = fn(&Quem) -> Option<String>;
    let cada: [(Chave, &str); 3] = [
        (
            |q| (!q.cpf.is_empty()).then(|| q.cpf.clone()),
            "Tem o mesmo CPF da {}, e o nome ou o nascimento é outro.",
        ),
        (|q| (!q.nome.is_empty()).then(|| q.nome.clone()), "Tem o mesmo nome da {}."),
        (
            |q| {
                (!q.fone.is_empty()).then(|| format!("{} {}", q.nome.split(' ').next().unwrap_or(""), q.fone))
            },
            "Tem o mesmo telefone e o mesmo primeiro nome da {}.",
        ),
    ];
    let mut dita: BTreeSet<i32> = linhas.iter().filter(|q| q.ja).map(|q| q.n).collect();
    for (i, (chave, porque)) in cada.into_iter().enumerate() {
        let mut antes: HashMap<String, Vec<&Quem>> = HashMap::new();
        let mut l: Vec<(i32, i32)> = vec![];
        for q in &linhas {
            let Some(k) = chave(q) else { continue };
            let de_antes = antes.entry(k).or_default();
            if !dita.contains(&q.n)
                && let Some(x) = de_antes.iter().find(|x| !q.outra(x, i == 0))
            {
                l.push((q.n, x.n));
                dita.insert(q.n);
            }
            de_antes.push(q);
        }
        for l in l.chunks(LOTE_REPETE) {
            sqlx::query(
                "update importacao_linhas l set dados = l.dados || jsonb_build_object('parece', x.p), porque = concat_ws(' ', x.porque, l.porque) \
                 from unnest($2::int[], $3::int[], $4::text[]) x(n, p, porque) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
            )
            .bind(id)
            .bind(l.iter().map(|x| x.0).collect::<Vec<_>>())
            .bind(l.iter().map(|x| x.1).collect::<Vec<_>>())
            .bind(l.iter().map(|x| porque.replace("{}", &onde(abas, x.1))).collect::<Vec<_>>())
            .execute(&mut **tx)
            .await?;
        }
    }
    Ok(())
}

/// As respostas de quem é quem. A mesma pessoa de uma ficha leva a ela o que a linha tem a mais; a mesma de outra linha
/// soma nela; outra pessoa ganha a própria ficha. Devolve `false` se havia pergunta e não veio resposta.
pub async fn responde(
    tx: &mut Tx,
    id: Uuid,
    outra: Option<&(dyn Fn(i32) -> bool + Send + Sync)>,
) -> Resposta<bool> {
    let l: Vec<(i32, Option<Uuid>, Option<i32>)> = sqlx::query_as(
        "select n, alvo_id, (dados->>'parece')::int from importacao_linhas \
         where importacao_id = $1 and situacao = 'nova' and (alvo_id is not null or dados ? 'parece') order by n",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(true);
    }
    let Some(outra) = outra else { return Ok(false) };
    let abas = abas_de(tx, id).await?;
    // Para onde cada linha já respondida foi: a ficha, ou a linha que ficou.
    let mut foi: HashMap<i32, Result<Uuid, i32>> = HashMap::new();
    let (mut outras, mut da_ficha, mut da_linha) = (vec![], (vec![], vec![], vec![]), vec![]);
    for (n, alvo, parece) in l {
        if outra(n) {
            outras.push(n);
            continue;
        }
        let onde_ = match (alvo, parece) {
            (Some(a), _) => Ok(a),
            (None, Some(p)) => foi.get(&p).copied().unwrap_or(Err(p)),
            (None, None) => continue,
        };
        foi.insert(n, onde_);
        match onde_ {
            Ok(a) => {
                da_ficha.0.push(n);
                da_ficha.1.push(a);
                da_ficha.2.push("Você disse que é a mesma pessoa da ficha que já existe.");
            }
            Err(p) => da_linha.push((n, p)),
        }
    }
    sqlx::query(
        "update importacao_linhas set alvo_id = null, dados = dados - 'parece', porque = null where importacao_id = $1 and n = any($2)",
    )
    .bind(id)
    .bind(&outras)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "update importacao_linhas l set alvo_id = x.alvo, dados = l.dados - 'parece', porque = x.porque, situacao = 'completa' \
         from unnest($2::int[], $3::uuid[], $4::text[]) x(n, alvo, porque) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(id)
    .bind(da_ficha.0)
    .bind(da_ficha.1)
    .bind(da_ficha.2)
    .execute(&mut **tx)
    .await?;
    for l in da_linha.chunks(LOTE_REPETE) {
        soma_linhas(tx, id, l.to_vec()).await?;
        sqlx::query(
            "update importacao_linhas l set situacao = 'repete', porque = x.porque from unnest($2::int[], $3::text[]) x(n, porque) \
             where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
        )
        .bind(id)
        .bind(l.iter().map(|x| x.0).collect::<Vec<_>>())
        .bind(
            l.iter()
                .map(|x| format!("Você disse que é a mesma pessoa da {}. O que ela tem a mais vai junto.", onde(&abas, x.1)))
                .collect::<Vec<_>>(),
        )
        .execute(&mut **tx)
        .await?;
    }
    if !so_de_animal(tx).await? {
        cpf_de_um_so(tx, id).await?;
    }
    Ok(true)
}

/// Duas pessoas com o mesmo CPF: o número é de uma delas. A ficha nova entra sem ele, e ele fica escrito nela.
async fn cpf_de_um_so(tx: &mut Tx, id: Uuid) -> Resposta<()> {
    // As linhas primeiro, e a troca depois pelo número delas: numa planilha grande, juntar as duas contas passa do tempo.
    let l: Vec<(i32, String)> = sqlx::query_as(
        "select x.n, x.cpf from (select n, n <> first_value(n) over (partition by dados->>'cpf' order by n) as repete, \
               dados->>'cpf' as cpf, alvo_id is null and not dados ? 'parece' as sabe \
             from importacao_linhas where importacao_id = $1 and situacao = 'nova' and dados ? 'cpf') x \
         where x.sabe and (x.repete or x.cpf in (select p.cpf from pacientes p where p.cpf is not null and p.junto_de is null))",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(());
    }
    let (n, cpf): (Vec<i32>, Vec<String>) = l.into_iter().unzip();
    sqlx::query(
        "update importacao_linhas l set dados = l.dados - 'cpf' || jsonb_build_object('sobra', coalesce(l.dados->'sobra', '[]') \
             || jsonb_build_array(jsonb_build_array('CPF que é também de outra pessoa', x.cpf))), \
           porque = concat_ws(' ', l.porque, 'O CPF é também de outra pessoa. Ficou escrito na ficha, fora do campo.') \
         from unnest($2::int[], $3::text[]) x(n, cpf) where l.importacao_id = $1 and l.n = any($2) and l.n = x.n",
    )
    .bind(id)
    .bind(n)
    .bind(cpf)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

const ENTRA_PACIENTES: &str = "with x as (select * from unnest($3::int[], $4::uuid[], $5::jsonb[]) x(n, id, dados)), \
     p as (insert into pacientes (clinica_id, id, nome, nome_social, nascimento, cpf, telefone, email, convenio, convenio_validade) \
       select $1, x.id, r.nome, r.nome_social, r.nascimento, r.cpf, r.telefone, r.email, r.convenio, r.convenio_validade \
       from x cross join lateral jsonb_populate_record(null::pacientes, x.dados) r on conflict do nothing returning id), \
     f as (insert into pacientes_ficha (clinica_id, paciente_id, cep, rua, numero, complemento, bairro, cidade, uf, mae, sexo, \
             responsavel_nome, responsavel_cpf, responsavel_parentesco, responsavel_telefone, emergencia_nome, emergencia_telefone, carteirinha, conheceu, observacao) \
       select $1, x.id, r.cep, r.rua, r.numero, r.complemento, r.bairro, r.cidade, r.uf, r.mae, r.sexo, r.responsavel_nome, \
         r.responsavel_cpf, r.responsavel_parentesco, r.responsavel_telefone, r.emergencia_nome, r.emergencia_telefone, r.carteirinha, r.conheceu, r.observacao \
       from x cross join lateral jsonb_populate_record(null::pacientes_ficha, x.dados) r \
       where x.id in (select id from p) and x.dados - '{nome,nome_social,nascimento,cpf,telefone,email,convenio,convenio_validade,codigo,alergias,remedios,talvez,sobra,abertas,saude}'::text[] <> '{}') \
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

/// Depois das fichas novas, o que as linhas de quem já tinha ficha têm a mais.
async fn completa(tx: &mut Tx, c: &Clinica, id: Uuid, quem: Uuid) -> Resposta<i64> {
    let l: Vec<(i32, Uuid, Option<String>, Value)> = sqlx::query_as(
        "select n, alvo_id, porque, dados from importacao_linhas \
         where importacao_id = $1 and situacao = 'completa' and alvo_id is not null order by n limit $2",
    )
    .bind(id)
    .bind(LOTE_ENTRA)
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return Ok(0);
    }
    let quantas = l.len() as i64;
    completa_fichas(tx, c, (id, quem), l).await?;
    Ok(quantas)
}

async fn entra(tx: &mut Tx, c: &Clinica, id: Uuid, tipo: &str, quem: Uuid) -> Resposta<i64> {
    let l: Vec<(i32, Value)> = sqlx::query_as(
        "select n, dados from importacao_linhas where importacao_id = $1 and situacao = 'nova' order by n limit $2",
    )
    .bind(id)
    .bind(if tipo == "agenda" { LOTE_AGENDA } else { LOTE_ENTRA })
    .fetch_all(&mut **tx)
    .await?;
    if l.is_empty() {
        return completa(tx, c, id, quem).await;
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
        if tipo == "procedimentos" {
            return Ok(());
        }
        let extras: Vec<(i32, &Value)> = n
            .iter()
            .copied()
            .zip(dados)
            .filter(|(_, d)| {
                ["alergias", "remedios", "talvez", "sobra", "abertas", "saude", "codigo", "confere"]
                    .iter()
                    .any(|k| d.get(*k).is_some())
            })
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
        // Na agenda o que entrou é o horário, e o que veio escrito ao lado é de quem vem nele.
        let dono = |n: i32, d: &Value| {
            let alvo = *foram.get(&n)?;
            if tipo == "agenda" { d.get("paciente_id")?.as_str()?.parse().ok() } else { Some(alvo) }
        };
        let l: Vec<(i32, Uuid, &Value)> =
            extras.into_iter().filter_map(|(n, d)| Some((n, dono(n, d)?, d))).collect();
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
