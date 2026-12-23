-- A segunda máquina, com o banco repetido ao vivo: o que o painel pode saber dela.
-- `entrega/reserva.sh` cria a vaga `reserva`, e a vigia anota em `plataforma_marcas` a última vez em que estava tudo em dia.
alter table plataforma_marcas drop constraint plataforma_marcas_nome_check;
alter table plataforma_marcas add constraint plataforma_marcas_nome_check
  check (nome in ('copia','prova','vigia','troca','reserva'));

-- Uma linha quando existe reserva, nenhuma quando nunca houve. `ligada` falso é reserva que caiu, e aí o atraso em segundos
-- é desde a última vez em que a vigia a viu em dia. O atraso é do que ela já gravou no disco dela: é o que se perderia se
-- a principal sumisse agora.
-- Roda como dono para o papel do painel não precisar de mais direito nenhum: daqui só saem estas quatro contas.
create function estado_da_replica()
returns table (ligada boolean, atraso_s int, atraso_bytes bigint, desde timestamptz)
language sql stable security definer set search_path = pg_catalog, public, pg_temp as $$
  select v.no_ar,
    case when not v.no_ar then extract(epoch from now() - (select m.quando from public.plataforma_marcas m where m.nome = 'reserva'))::int
      when v.falta = 0 then 0
      else extract(epoch from coalesce(v.flush_lag, interval '0'))::int end,
    v.falta, v.backend_start
  from (
    select coalesce(r.state = 'streaming', false) as no_ar, r.flush_lag, r.backend_start,
      greatest(0, pg_wal_lsn_diff(a.fim, coalesce(r.flush_lsn, s.restart_lsn)))::bigint as falta
    from pg_replication_slots s
    left join pg_stat_replication r on r.pid = s.active_pid
    cross join (select case when pg_is_in_recovery() then pg_last_wal_replay_lsn() else pg_current_wal_lsn() end as fim) a
    where s.slot_name = 'reserva' and s.slot_type = 'physical'
  ) v
$$;
revoke execute on function estado_da_replica() from public;
grant execute on function estado_da_replica() to silvea_plataforma;
