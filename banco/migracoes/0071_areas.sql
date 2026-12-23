-- Áreas da saúde: qual a clínica atende, a ficha de cada uma, vacinas, sessões contadas, anotação sigilosa e mapa
-- de aplicação. Contrato em docs/API-AREAS.md.

-- Na ordem que a clínica escolheu: a primeira dá a palavra que a tela usa.
create table clinica_areas (
  clinica_id uuid primary key references clinicas,
  areas text[] not null check (cardinality(areas) between 1 and 20 and array_position(areas, null) is null),
  versao int not null default 1
);
select proteger('clinica_areas', 'select, insert, update');

-- Vazio, vale o que o conselho diz.
alter table profissionais add column area text check (area ~ '^[a-z_]{2,40}$');

create table avaliacoes (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  ficha text not null check (ficha ~ '^[a-z0-9_]{2,40}$'),
  quando timestamptz not null,
  valores jsonb not null check (jsonb_typeof(valores) = 'object' and valores <> '{}'),
  -- Guardadas prontas: se a fórmula mudar um dia, o que a pessoa leu continua o mesmo.
  contas jsonb not null default '{}' check (jsonb_typeof(contas) = 'object'),
  faltou jsonb not null default '{}' check (jsonb_typeof(faltou) = 'object'),
  nota text check (length(nota) between 1 and 4000),
  atendimento_id uuid,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, feita_por) references usuarios
);
create index avaliacoes_do_paciente on avaliacoes (clinica_id, paciente_id, quando desc, id desc) include (ficha);
create index avaliacoes_do_atendimento on avaliacoes (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('avaliacoes');

create table aplicacoes (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  quando timestamptz not null,
  desenho text not null check (desenho in ('rosto','corpo')),
  pontos jsonb not null check (jsonb_typeof(pontos) = 'array' and jsonb_array_length(pontos) between 1 and 200),
  limites jsonb not null default '[]' check (jsonb_typeof(limites) = 'array' and jsonb_array_length(limites) <= 40),
  atendimento_id uuid,
  feita_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, feita_por) references usuarios
);
create index aplicacoes_do_paciente on aplicacoes (clinica_id, paciente_id, quando desc, id desc);
create index aplicacoes_do_atendimento on aplicacoes (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('aplicacoes', 'select, insert, update');

-- Avaliação e aplicação são prontuário: seguem o atendimento. Encerrou, não entra, não muda e não sai. Sem
-- atendimento, quem fez corrige no primeiro dia. Vale também para o desfazer.
create function prontuario_fixo() returns trigger language plpgsql as $$
declare
  a record; atendimento uuid := case when tg_op = 'INSERT' then new.atendimento_id else old.atendimento_id end;
begin
  if tg_op = 'UPDATE' then
    if new.atendimento_id is distinct from old.atendimento_id then
      raise exception 'o atendimento não troca' using errcode = 'restrict_violation', constraint = 'atendimento_nao_troca', table = tg_table_name;
    end if;
    new.criada_em := old.criada_em;
    new.feita_por := old.feita_por;
  end if;
  if atendimento is not null then
    -- Preso até o fim: ninguém encerra no meio desta gravação.
    select x.situacao, x.paciente_id into a from atendimentos x
      where x.clinica_id = coalesce(new.clinica_id, old.clinica_id) and x.id = atendimento for share;
    if a.situacao = 'encerrado' then
      raise exception 'atendimento encerrado' using errcode = 'restrict_violation', constraint = 'ja_encerrado', table = tg_table_name;
    end if;
    if tg_op = 'INSERT' and a.paciente_id is distinct from new.paciente_id then
      raise exception 'atendimento de outra pessoa' using errcode = 'restrict_violation', constraint = 'atendimento_de_outro', table = tg_table_name;
    end if;
  elsif tg_op <> 'INSERT' and old.criada_em < now() - interval '24 hours' then
    raise exception 'passou um dia' using errcode = 'restrict_violation', constraint = 'passou_um_dia', table = tg_table_name;
  end if;
  return coalesce(new, old);
end $$;
create trigger fixa before insert or update or delete on avaliacoes for each row execute function prontuario_fixo();
create trigger fixa before insert or update or delete on aplicacoes for each row execute function prontuario_fixo();

create table vacinas (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  vacina text not null check (length(vacina) between 2 and 120),
  dose text check (length(dose) between 1 and 40),
  aplicada_em date not null,
  lote text check (length(lote) between 1 and 40),
  fabricante text check (length(fabricante) between 1 and 80),
  validade date,
  local text check (length(local) between 1 and 80),
  -- Tomada em outro lugar: entra pelo que está na carteira.
  fora boolean not null default false,
  proxima_em date,
  registrada_por uuid not null,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint vacina_com_lote_vencido check (fora or validade is null or validade >= aplicada_em),
  constraint proxima_dose_depois check (proxima_em is null or proxima_em > aplicada_em),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, registrada_por) references usuarios
);
create index vacinas_do_paciente on vacinas (clinica_id, paciente_id, aplicada_em desc, id desc);
create index vacinas_a_vencer on vacinas (clinica_id, proxima_em, id) where proxima_em is not null;
select proteger('vacinas');

