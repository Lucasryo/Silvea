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

confere() {
  local r; r=$(no "$prova" psql -qAtX -v ON_ERROR_STOP=1 -c "$2" </dev/null)
  if [ "$r" = "$3" ]; then echo "ok: $1"; else echo "FALHOU: $1 (veio $r)"; exit 1; fi
}
confere "tem clínica" "select count(*) > 0 from clinicas" t
confere "toda tabela de clínica continua isolada" \
  "select count(*) from pg_class c join pg_attribute a on a.attrelid = c.oid and a.attname = 'clinica_id'
   where c.relnamespace = 'public'::regnamespace and c.relkind in ('r','p') and not (c.relrowsecurity and c.relforcerowsecurity)" 0
confere "o papel do servidor não vê nada sem dizer a clínica" \
  "set role silvea_app; select count(*) from pacientes" 0
confere "a trava do histórico voltou" \
  "select count(*) from pg_trigger where tgname = 'auditoria_fixa' and tgenabled = 'O'" 1
no "$prova" psql -X -c "select (select count(*) from clinicas) clinicas, (select count(*) from pacientes) pacientes,
  (select count(*) from atendimentos) atendimentos, (select max(quando) from auditoria) ultimo_registro" </dev/null
echo "A cópia volta."
