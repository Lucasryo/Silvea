-- O QR que nasce no banco da clínica. Cada um é de uma conta, com o valor travado, e morre quando a conta fecha de outro
-- jeito: quem pagou em dinheiro não paga de novo pelo código que ficou no celular.
create table pix_codigos (
  clinica_id uuid not null references clinicas,
  -- Vai para o banco junto da cobrança, sem traços, e volta com o pagamento.
  id uuid not null,
  lancamento_id uuid not null,
  valor bigint not null check (valor > 0),
  -- `nasce` ainda não tem resposta do banco, `aberto` pode ser pago, `fechado` acabou: pago, vencido ou cancelado.
  situacao text not null default 'nasce' check (situacao in ('nasce','aberto','fechado')),
  -- O número que o banco deu à cobrança.
  numero text collate "C" check (length(numero) between 1 and 80),
  codigo text check (length(codigo) between 20 and 600),
  vale_ate timestamptz,
  -- A última vez que alguém abriu este código, e quando perguntar por ele de novo.
  visto_em timestamptz not null default now(),
  proxima_em timestamptz not null default now(),
  falhou_em timestamptz,
  criado_em timestamptz not null default now(),
  primary key (clinica_id, id),
  check (situacao <> 'aberto' or (codigo is not null and vale_ate is not null)),
  foreign key (clinica_id, lancamento_id) references lancamentos
);
select proteger('pix_codigos', 'select, insert, update');
create index pix_codigos_da_conta on pix_codigos (clinica_id, lancamento_id);
create index pix_codigos_abertos on pix_codigos (clinica_id, proxima_em) where situacao = 'aberto';

-- Recebida em dinheiro, cancelada ou de outro valor: a Silvea vai logo cancelar o código, sem esperar a volta seguinte.
create function pix_codigo_sobrou() returns trigger language plpgsql as $$
begin
  update pix_codigos set proxima_em = now() where lancamento_id = new.id and situacao = 'aberto';
  if found then
    -- Quem já está com a linha da ligação na mão não faz o caixa esperar.
    update pix_banco set proxima_em = least(proxima_em, now())
      where clinica_id = (select b.clinica_id from pix_banco b where b.clinica_id = new.clinica_id for update skip locked);
  end if;
  return null;
end $$;
create trigger codigo_sobrou after update of situacao, valor on lancamentos for each row
  when (old.situacao = 'previsto' and (new.situacao <> 'previsto' or new.valor <> old.valor))
  execute function pix_codigo_sobrou();
