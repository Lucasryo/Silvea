-- O que muda por lei e o que vence.
--
-- IBS e CBS na nota de serviço, e o ISS que a empresa que paga retém. As regras e as datas moram em
-- `servidor/crates/recibos/src/reforma.rs`, com o endereço de cada fonte.

alter table nota_config
  -- Quem é do Simples e escolheu pagar CBS e IBS pelo regime regular segue o prazo dos outros.
  add ibscbs_regular boolean not null default false,
  -- A cidade manda a empresa que paga reter o ISS. A nota para CNPJ já nasce assim, e cada uma ainda muda.
  add iss_retido_empresa boolean not null default false,
  -- A classificação que a gerência confirmou com o contador, com quem e quando. Vazia é não confirmada.
  add nbs text check (nbs ~ '^\d{9}$'),
  add classe text check (classe ~ '^\d{6}$'),
  add classe_por uuid,
  add classe_em timestamptz,
  add constraint nota_config_classe check (num_nulls(nbs, classe, classe_por, classe_em) in (0, 4)),
  add constraint nota_config_regular check (not ibscbs_regular or simples = 'me_epp'),
  add foreign key (clinica_id, classe_por) references usuarios;

-- Saúde (04), veterinária (05) e estética (06).
alter table nota_config drop constraint nota_config_servico_check;
alter table nota_config add constraint nota_config_servico_check check (servico ~ '^0[456]\d{4}$');

alter table notas
  add iss_retido boolean not null default false,
  add onde text not null default 'clinica' check (onde in ('clinica','fora','distancia')),
  add constraint nota_retida check (not iss_retido or length(tomador ->> 'documento') = 14);

-- O que a nota disse de imposto e o que o governo calculou, lido do próprio arquivo: não há outra conta para divergir.
create function imposto_da_nota(p_xml text) returns jsonb language sql immutable strict parallel safe
set search_path = pg_catalog, pg_temp as $$
  with x as (select split_part(p_xml, '<DPS', 1) as volta, '<DPS' || split_part(p_xml, '<DPS', 2) as ida),
  t as (select volta, ida, split_part(volta, '<totCIBS>', 2) as total from x)
  select jsonb_strip_nulls(jsonb_build_object(
    'nbs', nullif(split_part(split_part(ida, '<cNBS>', 2), '</cNBS>', 1), ''),
    'classe', nullif(split_part(split_part(ida, '<cClassTrib>', 2), '</cClassTrib>', 1), ''),
    'retido', split_part(split_part(ida, '<tpRetISSQN>', 2), '</tpRetISSQN>', 1) = '2',
    'cbs', (nullif(split_part(split_part(total, '<vCBS>', 2), '</vCBS>', 1), '')::numeric * 100)::bigint,
    'ibs', (nullif(split_part(split_part(total, '<vIBSTot>', 2), '</vIBSTot>', 1), '')::numeric * 100)::bigint,
    'iss', (nullif(split_part(split_part(volta, '<vISSQN>', 2), '</vISSQN>', 1), '')::numeric * 100)::bigint,
    'liquido', (nullif(split_part(split_part(volta, '<vLiq>', 2), '</vLiq>', 1), '')::numeric * 100)::bigint
  )) from t
$$;

-- Papéis de quem trabalha sem sala de procedimento: registro no conselho, CNES, seguro e certificado digital.
alter table vig_papeis drop constraint vig_papeis_tipo_check;
alter table vig_papeis add constraint vig_papeis_tipo_check check (tipo in
  ('alvara','licenca','conselho','cnes','seguro','certificado','contrato','manutencao','pragas','agua','residuos','treinamento','outro'));
