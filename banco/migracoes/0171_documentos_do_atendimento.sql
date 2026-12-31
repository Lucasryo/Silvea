-- no-transaction
-- Os documentos de um atendimento, para levar à pessoa certa e para desfazer. As outras tabelas do atendimento já tinham o seu.
create index concurrently documentos_do_atendimento on documentos (clinica_id, atendimento_id) where atendimento_id is not null;
