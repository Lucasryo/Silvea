-- Linha do extrato do banco que já virou dinheiro no caixa. Serve para não oferecer duas vezes o mesmo depósito.
-- Do extrato só fica a marca da linha: o texto do banco traz nome e documento de quem pagou, e não é guardado.
create table extrato_linhas (
  clinica_id uuid not null references clinicas,
  banco_id text not null check (length(banco_id) between 1 and 160),
  lancamento_id uuid not null,
  em timestamptz not null default now(),
  primary key (clinica_id, banco_id),
  foreign key (clinica_id, lancamento_id) references lancamentos
);
create index on extrato_linhas (clinica_id, lancamento_id);
select proteger('extrato_linhas', 'select, insert, delete');
select captura('extrato_linhas', '{banco_id}', p_quando => 'insert,delete');
