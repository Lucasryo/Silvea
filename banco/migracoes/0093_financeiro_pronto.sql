-- O financeiro do primeiro dia. As linhas que o banco escreveu ficam aqui, separadas do caixa, até a pessoa aceitar: o
-- que ela aceita vira lançamento, e o resto continua sendo só o que o banco contou.
-- A porta é uma só, por `extrato_cargas.fonte`: hoje é arquivo. De onde a linha veio não muda nada do que se faz com ela.

create table extrato_contas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  nome text not null check (length(nome) between 2 and 60),
  -- Os últimos números, para reconhecer a mesma conta no próximo arquivo. O número inteiro não é guardado.
  fim text check (fim ~ '^[0-9]{3,6}$'),
  -- Fatura de cartão da própria clínica: o que ela gasta, e não o que ela recebe.
  cartao boolean not null default false,
  criada_em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, id)
);
create unique index extrato_conta_do_fim on extrato_contas (clinica_id, cartao, fim) where fim is not null;
select proteger('extrato_contas', 'select, insert, update');

-- Cada vez que chegaram linhas. Sem `conta_id` é o relatório da maquininha. Desfeita, ela e o que trouxe param de valer.
create table extrato_cargas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  conta_id uuid,
  fonte text not null default 'arquivo' check (fonte ~ '^[a-z_]{2,20}$'),
  nome text not null check (length(nome) between 1 and 160),
  de date not null,
  ate date not null,
  linhas int not null check (linhas >= 0),
  novas int not null check (novas >= 0),
  saldo bigint,
  saldo_em date,
  por uuid,
  em timestamptz not null default now(),
  desfeita_em timestamptz,
  primary key (clinica_id, id),
  check (de <= ate),
  check ((saldo is null) = (saldo_em is null)),
  foreign key (clinica_id, conta_id) references extrato_contas
);
create index extrato_cargas_da_conta on extrato_cargas (clinica_id, conta_id, em desc) where desfeita_em is null;
select proteger('extrato_cargas', 'select, insert, update');

create table extrato_movimentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  conta_id uuid not null,
  carga_id uuid not null,
  -- Segue a carga: desfeita, a linha não conta, e o mesmo arquivo pode entrar de novo.
  vale boolean not null default true,
  dia date not null,
  -- Positivo entrou, negativo saiu.
  valor bigint not null check (valor <> 0),
  -- A vez desta linha entre as iguais do mesmo dia. O número que o banco dá repete e muda de um arquivo para outro.
  n smallint not null check (n > 0),
  -- O que o banco escreveu, já sem CPF, CNPJ e número de documento.
  texto text not null check (length(texto) <= 200),
  -- Quem está do outro lado, com o sinal na frente. É por ele que as linhas iguais se juntam.
  grupo text collate "C" not null check (length(grupo) between 2 and 80),
  quem text not null check (length(quem) between 1 and 80),
  forma text not null check (forma in ('pix','credito','debito','dinheiro','boleto','convenio','transferencia')),
  -- Só o que a pessoa disse. O que as regras acham é lido de novo a cada vez, com o que a clínica sabe na hora.
  categoria text check (length(categoria) between 2 and 40),
  -- A conta do caixa que a pessoa apontou para esta linha.
  lancamento_id uuid,
  versao int not null default 1,
  primary key (clinica_id, id),
  foreign key (clinica_id, conta_id) references extrato_contas,
  foreign key (clinica_id, carga_id) references extrato_cargas,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
create unique index extrato_sem_repetir on extrato_movimentos (clinica_id, conta_id, dia, valor, n) where vale;
create index extrato_por_dia on extrato_movimentos (clinica_id, dia desc, id) where vale;
create index extrato_da_carga on extrato_movimentos (clinica_id, carga_id);
create index extrato_do_lancamento on extrato_movimentos (clinica_id, lancamento_id) where lancamento_id is not null;
select proteger('extrato_movimentos', 'select, insert, update');

-- Cada vez que a pessoa manda o que já se explica para o caixa. Um ano de clínica são milhares de linhas: o conjunto é
-- uma linha só no diário, e volta por ela.
create table extrato_fechamentos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  linhas int not null check (linhas > 0),
  novas int not null check (novas >= 0),
  entrou bigint not null,
  saiu bigint not null,
  por uuid not null,
  em timestamptz not null default now(),
  desfeito_em timestamptz,
  primary key (clinica_id, id)
);
select proteger('extrato_fechamentos', 'select, insert, update');

