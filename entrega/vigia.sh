#!/usr/bin/env bash
# Olha a casa a cada cinco minutos. Tudo bem: bate o ponto em AVISO_BATIDA. Algo errado: manda o que foi.
# Quem avisa é o outro lado, fora daqui: se a máquina inteira cair, a batida não chega e o aviso sai do mesmo jeito.
# O aviso nunca leva nome de clínica nem de paciente.
set -uo pipefail
. "$(dirname "$0")/comum.sh"
ruim=()
cheio=0
for s in banco silvea1 silvea2 balanceador https; do
  id=$(docker compose ps -q "$s")
  e=$([ -n "$id" ] && docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$id")
  case $e in healthy | running) ;; *) ruim+=("$s está ${e:-fora do ar}") ;; esac
done
onde=$(pega SILVEA_DOMINIO)
curl -fsS -m 10 --noproxy '*' -o /dev/null --resolve "painel.$onde:443:127.0.0.1" ${VIGIA_CURL:-} "https://painel.$onde/saude" 2>/dev/null || ruim+=("o https não responde")
for onde in "$aqui" /var/lib/docker; do
  uso=$(df --output=pcent "$onde" 2>/dev/null | tr -dc '0-9\n' | tail -1)
  [ "${uso:-0}" -le "$cheio" ] || cheio=$uso
  [ "${uso:-0}" -lt "${VIGIA_DISCO:-85}" ] || { ruim+=("disco com $uso% em uso"); break; }
done
[ "$(no_banco -c "select coalesce(last_failed_time > coalesce(last_archived_time, 'epoch') and last_failed_time > now() - interval '10 minutes', false) from pg_stat_archiver" 2>/dev/null)" != t ] ||
  ruim+=("a cópia contínua não está saindo da máquina")
velha() { local t; t=$(cat "$1" 2>/dev/null || echo 0); [ $(($(date +%s) - t)) -gt "$2" ]; }
! velha .ultima-copia $((26 * 3600)) || ruim+=("sem cópia nova há mais de um dia")
! velha .ultima-prova $((8 * 86400)) || ruim+=("há mais de oito dias ninguém prova que a cópia volta")

batida=$(pega AVISO_BATIDA)
if [ ${#ruim[@]} = 0 ]; then
  marca vigia true "" "$cheio"
  [ -z "$batida" ] || curl -fsS -m 10 --retry 3 -o /dev/null "$batida"
  diz "Tudo certo."
else
  texto=$(printf '%s\n' "${ruim[@]}")
  marca vigia false "$(printf '%s; ' "${ruim[@]}" | sed 's/; $//')" "$cheio"
  [ -z "$batida" ] || curl -fsS -m 10 --retry 3 -o /dev/null --data-raw "$texto" "$batida/fail"
  printf '%s\n' "$texto" >&2
  exit 1
fi
