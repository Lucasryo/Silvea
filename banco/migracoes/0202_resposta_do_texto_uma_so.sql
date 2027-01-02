-- no-transaction
-- A resposta "não é alergia dela" sobre um texto de antes é uma só por substância e frase: a tela não pergunta duas vezes.
create unique index concurrently if not exists alergias_de_outro_do_texto
  on alergias_de_outro (clinica_id, paciente_id, texto_id, substancia, frase) where texto_id is not null;
