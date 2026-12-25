-- O dinheiro para a frente. O saldo que a pessoa diz, quando não há extrato que diga por ela, e a conta que mudou de dia
-- sem esquecer quando vencia.

create table caixa_saldos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  -- Tudo o que há nas contas da clínica naquela hora. Pode estar no vermelho.
  valor bigint not null check (abs(valor) <= 10000000000),
  dia date not null,
  em timestamptz not null default now(),
  por uuid not null,
  vale boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id)
);
create index caixa_saldo_de_agora on caixa_saldos (clinica_id, em desc) where vale;
select proteger('caixa_saldos', 'select, insert, update');
select captura('caixa_saldos', p_quando => 'insert,update', p_evento => 'caixa',
  p_anula => $$update caixa_saldos set vale = false
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);

-- O vencimento de origem. A conta que se repete conta os meses por ele: o aluguel adiado para fevereiro ainda é o de janeiro.
alter table lancamentos add adiado_de date;

-- Quanto custa abrir a porta: o que a pessoa sabe do gasto e o caixa não. Vale no lugar da média, e diz onde ele entra.
create table custos_da_casa (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  categoria text not null check (length(categoria) between 2 and 40),
  -- Paga com ou sem paciente, existe só porque houve atendimento, ou não é gasto de atender.
  onde text not null check (onde in ('casa','atendimento','fora')),
  valor bigint check (valor between 0 and 10000000000),
  vale boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  unique (clinica_id, categoria)
);
select proteger('custos_da_casa', 'select, insert, update');
select captura('custos_da_casa', p_quando => 'insert,update', p_evento => 'custo',
  p_anula => $$update custos_da_casa set vale = false, versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);


-- Pacote de sessões que também é dinheiro: o que foi vendido, o que já foi feito e o que ainda se deve em atendimento.
create table pacotes (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  -- O atendimento que dá baixa sozinho. Vazio, qualquer um.
  tipo_id uuid,
  total smallint not null check (total between 1 and 200),
  preco bigint not null check (preco between 1 and 10000000000),
  validade date,
  vendido_em date not null,
  -- Pacote que começou antes da Silvea: o que já tinha sido feito e pago.
  antes smallint not null default 0 check (antes >= 0),
  pago_antes bigint not null default 0 check (pago_antes >= 0),
  parado_em date,
  parado_motivo text check (length(parado_motivo) between 3 and 300),
  devolvido bigint check (devolvido >= 0),
  vale boolean not null default true,
  criado_por uuid not null,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, tipo_id) references tipos_atendimento,
  check (antes <= total and pago_antes <= preco),
  check ((parado_em is null) = (parado_motivo is null) and (parado_em is null) = (devolvido is null))
);
create index pacotes_do_paciente on pacotes (clinica_id, paciente_id) where parado_em is null and vale;
select proteger('pacotes', 'select, insert, update');

create table pacote_usos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  pacote_id uuid not null,
  -- Nasceu do fim de um atendimento, ou foi escrito à mão.
  compromisso_id uuid,
  dia date not null,
  nota text check (length(nota) between 1 and 200),
  por uuid,
  vale boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, pacote_id) references pacotes,
  foreign key (clinica_id, compromisso_id) references compromissos
);
create index usos_do_pacote on pacote_usos (clinica_id, pacote_id, dia) where vale;
create unique index uso_do_compromisso on pacote_usos (clinica_id, compromisso_id) where compromisso_id is not null and vale;
select proteger('pacote_usos', 'select, insert, update');
alter table lancamentos add pacote_id uuid, add foreign key (clinica_id, pacote_id) references pacotes;
create index lancamentos_do_pacote on lancamentos (clinica_id, pacote_id) where pacote_id is not null;

select captura('pacotes', p_quando => 'insert,update', p_evento => 'pacote_vendido',
  p_anula => $$update pacotes set vale = false, versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$,
  p_guarda => $$not exists (select 1 from pacote_usos u where u.clinica_id = t.clinica_id and u.pacote_id = t.id and u.vale)$$);
select captura('pacote_usos', p_quando => 'insert,update', p_evento => 'pacote_vendido:pacote_id',
  p_anula => $$update pacote_usos set vale = false, versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);

