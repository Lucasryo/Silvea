-- O pacote e a conta que nasce sozinha se encontram no fim da visita. A sessão que o pacote já pagou não vira outra
-- conta, e a visita marcada no convênio não gasta sessão do pacote. O gatilho do pacote roda antes: vale o que ele gastou.
do $$ declare f text; de text; begin
  f := pg_get_functiondef('produz_da_visita(uuid, uuid)'::regprocedure);
  de := 'select k.fuso into fuso from clinicas k where k.id = p_clinica;';
  if position(de in f) = 0 then raise exception 'produz_da_visita mudou'; end if;
  execute replace(f, de, 'if exists (select 1 from pacote_usos u where u.clinica_id = p_clinica and u.compromisso_id = p_visita and u.vale) then return null; end if;
  ' || de);

  f := pg_get_functiondef('pacote_da_baixa()'::regprocedure);
  de := 'select (new.inicio at time zone c.fuso)::date into hoje';
  if position(de in f) = 0 then raise exception 'pacote_da_baixa mudou'; end if;
  execute replace(f, de, 'if new.convenio_id is not null then return null; end if;
  ' || de);
end $$;
