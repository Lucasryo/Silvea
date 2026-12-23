-- A nutricionista fora do consultório: o que a pessoa comeu ontem, o grupo da academia e a empresa em visita técnica.
-- Contrato em docs/API-AREAS.md. O controle diário da cozinha não é daqui: é de outro produto da casa.

-- ---------------------------------------------------------------------------------------------------------
-- Recordatório de 24 horas
-- ---------------------------------------------------------------------------------------------------------
create table recordatorios (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  dia date not null,
  -- A mesma forma do plano: refeições, itens e trocas. A conta fica no servidor.
  refeicoes jsonb not null default '[]' check (jsonb_typeof(refeicoes) = 'array'),
  nota text check (length(nota) between 1 and 4000),
  kcal int,
  -- Os alimentos como eram no dia: mudar um alimento da clínica depois não muda o que foi contado aqui.
  alimentos jsonb not null default '{}' check (jsonb_typeof(alimentos) = 'object'),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('recordatorios');
create index recordatorios_do_paciente on recordatorios (clinica_id, paciente_id, dia desc, id desc);

-- É prontuário: quem escreveu corrige no primeiro dia, e depois faz outro. Vale também para o desfazer.
create function recordatorio_fixo() returns trigger language plpgsql as $$
begin
  if old.criado_em < now() - interval '24 hours' then
    raise exception 'passou um dia' using errcode = 'restrict_violation', constraint = 'passou_um_dia', table = tg_table_name;
  end if;
  if tg_op = 'UPDATE' then
    new.criado_em := old.criado_em;
    new.criado_por := old.criado_por;
  end if;
  return coalesce(new, old);
end $$;
create trigger fixa before update or delete on recordatorios for each row execute function recordatorio_fixo();
select captura('recordatorios', p_evento => 'recordatorio:paciente_id');

-- ---------------------------------------------------------------------------------------------------------
-- Grupos: a academia, o box, a turma
-- ---------------------------------------------------------------------------------------------------------
create table grupos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  onde text check (length(onde) between 1 and 200),
  contato text check (length(contato) between 1 and 120),
  telefone text check (length(telefone) between 1 and 30),
  situacao text not null default 'ativo' check (situacao in ('ativo','encerrado')),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criado_por) references usuarios
);
select proteger('grupos');

create table grupo_pessoas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  grupo_id uuid not null,
  paciente_id uuid not null,
  entrou_em timestamptz not null default now(),
  posta_por uuid not null,
  primary key (clinica_id, id),
  unique (clinica_id, grupo_id, paciente_id),
  foreign key (clinica_id, grupo_id) references grupos,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, posta_por) references usuarios
);
select proteger('grupo_pessoas');
create index grupos_do_paciente on grupo_pessoas (clinica_id, paciente_id);

select captura('grupos', p_evento => 'grupo',
  p_guarda => $$not exists (select 1 from grupo_pessoas p where p.clinica_id = t.clinica_id and p.grupo_id = t.id)$$);
select captura('grupo_pessoas', p_evento => 'grupo:grupo_id');

-- ---------------------------------------------------------------------------------------------------------
-- Empresas em visita técnica
-- ---------------------------------------------------------------------------------------------------------
create table empresas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 160),
  -- Sem ponto nem barra. Pode ter letra.
  cnpj text check (cnpj ~ '^[0-9A-Z]{12}[0-9]{2}$'),
  tipo text not null check (tipo in ('restaurante','industria','escola','hospital','outro')),
  endereco text check (length(endereco) between 1 and 300),
  contato text check (length(contato) between 1 and 120),
  telefone text check (length(telefone) between 1 and 30),
  email text check (length(email) between 3 and 200),
  horas_mes numeric(5,1) check (horas_mes > 0 and horas_mes <= 744),
  responsavel_tecnica boolean not null default false,
  situacao text not null default 'ativa' check (situacao in ('ativa','encerrada')),
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, criada_por) references usuarios
);
select proteger('empresas');
create unique index empresa_cnpj on empresas (clinica_id, cnpj) where cnpj is not null;

create table visitas_tecnicas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  empresa_id uuid not null,
  dia date not null,
  roteiro text not null check (roteiro ~ '^[a-z_]{2,40}$'),
  situacao text not null default 'rascunho' check (situacao in ('rascunho','fechada')),
  -- [{item_id, vale, nota, quem, ate}]
  respostas jsonb not null default '[]' check (jsonb_typeof(respostas) = 'array'),
  texto text not null default '' check (length(texto) <= 8000),
  conforme_pct smallint check (conforme_pct between 0 and 100),
  -- O roteiro com as respostas, a conta e quem assina, como estavam na hora de fechar.
  fechado jsonb check (jsonb_typeof(fechado) = 'object'),
  -- A visita com que esta se compara, também a da hora de fechar.
  anterior_id uuid,
  profissional_id uuid,
  fechada_em timestamptz,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, empresa_id) references empresas,
  foreign key (clinica_id, anterior_id) references visitas_tecnicas,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, criada_por) references usuarios,
  check ((situacao = 'fechada') = (fechado is not null and fechada_em is not null and profissional_id is not null))
);
select proteger('visitas_tecnicas');
create index visitas_da_empresa on visitas_tecnicas (clinica_id, empresa_id, dia desc, id desc);

