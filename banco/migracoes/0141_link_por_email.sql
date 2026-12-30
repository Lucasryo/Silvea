-- no-transaction
-- Um link aberto por assunto e por caminho: o da recepção e o do e-mail valem juntos. Feito com gente usando.
create unique index concurrently link_aberto_do_assunto on links (clinica_id, assunto, assunto_id, por_email) where encerrado_em is null;
