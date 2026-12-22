#!/usr/bin/env bash
# Prova que a cópia volta: restaura num banco à parte, confere e apaga. Uso: testa-copia.sh <arquivo.dump>
# Lê SILVEA_BANCO_DONO ou usa o Postgres do compose. Não encosta no banco que está no ar.
set -euo pipefail
arquivo=$(realpath "${1:?diga o arquivo da cópia}")
aqui=$(cd "$(dirname "$0")" && pwd)
prova="silvea_prova_$(date +%s)"

no() {
  local banco=$1 programa=$2; shift 2
  if [ -n "${SILVEA_BANCO_DONO:-}" ]; then
    "$programa" --dbname="${SILVEA_BANCO_DONO%/*}/$banco" "$@"
  else
    docker compose --project-directory "$aqui" exec -T banco "$programa" -U silvea_dono --dbname="$banco" "$@"
  fi
}

[ ! -f "$arquivo.sha256" ] || sha256sum --quiet -c "$arquivo.sha256"
trap 'no postgres psql -qc "drop database if exists $prova" </dev/null' EXIT
no postgres psql -qc "create database $prova" </dev/null
no "$prova" pg_restore --exit-on-error <"$arquivo"

no "$prova" psql -qX -v ON_ERROR_STOP=1 <"$aqui/confere.sql"
echo "A cópia volta."
