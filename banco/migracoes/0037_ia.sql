-- IA com controle e consulta falada. Nada aqui muda o prontuário: a IA sugere, a pessoa aceita e assina.

-- A clínica liga a IA sabendo o que sai. Cada resposta é uma linha nova: vale a última.
create table ia_acordos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  usuario_id uuid not null,
  aceita boolean not null,
  -- Usos por mês. Chegou no teto, para até o mês virar ou alguém aumentar.
  teto_mes int not null check (teto_mes between 0 and 1000000),
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id)
);
create index acordo_de_agora on ia_acordos (clinica_id, quando desc, id desc);
create trigger acordo_fixo before update or delete on ia_acordos for each row execute function nao_muda();
select proteger('ia_acordos', 'select, insert');

-- Tudo que foi pedido à IA: quem, o que saiu daqui, o que voltou, o que a pessoa fez com aquilo, tempo e custo.
create table ia_pedidos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  usuario_id uuid not null,
  assunto text not null check (assunto in ('organiza','numeros')),
  atendimento_id uuid,
  -- O que foi para fora, em palavras. Nunca o conteúdo.
  saiu jsonb not null check (jsonb_typeof(saiu) = 'array'),
  situacao text not null default 'indo' check (situacao in ('indo','pronto','falhou')),
  resultado jsonb,
  erro text,
  entrada int not null default 0,
  saida int not null default 0,
  -- Milionésimos de dólar, para somar sem arredondar.
  custo bigint not null default 0,
  criado_em timestamptz not null default now(),
  pronto_em timestamptz,
  total int not null default 0 check (total >= 0),
  aceitos int check (aceitos between 0 and total),
  decidido_em timestamptz,
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id),
  foreign key (clinica_id, atendimento_id) references atendimentos (clinica_id, id),
  check ((situacao = 'pronto') = (resultado is not null)),
  check ((aceitos is null) = (decidido_em is null))
);
create index ia_por_dia on ia_pedidos (clinica_id, criado_em desc, id desc);
create index ia_da_pessoa on ia_pedidos (clinica_id, usuario_id, criado_em desc, id desc);
select proteger('ia_pedidos', 'select, insert, update');

-- Ouvir a consulta. O som nunca é guardado: chega, vira texto e some. Só existe com o sim do paciente.
create table gravacoes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  atendimento_id uuid not null,
  consentimento_id uuid not null,
  usuario_id uuid not null,
  comecou_em timestamptz not null default now(),
  parou_em timestamptz,
  apagada_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, atendimento_id) references atendimentos (clinica_id, id),
  foreign key (clinica_id, consentimento_id) references consentimentos (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios (clinica_id, id)
);
create index gravacoes_do_atendimento on gravacoes (clinica_id, atendimento_id, comecou_em desc) where apagada_em is null;
select proteger('gravacoes', 'select, insert, update');

create table gravacao_pedacos (
  clinica_id uuid not null,
  gravacao_id uuid not null,
  n int not null check (n between 0 and 2000),
  -- Em que minuto da conversa este pedaço começa, em milésimos de segundo.
  de_ms int not null check (de_ms >= 0),
  situacao text not null default 'indo' check (situacao in ('indo','pronto','falhou')),
  -- `[{"de": 0, "ate": 1800, "texto": "..."}]`, contando do começo da conversa.
  falas jsonb not null default '[]' check (jsonb_typeof(falas) = 'array'),
  criado_em timestamptz not null default now(),
  primary key (clinica_id, gravacao_id, n),
  foreign key (clinica_id, gravacao_id) references gravacoes (clinica_id, id)
);
select proteger('gravacao_pedacos', 'select, insert, update, delete');

-- A conversa escrita serve para conferir o rascunho. Sete dias depois de encerrar, ou trinta de abandono, some.
create function apaga_conversas_velhas() returns bigint
language sql volatile security definer set search_path = public, pg_temp as $$
  with velhas as (
    update gravacoes g set apagada_em = now(), parou_em = coalesce(g.parou_em, now())
    from atendimentos a
    where a.clinica_id = g.clinica_id and a.id = g.atendimento_id and g.apagada_em is null
      and (a.encerrado_em < now() - interval '7 days' or g.comecou_em < now() - interval '30 days')
    returning g.clinica_id, g.id),
  tira as (
    delete from gravacao_pedacos p using velhas v where p.clinica_id = v.clinica_id and p.gravacao_id = v.id)
  select count(*) from velhas
$$;
revoke execute on function apaga_conversas_velhas() from public;
grant execute on function apaga_conversas_velhas() to silvea_app;

alter table consentimentos drop constraint consentimentos_finalidade_check;
alter table consentimentos add constraint consentimentos_finalidade_check
  check (finalidade in ('mensagens','campanhas','imagem','pesquisa','gravacao'));
