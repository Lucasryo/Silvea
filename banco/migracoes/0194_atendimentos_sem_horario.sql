-- no-transaction
-- Atendimento sem horário na agenda: Hoje e Fechar o dia conferem, a cada minuto, se o de hoje foi cobrado.
create index concurrently atendimentos_sem_horario on atendimentos (clinica_id, comecou_em) where compromisso_id is null;
