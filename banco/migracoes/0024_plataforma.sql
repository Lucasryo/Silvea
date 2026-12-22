-- Plataforma: o lado do Silvea, que cria e cuida das clínicas. Outro papel no banco, sem acesso a paciente.
-- O que ela alcança está todo nesta folha. Tabela nova de clínica nasce fechada para ela.

do $$ begin
  create role silvea_plataforma nologin nobypassrls;
exception when duplicate_object or unique_violation then null; end $$;
grant usage on schema public to silvea_plataforma;

-- Marca da clínica: a gerência muda só estas colunas da própria linha.
alter table clinicas
  add column subtitulo text check (length(subtitulo) <= 80),
  add column selo boolean not null default true,
  add column endereco text check (length(endereco) <= 200),
  add column cnpj text check (cnpj ~ '^[0-9A-Z]{12}[0-9]{2}$'),
  add column cnes text check (cnes ~ '^[0-9]{7}$'),
  -- Quem escreve é o gatilho do contrato. A equipe lê e baixa, não escreve.
  add column suspensa boolean not null default false,
  add column versao int not null default 1,
  add constraint logo_curta check (length(logo) <= 65536),
  -- Endereços que são nossos. `painel` abriria a plataforma.
  add constraint slug_reservado check (slug not in
    ('painel','www','api','app','admin','silvea','plataforma','ajuda','suporte','status','mail','email','ftp','localhost'));
grant update (nome, subtitulo, cor, suave, logo, selo, endereco, cnpj, cnes, versao) on clinicas to silvea_app;

-- Tabela sem clínica: os planos à venda são os mesmos para todo mundo. O preço ainda não foi decidido, por isso zero.
create table planos (
  id text primary key,
  nome text not null,
  preco bigint not null check (preco >= 0),
  usuarios_ate int
);
insert into planos values ('essencial', 'Essencial', 0, 5), ('clinica', 'Clínica', 0, 25), ('rede', 'Rede', 0, null);

create table contratos (
  clinica_id uuid primary key references clinicas,
  plano_id text not null references planos,
  situacao text not null default 'implantacao' check (situacao in ('implantacao','ativa','atencao','suspensa','encerrada')),
  passo smallint not null default 1 check (passo between 1 and 5),
  area text check (length(area) between 2 and 80),
  -- O que a gerência da clínica lê quando a situação pede atenção.
  aviso text check (length(aviso) between 3 and 300),
  responsavel text not null check (length(responsavel) between 2 and 120),
  desde date not null default current_date,
  versao int not null default 1,
  check (situacao not in ('suspensa','encerrada') or aviso is not null)
);
alter table contratos enable row level security;
alter table contratos force row level security;
create policy da_clinica on contratos to silvea_app using (clinica_id = (select clinica_atual()));
create policy da_plataforma on contratos to silvea_plataforma using (true) with check (true);
grant select on contratos to silvea_app;
grant select on planos to silvea_app, silvea_plataforma;
grant select, insert, update on contratos to silvea_plataforma;
create policy da_plataforma on clinicas to silvea_plataforma using (true) with check (true);
grant select, insert on clinicas to silvea_plataforma;

-- Um lugar só para dizer que a clínica está parada: o contrato. A clínica leva uma cópia, lida junto do endereço.
create function contrato_suspende() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', new.clinica_id::text, true);
  update clinicas set suspensa = new.situacao in ('suspensa','encerrada') where id = new.clinica_id;
  return null;
end $$;
create trigger suspende after insert or update of situacao on contratos for each row execute function contrato_suspende();

-- Tabelas sem clínica: quem trabalha no Silvea não é de clínica nenhuma, e a sessão dela também não.
-- O servidor das clínicas (silvea_app) não lê nenhuma das três.
create table plataforma_usuarios (
  id uuid primary key,
  nome text not null check (length(nome) between 2 and 120),
  email text not null unique check (email = lower(email)),
  senha_hash text not null,
  ativo boolean not null default true
);
grant select on plataforma_usuarios to silvea_plataforma;
create table plataforma_sessoes (
  token_hash bytea primary key check (octet_length(token_hash) = 32),
  usuario_id uuid not null references plataforma_usuarios on delete cascade,
  expira_em timestamptz not null
);
create index plataforma_sessoes_vencidas on plataforma_sessoes (expira_em);
grant select, insert, delete on plataforma_sessoes to silvea_plataforma;
-- Tentativas de entrar, como em `entradas`: vale para qualquer e-mail, exista ou não.
create table plataforma_entradas (
  chave bytea primary key check (octet_length(chave) = 32),
  erros smallint not null default 1,
  presa_ate timestamptz,
  em timestamptz not null default now()
);
grant select, insert, update, delete on plataforma_entradas to silvea_plataforma;

