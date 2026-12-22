-- Alicerce: clínicas, pessoas, sessões, módulos, pacientes e histórico.
-- Regra de ouro: toda tabela com dado de clínica tem clinica_id na frente da chave e passa por proteger().

create extension if not exists btree_gist;
create extension if not exists unaccent;

-- O servidor troca para este papel em toda conexão. Ele não é dono de nada e não pula a segurança por linha.
do $$ begin
  create role silvea_app nologin nobypassrls;
exception when duplicate_object or unique_violation then null; end $$;
grant usage on schema public to silvea_app;

create function clinica_atual() returns uuid language sql stable parallel safe
  return nullif(current_setting('app.clinica', true), '')::uuid;

create function sem_acento(t text) returns text language sql immutable parallel safe strict
  return lower(public.unaccent('public.unaccent'::regdictionary, t));

-- Liga o isolamento por clínica numa tabela. `direitos` é o que o servidor pode fazer nela.
create function proteger(tabela regclass, direitos text default 'select, insert, update, delete') returns void
language plpgsql as $$
begin
  execute format('alter table %s enable row level security', tabela);
  execute format('alter table %s force row level security', tabela);
  execute format('create policy da_clinica on %s using (clinica_id = (select clinica_atual())) with check (clinica_id = (select clinica_atual()))', tabela);
  execute format('grant %s on %s to silvea_app', direitos, tabela);
end $$;
revoke execute on function proteger(regclass, text) from public;

create function nao_muda() returns trigger language plpgsql as $$
begin
  raise exception 'registro de % não pode ser alterado', tg_table_name using errcode = 'restrict_violation';
end $$;

create table clinicas (
  id uuid primary key,
  slug text not null unique check (slug ~ '^[a-z0-9]([a-z0-9-]{0,38}[a-z0-9])?$'),
  dominio text unique,
  nome text not null,
  cor text not null check (cor ~ '^#[0-9A-Fa-f]{6}$'),
  suave text not null check (suave ~ '^#[0-9A-Fa-f]{6}$'),
  logo text,
  fuso text not null default 'America/Sao_Paulo',
  ativa boolean not null default true,
  criada_em timestamptz not null default now()
);
-- Sem force: só a função abaixo, que é do dono, enxerga clínica antes de saber qual é.
alter table clinicas enable row level security;
create policy a_propria on clinicas using (id = (select clinica_atual()));
grant select on clinicas to silvea_app;

create function clinica_por_endereco(p_slug text, p_dominio text) returns setof clinicas
language sql stable security definer set search_path = public, pg_temp as $$
  select * from clinicas where ativa and (slug = p_slug or dominio = p_dominio) limit 1
$$;
revoke execute on function clinica_por_endereco(text, text) from public;
grant execute on function clinica_por_endereco(text, text) to silvea_app;

create table usuarios (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null,
  email text not null check (email = lower(email)),
  cargo text not null check (cargo in ('Recepcao','Profissional','Enfermagem','Financeiro','Gerencia')),
  senha_hash text not null,
  pin_hash text,
  permissoes_mais bigint not null default 0,
  permissoes_menos bigint not null default 0,
  ativo boolean not null default true,
  senha_erros smallint not null default 0,
  senha_presa_ate timestamptz,
  pin_erros smallint not null default 0,
  pin_preso_ate timestamptz,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  unique (clinica_id, email)
);
select proteger('usuarios', 'select, insert, update');

create table sessoes (
  clinica_id uuid not null,
  token_hash bytea not null check (octet_length(token_hash) = 32),
  usuario_id uuid not null,
  agente text,
  criada_em timestamptz not null default now(),
  vista_em timestamptz not null default now(),
  expira_em timestamptz not null,
  primary key (clinica_id, token_hash),
  foreign key (clinica_id, usuario_id) references usuarios on delete cascade
);
create index sessoes_do_usuario on sessoes (clinica_id, usuario_id);
select proteger('sessoes');

-- Só guarda o que a clínica mudou. Sem linha, vale o padrão do código (nucleo::modulos).
create table modulos_clinica (
  clinica_id uuid not null references clinicas,
  modulo text not null,
  estado text not null check (estado in ('desligado','ligado','teste')),
  cargos text[] not null default '{}',
  usuarios uuid[] not null default '{}',
  porcentagem smallint not null default 100 check (porcentagem between 0 and 100),
  versao int not null default 1,
  primary key (clinica_id, modulo)
);
select proteger('modulos_clinica');

create table salas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null,
  ordem smallint not null default 0,
  ativa boolean not null default true,
  primary key (clinica_id, id)
);
select proteger('salas');

create table profissionais (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  usuario_id uuid,
  nome text not null,
  curto text not null,
  conselho text,
  sala_id uuid,
  ordem smallint not null default 0,
  ativo boolean not null default true,
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios,
  foreign key (clinica_id, sala_id) references salas
);
create unique index profissional_do_usuario on profissionais (clinica_id, usuario_id) where usuario_id is not null;
select proteger('profissionais');

create table pacientes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 160),
  nome_social text,
  nascimento date,
  cpf text check (cpf ~ '^\d{11}$'),
  telefone text,
  email text,
  convenio text,
  convenio_validade date,
  versao int not null default 1,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id)
);
create unique index paciente_cpf on pacientes (clinica_id, cpf) where cpf is not null;
select proteger('pacientes', 'select, insert, update');

-- Busca por começo de qualquer palavra do nome. Trigrama não serve: com segurança por linha o Postgres
-- não usa índice de operador que não é leakproof. Comparação de texto em collate "C" é.
create table paciente_palavras (
  clinica_id uuid not null,
  palavra text collate "C" not null,
  paciente_id uuid not null,
  primary key (clinica_id, palavra, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes on delete cascade
);
create index palavras_do_paciente on paciente_palavras (clinica_id, paciente_id);
select proteger('paciente_palavras');

create function indexa_paciente() returns trigger language plpgsql as $$
begin
  if tg_op = 'UPDATE' then
    delete from paciente_palavras where clinica_id = new.clinica_id and paciente_id = new.id;
  end if;
  insert into paciente_palavras
  select new.clinica_id, p, new.id
  from (select distinct unnest(string_to_array(sem_acento(new.nome || ' ' || coalesce(new.nome_social, '')), ' ')) p) x
  where length(p) > 1;
  return null;
end $$;
create trigger indexa_ao_criar after insert on pacientes for each row execute function indexa_paciente();
create trigger indexa_ao_mudar after update of nome, nome_social on pacientes for each row
  when (old.nome is distinct from new.nome or old.nome_social is distinct from new.nome_social)
  execute function indexa_paciente();

create table auditoria (
  clinica_id uuid not null,
  id uuid not null,
  quando timestamptz not null default now(),
  usuario_id uuid,
  acao text not null,
  alvo text not null,
  alvo_id uuid,
  detalhe jsonb,
  primary key (clinica_id, id)
);
create index auditoria_do_alvo on auditoria (clinica_id, alvo_id, id) where alvo_id is not null;
create trigger auditoria_fixa before update or delete on auditoria for each row execute function nao_muda();
select proteger('auditoria', 'select, insert');
