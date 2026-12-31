-- no-transaction
-- Apagar um horário pergunta se há atendimento dele. `atendimento_do_compromisso` não responde: deixa de fora os abertos no
-- paciente errado, e cada linha apagada lia todos os da clínica. É o que o desfazer da importação faz, 200 por vez.
create index concurrently atendimentos_do_compromisso on atendimentos (clinica_id, compromisso_id) where compromisso_id is not null;
