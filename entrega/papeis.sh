#!/bin/sh
# Roda uma vez, quando o banco nasce. O servidor entra com `silvea_servidor`, que não é dono de nada e só
# alcança as tabelas trocando para `silvea_app`, onde vale a separação por clínica.
set -eu
psql -v ON_ERROR_STOP=1 -v senha="$SENHA_SERVIDOR" -U "$POSTGRES_USER" -d "$POSTGRES_DB" <<'SQL'
create role silvea_app nologin nobypassrls;
create role silvea_plataforma nologin nobypassrls;
create role silvea_servidor login noinherit nobypassrls password :'senha' in role silvea_app, silvea_plataforma;
revoke temporary on database silvea from public;
create extension pg_stat_statements;
-- O painel da Silvea mostra as consultas que mais pesam, sem os valores delas.
grant pg_read_all_stats to silvea_plataforma;
SQL
