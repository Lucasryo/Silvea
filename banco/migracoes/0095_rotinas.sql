-- Rotinas: a regra que o relógio cumpre. Mora na mesma tabela das outras regras, na mesma ordem, com a mesma história
-- e o mesmo desfazer. O que muda é ter passos: a regra sem passos quem consulta é a tela, na hora da decisão.

alter table regras
  -- Só mostra, prepara e espera o sim, ou faz sozinha.
  add column nivel text not null default 'mostra' check (nivel in ('mostra','prepara','sozinha')),
  -- O caminho, um item por passo. A forma de cada um é conferida em operacao::rotinas.
  add column passos jsonb check (jsonb_typeof(passos) = 'array' and jsonb_array_length(passos) between 1 and 5),
  -- Só vale o que acontece daqui para a frente: ligar não dispara o que já tinha vencido.
  add column valendo_em timestamptz,
  -- Quantas por dia são o normal dela, medido no passado da clínica na hora de ligar: {"media": 12, "pico": 20}.
  add column normal jsonb,
  -- Parou sozinha, e por quê: {"em": "...", "ia": 300, "normal": 12}.
  add column parou jsonb,
  -- Alguém viu o número e disse que pode: {"dia": "2026-12-21", "ate": 300}.
  add column folga jsonb;
alter table regras add constraint rotina_inteira check ((acao = 'rotina') = (passos is not null));

-- A volta de uma regra escreve a versão com o caminho junto.
update passo_tabelas set depois = $$insert into regra_versoes (clinica_id, regra_id, versao, dados, usuario_id)
  select r.clinica_id, r.id, r.versao, jsonb_build_object('quando', r.quando, 'limite', r.limite, 'acao', r.acao, 'exceto', r.exceto,
         'profissional_id', r.profissional_id, 'ligada', r.ligada, 'nivel', r.nivel, 'passos', r.passos, 'nota', 'Desfeito'), $2
  from regras r where r.clinica_id = ($1 ->> 'clinica_id')::uuid and r.id = ($1 ->> 'id')::uuid on conflict do nothing$$
where tabela = 'regras';

-- O que cada rotina fez, um a um. A chave de fora é a promessa: uma vez só por pessoa, por motivo e por passo, mesmo com
-- dois servidores no ar ou uma queda no meio.
create table rotina_feitos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  regra_id uuid not null,
  -- O caso: a consulta com a hora dela, o orçamento, o aniversário do ano. Mudou a hora, é outro caso.
  alvo text collate "C" not null check (length(alvo) between 1 and 120),
  -- O número do passo, que fica com ele quando a ordem muda.
  passo smallint not null check (passo between 0 and 999),
  dia date not null,
  quando timestamptz not null,
  -- mostrou: só mostrou. fez: mensagem ou tarefa criada. segurou: um freio não deixou. retirou: já não fazia sentido e
  -- saiu da fila sozinha. desfeito: alguém da equipe voltou atrás.
  situacao text not null check (situacao in ('mostrou','fez','segurou','retirou','desfeito')),
  porque text check (length(porque) between 2 and 200),
  -- A consulta, o orçamento, a conta ou o item. É por ele que se prova o que voltou.
  sobre uuid not null,
  paciente_id uuid,
  mensagem_id uuid,
  tarefa_id uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  constraint uma_vez_so unique (clinica_id, regra_id, alvo, passo),
  foreign key (clinica_id, regra_id) references regras,
  foreign key (clinica_id, paciente_id) references pacientes
);
create index feitos_por_dia on rotina_feitos (clinica_id, dia desc, regra_id) include (situacao);
create index feitos_do_paciente on rotina_feitos (clinica_id, paciente_id) where paciente_id is not null;
create index feitos_na_fila on rotina_feitos (clinica_id, regra_id) where situacao = 'fez';
create index feito_da_mensagem on rotina_feitos (clinica_id, mensagem_id) where mensagem_id is not null;
select proteger('rotina_feitos', 'select, insert, update');
select entra_no_paciente('rotina_feitos'::regclass);
select captura('rotina_feitos', p_quando => 'update', p_evento => 'mensagem');

-- A tarefa que a rotina criou e ninguém fez sai da lista. Só ela: o servidor continua sem poder apagar tarefa.
create function tira_tarefas_da_rotina(p_ids uuid[]) returns int language plpgsql
security definer set search_path = public, pg_temp as $$
declare n int;
begin
  delete from tarefas t where t.clinica_id = clinica_atual() and t.id = any(p_ids) and t.feita_em is null
    and exists (select 1 from rotina_feitos f where f.clinica_id = t.clinica_id and f.tarefa_id = t.id);
  get diagnostics n = row_count;
  return n;
end $$;
revoke execute on function tira_tarefas_da_rotina(uuid[]) from public;
grant execute on function tira_tarefas_da_rotina(uuid[]) to silvea_app;

-- A vez de cada clínica. Quem adianta a hora na linha fica com a vez; o outro servidor acha a linha já adiantada.
create table rotina_vez (
  clinica_id uuid primary key references clinicas,
  proxima timestamptz not null
);
create index rotina_vez_na_fila on rotina_vez (proxima);
select proteger('rotina_vez');

-- Ligar, religar pelo desfazer ou soltar uma que parou: a clínica volta para a fila.
create function rotina_na_fila() returns trigger language plpgsql as $$
begin
  insert into rotina_vez (clinica_id, proxima) values (new.clinica_id, '-infinity')
    on conflict (clinica_id) do update set proxima = '-infinity';
  return null;
end $$;
create trigger rotina_na_fila after insert or update on regras for each row
  when (new.passos is not null and new.ligada and new.parou is null) execute function rotina_na_fila();

create function clinicas_com_rotina(p_agora timestamptz, p_cabem int) returns table (id uuid, fuso text) language sql stable
security definer set search_path = public, pg_temp as $$
  select c.id, c.fuso from rotina_vez v join clinicas c on c.id = v.clinica_id
  where v.proxima <= p_agora and c.ativa and not c.suspensa order by v.proxima limit p_cabem
$$;
revoke execute on function clinicas_com_rotina(timestamptz, int) from public;
grant execute on function clinicas_com_rotina(timestamptz, int) to silvea_app;

-- Aniversário se procura pelo dia e pelo mês, sem ler a clínica inteira.
create index pacientes_por_aniversario on pacientes (clinica_id, ((extract(month from nascimento) * 100 + extract(day from nascimento))::int))
  where nascimento is not null and junto_de is null;
