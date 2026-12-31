-- no-transaction
-- Qual recibo refez este. A lista pergunta em cada linha, e quase sempre a resposta é nenhum.
create index concurrently recibos_que_refazem on recibos (clinica_id, refaz) where refaz is not null;
