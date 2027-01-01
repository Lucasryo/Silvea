//! Clínicas de mentira com volume de verdade. Tudo sai de `generate_series`, dentro do próprio banco.

use std::{str::FromStr, time::Instant};

use sqlx::{AssertSqlSafe, ConnectOptions, Connection, PgConnection, postgres::PgConnectOptions};

use crate::{Opcoes, POR_CLINICA, PROFISSIONAIS, Resultado};

/// Senha `silvea-exemplo` e PIN `2468`, os mesmos de `banco/exemplo.sql`.
const SENHA_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$2wPFmDC9oOu13MzGf2/S1A$jsf85e+vG4RvWAWF3rjGf4/C2XcEUGwdSSMGR/kVQdk";
const PIN_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$mKRErtOrqV54Q/rpwCyZJw$TDQ9TIgrAyha1CSVP5JfKUAP+qNJ4HO1/oxXH5tj9jo";

/// Um remédio que esbarra na alergia semeada, um de cada folha. Os mesmos ids de `banco/exemplo.sql`.
const REMEDIOS: &str = "
insert into medicamentos (id, nome, busca, unidade, tipo, substancias)
  select md5('med/' || n)::uuid, n, sem_acento(n), 'comprimido', t, s::text[] from (values
    ('Amoxicilina 500 mg', 'antibiotico', '{amoxicilina,penicilina}'), ('Paracetamol 500 mg', 'simples', '{paracetamol}'),
    ('Losartana 50 mg', 'simples', '{losartana}'), ('Sertralina 50 mg', 'controlado', '{sertralina}')) x(n, t, s)
  on conflict do nothing;
";

const FUNCOES: &str = "
create function pg_temp.cid(c int, k int, n bigint) returns uuid language sql immutable as $$
  select (lpad(to_hex(c), 8, '0') || '-' || lpad(to_hex(k), 4, '0') || '-7000-8000-' || lpad(to_hex(n), 12, '0'))::uuid $$;
create function pg_temp.sorte(n bigint, ate int) returns int language sql immutable as $$
  select (((hashint8(n)::bigint + 2147483648) * 31 + n) % ate)::int $$;
";

/// `{c}` é o número da clínica, `{pac}` os pacientes, `{antes}` e `{depois}` os dias de agenda.
const CLINICA: &str = "
insert into clinicas (id, slug, nome)
  values (pg_temp.cid({c}, 0, 0), 'carga-' || lpad('{c}', 3, '0'), 'Clínica de carga {c}');
select set_config('app.clinica', pg_temp.cid({c}, 0, 0)::text, true);
insert into salas (clinica_id, id, nome, ordem)
  select clinica_atual(), pg_temp.cid({c}, 3, n), 'Consultório ' || n, n from generate_series(1, {prof}) n;
insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash, pin_hash)
  select clinica_atual(), pg_temp.cid({c}, 1, n), 'Pessoa ' || n, 'u' || n || '@carga-' || lpad('{c}', 3, '0') || '.exemplo',
         case when n <= {prof} then 'Profissional' when n <= 14 then 'Enfermagem' when n <= 34 then 'Recepcao'
              when n <= 37 then 'Financeiro' else 'Gerencia' end, '{senha}', '{pin}'
  from generate_series(1, {gente}) n;
insert into profissionais (clinica_id, id, usuario_id, nome, curto, sala_id, ordem, conselho)
  select clinica_atual(), pg_temp.cid({c}, 2, n), pg_temp.cid({c}, 1, n), 'Dra. Pessoa ' || n, 'Dra. ' || n, pg_temp.cid({c}, 3, n), n, 'CRM ' || 100000 + n || ' SP'
  from generate_series(1, {prof}) n;
insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem, preco)
  select clinica_atual(), pg_temp.cid({c}, 4, n), (array['Consulta','Retorno','Exame'])[n], 30, n, 15000 + n * 5000 from generate_series(1, 3) n;
insert into procedimentos (clinica_id, id, nome, preco)
  select clinica_atual(), pg_temp.cid({c}, 12, n), (array['Consulta','Retorno','Exame'])[n], 15000 + n * 5000 from generate_series(1, 3) n;
