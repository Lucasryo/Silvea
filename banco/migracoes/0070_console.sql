-- O console de quem cuida da Silvea: erros agrupados, registro dos pedidos que importam, alertas que viram incidente,
-- auditoria que denuncia quem mexeu nela, papéis da equipe e chaves de leitura.
-- Continua valendo a regra da 0024: nada aqui guarda paciente, prontuário, agenda nem quem da clínica fez o pedido.
-- Endereço é o desenho da rota, e texto de erro chega limpo de número, nome entre aspas e e-mail (nucleo::diario).

-- 1. Papéis da equipe. Quem já entra continua podendo tudo.
alter table plataforma_usuarios add column papel text not null default 'dono'
  check (papel in ('dono','operacao','atendimento','financeiro','leitura'));
grant update (papel) on plataforma_usuarios to silvea_plataforma;
alter table plataforma_sessoes
  add column id uuid not null default gen_random_uuid() unique,
  add column criada_em timestamptz not null default now(),
  add column vista_em timestamptz not null default now(),
  add column origem text check (length(origem) <= 45),
  add column aparelho text check (length(aparelho) <= 60);
grant update (vista_em) on plataforma_sessoes to silvea_plataforma;

-- 2. Auditoria encadeada: cada linha leva o resumo da anterior. Trocar, tirar ou pôr uma no meio quebra dali em diante.
-- Só apagar as últimas passa despercebido, e por isso o selo do fim aparece na tela e sai na exportação.
alter table plataforma_historico
  add column n bigint, add column elo bytea, add column origem text check (length(origem) <= 45),
  add column aparelho text check (length(aparelho) <= 60);
create function historico_texto(h plataforma_historico) returns bytea language sql stable set search_path = public, pg_temp as $$
  select convert_to(jsonb_build_array(h.n, h.id, extract(epoch from h.quando), h.usuario_id, h.acao, h.clinica_id,
    h.detalhe, h.origem, h.aparelho)::text, 'UTF8')
$$;
create function historico_elo() returns trigger language plpgsql set search_path = public, pg_temp as $$
declare antes record;
begin
  -- Um por vez: dois elos presos na mesma linha partiriam a corrente.
  perform pg_advisory_xact_lock(7083, 1);
  select h.n, h.elo into antes from plataforma_historico h where h.n is not null order by h.n desc limit 1;
  new.n := coalesce(antes.n, 0) + 1;
  new.elo := sha256(coalesce(antes.elo, ''::bytea) || historico_texto(new));
  return new;
end $$;
alter table plataforma_historico disable trigger plataforma_historico_fixo;
alter table plataforma_historico no force row level security;
do $$
declare h plataforma_historico; anterior bytea := ''::bytea; i bigint := 0;
begin
  for h in select * from plataforma_historico order by id loop
    i := i + 1;
    h.n := i;
    anterior := sha256(anterior || historico_texto(h));
    update plataforma_historico set n = i, elo = anterior where id = h.id;
  end loop;
end $$;
alter table plataforma_historico force row level security;
alter table plataforma_historico enable trigger plataforma_historico_fixo;
alter table plataforma_historico alter column n set not null, alter column elo set not null;
create unique index historico_em_ordem on plataforma_historico (n);
create index historico_de_quem on plataforma_historico (usuario_id, id desc);
create index historico_do_erro on plataforma_historico ((detalhe->>'erro')) where detalhe ? 'erro';
create trigger plataforma_historico_corrente before insert on plataforma_historico
  for each row execute function historico_elo();
-- Refaz a conta desde a primeira. `quebrou` é a primeira linha que não confere.
create function confere_historico() returns table (total bigint, quebrou bigint, selo text)
language sql stable set search_path = public, pg_temp as $$
  with t as (
    select h.n, h.elo, row_number() over (order by h.n) as i,
      sha256(coalesce(lag(h.elo) over (order by h.n), ''::bytea) || historico_texto(h)) as certo
    from plataforma_historico h)
  select count(*), min(t.n) filter (where t.elo <> t.certo or t.n <> t.i),
    (select encode(u.elo, 'hex') from plataforma_historico u order by u.n desc limit 1) from t
$$;