create table tratamentos (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  area text check (area ~ '^[a-z_]{2,40}$'),
  total smallint not null check (total between 1 and 400),
  objetivo text check (length(objetivo) between 1 and 2000),
  profissional_id uuid,
  situacao text not null default 'andando' check (situacao in ('andando','terminado','parado')),
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, profissional_id) references profissionais,
  foreign key (clinica_id, criado_por) references usuarios
);
create index tratamentos_do_paciente on tratamentos (clinica_id, paciente_id, criado_em desc, id desc);
create index tratamentos_andando on tratamentos (clinica_id, criado_em, id) where situacao = 'andando';
select proteger('tratamentos', 'select, insert, update');

create table tratamento_sessoes (
  clinica_id uuid not null,
  id uuid not null,
  tratamento_id uuid not null,
  quando timestamptz not null default now(),
  como text not null check (como in ('feita','faltou','desmarcou')),
  atendimento_id uuid,
  nota text check (length(nota) between 1 and 1000),
  marcada_por uuid not null,
  primary key (clinica_id, id),
  foreign key (clinica_id, tratamento_id) references tratamentos,
  foreign key (clinica_id, atendimento_id) references atendimentos,
  foreign key (clinica_id, marcada_por) references usuarios
);
create index sessoes_do_tratamento on tratamento_sessoes (clinica_id, tratamento_id, quando, id);
-- Um atendimento conta uma sessão só, mesmo com dois toques no botão.
create unique index sessao_do_atendimento on tratamento_sessoes (clinica_id, atendimento_id) where atendimento_id is not null;
select proteger('tratamento_sessoes');

-- Só o autor abre. O texto chega fechado pelo cofre, em base64 e sempre do mesmo tamanho: nem o quanto foi escrito
-- aparece aqui, no diário do desfazer ou no arquivo de levar embora. Texto claro nem entra: a regra recusa.
-- O começo da regra é a versão do cofre, o byte 1. Depois dela vem a identidade da chave, que pode ser qualquer uma.
create table sigilosas (
  clinica_id uuid not null,
  id uuid not null,
  paciente_id uuid not null,
  autor_id uuid not null,
  quando timestamptz not null default now(),
  cifra text not null constraint sigilosa_fechada check (length(cifra) = 21892 and cifra ~ '^A[Q-Za-f][A-Za-z0-9+/]+={0,2}$'),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, autor_id) references usuarios
);
create index sigilosas_do_paciente on sigilosas (clinica_id, paciente_id, quando desc, id desc);
select proteger('sigilosas');
-- O autor entra na chave da cifra: trocado, o texto não abre mais.
create function sigilosa_e_do_autor() returns trigger language plpgsql as $$
begin
  if new.autor_id <> old.autor_id or new.id <> old.id then
    raise exception 'a anotação é de quem escreveu' using errcode = 'restrict_violation', constraint = 'so_o_autor', table = tg_table_name;
  end if;
  return new;
end $$;
create trigger do_autor before update on sigilosas for each row execute function sigilosa_e_do_autor();

-- Uma tabela nova com paciente entra na lista de juntar cadastros sem ninguém reescrever a lista inteira: duas
-- migrações que a copiassem ao mesmo tempo apagariam uma a linha da outra. Chame depois dos gatilhos da tabela.
create function entra_no_paciente(p_tabela regclass, p_chave text default 'id', p_regra text default 'muda') returns void
language plpgsql set search_path = public, pg_temp as $$
declare lista text;
begin
  select string_agg(format('(%L,%L,%L)', x.tabela, x.chave, x.regra), ', ' order by x.tabela) into lista
    from (select * from tabelas_do_paciente() t where t.tabela <> p_tabela::text
          union all select p_tabela::text, p_chave, p_regra) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) '
    || 'language sql immutable as $lista$ values ' || lista || ' $lista$';
  if p_regra <> 'propria' then perform tabela_de_paciente(p_tabela); end if;
end $$;
revoke execute on function entra_no_paciente(regclass, text, text) from public;
select entra_no_paciente(t::regclass) from unnest('{aplicacoes,avaliacoes,sigilosas,tratamentos,vacinas}'::text[]) t;

-- Atendimento aberto no paciente errado: o que foi preenchido nele vai junto. A sessão contada é do tratamento de
-- quem estava aqui, então fica lá, sem o atendimento, para a pessoa conferir.
create function fichas_vao_junto() returns trigger language plpgsql as $$
begin
  update avaliacoes set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  update aplicacoes set paciente_id = new.paciente_id, versao = versao + 1 where clinica_id = new.clinica_id and atendimento_id = new.id;
  update tratamento_sessoes set atendimento_id = null where clinica_id = new.clinica_id and atendimento_id = new.id;
  return null;
end $$;
create trigger fichas_vao_junto after update of paciente_id on atendimentos for each row
  when (new.paciente_id is distinct from old.paciente_id and not desfazendo() and not juntando()) execute function fichas_vao_junto();

select captura('clinica_areas', '{clinica_id}', p_evento => 'modulos:clinica_id');
select captura('avaliacoes', p_evento => 'avaliacao:paciente_id');
select captura('aplicacoes', p_evento => 'aplicacao:paciente_id');
select captura('vacinas', p_evento => 'vacina:paciente_id');
select captura('tratamentos', p_evento => 'tratamento:paciente_id');
select captura('tratamento_sessoes');
-- Sem aviso ao vivo: nem que alguém escreveu agora sai para as outras telas.
select captura('sigilosas');
