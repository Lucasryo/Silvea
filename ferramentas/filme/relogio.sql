-- Só no banco do filme: deixa a hora que o servidor lê do banco acompanhar a história. telas.js escolhe quanto anda.
-- Rode depois dos exemplos e antes de subir o servidor.
create schema if not exists historia;
create table if not exists historia.anda (quanto interval not null);
insert into historia.anda select '0' where not exists (select 1 from historia.anda);
create or replace function historia.now() returns timestamptz language sql stable as 'select pg_catalog.now() + (select quanto from historia.anda)';
grant usage on schema historia to public;
grant select on historia.anda to public;
do $$ begin execute format('alter database %I set search_path = historia, pg_catalog, public', current_database()); end $$;