-- A visita fechada é o que foi visto no dia, assinado. Não muda, não some, nem pelo desfazer.
create function visita_fixa() returns trigger language plpgsql as $$
begin
  if old.situacao = 'fechada' then
    raise exception 'visita fechada não pode ser alterada' using errcode = 'restrict_violation', constraint = 'visita_fechada', table = tg_table_name;
  end if;
  return coalesce(new, old);
end $$;
create trigger fixa before update or delete on visitas_tecnicas for each row execute function visita_fixa();

create table empresa_pendencias (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  empresa_id uuid not null,
  -- A visita que achou. Vazia, alguém anotou por fora.
  visita_id uuid,
  -- O item do roteiro. Não se chama `item_id` porque não é uuid, e o diário do desfazer lê esse nome como um.
  item text check (item ~ '^[a-z0-9_]{2,60}$'),
  texto text not null check (length(texto) between 2 and 1000),
  quem text not null check (length(quem) between 2 and 120),
  ate date not null,
  situacao text not null default 'aberta' check (situacao in ('aberta','resolvida')),
  resolvida_em timestamptz,
  resolvida_por uuid,
  criada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, empresa_id) references empresas,
  foreign key (clinica_id, visita_id) references visitas_tecnicas,
  foreign key (clinica_id, resolvida_por) references usuarios,
  foreign key (clinica_id, criada_por) references usuarios,
  check ((situacao = 'resolvida') = (resolvida_em is not null and resolvida_por is not null))
);
select proteger('empresa_pendencias', 'select, insert, update');
create index pendencias_por_prazo on empresa_pendencias (clinica_id, ate, id) where situacao = 'aberta';
create index pendencias_resolvidas on empresa_pendencias (clinica_id, resolvida_em desc, id desc) where situacao = 'resolvida';
create index pendencias_da_empresa on empresa_pendencias (clinica_id, empresa_id, situacao);
create index pendencias_da_visita on empresa_pendencias (clinica_id, visita_id) where visita_id is not null;
-- O mesmo item em duas visitas é a mesma pendência, que continua.
create unique index pendencia_aberta on empresa_pendencias (clinica_id, empresa_id, item) where situacao = 'aberta' and item is not null;

select captura('empresas', p_evento => 'empresa',
  p_guarda => $$not exists (select 1 from visitas_tecnicas v where v.clinica_id = t.clinica_id and v.empresa_id = t.id)
    and not exists (select 1 from empresa_pendencias p where p.clinica_id = t.clinica_id and p.empresa_id = t.id)$$);
-- O rascunho grava a cada pausa de quem escreve: só nascer, fechar e apagar são passos.
select captura('visitas_tecnicas', p_muda => '{situacao}', p_guarda => $$t.situacao = 'rascunho'$$, p_evento => 'empresa:empresa_id');
select captura('empresa_pendencias', p_evento => 'empresa:empresa_id');

-- ---------------------------------------------------------------------------------------------------------
-- Listas de todas as áreas: cada migração soma a sua linha ao que estiver valendo
-- ---------------------------------------------------------------------------------------------------------
do $$
declare
  f text;
begin
  select string_agg(format('(%L, %L, %L)', tabela, chave, regra), ', ' order by tabela collate "C") into f
    from (select * from tabelas_do_paciente() union all values ('grupo_pessoas', 'id', 'muda'), ('recordatorios', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';

  f := pg_get_functiondef('impede_juntar(uuid, uuid)'::regprocedure);
  execute regexp_replace(f, 'select case', $r$select case
    when exists (select 1 from grupo_pessoas a join grupo_pessoas b on b.clinica_id = a.clinica_id and b.grupo_id = a.grupo_id and b.paciente_id = p_para
                 where a.clinica_id = clinica_atual() and a.paciente_id = p_de) then 'mesmo_grupo'$r$);

  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  f := regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'recordatorio' then (select paciente_id from recordatorios where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'grupo' then (select nome from grupos where clinica_id = clinica_atual() and id = p_id)
    when 'empresa' then (select nome from empresas where clinica_id = clinica_atual() and id = p_id)
    when 'visita_tecnica' then (select e.nome from visitas_tecnicas v join empresas e on e.clinica_id = v.clinica_id and e.id = v.empresa_id where v.clinica_id = clinica_atual() and v.id = p_id)
    when 'pendencia' then (select e.nome from empresa_pendencias p join empresas e on e.clinica_id = p.clinica_id and e.id = p.empresa_id where p.clinica_id = clinica_atual() and p.id = p_id)$r$);

  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from recordatorios where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
select tabela_de_paciente('recordatorios');
select tabela_de_paciente('grupo_pessoas');
