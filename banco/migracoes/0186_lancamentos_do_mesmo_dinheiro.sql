-- no-transaction
-- O que saiu do mesmo pagamento: as formas dele, a sobra, e as contas que a sobra pagou. Recibo e Receita Saúde perguntam
-- isto por pagamento, e sem o índice cada pergunta lê todo o caixa da clínica.
create index concurrently lancamentos_do_mesmo_dinheiro on lancamentos (clinica_id, (coalesce(parte_de, credito_de, veio_de)))
  include (id, situacao, valor, parte_de, credito_de, veio_de) where coalesce(parte_de, credito_de, veio_de) is not null;
