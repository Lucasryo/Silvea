//! Quem lê um período inteiro espera a vez da clínica dele. Aqui uma clínica de um ano de trabalho pede cada rota de
//! leitura, e o que se conta são linhas lidas no banco, não tempo: dá o mesmo em máquina vazia e em máquina cheia.
//! Uma rota nova que só lê muito com um campo na busca que não está em [`BUSCAS`] passa sem ser vista: ponha o campo lá.

use sqlx::{PgPool, Row};

use super::*;

/// O que a clínica semeada tem de mais comprido é o ano: nove mil horários. Ler um terço disso é ler meses.
const MUITO: i64 = 3_000;

/// Fica aberto enquanto a tela estiver, e só lê a agenda do dia.
const VIVO: &str = "/ao-vivo";

/// Cada rota se pede sem nada na busca e com todos os campos de período que as rotas usam.
const BUSCAS: [&str; 3] = [
    "",
    "?de={antes}&ate={hoje}&dia={hoje}&ano={ano}&mes={mes}",
    "?de={antes}&ate={hoje}&ano={ano}&q=ana&busca=ana",
];

/// Lê muito, e não precisa de vez: o motivo ao lado.
const LE_E_PODE: &[(&str, &str)] = &[
    ("/caixa", "é a tela do balcão, que pede um dia: quem recebe não espera o relatório de outra pessoa"),
    ("/municipios", "a lista de cidades do país é pequena, igual para todos, e não cresce com a clínica"),
];

const SEMEIA: &str = "
set app.clinica = '{c}';
insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) values ('{c}', '{c}', 'Consulta', 15, 20000);
insert into procedimentos (clinica_id, id, nome, preco) values ('{c}', '{c}', 'Consulta', 20000);
insert into convenios (clinica_id, id, nome) values ('{c}', '{c}', 'Convênio Exemplo');
insert into pacientes (clinica_id, id, nome, nascimento, telefone, convenio_id, convenio)
  select '{c}', md5('p' || n)::uuid, (array['Ana','Bruno','Carla','Davi','Elisa'])[1 + n % 5] || ' ' || (array['Lima','Moura','Nunes','Prado'])[1 + n % 4] || ' ' || n,
    date '1950-01-01' + n * 9, '(11) 9' || lpad((n * 7919)::text, 8, '0'), case when n % 2 = 0 then '{c}'::uuid end, case when n % 2 = 0 then 'Convênio Exemplo' end
  from generate_series(1, 2000) n;
insert into pacientes (clinica_id, id, nome, nascimento) select '{c}', md5('r' || n)::uuid, nome, nascimento from pacientes, generate_series(1, 1) n
  where clinica_id = '{c}' and id = md5('p1')::uuid;
create temp table h as select n, md5('h' || n)::uuid as id, md5('p' || 1 + n % 2000)::uuid as paciente, (1 + n % 2000) % 2 = 0 as convenio,
    date_trunc('day', now()) - make_interval(days => 1 + n / 25) + make_interval(hours => 11, mins => 15 * (n % 25)) as inicio from generate_series(1, 9000) n;
analyze h; analyze pacientes;
insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, chegou_em, comecou_em, terminou_em, criado_por)
  select '{c}', id, paciente, '{prof}', '{c}', inicio, inicio + interval '15 minutes', 'finalizado', inicio, inicio, inicio + interval '14 minutes', '{quem}' from h;
insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, comecou_em, encerrado_em, encerrado_por, resumo_hash)
  select '{c}', id, paciente, '{prof}', id, 'encerrado', 'Retorno sem queixa.', inicio, inicio + interval '14 minutes', '{quem}', sha256('x') from h;
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, compromisso_id, criado_por)
  select '{c}', id, 'entrada', 'confirmado', 'Consulta', 'atendimentos', 20000, 'pix', inicio::date, inicio::date, inicio, '{quem}', paciente, id, '{quem}' from h where not convenio;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, lancamento_id, dia, valor, situacao, recebido_em)
  select '{c}', md5('o' || n)::uuid, '{prof}', paciente, '{c}', id, id, inicio::date, 20000, 'recebido', inicio::date from h where not convenio on conflict do nothing;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, convenio_id, compromisso_id, dia, valor, situacao)
  select '{c}', md5('o' || n)::uuid, '{prof}', paciente, '{c}', '{c}', id, inicio::date, 9000, 'aguarda' from h where convenio on conflict do nothing;
