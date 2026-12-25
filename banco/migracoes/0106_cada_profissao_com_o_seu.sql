-- Uma profissão não vê nada da outra, também em Tratamento e em Em casa: o servidor separa pela área, e o que já existe
-- ganha a área de quem fez. Quem não tem área reconhecida fica com a principal da clínica, como na tela.
alter table casa_programas add column area text check (area ~ '^[a-z_]{2,40}$');

create function pg_temp.area_de(p_clinica uuid, p_profissional uuid) returns text language sql as $$
  select coalesce(
    (select p.area from profissionais p where p.clinica_id = p_clinica and p.id = p_profissional and p.area = any(k.areas)),
    (select a.area from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id
       cross join unnest(k.areas) with ordinality a(area, n)
       join (values ('medica', 'CRM'), ('medica', 'COREN'), ('odonto', 'CRO'), ('nutricao', 'CRN'), ('veterinaria', 'CRMV'), ('psicologia', 'CRP'),
                    ('fisioterapia', 'CREFITO'), ('fono', 'CREFONO'), ('fono', 'CRFA'), ('terapia_ocupacional', 'CREFITO'), ('estetica', 'CRBM'),
                    ('estetica', 'CRF')) s(area, sigla) on s.area = a.area
       where p.clinica_id = p_clinica and p.id = p_profissional
         and s.sigla = upper(substring(coalesce(f.conselho, p.conselho) from '^\s*([[:alpha:]]+)'))
       order by a.n limit 1),
    k.areas[1])
  from (select coalesce((select nullif(c.areas, '{}') from clinica_areas c where c.clinica_id = p_clinica), '{medica}') as areas) k
$$;
update tratamentos t set area = pg_temp.area_de(t.clinica_id, coalesce(t.profissional_id,
    (select p.id from profissionais p where p.clinica_id = t.clinica_id and p.usuario_id = t.criado_por order by p.id limit 1)))
  where t.area is null;
update casa_programas c set area = pg_temp.area_de(c.clinica_id,
    (select p.id from profissionais p where p.clinica_id = c.clinica_id and p.usuario_id = c.criado_por order by p.id limit 1));
drop function pg_temp.area_de(uuid, uuid);
