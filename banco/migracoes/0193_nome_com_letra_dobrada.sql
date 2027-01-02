-- Nome se acha com a letra dobrada ou sem ela: quem digita "zaneti" acha Zanetti, e "mattos" acha Matos.

-- "zanetti" vira "zaneti". Número fica como está: o telefone 1122 não é o 12.
create function sem_dobra(t text) returns text language sql immutable parallel safe strict as $$
  select regexp_replace(t, '([a-z])\1+', '\1', 'g')
$$;

-- As palavras do nome, mais a forma sem a dobra das que têm uma.
create or replace function palavras_do_nome(t text) returns text[] language sql immutable parallel safe as $$
  select p || array(select sem_dobra(w) from unnest(p) w where w ~ '([a-z])\1')
  from (select regexp_split_to_array(t || case when t ~ '[''`´’]' then ' ' || regexp_replace(t, '[''`´’]', '', 'g') else '' end, '\W+') as p) x
$$;

-- Quem já está no cadastro ganha só a palavra que falta. A trava por clínica sai para esta volta.
alter table paciente_palavras no force row level security;
alter table tutor_palavras no force row level security;
insert into paciente_palavras (clinica_id, palavra, nome, paciente_id, morto)
  select clinica_id, sem_dobra(palavra), nome, paciente_id, morto from paciente_palavras where palavra ~ '([a-z])\1' and length(sem_dobra(palavra)) > 1
  on conflict do nothing;
insert into tutor_palavras (clinica_id, palavra, nome, tutor_id)
  select clinica_id, sem_dobra(palavra), nome, tutor_id from tutor_palavras where palavra ~ '([a-z])\1' and length(sem_dobra(palavra)) > 1
  on conflict do nothing;
alter table paciente_palavras force row level security;
alter table tutor_palavras force row level security;

-- Serviço sem valor combinado vale zero no convênio, que é "falta o valor", e nunca o preço do particular. Linha com o
-- preço vazio é a clínica dizendo que ele paga o da tabela dela, e continua voltando vazia.
create or replace function preco_do_convenio(p_clinica uuid, p_convenio uuid, p_procedimento uuid, p_dia date) returns bigint
language sql stable as $$
  select case when x.de is not null then x.preco
              when p_convenio is not null and p_procedimento is not null then 0 end
  from (select) n
  left join lateral (select preco, de from convenio_precos where clinica_id = p_clinica and convenio_id = p_convenio
    and procedimento_id = p_procedimento and de <= p_dia order by de desc limit 1) x on true
$$;
