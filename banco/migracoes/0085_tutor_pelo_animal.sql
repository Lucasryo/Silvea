-- O tutor também se acha pelo nome do animal: quem liga diz "é do Thor". As palavras dos animais entram junto
-- das do tutor, no mesmo índice, e a busca não cruza tabela nenhuma.

-- Refaz tudo de um tutor. A linha dele fica presa até o fim: dois animais novos no mesmo instante entram um de cada vez.
create function refaz_palavras_do_tutor(p_clinica uuid, p_tutor uuid) returns void language plpgsql as $$
declare t record;
begin
  select u.nome, u.telefone, u.cpf into t from tutores u where u.clinica_id = p_clinica and u.id = p_tutor for no key update;
  delete from tutor_palavras where clinica_id = p_clinica and tutor_id = p_tutor;
  if t.nome is null then return; end if;
  insert into tutor_palavras (clinica_id, palavra, nome, tutor_id)
  select distinct p_clinica, w, sem_acento(t.nome), p_tutor
  from unnest(regexp_split_to_array(sem_acento(t.nome || ' ' || coalesce((
                select string_agg(p.nome || ' ' || coalesce(p.nome_social, ''), ' ')
                from animais a join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id
                where a.clinica_id = p_clinica and a.tutor_id = p_tutor and p.junto_de is null), '')), '\W+')
              || palavras_do_telefone(t.telefone) || coalesce(t.cpf, '') || ''::text) w
  where w = '' or length(w) > 1;
end $$;

-- A da 0076, com as palavras pela função de cima.
create or replace function tutor_mudou() returns trigger language plpgsql as $$
declare p pacientes;
begin
  if tg_op = 'DELETE' then
    delete from tutor_palavras where clinica_id = old.clinica_id and tutor_id = old.id;
    return null;
  end if;
  perform refaz_palavras_do_tutor(new.clinica_id, new.id);
  if tg_op = 'INSERT' then return null; end if;
  -- Todos os animais dele, na mesma transação. O desfazer repõe cada ficha pela própria anotação.
  if (old.telefone, old.email) is distinct from (new.telefone, new.email) and not desfazendo() then
    update pacientes x set telefone = new.telefone, email = new.email, versao = x.versao + 1
      from animais a where a.clinica_id = new.clinica_id and a.tutor_id = new.id and x.clinica_id = a.clinica_id and x.id = a.paciente_id
        and (x.telefone, x.email) is distinct from (new.telefone, new.email);
  end if;
  if (old.nome, old.cpf) is distinct from (new.nome, new.cpf) then
    for p in select x.* from animais a join pacientes x on x.clinica_id = a.clinica_id and x.id = a.paciente_id
             where a.clinica_id = new.clinica_id and a.tutor_id = new.id loop
      perform refaz_palavras(p);
    end loop;
  end if;
  return null;
end $$;

-- Animal que chega, sai ou troca de tutor. Os dois tutores na mesma ordem sempre: duas trocas cruzadas não se travam.
create function animal_mudou_de_tutor() returns trigger language plpgsql as $$
declare
  c uuid := coalesce(new.clinica_id, old.clinica_id);
  t uuid;
begin
  for t in select distinct x from unnest(array[new.tutor_id, old.tutor_id]) x where x is not null order by x loop
    perform refaz_palavras_do_tutor(c, t);
  end loop;
  return null;
end $$;
create trigger tutor_segue_o_animal after insert or delete or update of tutor_id, paciente_id on animais
  for each row execute function animal_mudou_de_tutor();

-- Mudou o nome do animal, ou a ficha foi juntada em outra.
create function animal_mudou_de_nome() returns trigger language plpgsql as $$
declare t uuid;
begin
  select a.tutor_id into t from animais a where a.clinica_id = new.clinica_id and a.paciente_id = new.id;
  if found then perform refaz_palavras_do_tutor(new.clinica_id, t); end if;
  return null;
end $$;
create trigger tutor_segue_o_nome after update of nome, nome_social, junto_de on pacientes for each row
  when ((old.nome, old.nome_social, old.junto_de) is distinct from (new.nome, new.nome_social, new.junto_de))
  execute function animal_mudou_de_nome();

-- Quem já está no cadastro. As tabelas são de todas as clínicas: a trava por clínica sai só para esta volta.
alter table tutores no force row level security;
alter table animais no force row level security;
alter table pacientes no force row level security;
alter table tutor_palavras no force row level security;
insert into tutor_palavras (clinica_id, palavra, nome, tutor_id)
select distinct t.clinica_id, w, sem_acento(t.nome), t.id
from animais a
join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id
join pacientes p on p.clinica_id = a.clinica_id and p.id = a.paciente_id
cross join lateral regexp_split_to_table(sem_acento(p.nome || ' ' || coalesce(p.nome_social, '')), '\W+') w
where p.junto_de is null and length(w) > 1
on conflict do nothing;
alter table tutores force row level security;
alter table animais force row level security;
alter table pacientes force row level security;
alter table tutor_palavras force row level security;

-- A segunda palavra da busca se confere sem ler a tabela.
drop index palavras_do_tutor;
create index palavras_do_tutor on tutor_palavras (clinica_id, tutor_id, palavra);
