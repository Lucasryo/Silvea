-- Relatórios, fechamento do dia (RDO) e opinião do paciente.

-- Minutos em que cada pessoa abriu a agenda, por dia: expediente menos folga, bloqueio e feriado.
-- Bloqueio por cima de bloqueio conta uma vez, porque a conta é de intervalos.
create function minutos_abertos(p_fuso text, p_de date, p_ate date)
returns table (profissional_id uuid, dia date, minutos bigint) language sql stable as $$
  with a as (
    select e.profissional_id, d.dia::date as dia, d.dia as de, d.dia + interval '1 day' as ate,
           range_agg(tsrange(d.dia + make_interval(mins => e.de_min), d.dia + make_interval(mins => e.ate_min))) as aberto
    from generate_series(p_de::timestamp, p_ate::timestamp, interval '1 day') d(dia)
    join expedientes e on e.dia = extract(dow from d.dia)
    join profissionais p on p.id = e.profissional_id and p.ativo
    where not exists (select 1 from feriados f where f.dia = d.dia::date)
    group by e.profissional_id, d.dia),
  b as materialized (
    select b.profissional_id, tsrange(b.inicio at time zone p_fuso, b.fim at time zone p_fuso) as fechado
    from bloqueios b where b.sala_id is null and b.fim > p_de::timestamp at time zone p_fuso
      and b.inicio < (p_ate + 1)::timestamp at time zone p_fuso)
  select a.profissional_id, a.dia, coalesce(sum(extract(epoch from upper(r) - lower(r)) / 60), 0)::bigint
  from a
  left join lateral unnest(a.aberto - coalesce(
    (select range_agg(b.fechado) from b
     where (b.profissional_id is null or b.profissional_id = a.profissional_id) and b.fechado && tsrange(a.de, a.ate)),
    '{}'::tsmultirange)) r on true
  group by a.profissional_id, a.dia
$$;

-- A foto do dia, tirada sozinha de madrugada. O que mudar depois aparece como mudança, nunca por cima.
create table rdo_fechados (
  clinica_id uuid not null references clinicas,
  dia date not null,
  numeros jsonb not null check (jsonb_typeof(numeros) = 'object'),
  fechado_em timestamptz not null default now(),
  primary key (clinica_id, dia)
);
create trigger rdo_fixo before update or delete on rdo_fechados for each row execute function nao_muda();
select proteger('rdo_fechados', 'select, insert');

-- Quem fecha o dia é o próprio servidor, sem ninguém logado: só precisa saber que clínicas existem e a hora delas.
create function clinicas_para_fechar() returns table (id uuid, fuso text, ontem date)
language sql stable security definer set search_path = public, pg_temp as $$
  select c.id, c.fuso, (now() at time zone c.fuso)::date - 1 from clinicas c
  where c.ativa and (now() at time zone c.fuso)::time >= '00:05'
$$;
revoke execute on function clinicas_para_fechar() from public;
grant execute on function clinicas_para_fechar() to silvea_app;

-- De 0 a 10 e uma frase. Uma por visita, e quem respondeu não muda depois.
create table opinioes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  compromisso_id uuid not null,
  paciente_id uuid not null,
  profissional_id uuid not null,
  nota smallint not null check (nota between 0 and 10),
  texto text check (length(texto) between 1 and 1000),
  quando timestamptz not null default now(),
  tratada_em timestamptz,
  tratada_por uuid,
  tratamento text check (length(tratamento) between 3 and 500),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint uma_por_visita unique (clinica_id, compromisso_id),
  check (num_nonnulls(tratada_em, tratada_por, tratamento) in (0, 3)),
  foreign key (clinica_id, compromisso_id) references compromissos,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais
);
create index opinioes_do_periodo on opinioes (clinica_id, quando desc, id desc) include (profissional_id, nota);
create function opiniao_fixa() returns trigger language plpgsql as $$
declare muda text[] := '{tratada_em,tratada_por,tratamento,versao}';
begin
  if to_jsonb(new) - muda = to_jsonb(old) - muda then return new; end if;
  raise exception 'a opinião do paciente não pode ser alterada' using errcode = 'restrict_violation';
end $$;
create trigger opiniao_do_paciente before update on opinioes for each row execute function opiniao_fixa();
select proteger('opinioes', 'select, insert, update');
-- O convite usa a mesma porta dos outros links do paciente.
alter table links drop constraint links_assunto_check, add constraint links_assunto_check
  check (assunto in ('documento','receita','orcamento','preconsulta','chegada','opiniao'));

create index cancelados_do_periodo on lancamentos (clinica_id, cancelado_em) where cancelado_em is not null and confirmado_em is not null;
create index pacientes_novos on pacientes (clinica_id, criado_em);
