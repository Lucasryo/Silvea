-- no-transaction
-- Desfazer uma planilha pergunta, ficha por ficha, quais linhas dela completaram aquela ficha.
create index concurrently if not exists linhas_que_completaram on importacao_linhas (clinica_id, importacao_id, alvo_id)
  where situacao = 'completou';
