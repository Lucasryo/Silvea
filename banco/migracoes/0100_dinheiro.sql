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
