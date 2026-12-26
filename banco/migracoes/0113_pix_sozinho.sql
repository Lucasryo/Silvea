-- O banco da clínica diz que o Pix caiu, e a conta fecha sozinha. A ligação é pela API Pix, o padrão do Banco Central,
-- com a permissão que a própria clínica pede ao banco dela: só de ler o que entrou.

-- Endereço, segredo e certificado ficam fechados pelo cofre. Fora dele só vai o que serve para reconhecer qual é.
create table pix_banco (
  clinica_id uuid primary key references clinicas,
  ligada boolean not null default false,
  segredos bytea,
  mostra jsonb not null default '{}',
  certificado_ate timestamptz,
  ligada_por uuid,
  ligada_em timestamptz,
  -- Até quando já se perguntou ao banco. A pergunta seguinte volta um pouco, porque ele pode atrasar.
  lido_ate timestamptz,
  olhou_em timestamptz,
  proxima_em timestamptz not null default now(),
  -- Alguém abriu um código agora há pouco: pergunta mais vezes.
  quente_ate timestamptz,
  falhas int not null default 0,
  erro text,
  versao int not null default 1,
  check (not ligada or (segredos is not null and ligada_por is not null and lido_ate is not null)),
  foreign key (clinica_id, ligada_por) references usuarios
);
select proteger('pix_banco', 'select, insert, update');
create index pix_banco_na_vez on pix_banco (proxima_em) where ligada;

-- Cada Pix que o banco contou e é de uma cobrança nossa, uma vez só. O número é o que o Banco Central dá a ele.
create table pix_entrou (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  numero text collate "C" not null check (length(numero) between 1 and 64),
  lancamento_id uuid not null,
  valor bigint not null check (valor > 0),
  entrou_em timestamptz not null,
  -- `baixou` fechou a conta, `ja_estava` achou fechada por alguém, `conferir` espera uma pessoa.
  situacao text not null check (situacao in ('baixou','ja_estava','conferir')),
  porque text check (porque in ('valor','ja_paga','cancelada','devolvido','mes_fechado')),
  visto_em timestamptz,
  visto_por uuid,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check ((situacao = 'conferir') = (porque is not null)),
  check (visto_em is null or situacao = 'conferir'),
  foreign key (clinica_id, lancamento_id) references lancamentos,
  foreign key (clinica_id, visto_por) references usuarios
);
create unique index pix_uma_vez on pix_entrou (clinica_id, numero);
create index pix_do_lancamento on pix_entrou (clinica_id, lancamento_id);
create index pix_para_conferir on pix_entrou (clinica_id, entrou_em desc) where situacao = 'conferir' and visto_em is null;
select proteger('pix_entrou', 'select, insert, update');
-- O que o banco contou não volta. O "já conferi" de uma pessoa, sim.
select captura('pix_entrou', p_muda => '{visto_em,visto_por}', p_quando => 'update');

-- Confirmado sem ninguém tocar: quem disse foi o banco.
alter table lancamentos add column pelo_banco boolean not null default false;
alter table lancamentos drop constraint confirmado_inteiro;
alter table lancamentos add constraint confirmado_inteiro check (situacao <> 'confirmado' or (confirmado_em is not null
  and (confirmado_por is not null or pelo_banco) and (forma is not null or trazido_de is not null))) not valid;
alter table lancamentos validate constraint confirmado_inteiro;

-- As clínicas em que está na hora de perguntar, uma vez cada. Quem pegou tem um minuto e meio; depois disso outro servidor
-- pega.
create function pix_na_vez(p_cabem int) returns table (clinica uuid) language sql
security definer set search_path = public, pg_temp as $$
  with vez as (select b.clinica_id from pix_banco b where b.ligada and b.proxima_em <= now()
    order by b.proxima_em limit p_cabem for update skip locked)
  update pix_banco b set proxima_em = now() + interval '90 seconds' from vez v where b.clinica_id = v.clinica_id
  returning b.clinica_id
$$;
revoke execute on function pix_na_vez(int) from public;
grant execute on function pix_na_vez(int) to silvea_app;
