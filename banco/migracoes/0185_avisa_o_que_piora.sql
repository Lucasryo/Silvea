-- O alerta que piora avisa de novo, e todo ano começa com os feriados nacionais já fechados.

-- 1. O quanto passou do limite, e até onde quem recebe o aviso já sabe.
alter table plataforma_incidentes
  add column grau smallint not null default 0 check (grau >= 0),
  add column grau_avisado smallint not null default 0 check (grau_avisado >= 0);

-- 2. Até que ano os feriados nacionais já foram fechados. Cada ano se fecha uma vez só: o dia que a clínica reabriu depois
-- continua aberto.
alter table clinicas add column feriados_ate smallint check (feriados_ate between 2020 and 2200);

-- Deste ano, só os que ainda vêm; do próximo, todos. Dia que já é feriado da clínica fica como ela escreveu, e o que ela
-- tirou antes desta coluna existir não volta.
create function poe_feriados(p_clinica uuid, p_por uuid, p_agora timestamptz) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare z text := fuso_da_clinica(p_clinica); hoje date := (p_agora at time zone z)::date; ate int; este int; n int;
begin
  este := extract(year from hoje)::int;
  select coalesce(feriados_ate, 0) into ate from clinicas where id = p_clinica;
  with d as (select f.dia, f.nome, md5('feriado/' || p_clinica::text || '/' || f.dia::text)::uuid as id
      from generate_series(greatest(este, ate + 1), este + 1) a, lateral feriados_nacionais(a) f where f.dia >= hoje),
    f as (insert into feriados (clinica_id, dia, nome) select p_clinica, d.dia, d.nome from d
      where not exists (select from auditoria t where t.clinica_id = p_clinica and t.acao = 'tirou_feriado' and t.alvo_id = d.id)
      on conflict do nothing returning dia, nome)
  insert into bloqueios (clinica_id, id, inicio, fim, motivo, sobre_marcados, criado_por)
    select p_clinica, md5('feriado/' || p_clinica::text || '/' || f.dia::text)::uuid, f.dia::timestamp at time zone z,
      (f.dia + 1)::timestamp at time zone z, f.nome, true, p_por from f on conflict do nothing;
  get diagnostics n = row_count;
  update clinicas set feriados_ate = este + 1 where id = p_clinica and ate < este + 1;
  return n;
end $$;
revoke execute on function poe_feriados(uuid, uuid, timestamptz) from public;

create or replace function fecha_feriados(p_clinica uuid, p_por uuid) returns int language sql
security definer set search_path = public, pg_temp as $$ select poe_feriados(p_clinica, p_por, now()) $$;

-- De hora em hora, as clínicas em que o ano virou. Quem consta é a pessoa mais antiga da gerência. Uma que falha não segura
-- as outras. Devolve quantas ficaram sem.
create function feriados_de_cada_ano(p_agora timestamptz) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare c uuid; quem uuid; faltou int := 0;
begin
  for c in select id from clinicas where ativa
      and coalesce(feriados_ate, 0) <= extract(year from p_agora at time zone fuso)::int order by id for no key update skip locked loop
    perform set_config('app.clinica', c::text, true);
    select id into quem from usuarios where clinica_id = c and ativo order by cargo <> 'Gerencia', criado_em, id limit 1;
    continue when quem is null;
    begin
      perform poe_feriados(c, quem, p_agora);
    exception when others then
      faltou := faltou + 1;
    end;
  end loop;
  perform set_config('app.clinica', '', true);
  return faltou;
end $$;
revoke execute on function feriados_de_cada_ano(timestamptz) from public;
grant execute on function feriados_de_cada_ano(timestamptz) to silvea_plataforma;

-- Troca o fuso e guarda a hora do relógio do que ainda vem, agora também com vagas vizinhas.
create or replace function troca_fuso(p_clinica uuid, p_fuso text) returns bigint language plpgsql
security definer set search_path = public, pg_temp as $$
declare era text; n bigint; passo text := coalesce(current_setting('app.passo', true), '');
  aviso text := coalesce(current_setting('app.sem_aviso', true), ''); volta text := coalesce(current_setting('app.desfaz', true), '');
begin
  if p_clinica is distinct from nullif(current_setting('app.clinica', true), '')::uuid then
    raise exception 'outra clínica' using errcode = 'insufficient_privilege';
  end if;
  perform fila_da_agenda(p_clinica);
  select fuso into era from clinicas where id = p_clinica for update;
  if era is null or era = p_fuso then return 0; end if;
  -- Para o paciente nada mudou, então ninguém recebe aviso, nem se abre vaga. Também não vira um passo do desfazer: a volta é
  -- escolher o fuso de antes.
  perform set_config('app.passo', '', true), set_config('app.sem_aviso', 'sim', true), set_config('app.desfaz', 'sim', true);
  set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento deferred;
  -- O bloqueio sai do caminho enquanto os horários andam, e volta no lugar novo.
  update bloqueios set inicio = inicio + interval '400 years', fim = fim + interval '400 years'
    where clinica_id = p_clinica and fim > now() and fim < now() + interval '100 years';
  update compromissos set inicio = (inicio at time zone era) at time zone p_fuso, fim = (fim at time zone era) at time zone p_fuso,
      versao = versao + 1
    where clinica_id = p_clinica and inicio > now();
  get diagnostics n = row_count;
  update bloqueios set inicio = ((inicio - interval '400 years') at time zone era) at time zone p_fuso,
      fim = ((fim - interval '400 years') at time zone era) at time zone p_fuso
    where clinica_id = p_clinica and fim > now() + interval '300 years';
  -- A vaga anda com a agenda, aberta ou fechada: a das 9h continua a das 9h. Duas vagas vizinhas passam uma pelo lugar da
  -- outra, e por isso também saem do caminho. A que cairia numa hora que já passou fecha onde está.
  update vagas_abertas set situacao = 'fechada'
    where clinica_id = p_clinica and situacao = 'aberta' and inicio > now() and (inicio at time zone era) at time zone p_fuso <= now();
  update vagas_abertas set inicio = inicio + interval '400 years', fim = fim + interval '400 years'
    where clinica_id = p_clinica and inicio > now() and (inicio at time zone era) at time zone p_fuso > now();
  update vagas_abertas set inicio = ((inicio - interval '400 years') at time zone era) at time zone p_fuso,
      fim = ((fim - interval '400 years') at time zone era) at time zone p_fuso
    where clinica_id = p_clinica and inicio > now() + interval '300 years';
  update clinicas set fuso = p_fuso where id = p_clinica;
  set constraints sem_choque_profissional, sem_choque_sala, sem_choque_equipamento immediate;
  perform set_config('app.passo', passo, true), set_config('app.sem_aviso', aviso, true), set_config('app.desfaz', volta, true);
  return n;
end $$;