create table extrato_fechadas (
  clinica_id uuid not null references clinicas,
  fechamento_id uuid not null,
  movimento_id uuid not null,
  vale boolean not null default true,
  -- Sem lançamento, é dinheiro que só mudou de conta ou que o caixa já tinha contado de outro jeito.
  lancamento_id uuid,
  -- O lançamento nasceu desta linha. Se já existia, ele não sai quando se desfaz.
  nasceu boolean not null,
  categoria text not null check (length(categoria) between 2 and 40),
  porque text check (length(porque) between 1 and 200),
  primary key (clinica_id, fechamento_id, movimento_id),
  check (lancamento_id is not null or not nasceu),
  foreign key (clinica_id, fechamento_id) references extrato_fechamentos,
  foreign key (clinica_id, movimento_id) references extrato_movimentos,
  foreign key (clinica_id, lancamento_id) references lancamentos
);
create unique index extrato_fecha_uma_vez on extrato_fechadas (clinica_id, movimento_id) where vale;
create unique index extrato_paga_uma_vez on extrato_fechadas (clinica_id, lancamento_id) where vale and lancamento_id is not null;
select proteger('extrato_fechadas', 'select, insert, update');

-- Os lançamentos que nascem juntos. No diário vai só o fechamento, e não uma foto de cada um.
create function extrato_nascem(p_fechamento uuid, p_quem uuid, p_mov uuid[], p_id uuid[], p_nome text[], p_categoria text[], p_porque text[]) returns void
language plpgsql set search_path = public, pg_temp as $$
declare passo text := current_setting('app.passo', true);
begin
  perform set_config('app.passo', '', true);
  insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, forma, vence_em, dia, confirmado_em, confirmado_por, criado_por)
    select m.clinica_id, x.id, case when m.valor > 0 then 'entrada' else 'saida' end, 'confirmado', x.nome, x.categoria, abs(m.valor), m.forma, m.dia, m.dia, now(), p_quem, p_quem
    from unnest(p_mov, p_id, p_nome, p_categoria) x(mov, id, nome, categoria) join extrato_movimentos m on m.id = x.mov;
  insert into extrato_fechadas (clinica_id, fechamento_id, movimento_id, lancamento_id, nasceu, categoria, porque)
    select clinica_atual(), p_fechamento, x.mov, x.id, true, x.categoria, x.porque from unnest(p_mov, p_id, p_categoria, p_porque) x(mov, id, categoria, porque);
  perform set_config('app.passo', passo, true);
end $$;

create function fechamento_leva_o_que_nasceu() returns trigger language plpgsql set search_path = public, pg_temp as $$
declare passo text := current_setting('app.passo', true);
begin
  perform set_config('app.passo', '', true);
  update extrato_fechadas set vale = new.desfeito_em is null where clinica_id = new.clinica_id and fechamento_id = new.id;
  if new.desfeito_em is not null then
    update lancamentos l set situacao = 'cancelado', cancelado_em = new.desfeito_em, cancelado_por = coalesce(nullif(current_setting('app.quem', true), '')::uuid, new.por),
        cancelado_motivo = 'Fechamento do extrato desfeito', versao = versao + 1
      from extrato_fechadas f where f.clinica_id = new.clinica_id and f.fechamento_id = new.id and f.nasceu and l.clinica_id = f.clinica_id and l.id = f.lancamento_id;
  else
    update lancamentos l set situacao = 'confirmado', cancelado_em = null, cancelado_por = null, cancelado_motivo = null, versao = versao + 1
      from extrato_fechadas f where f.clinica_id = new.clinica_id and f.fechamento_id = new.id and f.nasceu and l.clinica_id = f.clinica_id and l.id = f.lancamento_id;
  end if;
  perform set_config('app.passo', passo, true);
  return null;
end $$;
create trigger fechamento_leva_o_que_nasceu after update on extrato_fechamentos for each row
  when ((old.desfeito_em is null) <> (new.desfeito_em is null)) execute function fechamento_leva_o_que_nasceu();

-- O que a pessoa ensinou: este é sempre aquilo.
create table extrato_aprendidos (
  clinica_id uuid not null references clinicas,
  grupo text collate "C" not null check (length(grupo) between 2 and 80),
  categoria text not null check (length(categoria) between 2 and 40),
  por uuid not null,
  em timestamptz not null default now(),
  versao int not null default 1,
  primary key (clinica_id, grupo)
);
select proteger('extrato_aprendidos');

