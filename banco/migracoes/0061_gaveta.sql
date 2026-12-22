-- A gaveta conferida no fim do dia entra na folha do dia como anotação, com os dois números guardados.
alter table rdo_anotacoes add column contado bigint check (contado >= 0), add column esperado bigint,
  add constraint gaveta_tem_os_dois check ((contado is null) = (esperado is null));
create index gavetas_do_dia on rdo_anotacoes (clinica_id, dia, de) where contado is not null and tirada_em is null;
