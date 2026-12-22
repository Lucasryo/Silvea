-- O que uma cópia precisa trazer de volta. Para no primeiro erro. Serve ao testa-copia.sh e ao restaura.sh.
\set ON_ERROR_STOP on
do $$
declare n bigint;
begin
  select count(*) into n from pg_class c join pg_attribute a on a.attrelid = c.oid and a.attname = 'clinica_id'
    where c.relnamespace = 'public'::regnamespace and c.relkind in ('r','p') and not (c.relrowsecurity and c.relforcerowsecurity);
  if n > 0 then raise exception 'FALHOU: % tabelas voltaram sem a separação por clínica', n; end if;
  select count(*) into n from pg_trigger where tgname = 'auditoria_fixa' and tgenabled = 'O';
  if n <> 1 then raise exception 'FALHOU: a trava do histórico não voltou'; end if;
  if (select count(*) from _sqlx_migrations where success) = 0 then raise exception 'FALHOU: faltam as migrações'; end if;
  set local role silvea_app;
  select count(*) into n from pacientes;
  if n > 0 then raise exception 'FALHOU: o papel do servidor vê paciente sem dizer a clínica'; end if;
end $$;
select (select count(*) from clinicas) clinicas, (select count(*) from pacientes) pacientes,
  (select count(*) from atendimentos) atendimentos, (select max(quando) from auditoria) ultimo_registro;
