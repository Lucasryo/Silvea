-- Até onde vai o plano de cada clínica. Regra que não se discute: limite nunca impede atender, ler, prescrever, assinar
-- nem cobrar. Quem barra são só os gatilhos daqui, e nenhum deles mora em tabela de atendimento, receita, documento,
-- agenda nem caixa. Os nomes e o que acontece ao passar moram em nucleo::limites_plano.

create function limites_que_existem() returns text[] language sql immutable parallel safe
  return array['pessoas','profissionais','arquivos_mb','mensagens_mes','chamadas_dia','avisos','ia_mes'];

-- {recurso: teto}. Sem a chave, ou nulo, é sem limite.
create function tetos_certos(t jsonb) returns boolean language sql immutable parallel safe as $$
  select jsonb_typeof(t) = 'object' and not exists (
    select 1 from jsonb_each(t) e where not e.key = any(limites_que_existem())
      or case jsonb_typeof(e.value) when 'null' then false
              when 'number' then (e.value #>> '{}') !~ '^[0-9]{1,9}$' else true end)
$$;
-- {recurso: {teto, ate, motivo}}. `teto` nulo é sem limite para esta clínica; `ate` é o último dia em que vale.
create function excecoes_certas(t jsonb) returns boolean language sql immutable parallel safe as $$
  select jsonb_typeof(t) = 'object' and not exists (
    select 1 from jsonb_each(t) e where not e.key = any(limites_que_existem())
      or jsonb_typeof(e.value) <> 'object' or not e.value ?& array['teto','ate','motivo']
      or not tetos_certos(jsonb_build_object(e.key, e.value -> 'teto'))
      or coalesce(e.value ->> 'ate', '2000-01-01') !~ '^\d{4}-\d{2}-\d{2}$'
      or coalesce(length(e.value ->> 'motivo'), 0) not between 3 and 200)
$$;

alter table planos add column limites jsonb not null default '{}' check (tetos_certos(limites));
update planos set limites = jsonb_build_object('pessoas', usuarios_ate) where usuarios_ate is not null;
grant update (limites) on planos to silvea_plataforma;
-- `usuarios_ate` já existia e as telas de hoje escrevem nela. As duas andam juntas: quem mudar uma muda a outra.
create function plano_uma_conta_so() returns trigger language plpgsql as $$
begin
  if tg_op = 'INSERT' then
    if new.limites ? 'pessoas' then new.usuarios_ate := (new.limites ->> 'pessoas')::int;
    elsif new.usuarios_ate is not null then new.limites := new.limites || jsonb_build_object('pessoas', new.usuarios_ate); end if;
  elsif new.limites -> 'pessoas' is distinct from old.limites -> 'pessoas' then
    new.usuarios_ate := (new.limites ->> 'pessoas')::int;
  elsif new.usuarios_ate is distinct from old.usuarios_ate then
    new.limites := new.limites || jsonb_build_object('pessoas', new.usuarios_ate);
  end if;
  return new;
end $$;
create trigger plano_uma_conta_so before insert or update on planos for each row execute function plano_uma_conta_so();

-- O que foi combinado com uma clínica só, com motivo e, se for o caso, dia para acabar. Uma linha por clínica: quem
-- grava troca a combinação inteira, com a versão.
create table limites_clinica (
  clinica_id uuid primary key references clinicas,
  limites jsonb not null default '{}' check (excecoes_certas(limites)),
  mudou_em timestamptz not null default now(),
  versao int not null default 1
);
alter table limites_clinica enable row level security;
alter table limites_clinica force row level security;
create policy da_clinica on limites_clinica for select to silvea_app using (clinica_id = (select clinica_atual()));
create policy da_plataforma on limites_clinica to silvea_plataforma using (true) with check (true);
grant select on limites_clinica to silvea_app;
grant select, insert, update on limites_clinica to silvea_plataforma;

-- O que se gasta por dia e não tem linha própria para contar.
create table limites_usos (
  clinica_id uuid not null references clinicas,
  recurso text not null check (recurso = any(limites_que_existem())),
  dia date not null,
  quantos bigint not null default 0 check (quantos >= 0),
  primary key (clinica_id, recurso, dia)
);
select proteger('limites_usos', 'select, insert, update');

create index anexos_no_espaco on anexos (clinica_id) include (tamanho) where situacao = 'pronto';
create index mensagens_que_sairam on mensagens (clinica_id, enviada_em) where situacao = 'enviada';

create function fuso_da_clinica(p_clinica uuid) returns text language sql stable as $$
  select coalesce((select c.fuso from clinicas c where c.id = p_clinica), 'America/Sao_Paulo')
$$;

-- O teto que vale hoje. A exceção vence o plano; sem contrato, não há limite.
create function teto_do_limite(p_clinica uuid, p_recurso text) returns int language plpgsql stable as $$
declare x jsonb;
begin
  select l.limites -> p_recurso into x from limites_clinica l where l.clinica_id = p_clinica;
  if x is not null and (x ->> 'ate' is null or (x ->> 'ate')::date >= (now() at time zone 'America/Sao_Paulo')::date) then
    return (x ->> 'teto')::int;
  end if;
  return (select (p.limites ->> p_recurso)::int from contratos c join planos p on p.id = c.plano_id where c.clinica_id = p_clinica);
end $$;

-- Quanto já foi. Só conta, nunca abre: é o que a plataforma pode saber.
create function usado_do_limite(p_clinica uuid, p_recurso text) returns bigint language plpgsql stable as $$
declare z text; mes timestamptz;
begin
  case p_recurso
    when 'pessoas' then return (select count(*) from usuarios u where u.clinica_id = p_clinica and u.ativo);
    when 'profissionais' then return (select count(*) from profissionais p where p.clinica_id = p_clinica and p.ativo);
    when 'arquivos_mb' then
      return (select (coalesce(sum(a.tamanho), 0) + 1048575)::bigint / 1048576 from anexos a where a.clinica_id = p_clinica and a.situacao = 'pronto');
    when 'avisos' then
      -- A tabela é da migração das ligações.
      if to_regclass('public.ligacoes_avisos') is null then return 0; end if;
      return (select count(*) from ligacoes_avisos a where a.clinica_id = p_clinica);
    else null;
  end case;
  z := fuso_da_clinica(p_clinica);
  if p_recurso = 'chamadas_dia' then
    return coalesce((select u.quantos from limites_usos u
      where u.clinica_id = p_clinica and u.recurso = p_recurso and u.dia = (now() at time zone z)::date), 0);
  end if;
  mes := date_trunc('month', now() at time zone z) at time zone z;
  if p_recurso = 'mensagens_mes' then
    return (select count(*) from mensagens m where m.clinica_id = p_clinica and m.situacao = 'enviada' and m.enviada_em >= mes);
  end if;
  if p_recurso = 'ia_mes' then
    return (select count(*) from ia_pedidos i where i.clinica_id = p_clinica and i.criado_em >= mes);
  end if;
  raise exception 'limite desconhecido: %', p_recurso using errcode = 'invalid_parameter_value';
end $$;

-- Quando a conta volta a zero, para as que voltam.
create function limite_renova(p_clinica uuid, p_recurso text) returns timestamptz language plpgsql stable as $$
declare z text := fuso_da_clinica(p_clinica); agora timestamp := now() at time zone z;
begin
  return case when p_recurso = 'chamadas_dia' then (date_trunc('day', agora) + interval '1 day') at time zone z
              when p_recurso in ('mensagens_mes','ia_mes') then (date_trunc('month', agora) + interval '1 month') at time zone z end;
end $$;

-- Todos os limites da clínica do pedido, na ordem da tela.
create function limites_de_agora() returns table (recurso text, usado bigint, teto int, renova_em timestamptz) language sql stable as $$
  select r, usado_do_limite(clinica_atual(), r), teto_do_limite(clinica_atual(), r), limite_renova(clinica_atual(), r)
  from unnest(limites_que_existem()) with ordinality u(r, o) order by o
$$;

-- Os mesmos, de todas as clínicas ou de uma, para o painel da Silvea. É mais uma janela que só mostra contas.
-- `do_plano` é o teto sem a exceção.
create function limites_das_clinicas(p_clinica uuid default null)
returns table (clinica_id uuid, recurso text, usado bigint, teto int, do_plano int)
language plpgsql security definer set search_path = public, pg_temp as $$
declare c record; antes text := current_setting('app.clinica', true);
begin
  for c in select k.id from clinicas k where p_clinica is null or k.id = p_clinica loop
    perform set_config('app.clinica', c.id::text, true);
    return query select c.id, r, usado_do_limite(c.id, r), teto_do_limite(c.id, r),
        (select (p.limites ->> r)::int from contratos t join planos p on p.id = t.plano_id where t.clinica_id = c.id)
      from unnest(limites_que_existem()) with ordinality u(r, o) order by o;
  end loop;
  perform set_config('app.clinica', coalesce(antes, ''), true);
end $$;
revoke execute on function limites_das_clinicas(uuid) from public;
grant execute on function limites_das_clinicas(uuid) to silvea_plataforma;

-- Barra o que passou do teto. Depois de gravar, e não antes: repetir um pedido que já entrou não é mais um. Voltar um
-- passo sempre pode: quem saiu por engano volta, mesmo com a casa cheia.
create function barra_no_limite() returns trigger language plpgsql as $$
declare r text := tg_argv[0]; teto int;
begin
  if desfazendo() then return null; end if;
  teto := teto_do_limite(new.clinica_id, r);
  if teto is null then return null; end if;
  -- Dois ao mesmo tempo no último lugar: o segundo espera o primeiro e vê que encheu.
  perform pg_advisory_xact_lock(hashtextextended('limite/' || r || '/' || new.clinica_id, 0));
  if usado_do_limite(new.clinica_id, r) > teto then
    raise exception '%', format(case r
        when 'pessoas' then 'O plano da clínica vai até %s pessoas com acesso. Encerre um acesso parado ou fale com a Silvea.'
        when 'profissionais' then 'O plano da clínica vai até %s profissionais. Tire de uso quem saiu ou fale com a Silvea.'
        when 'avisos' then 'O plano da clínica vai até %s avisos. Apague um que não usa ou fale com a Silvea.'
        when 'ia_mes' then 'A clínica usou as %s ajudas da IA deste mês. O trabalho segue sem ela até o mês virar.'
        else 'A clínica chegou ao limite de %s do plano.' end, teto)
      using errcode = 'check_violation', constraint = 'limite_' || r;
  end if;
  return null;
end $$;
create trigger limite_ao_criar after insert on usuarios for each row when (new.ativo) execute function barra_no_limite('pessoas');
create trigger limite_ao_voltar after update of ativo on usuarios for each row when (new.ativo and not old.ativo) execute function barra_no_limite('pessoas');
create trigger limite_ao_criar after insert on profissionais for each row when (new.ativo) execute function barra_no_limite('profissionais');
create trigger limite_ao_voltar after update of ativo on profissionais for each row when (new.ativo and not old.ativo) execute function barra_no_limite('profissionais');
create trigger limite_ao_pedir after insert on ia_pedidos for each row execute function barra_no_limite('ia_mes');
do $$ begin
  if to_regclass('public.ligacoes_avisos') is not null then
    create trigger limite_ao_criar after insert on ligacoes_avisos for each row execute function barra_no_limite('avisos');
  end if;
end $$;