create table plataforma_historico (
  id uuid primary key,
  quando timestamptz not null default now(),
  usuario_id uuid not null,
  acao text not null,
  -- Vazia quando a ação não é sobre uma clínica, como entrar.
  clinica_id uuid,
  detalhe jsonb
);
create index historico_da_clinica on plataforma_historico (clinica_id, id desc) where clinica_id is not null;
alter table plataforma_historico enable row level security;
alter table plataforma_historico force row level security;
create policy da_plataforma on plataforma_historico to silvea_plataforma using (true) with check (true);
create trigger plataforma_historico_fixo before update or delete on plataforma_historico for each row execute function nao_muda();
grant select, insert on plataforma_historico to silvea_plataforma;

-- Contagens de uso por clínica, sem abrir nenhum dado. É a única janela da plataforma para dentro.
create function uso_da_clinica(p_clinica uuid) returns table (usuarios bigint, modulos text[], usada_em timestamptz)
language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  return query select
    (select count(*) from usuarios u where u.clinica_id = p_clinica and u.ativo),
    -- Só o que a clínica mudou, como "estoque desligado". O padrão mora no código.
    (select coalesce(array_agg(m.modulo || ' ' || m.estado), '{}') from modulos_clinica m where m.clinica_id = p_clinica),
    (select max(s.vista_em) from sessoes s where s.clinica_id = p_clinica);
end $$;
revoke execute on function uso_da_clinica(uuid) from public;
grant execute on function uso_da_clinica(uuid) to silvea_plataforma;

-- Primeira pessoa da clínica nova e as listas para a agenda abrir. A plataforma cria uma vez, e nunca mais mexe em
-- gente: repetir só troca a senha inicial enquanto ninguém entrou, para o caso de a resposta ter se perdido.
create function prepara_clinica(p_clinica uuid, p_id uuid, p_nome text, p_email text, p_senha_hash text) returns boolean
language plpgsql security definer set search_path = public, pg_temp as $$
begin
  perform set_config('app.clinica', p_clinica::text, true);
  if exists (select 1 from usuarios where clinica_id = p_clinica) then
    if exists (select 1 from auditoria where clinica_id = p_clinica)
       or (select count(*) from usuarios where clinica_id = p_clinica) > 1 then
      return false;
    end if;
    update usuarios set senha_hash = p_senha_hash where clinica_id = p_clinica and email = lower(p_email);
    return found;
  end if;
  insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash)
  values (p_clinica, p_id, p_nome, lower(p_email), 'Gerencia', p_senha_hash);
  insert into salas (clinica_id, id, nome, ordem) values (p_clinica, gen_random_uuid(), 'Consultório 1', 1);
  insert into tipos_atendimento (clinica_id, id, nome, duracao_min, ordem)
  select p_clinica, gen_random_uuid(), t.nome, t.dura, t.ordem
  from (values ('Consulta', 45, 1), ('Retorno', 30, 2), ('Procedimento', 30, 3)) t(nome, dura, ordem);
  insert into horarios_clinica (clinica_id, dia, de_min, ate_min) select p_clinica, d, 480, 1080 from generate_series(1, 5) d;
  insert into canais (clinica_id, id, nome) values (p_clinica, p_id, 'Equipe');
  insert into canal_pessoas (clinica_id, canal_id, usuario_id) values (p_clinica, p_id, p_id);
  return true;
end $$;
revoke execute on function prepara_clinica(uuid, uuid, text, text, text) from public;
grant execute on function prepara_clinica(uuid, uuid, text, text, text) to silvea_plataforma;
