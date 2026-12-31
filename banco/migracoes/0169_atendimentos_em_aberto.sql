-- no-transaction
-- Os atendimentos abertos de quem atende, no alto de Hoje. Sem isto, a consulta lê todos os que a clínica já teve.
create index concurrently atendimentos_em_aberto on atendimentos (clinica_id, profissional_id, comecou_em desc) where situacao = 'aberto';