insert into auditoria (clinica_id, id, quando, usuario_id, acao, alvo, alvo_id) select '{c}', md5('a' || n)::uuid, inicio, '{quem}', 'marcou', 'compromisso', id from h;
insert into mensagens (clinica_id, id, paciente_id, texto, situacao, sair_em, aprovada_por, enviada_em, assunto, assunto_id)
  select '{c}', md5('m' || n)::uuid, paciente, 'Sua consulta é amanhã.', 'enviada', inicio, '{quem}', inicio, 'confirmacao', id from h;
";

/// O id que faz a rota ler: a ficha, quem atende, o convênio. O resto fica com um que não existe.
fn cheio(caminho: &str, c: &apoio::Casa) -> String {
    let id = if caminho.starts_with("/pacientes/") { c.paciente } else { c.id };
    caminho.replacen("{id}", &id.to_string(), 1).replace("{profissional_id}", &c.profissional.to_string())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_le_muito_espera_a_vez(dono: PgPool) {
    let b = Banca::nova_com(dono, |app| todas(app, "/nao-existe", Ia::nova(None, None))).await;
    tudo_ligado(&b).await;
    let casa = &b.casas[0];
    let quem = &casa.pessoas[&Cargo::Profissional];
    let sql = SEMEIA
        .replace("{c}", &casa.id.to_string())
        .replace("{prof}", &casa.profissional.to_string())
        .replace("{quem}", &quem.id.to_string());
    // Numa conexão só: a tabela de apoio é dela.
    let mut con = b.dono.acquire().await.unwrap();
    for parte in sql.split(";\n") {
        sqlx::raw_sql(sqlx::AssertSqlSafe(parte.to_owned()))
            .execute(&mut *con)
            .await
            .unwrap_or_else(|e| panic!("{e}\n{parte}"));
    }
    sqlx::query("update usuarios set permissoes_mais = (1::bigint << 62) - 1 where id = $1")
        .bind(quem.id)
        .execute(&mut *con)
        .await
        .unwrap();
    sqlx::raw_sql("vacuum analyze").execute(&mut *con).await.unwrap();
    b.app.esquece_pessoa(casa.id, quem.id).await;
    let datas = sqlx::query(
        "select (h - 360)::text, h::text, to_char(h - 20, 'YYYY-MM'), extract(year from h - 20)::int::text \
           from (select (now() at time zone 'America/Sao_Paulo')::date h) x",
    )
    .fetch_one(&mut *con)
    .await
    .unwrap();
    let data = |i: usize| datas.get::<String, _>(i);

    // Cada conexão guarda a conta dela e só a entrega quando quer: aqui todas entregam, e só então se lê.
    let lidas = async || -> i64 {
        let mut todas = vec![];
        for _ in 0..b.app.config.conexoes {
            todas.push(b.app.banco.acquire().await.unwrap());
        }
        for con in &mut todas {
            sqlx::query("select pg_stat_force_next_flush()").execute(&mut **con).await.unwrap();
        }
        drop(todas);
        sqlx::query_scalar(
            "select coalesce(sum(seq_tup_read + coalesce(idx_tup_fetch, 0)), 0)::bigint from pg_stat_user_tables",
        )
        .fetch_one(&b.dono)
        .await
        .unwrap()
    };
    let cookie = format!("silvea_sessao={}", quem.token);
    let (mut medidas, mut responderam) = (vec![], 0);
    for (metodo, caminho) in do_codigo(&fontes()).into_keys() {
        if metodo != "GET" || caminho.starts_with("/plataforma") || caminho == VIVO {
            continue;
        }
        let url = endereco(&cheio(&caminho, casa));
        let (mut maior, mut certo) = (0, false);
        for busca in BUSCAS {
            let busca = busca
                .replace("{antes}", &data(0))
                .replace("{hoje}", &data(1))
                .replace("{mes}", &data(2))
                .replace("{ano}", &data(3));
            let antes = lidas().await;
            let st = b.pede_cru(casa.slug, Some(&cookie), "GET", &format!("{url}{busca}"), None).await.0;
            maior = maior.max(lidas().await - antes);
            certo |= st.is_success();
        }
        responderam += usize::from(certo);
        medidas.push((maior, caminho));
    }
    medidas.sort();
    medidas.reverse();
    let da_lista = |c: &str| nucleo::limites::le_muito(c) || LE_E_PODE.iter().any(|(x, _)| *x == c);
    let fora: Vec<String> = medidas
        .iter()
        .filter(|(n, c)| *n >= MUITO && !da_lista(c))
        .map(|(n, c)| format!("{n} linhas: {c}"))
        .collect();
    assert!(
        fora.is_empty(),
        "leem meses de dados e não esperam a vez da clínica. Ponha em LE_MUITO, em nucleo/src/limites.rs, ou faça ler menos:\n{}",
        fora.join("\n")
    );
    assert!(responderam > 150, "só {responderam} responderam: a medida não vale");
}
