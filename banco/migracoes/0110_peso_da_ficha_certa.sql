-- O peso que vai para a conta da anestesia, para o cartão do animal e para o documento. O que foi escrito na ficha
-- errada, e já ganhou a marca de engano, não é o peso deste animal.
create or replace function peso_do_animal(p_paciente uuid) returns jsonb language sql stable as $$
  select jsonb_build_object('kg', v.valores -> 'peso', 'em', to_jsonb(v.quando)) from avaliacoes v
    where v.clinica_id = clinica_atual() and v.paciente_id = p_paciente and v.ficha = 'sinais_animal'
      and jsonb_typeof(v.valores -> 'peso') = 'number'
      and not exists (select from atendimentos t where t.clinica_id = v.clinica_id and t.id = v.atendimento_id and t.enganado_em is not null)
    order by v.quando desc limit 1
$$;
