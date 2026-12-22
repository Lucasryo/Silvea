-- Perguntar e ouvir "não tenho" também é registro: sem isso, "ninguém perguntou" e "não tem" ficam iguais na tela.
-- Vale enquanto nenhuma alergia for registrada nem retirada depois da pergunta.
alter table pacientes add column alergia_perguntada_em timestamptz, add column alergia_perguntada_por uuid,
  add constraint alergia_perguntada check ((alergia_perguntada_em is null) = (alergia_perguntada_por is null)),
  add foreign key (clinica_id, alergia_perguntada_por) references usuarios (clinica_id, id);
