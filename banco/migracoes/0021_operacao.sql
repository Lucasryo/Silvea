-- Operação: estoque, recados, tarefas, passagem do dia, ajustes, feriados, regras e fila de mensagens.

create table estoque_itens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  -- Uma caixa, duas caixas.
  unidade text not null check (length(unidade) between 1 and 40),
  unidades text not null check (length(unidades) between 1 and 40),
  -- De quanto em quanto se costuma contar: agulha de 100 em 100.
  passo int not null default 1 check (passo between 1 and 100000),
  entrega_dias smallint not null default 7 check (entrega_dias between 0 and 180),
  ativo boolean not null default true,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id)
);
-- "Gaze" e "gaze" são a mesma coisa.
create unique index estoque_nome on estoque_itens (clinica_id, sem_acento(nome));
select proteger('estoque_itens', 'select, insert, update');

create table estoque_lotes (
  clinica_id uuid not null,
  id uuid not null,
  item_id uuid not null,
  lote text not null check (length(lote) between 1 and 60),
  vence_em date,
  saldo int not null default 0 constraint sem_saldo check (saldo >= 0),
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  unique (clinica_id, item_id, lote),
  foreign key (clinica_id, item_id) references estoque_itens
);
create index lotes_com_saldo on estoque_lotes (clinica_id, item_id, vence_em) where saldo > 0;
-- O servidor não escreve saldo: quem soma é o gatilho do movimento.
select proteger('estoque_lotes', 'select');
grant insert (clinica_id, id, item_id, lote, vence_em) on estoque_lotes to silvea_app;

create table estoque_movimentos (
  clinica_id uuid not null,
  id uuid not null,
  item_id uuid not null,
  lote_id uuid not null,
  -- Um uso pode sair de dois lotes: são duas linhas do mesmo pedido. Repetir o envio não conta de novo.
  pedido uuid not null,
  tipo text not null check (tipo in ('entrada','uso','perda','contagem')),
  quantidade int not null check (quantidade <> 0),
  destino text check (length(destino) <= 120),
  motivo text check (length(motivo) between 3 and 200),
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  check ((tipo = 'entrada' and quantidade > 0) or (tipo in ('uso','perda') and quantidade < 0) or tipo = 'contagem'),
  check (tipo not in ('perda','contagem') or motivo is not null),
  unique (clinica_id, pedido, lote_id),
  foreign key (clinica_id, item_id) references estoque_itens,
  foreign key (clinica_id, lote_id) references estoque_lotes
);
create index movimentos_do_item on estoque_movimentos (clinica_id, item_id, id desc);
-- O uso de 30 dias sai só do índice.
create index usos_recentes on estoque_movimentos (clinica_id, quando) include (item_id, quantidade) where tipo = 'uso';
create trigger movimento_fixo before update or delete on estoque_movimentos for each row execute function nao_muda();
create function soma_saldo() returns trigger language plpgsql security definer set search_path = public, pg_temp as $$
begin
  if new.clinica_id is distinct from clinica_atual() then
    raise exception 'clínica errada' using errcode = 'insufficient_privilege';
  end if;
  update estoque_lotes set saldo = saldo + new.quantidade
  where clinica_id = new.clinica_id and id = new.lote_id and item_id = new.item_id;
  if not found then raise exception 'lote não é deste item' using errcode = 'foreign_key_violation'; end if;
  return null;
end $$;
create trigger soma_no_lote after insert on estoque_movimentos for each row execute function soma_saldo();
select proteger('estoque_movimentos', 'select, insert');

-- Canal com pessoas escolhidas, ou conversa direta entre duas.
create table canais (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text check (length(nome) between 2 and 60),
  direta boolean not null default false,
  criado_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (direta = (nome is null))
);
create unique index canal_nome on canais (clinica_id, sem_acento(nome)) where nome is not null;
select proteger('canais', 'select, insert, update');
create table canal_pessoas (
  clinica_id uuid not null,
  canal_id uuid not null,
  usuario_id uuid not null,
  lido_ate timestamptz not null default '-infinity',
  primary key (clinica_id, canal_id, usuario_id),
  foreign key (clinica_id, canal_id) references canais on delete cascade,
  foreign key (clinica_id, usuario_id) references usuarios
);
create index canais_da_pessoa on canal_pessoas (clinica_id, usuario_id);
select proteger('canal_pessoas');

create table recados (
  clinica_id uuid not null,
  id uuid not null,
  canal_id uuid not null,
  de uuid not null,
  texto text not null check (length(texto) between 1 and 2000),
  paciente_id uuid,
  enviado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, canal_id) references canais,
  foreign key (clinica_id, de) references usuarios,
  foreign key (clinica_id, paciente_id) references pacientes
);
-- Pela hora do servidor: o id pode vir da tela, com o relógio dela.
create index recados_do_canal on recados (clinica_id, canal_id, enviado_em desc, id desc);
select proteger('recados', 'select, insert');
create table recado_respostas (
  clinica_id uuid not null,
  recado_id uuid not null,
  usuario_id uuid not null,
  resposta text not null check (resposta in ('entendi','ja_vou','feito','em_10')),
  quando timestamptz not null default now(),
  primary key (clinica_id, recado_id, usuario_id),
  foreign key (clinica_id, recado_id) references recados,
  foreign key (clinica_id, usuario_id) references usuarios
);
select proteger('recado_respostas');

