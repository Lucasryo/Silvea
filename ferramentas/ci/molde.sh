#!/usr/bin/env bash
# Deixa o banco pronto para os testes de Rust. Cada teste cria o seu banco, e no Postgres banco novo é cópia do
# `template1`. Com as migrações já postas ali, uma vez, o teste não sobe todas de novo: o sqlx confere a soma de cada
# uma e segue. Soma que não bate derruba o teste, então este atalho não esconde migração mudada. Quem prova que as
# migrações sobem do zero, pelo programa de verdade, é o trabalho "Migrações e carga".
# Só serve para banco descartável: mexe no molde de todos os bancos da máquina.
# Uso: DATABASE_URL=postgres://.../postgres ferramentas/ci/molde.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${DATABASE_URL:?diga o banco}"
[ "${CI:-}" = true ] || [ "${DESCARTAVEL:-}" = sim ] || {
  echo "Isto muda o molde de todos os bancos deste Postgres. Se ele é mesmo descartável, rode com DESCARTAVEL=sim." >&2
  exit 1
}
molde=${DATABASE_URL%/*}/template1
# Banco de teste não precisa sobreviver a queda de energia, e vive poucos segundos: a faxina só atrapalharia a cópia.
psql "$DATABASE_URL" -q -v ON_ERROR_STOP=1 -c 'alter system set fsync = off' -c 'alter system set full_page_writes = off' \
  -c 'alter system set synchronous_commit = off' -c 'alter system set autovacuum = off' >/dev/null
# As escolhas da produção, em entrega/docker-compose.yml: sem o jit, consulta grande não gasta um segundo se preparando.
psql "$DATABASE_URL" -q -v ON_ERROR_STOP=1 -c 'alter system set jit = off' -c 'alter system set random_page_cost = 1.1' \
  -c "alter system set work_mem = '8MB'" -c 'select pg_reload_conf()' >/dev/null

{
  # A mesma tabela que o sqlx cria.
  echo '\set ON_ERROR_STOP 1'
  echo 'create table _sqlx_migrations (version bigint primary key, description text not null, installed_on timestamptz not null
    default now(), success boolean not null, checksum bytea not null, execution_time bigint not null);'
  for f in banco/migracoes/*.sql; do
    nome=$(basename "$f" .sql)
    soma=$(sha384sum "$f" | cut -d' ' -f1)
    fora=$(head -n 1 "$f" | grep -c '^-- no-transaction' || true)
    [ "$fora" = 1 ] || echo 'begin;'
    echo "\\i $f"
    [ "$fora" = 1 ] || echo 'commit;'
    echo "insert into _sqlx_migrations values ($((10#${nome%%_*})), '$(tr _ ' ' <<<"${nome#*_}")', now(), true, '\\x$soma', 0);"
  done
} | psql "$molde" -q >/dev/null
echo "Molde pronto, com $(psql "$molde" -Atc 'select count(*) from _sqlx_migrations') migrações."