-- A baixa ao encerrar: o atendimento finalizado gasta uma sessão do pacote que vence primeiro, no mesmo passo, e o passo
-- desfeito devolve. Serve à consulta encerrada, à agenda e a quem mais finalizar um horário.
create function pacote_da_baixa() returns trigger language plpgsql as $$
declare hoje date; qual uuid;
begin
  if desfazendo() then return null; end if;
  if old.situacao = 'finalizado' then
    update pacote_usos set vale = false, versao = versao + 1 where clinica_id = new.clinica_id and compromisso_id = new.id and vale;
    return null;
  end if;
  select (new.inicio at time zone c.fuso)::date into hoje from clinicas c where c.id = new.clinica_id;
  select p.id into qual from pacotes p
    where p.clinica_id = new.clinica_id and p.paciente_id = new.paciente_id and p.parado_em is null and p.vale
      and (p.tipo_id is null or p.tipo_id = new.tipo_id) and p.vendido_em <= hoje and (p.validade is null or p.validade >= hoje)
      and p.antes + (select count(*) from pacote_usos u where u.clinica_id = p.clinica_id and u.pacote_id = p.id and u.vale) < p.total
    order by p.tipo_id is null, p.validade nulls last, p.vendido_em, p.id limit 1 for update of p;
  if qual is null then return null; end if;
  insert into pacote_usos (clinica_id, id, pacote_id, compromisso_id, dia, por)
    values (new.clinica_id, id_em_ordem(), qual, new.id, hoje, nullif(current_setting('app.quem', true), '')::uuid)
    on conflict do nothing;
  perform avisa('pacote_vendido', qual, 1);
  return null;
end $$;
create trigger baixa_do_pacote after update of situacao on compromissos for each row
  when ((old.situacao = 'finalizado') <> (new.situacao = 'finalizado')) execute function pacote_da_baixa();

-- Quando duas fichas se juntam, o pacote vai com a pessoa, e o histórico sabe de quem ele é.
do $$ declare f text; begin
  select string_agg(format('(%L, %L, %L)', x.tabela, x.chave, x.regra), ', ' order by x.tabela, x.chave) into f
    from (select * from tabelas_do_paciente() union all values ('pacotes', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';
  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'pacote_vendido' then (select paciente_id from pacotes where clinica_id = clinica_atual() and id = p_id)$r$, 1, 2);
  f := pg_get_functiondef('coisas_da_pessoa(uuid)'::regprocedure);
  execute regexp_replace(f, 'select p_paciente', $r$select p_paciente
  union all select id from pacotes where clinica_id = clinica_atual() and paciente_id = p_paciente$r$);
end $$;
select tabela_de_paciente('pacotes');


-- A conversa com quem deve: o que já foi dito, o que a pessoa prometeu e quando a clínica decidiu parar.
create table cobrancas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  como text not null check (como in ('falou','sem_resposta','prometeu','parou','voltou')),
  texto text check (length(texto) between 1 and 500),
  promete date,
  dia date not null,
  em timestamptz not null default now(),
  por uuid not null,
  vale boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes,
  check ((como = 'prometeu') = (promete is not null))
);
create index cobrancas_do_paciente on cobrancas (clinica_id, paciente_id, em desc) where vale;
select proteger('cobrancas', 'select, insert, update');
select captura('cobrancas', p_quando => 'insert,update', p_evento => 'cobranca:paciente_id',
  p_anula => $$update cobrancas set vale = false, versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
do $$ declare f text; begin
  select string_agg(format('(%L, %L, %L)', x.tabela, x.chave, x.regra), ', ' order by x.tabela, x.chave) into f
    from (select * from tabelas_do_paciente() union all values ('cobrancas', 'id', 'muda')) x;
  execute 'create or replace function tabelas_do_paciente() returns table (tabela text, chave text, regra text) language sql immutable as $l$ values ' || f || ' $l$';
  f := pg_get_functiondef('alvo_do_historico(text, uuid)'::regprocedure);
  execute regexp_replace(f, 'case p_alvo', $r$case p_alvo
    when 'cobranca' then p_id$r$, 1, 2);
end $$;
select tabela_de_paciente('cobrancas');
