-- Para casa: o que a pessoa faz entre um encontro e outro, e o que ela marca pelo celular. E as metas do tratamento.
-- Contrato em docs/API-AREAS.md.

create table casa_programas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  situacao text not null default 'andando' check (situacao in ('andando','encerrado')),
  de date not null,
  ate date check (ate >= de),
  -- [{id, tipo, nome, como, quantas, dias, vezes_por_dia, pergunta, desde}]. `desde` é de quando vale o combinado do
  -- item: mudou os dias ou as vezes, a conta recomeça ali, e o que passou não vira falta.
  itens jsonb not null check (jsonb_typeof(itens) = 'array' and jsonb_array_length(itens) between 1 and 20),
  recado text check (length(recado) between 1 and 1000),
  -- Voltou depois de encerrado: os dias parados não contam.
  andando_desde date not null,
  encerrado_em timestamptz,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, criado_por) references usuarios,
  check ((situacao = 'encerrado') = (encerrado_em is not null))
);
select proteger('casa_programas', 'select, insert, update');
create index casa_do_paciente on casa_programas (clinica_id, paciente_id, criado_em desc, id desc);

-- O que a pessoa marcou pelo celular. Não se apaga nem se reescreve: ela só desmarca, e no mesmo dia.
create table casa_marcas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  programa_id uuid not null,
  item_id uuid not null,
  -- Como o item era na hora: mudar o programa depois não muda o que a pessoa respondeu.
  item text not null check (length(item) between 2 and 120),
  pergunta text check (pergunta in ('dor','humor','livre')),
  dia date not null,
  vez smallint not null check (vez between 1 and 6),
  quando timestamptz not null default now(),
  nota smallint check (nota between 0 and 10),
  texto text check (length(texto) between 1 and 600),
  desmarcada_em timestamptz,
  primary key (clinica_id, id),
  foreign key (clinica_id, programa_id) references casa_programas
);
-- O pedido do celular entra por aqui sem sessão: pode pôr uma marca e desmarcar, mais nada.
select proteger('casa_marcas', 'select, insert');
grant update (desmarcada_em) on casa_marcas to silvea_app;
create unique index casa_marca_repetida on casa_marcas (clinica_id, programa_id, dia, item_id, vez) where desmarcada_em is null;
create index casa_marcas_do_programa on casa_marcas (clinica_id, programa_id, quando desc, id desc) where desmarcada_em is null;

create function casa_marca_fixa() returns trigger language plpgsql as $$
begin
  if tg_op = 'DELETE' or old.desmarcada_em is not null or new.desmarcada_em is null
     or to_jsonb(new) - 'desmarcada_em' <> to_jsonb(old) - 'desmarcada_em' or old.quando < now() - interval '24 hours' then
    raise exception 'o que a pessoa marcou não pode ser alterado' using errcode = 'restrict_violation', constraint = 'marca_fixa';
  end if;
  return new;
end $$;
create trigger marca_fixa before update or delete on casa_marcas for each row execute function casa_marca_fixa();

-- Modelos da clínica, sem paciente. Sem área, serve a todas.
create table casa_modelos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  area text check (area ~ '^[a-z_]{2,40}$'),
  nome text not null check (length(nome) between 2 and 120),
  itens jsonb not null check (jsonb_typeof(itens) = 'array' and jsonb_array_length(itens) between 1 and 20),
  recado text check (length(recado) between 1 and 1000),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('casa_modelos', 'select, insert, delete');

-- Sete dias do programa, item a item, até hoje ou até o último em que ele valeu. `fechado` é o dia que já acabou:
-- só nele o que faltou conta como falta. Serve à clínica e ao celular, que são áreas diferentes.
create function casa_semana(p casa_programas, p_fuso text)
returns table (dia date, item_id uuid, vezes int, feitos int, fechado boolean) language sql stable as $$
  with h as (select (now() at time zone p_fuso)::date as hoje, (p.encerrado_em at time zone p_fuso)::date as fim),
  r as (select hoje, fim, least(hoje, p.ate, fim) as ultimo from h),
  i as (select (x ->> 'id')::uuid as id, (x ->> 'vezes_por_dia')::int as vezes, x -> 'dias' as dias,
               greatest(p.de, p.andando_desde, (x ->> 'desde')::date) as desde
        from jsonb_array_elements(p.itens) x),
  m as (select m.dia, m.item_id, count(*)::int as n from casa_marcas m, r
        where m.clinica_id = p.clinica_id and m.programa_id = p.id and m.desmarcada_em is null and m.dia between r.ultimo - 6 and r.ultimo
        group by 1, 2)
  select d.dia, i.id, i.vezes, least(coalesce(m.n, 0), i.vezes), d.dia < r.hoje and d.dia is distinct from r.fim
  from r cross join lateral (select r.ultimo - g as dia from generate_series(0, 6) g) d
  join i on d.dia >= i.desde and (i.dias = '[]' or i.dias @> to_jsonb(extract(dow from d.dia)::int))
  left join m on m.dia = d.dia and m.item_id = i.id
