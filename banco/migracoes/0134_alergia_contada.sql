-- A alergia que a pessoa contou vale até entrar na ficha, mesmo que alguém tenha dito que já registrou: a receita e a ficha
-- procuram também entre os avisos conferidos. A tabela ainda é pequena, por isso o jeito comum e não `concurrently`.
create index alergias_contadas on avisos_paciente (clinica_id, paciente_id) where tipo = 'alergia';
