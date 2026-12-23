-- Nutrição: catálogo de alimentos, alimentos e receitas da clínica, e o plano alimentar.

-- Catálogo comum a todas as clínicas: não tem dado de ninguém. Vem de `banco/catalogo/alimentos.tsv`, pelo
-- `silvea migrar`. Nutriente que a fonte não mediu não tem chave em `por_100g`: ausente é diferente de zero.
create table alimentos (
  id uuid primary key,
  nome text not null,
  busca text collate "C" not null,
  grupo text not null,
  fonte text not null,
  por_100g jsonb not null check (jsonb_typeof(por_100g) = 'object')
);
create index alimentos_do_grupo on alimentos (grupo);
grant select on alimentos to silvea_app;
-- Uma linha por palavra do nome, para achar pelo começo de qualquer uma.
create table alimento_palavras (
  palavra text collate "C" not null,
  alimento_id uuid not null references alimentos on delete cascade,
  primary key (palavra, alimento_id)
);
create index palavras_do_alimento on alimento_palavras (alimento_id);
grant select on alimento_palavras to silvea_app;

create function palavras_de(p text) returns setof text language sql immutable as $$
  select distinct w from unnest(regexp_split_to_array(sem_acento(p), '\W+')) w where w <> ''
$$;
create function indexa_alimento() returns trigger language plpgsql as $$
begin
  delete from alimento_palavras where alimento_id = new.id;
  insert into alimento_palavras select w, new.id from palavras_de(new.nome) w;
  return null;
end $$;
create trigger indexa_ao_gravar after insert or update of nome on alimentos for each row execute function indexa_alimento();

