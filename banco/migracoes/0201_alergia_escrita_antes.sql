-- "Não é alergia dela" também se responde sobre o que já estava escrito: consulta passada, complemento, documento,
-- resposta do celular e o que veio de outro sistema. A resposta sobre uma consulta continua ligada a ela. A dos outros
-- diz de que texto é, e não o prende: o texto pode sair, e a resposta fica sem uso.
alter table alergias_de_outro
  alter column atendimento_id drop not null,
  add column texto_id uuid,
  add constraint alergias_de_outro_de_um_texto check (num_nonnulls(atendimento_id, texto_id) = 1);