insert into profissional_tipos (clinica_id, profissional_id, tipo_id)
  select clinica_atual(), pg_temp.cid({c}, 2, p), pg_temp.cid({c}, 4, t) from generate_series(1, {prof}) p, generate_series(1, 3) t;
insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min)
  select clinica_atual(), pg_temp.cid({c}, 10, p * 100 + d * 10 + h), pg_temp.cid({c}, 2, p), d, 480 + h * 360, 720 + h * 360
  from generate_series(1, {prof}) p, generate_series(0, 6) d, generate_series(0, 1) h;
insert into pacientes (clinica_id, id, nome, nascimento, telefone, convenio, convenio_validade, criado_em)
  select clinica_atual(), pg_temp.cid({c}, 5, n),
         (array['Ana','Bruno','Carla','Daniel','Elisa','Fábio','Helena','Igor','Joana','Lucas','Marcos','Marina','Nair','Otávio',
                'Paula','Rafael','Rosa','Sofia','Teresa','Vera'])[1 + pg_temp.sorte(n, 20)] || ' ' ||
         (array['Almeida','Amaral','Barros','Cardoso','Coelho','Duarte','Farias','Gomes','Lacerda','Lima','Matos','Moura','Nunes',
                'Pires','Prado','Ramos','Rocha','Silva','Souza','Vidal'])[1 + pg_temp.sorte(n * 7 + 1, 20)] || ' ' ||
         (array['de Assis','Batista','Campos','Dias','Esteves','Freitas','Guerra','Machado','Neves','Teles'])[1 + pg_temp.sorte(n * 13 + 2, 10)],
         date '1940-01-01' + pg_temp.sorte(n * 3, 27000), '(11) 9' || lpad((n * 7919 % 100000000)::text, 8, '0'),
         case when n % 3 = 0 then null else 'Convênio Exemplo' end, case when n % 3 = 0 then null else current_date + (n % 400)::int end,
         now() - make_interval(days => pg_temp.sorte(n * 17, 900), mins => pg_temp.sorte(n, 600))
  from generate_series(1, {pac}) n;
insert into alergias (clinica_id, id, paciente_id, substancia, gravidade, registrada_por)
  select clinica_atual(), pg_temp.cid({c}, 11, n), pg_temp.cid({c}, 5, n), 'Penicilina', 'grave', pg_temp.cid({c}, 1, 1)
  from generate_series(1, {pac}, 9) n;

create temp table vagas on commit drop as
  select ((d + 1000)::bigint * 8 + p) * 16 + s n, d, p, s,
         ((now() at time zone 'America/Sao_Paulo')::date + d + make_interval(mins => 480 + s * 30 + (s / 8) * 120)) at time zone 'America/Sao_Paulo' inicio
  from generate_series(-{antes}, {depois}) d, generate_series(1, {prof}) p, generate_series(0, 15) s
  where d = 0 or extract(dow from (now() at time zone 'America/Sao_Paulo')::date + d) <> 0;
-- As tabelas acabaram de encher e ninguém contou as linhas: sem isto o Postgres junta uma a uma, e leva minutos.
set local enable_nestloop = off;
delete from vagas where pg_temp.sorte(n, 100) >= case when d <= 0 then 85 when d <= 14 then 60 else 30 end;
insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao,
                          chegou_em, comecou_em, terminou_em, motivo, criado_por, criado_em)
  select clinica_atual(), pg_temp.cid({c}, 6, n), pg_temp.cid({c}, 5, 1 + pg_temp.sorte(n * 5, {pac})), pg_temp.cid({c}, 2, p),
         pg_temp.cid({c}, 3, p), pg_temp.cid({c}, 4, 1 + n % 3), inicio, inicio + interval '30 minutes', st,
         case when st in ('chegou','atendimento','finalizado') then inicio - interval '8 minutes' end,
         case when st in ('atendimento','finalizado') then inicio end,
         case when st = 'finalizado' then inicio + interval '28 minutes' end,
         case when st = 'cancelado' then 'Pediu para mudar' end, pg_temp.cid({c}, 1, 15), inicio - interval '9 days'
  from (select *, case when d < 0 then case when pg_temp.sorte(n * 11, 100) < 90 then 'finalizado' when pg_temp.sorte(n * 11, 100) < 96 then 'faltou' else 'cancelado' end
                       when d > 0 then case when n % 2 = 0 then 'confirmado' else 'marcado' end
                       when s < 3 then 'finalizado' when s = 3 then 'atendimento' when s = 4 then 'chegou'
                       when n % 2 = 0 then 'confirmado' else 'marcado' end st from vagas) x;
insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id, situacao, texto, marcas,
                          comecou_em, encerrado_em, encerrado_por, resumo_hash)
  select clinica_id, pg_temp.cid({c}, 7, n), paciente_id, profissional_id, id, 'encerrado', texto,
         '[{\"id\":\"m1\",\"regiao\":\"lombar\",\"lado\":\"direito\",\"tipo\":\"dor\",\"forca\":6,\"desde\":\"uma semana\",\"nota\":\"\"}]',
         inicio, terminou_em, pg_temp.cid({c}, 1, p), sha256(convert_to(texto, 'UTF8'))
  from (select c.*, v.n, v.p, 'Queixa: dor nas costas há ' || (1 + v.n % 9) || ' dias, piora ao sentar.' || E'\\n' ||
               'Exame: ' || repeat('marcha normal, força preservada, sem sinal de alarme. ', 6 + (v.n % 8)::int) || E'\\n' ||
               'Conduta: manter remédio, gelo no local e repouso relativo.' || E'\\n' || 'Orientações: voltar em 30 dias, antes se piorar.' texto
        from compromissos c join vagas v on c.id = pg_temp.cid({c}, 6, v.n) where c.situacao = 'finalizado') x;
insert into receitas (clinica_id, id, paciente_id, profissional_id, atendimento_id, situacao, itens, assinada_em, assinada_por, resumo_hash, criada_em)
  select clinica_id, pg_temp.cid({c}, 8, n), paciente_id, profissional_id, a.id, 'assinada',
         '[{\"nome\":\"Paracetamol 500 mg\",\"unidade\":\"comprimido\",\"tipo\":\"simples\",\"dose\":1,\"vezes\":3,\"se_precisar\":false,\"dias\":5,\"continuo\":false,\"folha\":\"simples\",\"instrucao\":\"1 comprimido a cada 8 horas, por 5 dias\",\"quantidade\":15}]',
         encerrado_em, encerrado_por, resumo_hash, comecou_em
  from vagas v join atendimentos a on a.id = pg_temp.cid({c}, 7, v.n) where v.n % 3 = 0;
insert into auditoria (clinica_id, id, quando, usuario_id, acao, alvo, alvo_id)
  select clinica_atual(), pg_temp.cid({c}, 9, n * 2 + a), inicio - interval '9 days', pg_temp.cid({c}, 1, 15 + n % 20),
         case a when 0 then 'marcou' else 'confirmou' end, 'compromisso', pg_temp.cid({c}, 6, n)
  from vagas, generate_series(0, 1) a;
-- O passado está pago, menos um em doze. Hoje ninguém pagou: é o que o balcão vai receber.
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em,
                         confirmado_por, paciente_id, compromisso_id, criado_por, criado_em)
  select clinica_id, pg_temp.cid({c}, 13, n), 'entrada', case when pago then 'confirmado' else 'previsto' end, 'Consulta', 'atendimentos',
         15000 + (1 + n % 3) * 5000, case when pago and n % 4 < 2 then 500 else 0 end,
         case when pago then (array['pix','credito','debito','dinheiro'])[1 + n % 4] end, dia, dia, case when pago then terminou_em end,
         case when pago then pg_temp.cid({c}, 1, 15 + n % 20) end, paciente_id, id, pg_temp.cid({c}, 1, 15), inicio
  from (select c.*, v.n, n % 12 <> 0 as pago, (c.inicio at time zone 'America/Sao_Paulo')::date as dia
        from compromissos c join vagas v on c.id = pg_temp.cid({c}, 6, v.n) where v.d < 0 and c.situacao = 'finalizado') x;
insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por,
                         criado_por, criado_em)
  select clinica_atual(), pg_temp.cid({c}, 14, 100000 + d), 'saida', case when d <= 0 then 'confirmado' else 'previsto' end,
         'Conta da casa', (array['aluguel','materiais','equipe'])[1 + abs(d) % 3], 40000 + abs(d) * 37, case when d <= 0 then 'boleto' end, q, q,
         case when d <= 0 then q + interval '12 hours' end, case when d <= 0 then pg_temp.cid({c}, 1, 35) end, pg_temp.cid({c}, 1, 35), now()
  from (select d, current_date + d as q from generate_series(-{antes}, 30) d) x;
insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, lancamento_id, dia, valor, taxa,
                      situacao, recebido_em)
  select clinica_id, pg_temp.cid({c}, 15, n), pg_temp.cid({c}, 2, p), paciente_id, pg_temp.cid({c}, 12, 1 + n % 3), compromisso_id, l.id,
         l.dia, valor, taxa, case l.situacao when 'confirmado' then 'recebido' else 'aguarda' end,
         case l.situacao when 'confirmado' then l.dia end
  from vagas v join lancamentos l on l.id = pg_temp.cid({c}, 13, v.n);
insert into mensagens (clinica_id, id, paciente_id, texto, situacao, sair_em, aprovada_por, enviada_em, assunto, assunto_id, criada_em)
  select clinica_id, pg_temp.cid({c}, 16, n), paciente_id, 'Oi! Sua consulta é amanhã. Responda 1 para confirmar.', 'enviada',
         c.inicio - interval '1 day', pg_temp.cid({c}, 1, 15), c.inicio - interval '1 day', 'confirmacao', c.id, c.inicio - interval '1 day'
  from compromissos c join vagas v on c.id = pg_temp.cid({c}, 6, v.n) where v.d <= 0 and v.n % 2 = 0;
";

/// O segredo da sessão é calculado, para quem mede não precisar entrar nem consultar o banco. Por isso este
/// comando recusa banco com clínica de verdade.
const SESSOES: &str = "
select set_config('app.clinica', pg_temp.cid({c}, 0, 0)::text, true);
insert into sessoes (clinica_id, token_hash, usuario_id, agente, expira_em)
  select clinica_atual(), sha256(convert_to(encode(sha256(convert_to('carga/{c}/' || n, 'UTF8')), 'hex'), 'UTF8')),
         pg_temp.cid({c}, 1, n), 'carga', now() + interval '7 days'
  from generate_series(1, {gente}) n
  on conflict (clinica_id, token_hash) do update set expira_em = excluded.expira_em;

-- Quem espera a vez com o celular na mão: os últimos horários de hoje, já com a data de nascimento conferida.
create temp table celulares on commit drop as
  select n, sha256(convert_to(encode(sha256(convert_to('carga/{c}/link/' || n, 'UTF8')), 'hex'), 'UTF8')) as link,
         sha256(convert_to(encode(sha256(convert_to('carga/{c}/passe/' || n, 'UTF8')), 'hex'), 'UTF8')) as passe
  from generate_series(1, {gente}) n;
delete from links where token_hash in (select link from celulares);
insert into links (clinica_id, token_hash, paciente_id, assunto, assunto_id, expira_em, passe_hash, aberto_em, aberturas, criado_por)
  select clinica_atual(), link, paciente_id, 'chegada', id, now() + interval '7 days', passe, now(), 1, pg_temp.cid({c}, 1, 15)
  from celulares join (
    select id, paciente_id, row_number() over (order by inicio desc, id) as n from compromissos
    where clinica_id = clinica_atual() and situacao in ('marcado', 'confirmado', 'chegou')
      and inicio >= date_trunc('day', now() at time zone 'America/Sao_Paulo') at time zone 'America/Sao_Paulo'
      and inicio < (date_trunc('day', now() at time zone 'America/Sao_Paulo') + interval '1 day') at time zone 'America/Sao_Paulo') c using (n)
  on conflict do nothing;