$$;
create function casa_resumo(p casa_programas, p_fuso text)
returns table (feitos_7d int, esperados_7d int, ultimo_em timestamptz, dor_media_7d float8, humor_media_7d float8) language sql stable as $$
  select s.feitos, s.esperados, u.quando, n.dor, n.humor
  from (select coalesce(sum(x.feitos), 0)::int as feitos, coalesce(sum(case when x.fechado then x.vezes else x.feitos end), 0)::int as esperados
        from casa_semana(p, p_fuso) x) s
  left join lateral (select m.quando from casa_marcas m where m.clinica_id = p.clinica_id and m.programa_id = p.id and m.desmarcada_em is null
                     order by m.quando desc, m.id desc limit 1) u on true
  cross join lateral (select round(avg(m.nota) filter (where m.pergunta = 'dor'), 1)::float8 as dor,
                             round(avg(m.nota) filter (where m.pergunta = 'humor'), 1)::float8 as humor
                      from casa_marcas m, (select least((now() at time zone p_fuso)::date, p.ate, (p.encerrado_em at time zone p_fuso)::date) as ultimo) r
                      where m.clinica_id = p.clinica_id and m.programa_id = p.id and m.desmarcada_em is null and m.nota is not null
                        and m.dia between r.ultimo - 6 and r.ultimo) n
$$;

-- ---------------------------------------------------------------------------------------------------------
-- Metas do tratamento
-- ---------------------------------------------------------------------------------------------------------
-- `metas` já é a meta de dinheiro do mês. Começo, alvo e agora são número ou texto curto, os três do mesmo jeito.
create table tratamento_metas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  tratamento_id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  comeco jsonb check (jsonb_typeof(comeco) in ('number','string')),
  alvo jsonb not null check (jsonb_typeof(alvo) in ('number','string')),
  -- O que a pessoa escreveu à mão, e quando. Medida mais nova que ele vale no lugar.
  agora jsonb check (jsonb_typeof(agora) in ('number','string')),
  agora_em timestamptz,
  unidade text check (length(unidade) between 1 and 20),
  situacao text not null default 'andando' check (situacao in ('andando','alcancada','deixada')),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, tratamento_id) references tratamentos,
  foreign key (clinica_id, criada_por) references usuarios,
  check ((agora is null) = (agora_em is null)),
  constraint meta_do_mesmo_jeito check (jsonb_typeof(coalesce(comeco, alvo)) = jsonb_typeof(alvo) and jsonb_typeof(coalesce(agora, alvo)) = jsonb_typeof(alvo))
);
select proteger('tratamento_metas', 'select, insert, update');
create index metas_do_tratamento on tratamento_metas (clinica_id, tratamento_id, criada_em, id);

create table tratamento_meta_passos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  meta_id uuid not null,
  quando timestamptz not null,
  valor float8 not null check (valor between -1000000 and 1000000),
  -- Em palavras, quando a meta é em palavras.
  agora text check (length(agora) between 1 and 120),
  nota text check (length(nota) between 1 and 1000),
  atendimento_id uuid,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, meta_id) references tratamento_metas,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, feita_por) references usuarios
);
select proteger('tratamento_meta_passos', 'select, insert, delete');
grant update (atendimento_id) on tratamento_meta_passos to silvea_app;
create index passos_da_meta on tratamento_meta_passos (clinica_id, meta_id, quando desc, id desc);
create index passos_da_meta_no_atendimento on tratamento_meta_passos (clinica_id, atendimento_id) where atendimento_id is not null;

-- Medida é prontuário: segue o atendimento, como as fichas da área. Encerrou, ou passou um dia, fica.
create function meta_passo_fixo() returns trigger language plpgsql as $$
declare
  a record; atendimento uuid := case when tg_op = 'INSERT' then new.atendimento_id else old.atendimento_id end; dono uuid;
