-- no-transaction
-- A guia que ainda vai para o convênio: o prazo dela aparece em Hoje sem ler o que já foi enviado.
create index concurrently producao_por_enviar on producao (clinica_id, convenio_id, dia)
  where convenio_id is not null and situacao = 'aguarda' and entrega_id is null and lancamento_id is null and parte_de is null;