";

pub async fn semear(o: &Opcoes) -> Resultado<()> {
    let url = std::env::var("SILVEA_BANCO_DONO")
        .or_else(|_| std::env::var("SILVEA_BANCO"))
        .map_err(|_| "falta SILVEA_BANCO")?;
    let clinicas: u32 = o.pega("clinicas", 30)?;
    let pacientes: u32 = o.pega("pacientes", 5000)?;
    let dias = o.pega("meses", 6u32)? * 30;
    let opcoes = PgConnectOptions::from_str(&url)?.disable_statement_logging();

    let mut con = PgConnection::connect_with(&opcoes).await?;
    let de_verdade: i64 = sqlx::query_scalar(
        "select count(*) from clinicas where slug not in ('lumiar', 'aroeira', 'quintal', 'horta', 'vertice', 'ipe', 'alva') and slug !~ '^carga-[0-9]{3}$'",
    )
    .fetch_one(&mut con)
    .await?;
    if de_verdade > 0 {
        return Err("este banco tem clínica de verdade: a carga não entra aqui".into());
    }
    let ja: Vec<String> =
        sqlx::query_scalar("select slug from clinicas where slug like 'carga-%'").fetch_all(&mut con).await?;

    let comeco = Instant::now();
    sqlx::raw_sql(REMEDIOS).execute(&mut con).await?;
    let mut linhas = tokio::task::JoinSet::new();
    // Três de cada vez: o banco grava em paralelo e ainda sobra máquina para os outros.
    for l in 0..3 {
        let (opcoes, ja) = (opcoes.clone(), ja.clone());
        linhas.spawn(async move {
            let mut con = PgConnection::connect_with(&opcoes).await?;
            sqlx::raw_sql(FUNCOES).execute(&mut con).await?;
            for c in (l..clinicas).step_by(3) {
                let mut sql = String::new();
                if !ja.contains(&format!("carga-{c:03}")) {
                    sql.push_str(CLINICA);
                }
                sql.push_str(SESSOES);
                // Só entram números e os dois resumos fixos daqui de cima.
                let sql = sql
                    .replace("{c}", &c.to_string())
                    .replace("{pac}", &pacientes.to_string())
                    .replace("{antes}", &(dias * 2 / 3).to_string())
                    .replace("{depois}", &(dias / 3).to_string())
                    .replace("{prof}", &PROFISSIONAIS.to_string())
                    .replace("{gente}", &POR_CLINICA.to_string())
                    .replace("{senha}", SENHA_HASH)
                    .replace("{pin}", PIN_HASH);
                let mut tx = con.begin().await?;
                sqlx::raw_sql(AssertSqlSafe(sql)).execute(&mut *tx).await?;
                tx.commit().await?;
            }
            Ok::<_, sqlx::Error>(())
        });
    }
    while let Some(r) = linhas.join_next().await {
        r??;
    }
    // Sem isto o Postgres escolhe caminhos pensando que as tabelas estão vazias.
    sqlx::raw_sql("vacuum analyze").execute(&mut con).await?;
    let (pac, comp, atend, din, mb): (i64, i64, i64, i64, i64) = sqlx::query_as(
        "select (select reltuples::bigint from pg_class where oid = 'pacientes'::regclass), \
                (select reltuples::bigint from pg_class where oid = 'compromissos'::regclass), \
                (select reltuples::bigint from pg_class where oid = 'atendimentos'::regclass), \
                (select reltuples::bigint from pg_class where oid = 'lancamentos'::regclass), \
                pg_database_size(current_database()) / 1048576",
    )
    .fetch_one(&mut con)
    .await?;
    println!(
        "{clinicas} clínicas, {} pessoas, {pac} pacientes, {comp} compromissos, {atend} atendimentos, {din} lançamentos, {mb} MB em {:.0} s",
        clinicas * POR_CLINICA,
        comeco.elapsed().as_secs_f32()
    );
    Ok(())
}
