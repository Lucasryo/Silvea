-- O Assistente: a conversa de cada pessoa com a Silvea, que só ela lê. O que foi feito mora na agenda, nas fichas e no
-- histórico; aqui fica só a conversa, e por pouco tempo.
create table assistente_conversas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  usuario_id uuid not null,
  titulo text not null check (length(titulo) between 1 and 80),
  criada_em timestamptz not null default now(),
  mexido_em timestamptz not null default now(),
  apagada_em timestamptz,
  -- Quando ela some de vez: 90 dias depois da última fala, ou 7 dias depois de apagada.
  some_em timestamptz not null default now() + interval '90 days',
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id)
);
create index assistente_da_pessoa on assistente_conversas (clinica_id, usuario_id, mexido_em desc, id desc) where apagada_em is null;
-- A limpeza olha todas as clínicas de uma vez.
create index assistente_que_some on assistente_conversas (some_em);
select proteger('assistente_conversas', 'select, insert, update');

create table assistente_falas (
  clinica_id uuid not null,
  conversa_id uuid not null,
  id uuid not null,
  -- O lugar na conversa. Fala trocada fica onde estava.
  n int not null check (n between 1 and 400),
  quem text not null check (quem in ('pessoa','silvea')),
  conteudo jsonb not null check (jsonb_typeof(conteudo) = 'object'),
  criado_em timestamptz not null default now(),
  primary key (clinica_id, conversa_id, id),
  unique (clinica_id, conversa_id, n),
  foreign key (clinica_id, conversa_id) references assistente_conversas (clinica_id, id)
);
select proteger('assistente_falas', 'select, insert, update');

-- A frase que as regras não entendem e a IA lê.
alter table ia_pedidos drop constraint ia_pedidos_assunto_check;
alter table ia_pedidos add constraint ia_pedidos_assunto_check check (assunto in ('organiza','numeros','conversa'));
-- O que a IA leu traz o nome de quem a pessoa falou, e a tela só usa na hora.
create index ia_conversa_lida on ia_pedidos (criado_em) where assunto = 'conversa' and resultado <> '{}';

-- Conversas do Assistente que passaram do prazo, e o que a IA leu para elas há mais de um dia. Aos poucos: quem chama
-- repete enquanto vier alguma.
create function apaga_conversas_do_assistente() returns bigint
language sql volatile security definer set search_path = public, pg_temp as $$
  with velhas as materialized (
    select clinica_id, id from assistente_conversas where some_em < now() order by some_em limit 500 for update skip locked),
  falas as (
    delete from assistente_falas f using velhas v where f.clinica_id = v.clinica_id and f.conversa_id = v.id),
  conversas as (
    delete from assistente_conversas c using velhas v where c.clinica_id = v.clinica_id and c.id = v.id returning 1),
  lidas as (
    update ia_pedidos p set resultado = '{}', versao = p.versao + 1
    from (select clinica_id, id from ia_pedidos where assunto = 'conversa' and resultado <> '{}'
            and criado_em < now() - interval '1 day' order by criado_em limit 500 for update skip locked) x
    where p.clinica_id = x.clinica_id and p.id = x.id returning 1)
  select (select count(*) from conversas) + (select count(*) from lidas)
$$;
revoke execute on function apaga_conversas_do_assistente() from public;
grant execute on function apaga_conversas_do_assistente() to silvea_app;