-- 3. Um registro por pedido que importa: o que falhou, foi recusado ou demorou, e um de cada cinquenta dos normais.
create table plataforma_registros (
  -- O número do pedido. Quem viu o erro na tela lê os oito primeiros para a Silvea.
  id uuid primary key,
  em timestamptz not null default now(),
  nivel text not null check (nivel in ('erro','lotado','recusado','lento','aviso','normal')),
  servidor text not null check (length(servidor) <= 60),
  versao text not null check (length(versao) <= 40),
  metodo text not null check (length(metodo) <= 10),
  rota text not null check (length(rota) <= 200),
  status smallint not null,
  ms int not null,
  codigo text check (length(codigo) <= 60),
  texto text check (length(texto) <= 400),
  clinica_id uuid,
  aparelho text check (length(aparelho) <= 60),
  -- Só a rede, sem o fim do endereço, e só em tentativa de entrar recusada.
  origem text check (length(origem) <= 45),
  erro_id uuid
);
create index registros_no_tempo on plataforma_registros (em desc, id);
create index registros_da_clinica on plataforma_registros (clinica_id, em desc) where clinica_id is not null;
create index registros_do_erro on plataforma_registros (erro_id, em desc) where erro_id is not null;

-- 4. O mesmo defeito mil vezes é um erro só, com começo, fim e dono.
create table plataforma_erros (
  id uuid primary key,
  impressao bytea not null unique check (octet_length(impressao) = 32),
  origem text not null check (origem in ('servidor','tela','tarefa')),
  titulo text not null check (length(titulo) between 1 and 400),
  onde text not null check (length(onde) <= 200),
  pilha text check (length(pilha) <= 2000),
  primeira timestamptz not null default now(),
  ultima timestamptz not null default now(),
  vezes bigint not null default 0,
  versao_primeira text not null,
  versao_ultima text not null,
  estado text not null default 'aberto' check (estado in ('aberto','resolvido','ignorado')),
  resolvido_em timestamptz,
  -- Cheia quando a correção sai só na próxima versão: esta aqui continua falhando sem reabrir.
  resolvido_na text,
  voltou_em timestamptz,
  dono_id uuid references plataforma_usuarios,
  versao int not null default 1
);
create index erros_por_estado on plataforma_erros (estado, ultima desc);
create table plataforma_erros_horas (
  erro_id uuid not null references plataforma_erros on delete cascade,
  hora timestamptz not null,
  vezes int not null,
  primary key (erro_id, hora)
);
create table plataforma_erros_clinicas (
  erro_id uuid not null references plataforma_erros on delete cascade,
  clinica_id uuid not null,
  vezes int not null,
  ultima timestamptz not null default now(),
  primary key (erro_id, clinica_id)
);

-- 5. Cada caminho do sistema, hora a hora. `faixas` conta quantos pedidos couberam em cada tempo (nucleo::medidas).
create table plataforma_rotas_horas (
  hora timestamptz not null,
  rota text not null check (length(rota) between 1 and 200),
  pedidos int not null,
  falhas int not null,
  recusados int not null,
  soma_ms bigint not null,
  faixas int[] not null,
  primary key (hora, rota)
);
-- O dia fechado, para a disponibilidade de meses e o crescimento do banco.
create table plataforma_dias (
  dia date primary key,
  pedidos bigint not null,
  falhas bigint not null,
  recusas bigint not null,
  p95_ms int not null,
  -- Minutos em que algum servidor deu notícia, e os que deveria ter dado.
  no_ar int not null,
  esperados int not null,
  banco_mb int not null
);
-- O que roda sozinho: quando rodou, se deu certo e de quanto em quanto tempo deveria.
create table plataforma_tarefas (
  nome text not null check (length(nome) between 2 and 60),
  servidor text not null check (length(servidor) <= 60),
  ultima timestamptz not null default now(),
  certo boolean not null,
  ms int not null,
  cada_s int not null,
  falhas int not null default 0,
  primary key (nome, servidor)
);