create table tarefas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  texto text not null check (length(texto) between 2 and 500),
  de uuid not null,
  para uuid,
  para_cargo text check (para_cargo in ('Recepcao','Profissional','Enfermagem','Financeiro','Gerencia')),
  paciente_id uuid,
  recado_id uuid,
  prazo timestamptz,
  feita_em timestamptz,
  feita_por uuid,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (num_nonnulls(para, para_cargo) = 1),
  check ((feita_em is null) = (feita_por is null)),
  foreign key (clinica_id, de) references usuarios,
  foreign key (clinica_id, para) references usuarios,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, recado_id) references recados
);
create index tarefas_abertas on tarefas (clinica_id, prazo, id) where feita_em is null;
-- O recado mostra a tarefa que nasceu dele.
create index tarefas_do_recado on tarefas (clinica_id, recado_id) where recado_id is not null;
create index tarefas_feitas on tarefas (clinica_id, feita_em desc) where feita_em is not null;
select proteger('tarefas', 'select, insert, update');

create table passagens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  dia date not null,
  usuario_id uuid not null,
  -- Quem recebe confirma com o PIN, e as tarefas abertas da lista passam para ela.
  para uuid not null check (para <> usuario_id),
  texto text not null check (length(texto) between 2 and 4000),
  tarefas uuid[] not null default '{}' check (cardinality(tarefas) <= 100),
  lida_em timestamptz,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios,
  foreign key (clinica_id, para) references usuarios
);
create index passagens_do_dia on passagens (clinica_id, dia desc);
create trigger passagem_recebida before update on passagens for each row
  when (old.lida_em is not null) execute function nao_muda();
select proteger('passagens', 'select, insert');
grant update (lida_em) on passagens to silvea_app;

create table mural (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  titulo text not null check (length(titulo) between 2 and 120),
  texto text not null default '' check (length(texto) <= 1000),
  de uuid not null,
  ate date,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, de) references usuarios
);
select proteger('mural', 'select, insert, delete');
create table mural_leituras (
  clinica_id uuid not null,
  aviso_id uuid not null,
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, aviso_id, usuario_id),
  foreign key (clinica_id, aviso_id) references mural on delete cascade,
  foreign key (clinica_id, usuario_id) references usuarios
);
select proteger('mural_leituras', 'select, insert');

create table horarios_clinica (
  clinica_id uuid not null references clinicas,
  dia smallint not null check (dia between 0 and 6),
  de_min smallint not null,
  ate_min smallint not null check (ate_min <= 1440),
  primary key (clinica_id, dia),
  check (de_min >= 0 and ate_min > de_min)
);
select proteger('horarios_clinica');
create table feriados (
  clinica_id uuid not null references clinicas,
  dia date not null,
  nome text not null check (length(nome) between 2 and 120),
  primary key (clinica_id, dia)
);
-- Quem cria o feriado cria junto o bloqueio do dia inteiro: é por ele que a agenda respeita.
select proteger('feriados');
-- Ajustes simples: chave conhecida no código, valor validado lá.
create table ajustes (
  clinica_id uuid not null references clinicas,
  chave text not null,
  valor jsonb not null,
  versao int not null default 1,
  primary key (clinica_id, chave)
);
select proteger('ajustes');

-- Frases que o sistema cumpre. As que protegem o paciente moram no código e não desligam.
create table regras (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  ordem int not null,
  -- Nomes das listas fechadas em operacao::frases.
  quando text not null,
  limite int,
  acao text not null,
  exceto text,
  -- Nulo vale para todos os pacientes; preenchido, só para os de um profissional.
  profissional_id uuid,
  ligada boolean not null default true,
  versao int not null default 1,
  criada_por uuid not null,
  primary key (clinica_id, id),
  foreign key (clinica_id, profissional_id) references profissionais
);
create index regras_em_ordem on regras (clinica_id, ordem, id);
select proteger('regras', 'select, insert, update');
create table regra_versoes (
  clinica_id uuid not null,
  regra_id uuid not null,
  versao int not null,
  dados jsonb not null,
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, regra_id, versao)
);
create trigger regra_versao_fixa before update or delete on regra_versoes for each row execute function nao_muda();
select proteger('regra_versoes', 'select, insert');

-- Mensagem para fora. Nada sai sem canal contratado: fica pronta, esperando.
create table mensagens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  paciente_id uuid not null,
  canal text not null default 'whatsapp' check (canal in ('whatsapp','sms','email')),
  texto text not null check (length(texto) between 1 and 2000),
  situacao text not null default 'pronta' check (situacao in ('pronta','aprovada','enviada','falhou','cancelada')),
  sair_em timestamptz not null default now(),
  aprovada_por uuid,
  enviada_em timestamptz,
  tentativas smallint not null default 0,
  assunto text not null,
  assunto_id uuid,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes
);
create index mensagens_por_situacao on mensagens (clinica_id, situacao, criada_em desc, id desc);
create index mensagens_na_fila on mensagens (sair_em) where situacao = 'aprovada';
create index mensagens_do_paciente on mensagens (clinica_id, paciente_id, criada_em desc);
select proteger('mensagens', 'select, insert, update');

-- O painel avisa quem escreveu a receita e não assinou.
create index receitas_em_rascunho on receitas (clinica_id, profissional_id, criada_em) where situacao = 'rascunho';

-- As entradas de cada pessoa, para a tela de acessos dizer se o aparelho é novo sem ler o histórico todo.
create index entradas_da_pessoa on auditoria (clinica_id, usuario_id, quando) where acao = 'entrou';
