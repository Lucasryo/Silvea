-- O serviço cobrado à parte, feito numa visita, tem a conta dele. `compromisso_id` continua sendo só do serviço da
-- própria visita: é por ele que o fim da consulta sabe se já foi cobrada, e um exame ali deixaria a consulta de graça.

alter table producao
  -- A visita em que este serviço à parte foi feito.
  add a_parte_de uuid,
  add foreign key (clinica_id, a_parte_de) references compromissos (clinica_id, id),
  add constraint a_parte_ou_da_visita check (a_parte_de is null or compromisso_id is null);
create index producao_a_parte on producao (clinica_id, a_parte_de) where a_parte_de is not null;