-- A conta que se repete. Com o sim, ela já aparece no caixa antes de vencer. Com o não, ninguém pergunta de novo.
create table extrato_fixas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  grupo text collate "C" not null check (length(grupo) between 2 and 80),
  nome text not null check (length(nome) between 2 and 80),
  categoria text not null check (length(categoria) between 2 and 40),
  valor bigint not null check (valor > 0),
  dia smallint not null check (dia between 1 and 31),
  -- Sem resposta, volta a ser pergunta: é assim que se desfaz.
  repete boolean,
  versao int not null default 1,
  primary key (clinica_id, id),
  unique (clinica_id, grupo)
);
select proteger('extrato_fixas', 'select, insert, update');
alter table lancamentos add fixa_id uuid, add foreign key (clinica_id, fixa_id) references extrato_fixas;
create index lancamentos_da_fixa on lancamentos (clinica_id, fixa_id, vence_em) where fixa_id is not null;

-- O relatório da maquininha: por ele se sabe a taxa de cada venda e o dia em que o dinheiro cai.
create table maquininha_vendas (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  carga_id uuid not null,
  vale boolean not null default true,
  vendida_em date not null,
  recebe_em date,
  bruto bigint not null check (bruto > 0),
  taxa bigint not null check (taxa between 0 and bruto),
  forma text not null check (forma in ('credito','debito','pix')),
  parcela smallint not null check (parcela between 1 and 99),
  parcelas smallint not null check (parcelas between parcela and 99),
  n smallint not null check (n > 0),
  primary key (clinica_id, id),
  foreign key (clinica_id, carga_id) references extrato_cargas
);
create unique index venda_sem_repetir on maquininha_vendas (clinica_id, vendida_em, bruto, forma, parcela, parcelas, n) where vale;
create index vendas_que_caem on maquininha_vendas (clinica_id, recebe_em) where vale;
create index vendas_da_carga on maquininha_vendas (clinica_id, carga_id);
select proteger('maquininha_vendas', 'select, insert, update');

-- A taxa que a clínica combinou, para conferir a que foi cobrada. De tantas a tantas parcelas.
create table maquininha_combinado (
  clinica_id uuid not null references clinicas,
  forma text not null check (forma in ('credito','debito','pix')),
  de smallint not null check (de between 1 and 99),
  ate smallint not null check (ate between 1 and 99),
  -- Em centésimos: 349 é 3,49%.
  taxa int not null check (taxa between 0 and 5000),
  versao int not null default 1,
  primary key (clinica_id, forma, de),
  check (de <= ate)
);
select proteger('maquininha_combinado');

-- Desfazer a carga tira da conta o que ela trouxe, de uma vez, sem guardar uma cópia de cada linha no diário.
create function carga_leva_as_linhas() returns trigger language plpgsql as $$
begin
  update extrato_movimentos set vale = new.desfeita_em is null where clinica_id = new.clinica_id and carga_id = new.id;
  update maquininha_vendas set vale = new.desfeita_em is null where clinica_id = new.clinica_id and carga_id = new.id;
  return null;
end $$;
create trigger carga_leva_as_linhas after update on extrato_cargas for each row
  when ((old.desfeita_em is null) <> (new.desfeita_em is null)) execute function carga_leva_as_linhas();

select captura('extrato_contas', p_quando => 'insert,update', p_anula => 'fica');
select captura('extrato_cargas', p_quando => 'insert,update',
  p_guarda => $$not exists (select 1 from extrato_movimentos m join extrato_fechadas f on f.clinica_id = m.clinica_id and f.movimento_id = m.id and f.vale
                            where m.clinica_id = t.clinica_id and m.carga_id = t.id)$$,
  p_anula => $$update extrato_cargas set desfeita_em = now()
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
-- Lançamento que alguém mudou depois não sai por baixo da mudança.
select captura('extrato_fechamentos', p_quando => 'insert,update', p_evento => 'caixa',
  p_guarda => $$not exists (select 1 from extrato_fechadas f join lancamentos l on l.clinica_id = f.clinica_id and l.id = f.lancamento_id
                              join extrato_movimentos m on m.clinica_id = f.clinica_id and m.id = f.movimento_id
                            where f.clinica_id = t.clinica_id and f.fechamento_id = t.id and f.nasceu
                              and (l.situacao, l.valor, l.forma) is distinct from ('confirmado', abs(m.valor), m.forma))$$,
  p_anula => $$update extrato_fechamentos set desfeito_em = now()
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('extrato_movimentos', p_fora => '{vale}', p_quando => 'update');
select captura('extrato_aprendidos', '{grupo}');
select captura('extrato_fixas', p_quando => 'insert,update',
  p_anula => $$update extrato_fixas set repete = null, versao = versao + 1
               where clinica_id = ($1 ->> 'clinica_id')::uuid and id = ($1 ->> 'id')::uuid$$);
select captura('maquininha_combinado', '{forma,de}');
