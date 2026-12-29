-- Todas as alergias de uma pessoa, também as que já saíram da ficha. A que ela contou só para de avisar quando está registrada,
-- e essa procura lia as alergias da clínica inteira. A tabela ainda é pequena, por isso o jeito comum e não `concurrently`.
create index alergias_do_paciente on alergias (clinica_id, paciente_id);
