-- O paciente avisa pelo celular que vai atrasar. Vale para aquele horário: remarcou, o aviso cai.
alter table compromissos add column atraso_min smallint check (atraso_min between 5 and 90);

create function atraso_cai() returns trigger language plpgsql as $$
begin
  new.atraso_min := null;
  return new;
end $$;

create trigger atraso_cai before update of inicio on compromissos
  for each row when (old.inicio is distinct from new.inicio and new.atraso_min is not null)
  execute function atraso_cai();