begin
  if tg_op = 'UPDATE' then
    -- O atendimento foi para outra pessoa: a medida fica com o tratamento de quem estava aqui.
    if new.atendimento_id is null and to_jsonb(new) - 'atendimento_id' = to_jsonb(old) - 'atendimento_id' then return new; end if;
    if desfazendo() then return new; end if;
    raise exception 'medida não pode ser alterada' using errcode = 'restrict_violation', constraint = 'medida_fixa', table = tg_table_name;
  end if;
  if atendimento is not null then
    select x.situacao, x.paciente_id into a from atendimentos x
      where x.clinica_id = coalesce(new.clinica_id, old.clinica_id) and x.id = atendimento for share;
    if a.situacao = 'encerrado' then
      raise exception 'atendimento encerrado' using errcode = 'restrict_violation', constraint = 'ja_encerrado', table = tg_table_name;
    end if;
    if tg_op = 'INSERT' then
      select t.paciente_id into dono from tratamento_metas m join tratamentos t on t.clinica_id = m.clinica_id and t.id = m.tratamento_id
        where m.clinica_id = new.clinica_id and m.id = new.meta_id;
      if a.paciente_id is distinct from dono then
        raise exception 'atendimento de outra pessoa' using errcode = 'restrict_violation', constraint = 'atendimento_de_outro', table = tg_table_name;
      end if;
    end if;
  elsif tg_op = 'DELETE' and old.criada_em < now() - interval '24 hours' then
    raise exception 'passou um dia' using errcode = 'restrict_violation', constraint = 'passou_um_dia', table = tg_table_name;
  end if;
  return coalesce(new, old);
end $$;
create trigger fixa before insert or update or delete on tratamento_meta_passos for each row execute function meta_passo_fixo();

create function medidas_soltam_atendimento() returns trigger language plpgsql as $$
begin
  update tratamento_meta_passos set atendimento_id = null where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger medidas_soltam after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not desfazendo() and not juntando()) execute function medidas_soltam_atendimento();

-- ---------------------------------------------------------------------------------------------------------
-- Como volta
-- ---------------------------------------------------------------------------------------------------------
select captura('casa_programas', p_evento => 'para_casa:paciente_id',
  p_guarda => $$not exists (select 1 from casa_marcas m where m.clinica_id = t.clinica_id and m.programa_id = t.id)$$);
select captura('casa_modelos');
-- Sem o paciente na linha, o aviso ao vivo vai pelo tratamento.
select captura('tratamento_metas',
  p_guarda => $$not exists (select 1 from tratamento_meta_passos s where s.clinica_id = t.clinica_id and s.meta_id = t.id)$$,
  p_depois => $$select avisa('tratamento', t.paciente_id, t.versao) from tratamentos t
    where t.clinica_id = ($1 ->> 'clinica_id')::uuid and t.id = ($1 ->> 'tratamento_id')::uuid$$);
select captura('tratamento_meta_passos',
  p_depois => $$select avisa('tratamento', t.paciente_id, t.versao) from tratamento_metas m join tratamentos t on t.clinica_id = m.clinica_id and t.id = m.tratamento_id
    where m.clinica_id = ($1 ->> 'clinica_id')::uuid and m.id = ($1 ->> 'meta_id')::uuid$$);

-- ---------------------------------------------------------------------------------------------------------
-- Listas de todas as áreas
-- ---------------------------------------------------------------------------------------------------------
-- Cada migração soma a sua linha ao que estiver valendo, sem copiar a lista: `entra_no_paciente` (0071) para a
-- tabela com paciente, e a troca por texto para as outras. O histórico do programa e da meta tem o paciente como alvo,
-- então `coisas_da_pessoa` e `impede_juntar` não mudam.
select entra_no_paciente('casa_programas');
do $$
declare f text;
begin
  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'modelo_de_casa' then (select nome from casa_modelos where clinica_id = clinica_atual() and id = p_id)$r$);

  select pg_get_constraintdef(oid) into strict f from pg_constraint where conrelid = 'links'::regclass and conname = 'links_assunto_check';
  if f not like '%para_casa%' then
    alter table links drop constraint links_assunto_check;
    execute 'alter table links add constraint links_assunto_check ' || replace(f, 'ARRAY[', 'ARRAY[''para_casa''::text, ');
  end if;
end $$;