create table alimentos_da_clinica (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  grupo text not null default 'Da clínica' check (length(grupo) between 2 and 60),
  por_100g jsonb not null check (jsonb_typeof(por_100g) = 'object'),
  medidas jsonb not null default '[]' check (jsonb_typeof(medidas) = 'array'),
  -- Tirado da busca. Continua aqui: rascunho e receita ainda podem apontar para ele.
  ativo boolean not null default true,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('alimentos_da_clinica');
create index alimentos_da_clinica_grupo on alimentos_da_clinica (clinica_id, grupo) where ativo;

-- Receita de cozinha: é da clínica, sem paciente. Os nutrientes saem dos ingredientes a cada leitura.
create table receitas_de_cozinha (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  grupo text not null default 'Receitas da clínica' check (length(grupo) between 2 and 60),
  porcoes numeric(6,2) not null check (porcoes > 0),
  -- Peso pronto. Vazio, vale a soma do que entrou, e a tela diz.
  gramas numeric(8,1) check (gramas > 0),
  ingredientes jsonb not null check (jsonb_typeof(ingredientes) = 'array'),
  preparo text not null default '' check (length(preparo) <= 8000),
  minutos smallint check (minutos between 1 and 2880),
  alergenos text[] not null default '{}' check (cardinality(alergenos) <= 20),
  ativo boolean not null default true,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('receitas_de_cozinha');
create index receitas_de_cozinha_grupo on receitas_de_cozinha (clinica_id, grupo) where ativo;

create table despensa_palavras (
  clinica_id uuid not null references clinicas,
  palavra text collate "C" not null,
  alimento_id uuid not null,
  primary key (clinica_id, palavra, alimento_id)
);
select proteger('despensa_palavras');
create index palavras_da_despensa on despensa_palavras (clinica_id, alimento_id);
create function indexa_despensa() returns trigger language plpgsql as $$
begin
  if tg_op <> 'INSERT' then
    delete from despensa_palavras where clinica_id = old.clinica_id and alimento_id = old.id;
  end if;
  if tg_op <> 'DELETE' then
    if new.ativo then
      insert into despensa_palavras select new.clinica_id, w, new.id from palavras_de(new.nome) w;
    end if;
  end if;
  return null;
end $$;
create trigger indexa_ao_gravar after insert or delete or update of nome, ativo on alimentos_da_clinica for each row execute function indexa_despensa();
create trigger indexa_ao_gravar after insert or delete or update of nome, ativo on receitas_de_cozinha for each row execute function indexa_despensa();

-- O que esta clínica mais usa, e as medidas que ela mesma escreveu: "colher de sopa", 25 g.
create table alimento_usos (
  clinica_id uuid not null references clinicas,
  alimento_id uuid not null,
  vezes int not null default 1,
  medidas jsonb not null default '[]',
  primary key (clinica_id, alimento_id)
);
select proteger('alimento_usos');
create index alimentos_mais_usados on alimento_usos (clinica_id, vezes desc, alimento_id);

create table planos_alimentares (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- Vazio só no modelo, que é da clínica.
  paciente_id uuid,
  modelo boolean not null default false,
  nome text not null check (length(nome) between 2 and 120),
  situacao text not null default 'rascunho' check (situacao in ('rascunho','valendo','encerrado')),
  meta jsonb check (jsonb_typeof(meta) = 'object'),
  -- A caloria do dia, para a lista não refazer a conta de cada plano.
  kcal int,
  refeicoes jsonb not null default '[]' check (jsonb_typeof(refeicoes) = 'array'),
  orientacoes text not null default '' check (length(orientacoes) <= 8000),
  de date,
  ate date check (ate >= de),
  -- Os alimentos como eram quando passou a valer: mudar o catálogo depois não muda o que o paciente recebeu.
  alimentos jsonb,
  -- O que o celular do paciente mostra, pronto.
  celular jsonb,
  profissional_id uuid,
  valendo_em timestamptz,
  encerrado_em timestamptz,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, criado_por) references usuarios,
  check (modelo = (paciente_id is null)),
  check (not modelo or situacao = 'rascunho'),
  check ((situacao = 'rascunho') = (valendo_em is null)),
  check ((situacao = 'rascunho') = (alimentos is null)),
  check ((situacao = 'rascunho') = (celular is null)),
  check ((situacao = 'encerrado') = (encerrado_em is not null)),
  check (situacao = 'rascunho' or profissional_id is not null)
);
select proteger('planos_alimentares');
create index planos_do_paciente_alimentar on planos_alimentares (clinica_id, paciente_id, id desc);
create index modelos_alimentares on planos_alimentares (clinica_id, nome) where modelo;
create unique index plano_valendo on planos_alimentares (clinica_id, paciente_id) where situacao = 'valendo';

-- O que já valeu não muda nem se apaga. Só pode encerrar, e o encerrado só reabre pelo desfazer.
create function plano_alimentar_fixo() returns trigger language plpgsql as $$
declare
  livre text[] := '{situacao,encerrado_em,versao}';
begin
  if old.situacao = 'rascunho' then return coalesce(new, old); end if;
  if tg_op = 'DELETE' or to_jsonb(new) - livre <> to_jsonb(old) - livre
     or not ((old.situacao = 'valendo' and new.situacao in ('valendo','encerrado'))
             or new.situacao = old.situacao or (desfazendo() and new.situacao = 'valendo')) then
    raise exception 'plano que já valeu não pode ser alterado' using errcode = 'restrict_violation', constraint = 'ja_vale';
  end if;
  return new;
end $$;
create trigger plano_fixo before update or delete on planos_alimentares for each row execute function plano_alimentar_fixo();

-- ---------------------------------------------------------------------------------------------------------
-- O alimento, venha de onde vier. Receita sai com os ingredientes, e a conta dela é do servidor.
-- ---------------------------------------------------------------------------------------------------------
create function alimentos_por_id(p_ids uuid[]) returns table (
  id uuid, nome text, grupo text, fonte text, por_100g jsonb, medidas jsonb, origem text, ativo boolean,
  porcoes float8, gramas float8, ingredientes jsonb, preparo text, minutos smallint, alergenos text[], versao int
) language sql stable as $$
  select a.id, a.nome, a.grupo, a.fonte, a.por_100g,
         coalesce((select u.medidas from alimento_usos u where u.clinica_id = (select clinica_atual()) and u.alimento_id = a.id), '[]'),
         'catalogo', true, null::float8, null::float8, null::jsonb, null::text, null::smallint, '{}'::text[], null::int
  from alimentos a where a.id = any(p_ids)
  union all
  select a.id, a.nome, a.grupo, 'Da clínica', a.por_100g,
         a.medidas || coalesce((select u.medidas from alimento_usos u where u.clinica_id = a.clinica_id and u.alimento_id = a.id), '[]'),
         'clinica', a.ativo, null, null, null, null, null, '{}', a.versao
  from alimentos_da_clinica a where a.clinica_id = (select clinica_atual()) and a.id = any(p_ids)
  union all
  select r.id, r.nome, r.grupo, 'Receita da clínica', '{}', '[]', 'receita', r.ativo, r.porcoes::float8, r.gramas::float8, r.ingredientes, r.preparo, r.minutos, r.alergenos, r.versao
  from receitas_de_cozinha r where r.clinica_id = (select clinica_atual()) and r.id = any(p_ids)
$$;

-- Os ids que servem para a busca, na ordem da tela. `p_palavras` já vem sem acento; cada uma é o começo de uma
-- palavra do nome. Vem antes o nome que começa pela palavra inteira, depois o que começa por ela, e entre iguais o mais
-- simples, que diz menos antes da vírgula e no todo: "mama" traz "Mamão, Papaia, cru" antes de "Mamão verde, doce em
-- calda". Sem busca, a ordem é a do alfabeto.
create function acha_alimentos(p_palavras text[], p_grupo text, p_depois uuid, p_limite int) returns table (id uuid, ordem bigint)
language sql stable as $$
  with achado as (
    select x.alimento_id from (
      select p.alimento_id, w.n from unnest(p_palavras) with ordinality w(c, n)
        join alimento_palavras p on p.palavra >= w.c and p.palavra < w.c || chr(1114111)
      union
      select p.alimento_id, w.n from unnest(p_palavras) with ordinality w(c, n)
        join despensa_palavras p on p.clinica_id = (select clinica_atual()) and p.palavra >= w.c and p.palavra < w.c || chr(1114111)
    ) x group by 1 having count(*) = cardinality(p_palavras)
  ), fila as (
    select a.id, a.busca as nome, a.grupo from alimentos a
      where case when p_palavras = '{}' then a.grupo = p_grupo else a.id in (select alimento_id from achado) end
    union all
    select a.id, sem_acento(a.nome), a.grupo from alimentos_da_clinica a
      where a.clinica_id = (select clinica_atual()) and a.ativo
        and case when p_palavras = '{}' then a.grupo = p_grupo else a.id in (select alimento_id from achado) end
    union all
    select a.id, sem_acento(a.nome), a.grupo from receitas_de_cozinha a
      where a.clinica_id = (select clinica_atual()) and a.ativo
        and case when p_palavras = '{}' then a.grupo = p_grupo else a.id in (select alimento_id from achado) end
  ), posta as (
    select f.id, row_number() over (order by case when p_palavras <> '{}' then
        array[(l.p[1] <> p_palavras[1])::int, (not starts_with(f.nome, p_palavras[1]))::int,
          cardinality(regexp_split_to_array(split_part(f.nome, ',', 1), '\W+')), cardinality(l.p), length(f.nome)] end,
        f.nome collate "C", f.id) as n
    from fila f, lateral (select regexp_split_to_array(f.nome, '\W+') as p) l where p_grupo is null or f.grupo = p_grupo
  )
  select p.id, p.n from posta p
  where p_depois is null or p.n > (select x.n from posta x where x.id = p_depois) order by p.n limit p_limite
$$;

-- ---------------------------------------------------------------------------------------------------------
-- Como volta
-- ---------------------------------------------------------------------------------------------------------
select captura('alimentos_da_clinica');
select captura('receitas_de_cozinha');
-- O rascunho grava a cada pausa de quem escreve: só nascer, valer, encerrar e apagar são passos.
select captura('planos_alimentares', p_fora => '{alimentos,celular}', p_muda => '{situacao,paciente_id}',
  p_guarda => $$t.situacao = 'rascunho'$$);

-- ---------------------------------------------------------------------------------------------------------
-- O plano segue a pessoa quando duas fichas se juntam
-- ---------------------------------------------------------------------------------------------------------
-- Estas funções são de todas as áreas. Cada migração soma a sua linha ao que já existe, em vez de copiar a lista.
do $$
declare
  f text;
begin
  select string_agg(format('(%L, %L, %L)', tabela, chave, regra), ', ' order by tabela collate "C") into f
    from (select * from tabelas_do_paciente() union all values ('planos_alimentares', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';

  f := pg_get_functiondef('impede_juntar(uuid, uuid)'::regprocedure);
  execute regexp_replace(f, 'select case', $r$select case
    when (select count(*) from planos_alimentares where clinica_id = clinica_atual() and paciente_id in (p_de, p_para) and situacao = 'valendo') > 1
      then 'dois_planos_alimentares'$r$);

  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  f := regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'plano_alimentar' then (select paciente_id from planos_alimentares where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'alimento' then (select nome from alimentos_da_clinica where clinica_id = clinica_atual() and id = p_id)
    when 'receita_de_cozinha' then (select nome from receitas_de_cozinha where clinica_id = clinica_atual() and id = p_id)$r$);

  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from planos_alimentares where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);

  -- O link do celular ganha o assunto.
  select pg_get_constraintdef(oid) into strict f from pg_constraint where conrelid = 'links'::regclass and conname = 'links_assunto_check';
  if f not like '%plano_alimentar%' then
    alter table links drop constraint links_assunto_check;
    execute 'alter table links add constraint links_assunto_check ' || replace(f, 'ARRAY[', 'ARRAY[''plano_alimentar''::text, ');
  end if;
end $$;
select tabela_de_paciente('planos_alimentares');
