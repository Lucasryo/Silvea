-- Nome com apóstrofo se acha com e sem ele: D'Ávila responde a "avila", "d'avila" e "davila".

-- As palavras de um nome. O apóstrofo separa, como sempre, e também some, juntando o que ele separava.
create function palavras_do_nome(t text) returns text[] language sql immutable parallel safe as $$
  select regexp_split_to_array(t || case when t ~ '[''`´’]' then ' ' || regexp_replace(t, '[''`´’]', '', 'g') else '' end, '\W+')
$$;

-- As duas funções entram na versão que estiver no banco: o que as outras migrações somaram fica.
do $$ declare f text; n text; begin
  f := pg_get_functiondef('refaz_palavras(pacientes)'::regprocedure);
  n := regexp_replace(f, 'regexp_split_to_array\((ordem .+?), ''\\W\+''\)', 'palavras_do_nome(\1)');
  if n = f then raise exception 'refaz_palavras mudou'; end if;
  execute n;
  f := pg_get_functiondef('refaz_palavras_do_tutor(uuid,uuid)'::regprocedure);
  n := regexp_replace(f, 'regexp_split_to_array\((sem_acento\(t\.nome .+?), ''\\W\+''\)', 'palavras_do_nome(\1)');
  if n = f then raise exception 'refaz_palavras_do_tutor mudou'; end if;
  execute n;
end $$;

-- Quem já está no cadastro. As tabelas são de todas as clínicas: a trava por clínica sai só para esta volta.
alter table pacientes no force row level security;
alter table pacientes_ficha no force row level security;
alter table paciente_palavras no force row level security;
alter table animais no force row level security;
alter table tutores no force row level security;
alter table tutor_palavras no force row level security;
do $$ declare p pacientes; t record; begin
  for p in select x.* from pacientes x where x.junto_de is null and (x.nome || coalesce(x.nome_social, '') || coalesce((
      select u.nome from animais a join tutores u on u.clinica_id = a.clinica_id and u.id = a.tutor_id
      where a.clinica_id = x.clinica_id and a.paciente_id = x.id), '')) ~ '[''`´’]' loop
    perform refaz_palavras(p);
  end loop;
  for t in select u.clinica_id, u.id from tutores u where (u.nome || coalesce((
      select string_agg(q.nome || coalesce(q.nome_social, ''), '') from animais a join pacientes q on q.clinica_id = a.clinica_id and q.id = a.paciente_id
      where a.clinica_id = u.clinica_id and a.tutor_id = u.id), '')) ~ '[''`´’]' loop
    perform refaz_palavras_do_tutor(t.clinica_id, t.id);
  end loop;
end $$;
alter table pacientes force row level security;
alter table pacientes_ficha force row level security;
alter table paciente_palavras force row level security;
alter table animais force row level security;
alter table tutores force row level security;
alter table tutor_palavras force row level security;
