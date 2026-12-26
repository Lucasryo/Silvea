#!/usr/bin/env bash
# Põe as clínicas de exemplo, uma vez só: depois, o que a pessoa mexeu continua lá.
set -euo pipefail
[ "$(psql -Atc 'select count(*) from clinicas')" = 0 ] || exit 0
for f in exemplo exemplo-historia exemplo-areas exemplo-para-casa exemplo-nutricao-fora exemplo-veterinaria-funda exemplo-contas exemplo-dinheiro; do
  echo "Exemplo: $f"
  psql -q -v ON_ERROR_STOP=1 -o /dev/null -f "$f.sql"
done