-- 6. Regras de alerta. Sem linha, vale o padrão do código (plataforma::alertas).
create table plataforma_regras (
  id text primary key check (length(id) between 2 and 40),
  ligada boolean not null default true,
  limite int check (limite between 1 and 1000000),
  silencio_ate timestamptz,
  versao int not null default 1
);
create table plataforma_incidentes (
  id uuid primary key,
  regra text not null check (length(regra) <= 40),
  -- De quem é: o servidor, o erro ou a clínica. Um aberto por vez para cada.
  chave text not null default '' check (length(chave) <= 80),
  nivel text not null check (nivel in ('mal','olhar')),
  titulo text not null check (length(titulo) between 3 and 200),
  texto text not null check (length(texto) <= 1000),
  recurso text,
  erro_id uuid,
  abriu_em timestamptz not null default now(),
  visto_em timestamptz not null default now(),
  fechou_em timestamptz,
  assumido_em timestamptz,
  assumido_por uuid references plataforma_usuarios,
  -- Vai para a página de situação. Só quando alguém decide.
  publico boolean not null default false,
  avisou_abriu timestamptz,
  avisou_fechou timestamptz,
  versao int not null default 1
);
create unique index incidente_aberto on plataforma_incidentes (regra, chave) where fechou_em is null;
create index incidentes_recentes on plataforma_incidentes (abriu_em desc);
create table plataforma_incidentes_notas (
  id uuid primary key,
  incidente_id uuid not null references plataforma_incidentes,
  quando timestamptz not null default now(),
  usuario_id uuid references plataforma_usuarios,
  situacao text not null check (situacao in ('investigando','identificado','acompanhando','resolvido')),
  texto text not null check (length(texto) between 3 and 600),
  publico boolean not null default false
);
create index notas_do_incidente on plataforma_incidentes_notas (incidente_id, id);
-- Para onde o alerta sai. O endereço é segredo: quem o tem escreve no canal. Fica fechado no cofre.
create table plataforma_canais (
  id uuid primary key,
  nome text not null check (length(nome) between 2 and 60),
  tipo text not null check (tipo in ('slack','discord','outro')),
  segredo bytea not null,
  dica text not null check (length(dica) <= 120),
  -- `olhar` recebe tudo; `mal` só o que é para já.
  nivel text not null default 'mal' check (nivel in ('mal','olhar')),
  ativo boolean not null default true,
  ultimo_em timestamptz,
  ultimo_erro text check (length(ultimo_erro) <= 200),
  versao int not null default 1
);

-- 7. Chaves de leitura, para o painel de fora, o cofre de auditoria e a planilha. Guarda só o resumo.
create table plataforma_chaves (
  id uuid primary key,
  nome text not null check (length(nome) between 2 and 60),
  resumo bytea not null unique check (octet_length(resumo) = 32),
  comeco text not null check (length(comeco) between 4 and 16),
  alcance text[] not null check (array_length(alcance, 1) between 1 and 4),
  criada_por uuid not null references plataforma_usuarios,
  criada_em timestamptz not null default now(),
  expira_em timestamptz not null,
  usada_em timestamptz,
  usos bigint not null default 0,
  cortada_em timestamptz
);

do $$ declare t text; begin
  foreach t in array array['plataforma_registros','plataforma_erros','plataforma_erros_horas','plataforma_erros_clinicas'] loop
    execute format('alter table %I enable row level security', t);
    execute format('alter table %I force row level security', t);
    execute format('create policy da_plataforma on %I to silvea_plataforma using (true) with check (true)', t);
  end loop;
end $$;
grant select, insert, delete on plataforma_registros to silvea_plataforma;
grant select, insert, update, delete on plataforma_erros, plataforma_erros_horas, plataforma_erros_clinicas,
  plataforma_rotas_horas, plataforma_dias, plataforma_tarefas to silvea_plataforma;
grant select, insert, update on plataforma_regras, plataforma_incidentes, plataforma_chaves to silvea_plataforma;
grant select, insert on plataforma_incidentes_notas to silvea_plataforma;
grant select, insert, update, delete on plataforma_canais to silvea_plataforma;

-- 8. Contas por clínica, sem abrir nenhum dado: gente, segundo fator, sessões abertas e espaço dos arquivos.
create function contas_das_clinicas() returns table (clinica_id uuid, pessoas bigint, com_fator bigint, sessoes bigint, arquivos_mb bigint, presas bigint)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select k.id from clinicas k loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id,
      (select count(*) from usuarios u where u.clinica_id = c.id and u.ativo),
      (select count(*) from fatores f join usuarios u on u.clinica_id = f.clinica_id and u.id = f.usuario_id and u.ativo
         where f.clinica_id = c.id and f.ligado_em is not null),
      (select count(*) from sessoes s where s.clinica_id = c.id and s.expira_em > now()),
      (select coalesce(sum(a.tamanho), 0)::bigint / 1048576 from anexos a where a.clinica_id = c.id and a.situacao = 'pronto'),
      (select count(*) from entradas e where e.clinica_id = c.id and e.presa_ate > now());
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
revoke execute on function contas_das_clinicas() from public;
grant execute on function contas_das_clinicas() to silvea_plataforma;

-- 9. As consultas que mais pesam, no desenho delas e sem os valores. Só quem manda no servidor do banco dá esta
-- leitura: na instalação ela já vem de `entrega/papeis.sh`, e sem ela a tela diz que o banco não conta.
do $$ begin
  grant pg_read_all_stats to silvea_plataforma;
exception when insufficient_privilege then null;
end $$;
