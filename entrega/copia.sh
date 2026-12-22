#!/usr/bin/env bash
# Cópia de segurança do banco. Uso: copia.sh <pasta>. Lê SILVEA_BANCO_DONO ou usa o Postgres do compose.
set -euo pipefail
pasta=${1:?diga a pasta das cópias}
arquivo="$pasta/silvea-$(date -u +%Y%m%dT%H%M%SZ).dump"
umask 077
trap 'rm -f "$arquivo.parcial"' EXIT
if [ -n "${SILVEA_BANCO_DONO:-}" ]; then
  pg_dump --format=custom --compress=6 --dbname="$SILVEA_BANCO_DONO" >"$arquivo.parcial"
else
  docker compose --project-directory "$(dirname "$0")" exec -T banco \
    pg_dump --format=custom --compress=6 -U silvea_dono silvea >"$arquivo.parcial"
fi
# Só ganha o nome final quando terminou: cópia pela metade não se confunde com cópia boa.
mv "$arquivo.parcial" "$arquivo"
sha256sum "$arquivo" >"$arquivo.sha256"
echo "$arquivo"
