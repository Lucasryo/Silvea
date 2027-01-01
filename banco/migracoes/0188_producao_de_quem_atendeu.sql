-- no-transaction
-- Quem atendeu em cada pagamento, para o aviso do Receita Saúde separar por profissional sem abrir a produção.
create index concurrently producao_de_quem_atendeu on producao (clinica_id, lancamento_id)
  include (profissional_id, procedimento_id, valor, situacao) where lancamento_id is not null;
