-- no-transaction
-- O pagamento de quem paga do próprio bolso: o aviso do Receita Saúde soma o ano inteiro sem abrir o caixa.
create index concurrently lancamentos_de_gente on lancamentos (clinica_id, dia, id)
  include (paciente_id, valor, situacao, compromisso_id, orcamento_id, trazido_de, forma, confirmado_em)
  where tipo = 'entrada' and confirmado_em is not null and paciente_id is not null and convenio_id is null
    and coalesce(parte_de, credito_de, veio_de, estorno_de) is null;
