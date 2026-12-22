-- Operação: estoque, recados, tarefas, passagem do dia, ajustes, feriados, regras e fila de mensagens.

create table estoque_itens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 120),
  unidade text not null,
  unidades text not null,
  passo int not null default 1 check (passo > 0),
  entrega_dias smallint not null default 7 check (entrega_dias between 0 and 180),
  ativo boolean not null default true,
  versao int not null default 1,
  primary key (clinica_id, id),
  unique (clinica_id, nome)
);
select proteger('estoque_itens');

create table estoque_lotes (
  clinica_id uuid not null,
  id uuid not null,
  item_id uuid not null,
  lote text not null,
  vence_em date,
  saldo int not null default 0 check (saldo >= 0),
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
  tipo text not null check (tipo in ('entrada','uso','perda','contagem')),
  quantidade int not null check (quantidade <> 0),
  destino text,
  motivo text,
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  check ((tipo = 'entrada' and quantidade > 0) or (tipo in ('uso','perda') and quantidade < 0) or tipo = 'contagem'),
  check (tipo not in ('perda','contagem') or motivo is not null),
  foreign key (clinica_id, item_id) references estoque_itens,
  foreign key (clinica_id, lote_id) references estoque_lotes
);
create index movimentos_do_item on estoque_movimentos (clinica_id, item_id, quando desc);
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
  nome text,
  direta boolean not null default false,
  primary key (clinica_id, id),
  check (direta or nome is not null)
);
select proteger('canais');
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
create index recados_do_canal on recados (clinica_id, canal_id, id desc);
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
  para_cargo text,
  paciente_id uuid,
  recado_id uuid,
  prazo timestamptz,
  feita_em timestamptz,
  feita_por uuid,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id),
  check (para is not null or para_cargo is not null),
  foreign key (clinica_id, para) references usuarios,
  foreign key (clinica_id, paciente_id) references pacientes,
  foreign key (clinica_id, recado_id) references recados
);
create index tarefas_abertas on tarefas (clinica_id, para, prazo) where feita_em is null;
select proteger('tarefas', 'select, insert, update');

create table passagens (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  dia date not null,
  usuario_id uuid not null,
  texto text not null check (length(texto) between 2 and 4000),
  lida_por uuid,
  lida_em timestamptz,
  criada_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, usuario_id) references usuarios
);
create index passagens_do_dia on passagens (clinica_id, dia desc);
select proteger('passagens', 'select, insert, update');

create table mural (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  texto text not null check (length(texto) between 2 and 1000),
  de uuid not null,
  ate date,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  foreign key (clinica_id, de) references usuarios
);
select proteger('mural');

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
  nome text not null,
  primary key (clinica_id, dia)
);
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
  quando text not null,
  limite int,
  acao text not null,
  exceto text,
  ligada boolean not null default true,
  versao int not null default 1,
  criada_por uuid not null,
  primary key (clinica_id, id)
);
create index regras_em_ordem on regras (clinica_id, ordem) where ligada;
select proteger('regras');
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
  primary key (clinica_id, id),
  foreign key (clinica_id, paciente_id) references pacientes
);
create index mensagens_na_fila on mensagens (sair_em) where situacao = 'aprovada';
create index mensagens_do_paciente on mensagens (clinica_id, paciente_id, criada_em desc);
select proteger('mensagens', 'select, insert, update');
