-- Os números das contas da consulta: peso, altura e creatinina da Nair, e a gestação da Teresa, na Lumiar. Tudo inventado.
-- Liga o módulo nas clínicas de exemplo que têm conta. Roda depois de exemplo-areas.sql, e de novo sem repetir.
--   psql < banco/exemplo-contas.sql
begin;
do $$
declare casa text;
begin
  foreach casa in array '{lumiar,horta,quintal,vertice}'::text[] loop
    if exists (select 1 from clinicas where id = md5(casa)::uuid) then
      perform set_config('app.clinica', md5(casa)::uuid::text, true);
      insert into modulos_clinica (clinica_id, modulo, estado) values (clinica_atual(), 'calculos', 'ligado') on conflict do nothing;
    end if;
  end loop;
end $$;

select set_config('app.clinica', md5('lumiar')::uuid::text, true);
insert into pacientes_ficha (clinica_id, paciente_id, sexo)
values (clinica_atual(), md5('lumiar/pac/Teresa Nunes')::uuid, 'feminino') on conflict do nothing;
insert into avaliacoes (clinica_id, id, paciente_id, ficha, quando, valores, contas, faltou, feita_por)
select clinica_atual(), md5('lumiar/contas/' || nome || ficha)::uuid, md5('lumiar/pac/' || nome)::uuid, ficha, now() - make_interval(days => ha), v, '{}', '{}', md5('lumiar/marina')::uuid
from (values
  ('Nair Coelho', 'antropometria', 225, '{"peso": 78.4, "altura": 162}'::jsonb),
  ('Teresa Nunes', 'antropometria', 12, '{"peso": 66.2, "altura": 165}'::jsonb),
  ('Teresa Nunes', 'gestacao', 70, jsonb_build_object('dum', (now() at time zone 'America/Sao_Paulo')::date - 133,
     'us_dia', (now() at time zone 'America/Sao_Paulo')::date - 77, 'us_semanas', 9, 'us_dias', 2))) x(nome, ficha, ha, v)
on conflict do nothing;
insert into exames (clinica_id, id, paciente_id, nome, feito_em, laboratorio, registrado_por)
select clinica_atual(), md5('lumiar/contas/rim/' || ha)::uuid, md5('lumiar/pac/Nair Coelho')::uuid, 'Função renal', (now() at time zone 'America/Sao_Paulo')::date - ha, 'Laboratório Exemplo', md5('lumiar/marina')::uuid
from unnest('{1290,905,560,310,118,24}'::int[]) ha on conflict do nothing;
insert into exame_itens (clinica_id, exame_id, ordem, nome, valor, unidade, faixa_min, faixa_max)
select clinica_atual(), md5('lumiar/contas/rim/' || ha)::uuid, 0, 'Creatinina', v, 'mg/dL', 0.5, 1.1
from (values (1290, 0.78), (905, 0.84), (560, 0.92), (310, 1.0), (118, 1.08), (24, 1.21)) x(ha, v) on conflict do nothing;
commit;
