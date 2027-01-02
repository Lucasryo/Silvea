-- "Não é para a receita": o pedaço da evolução que fala de remédio e a pessoa disse que não é para prescrever. Vale
-- enquanto o pedaço for o mesmo. Dele fica só o resumo: o texto mora na evolução, e em nenhum outro lugar.
create table trechos_respondidos (
  clinica_id uuid not null references clinicas,
  id uuid not null,
  atendimento_id uuid not null,
  trecho text not null check (trecho ~ '^[0-9a-f]{64}$'),
  usuario_id uuid not null,
  quando timestamptz not null default now(),
  primary key (clinica_id, id),
  unique (clinica_id, atendimento_id, trecho),
  foreign key (clinica_id, atendimento_id) references atendimentos on delete cascade
);
select proteger('trechos_respondidos', 'select, insert');
select captura('trechos_respondidos');
