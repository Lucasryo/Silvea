-- Busca de paciente: lista em ordem de nome, telefone e CPF pelo mesmo índice.
-- A linha guarda também o nome sem acento. Assim a página sai do índice já em ordem, sem juntar nem ordenar
-- os milhares de Marias. A palavra vazia é a lista inteira, para quando a busca está em branco.

drop trigger indexa_ao_criar on pacientes;
drop trigger indexa_ao_mudar on pacientes;
drop function indexa_paciente();
drop table paciente_palavras;

create table paciente_palavras (
  clinica_id uuid not null,
  palavra text collate "C" not null,
  nome text collate "C" not null,
  paciente_id uuid not null,
  primary key (clinica_id, palavra, nome, paciente_id),
  foreign key (clinica_id, paciente_id) references pacientes on delete cascade
);
-- Com a palavra no fim, "todas as palavras batem" se responde só com o índice.
create index palavras_do_paciente on paciente_palavras (clinica_id, paciente_id, palavra);
select proteger('paciente_palavras');

-- Telefone entra com DDD, sem DDD e só o final. O 55 do país sai.
create function palavras_do_telefone(t text) returns text[] language sql immutable parallel safe as $$
  select case when length(n) >= 10 then array[n, substr(n, 3), right(n, 4)]
              when length(n) >= 8 then array[n, right(n, 4)]
              else '{}' end
  from (select case when length(d) in (12, 13) and d like '55%' then substr(d, 3) else d end n
        from (select regexp_replace(coalesce(t, ''), '\D', '', 'g') d) x) y
$$;

create function indexa_paciente() returns trigger language plpgsql as $$
declare
  ordem text := sem_acento(new.nome);
begin
  if tg_op = 'UPDATE' then
    delete from paciente_palavras where clinica_id = new.clinica_id and paciente_id = new.id;
  end if;
  insert into paciente_palavras (clinica_id, palavra, nome, paciente_id)
  select distinct new.clinica_id, p, ordem, new.id
  from unnest(regexp_split_to_array(ordem || ' ' || sem_acento(coalesce(new.nome_social, '')), '\W+')
              || palavras_do_telefone(new.telefone) || coalesce(new.cpf, '') || ''::text) p
  where p = '' or length(p) > 1;
  return null;
end $$;
create trigger indexa_ao_criar after insert on pacientes for each row execute function indexa_paciente();
create trigger indexa_ao_mudar after update on pacientes for each row
  when ((old.nome, old.nome_social, old.telefone, old.cpf)
        is distinct from (new.nome, new.nome_social, new.telefone, new.cpf))
  execute function indexa_paciente();

-- Quem já estava cadastrado. O dono precisa enxergar todas as clínicas só durante esta conta.
alter table pacientes no force row level security;
alter table paciente_palavras no force row level security;
insert into paciente_palavras (clinica_id, palavra, nome, paciente_id)
select distinct c.clinica_id, p, sem_acento(c.nome), c.id
from pacientes c,
     unnest(regexp_split_to_array(sem_acento(c.nome || ' ' || coalesce(c.nome_social, '')), '\W+')
            || palavras_do_telefone(c.telefone) || coalesce(c.cpf, '') || ''::text) p
where p = '' or length(p) > 1;
alter table pacientes force row level security;
alter table paciente_palavras force row level security;
