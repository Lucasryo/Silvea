-- O que abre um link no celular. Gente diz quando nasceu. Do animal a data costuma ser estimada, e quem abre é o tutor:
-- diz os 4 últimos números do telefone dele. `valor` nulo é o que falta na ficha, e aí o link nem sai.
-- Uma conta só para criar o link, abrir a porta e chegar pela televisão da sala.
create function chave_do_paciente(p_paciente uuid) returns table (chave text, valor text) language sql stable as $$
  select case when t.id is null then 'nascimento' else 'telefone' end,
    case when t.id is null then to_char(p.nascimento, 'YYYY-MM-DD') when length(d.numeros) >= 8 then right(d.numeros, 4) end
  from pacientes p
    left join animais a on a.clinica_id = p.clinica_id and a.paciente_id = p.id
    left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id
    cross join lateral (select regexp_replace(t.telefone, '\D', '', 'g') as numeros) d
  where p.id = p_paciente
$$;
