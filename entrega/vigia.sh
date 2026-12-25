#!/usr/bin/env bash
# Olha a casa a cada cinco minutos. Tudo bem: bate o ponto em AVISO_BATIDA. Algo errado: manda o que foi.
# Quem avisa é o outro lado, fora daqui: se a máquina inteira cair, a batida não chega e o aviso sai do mesmo jeito.
# O aviso nunca leva nome de clínica nem de paciente.
set -uo pipefail
. "$(dirname "$0")/comum.sh"
. ./replica.sh
ruim=()
cheio=0
eu=$(papel)
# Duas principais ao mesmo tempo: a rede entre elas caiu, alguém mandou a reserva assumir e esta continuou viva. Quem
# manda é a história mais nova. A mais velha para na hora, para a clínica não gravar nas duas.
if [ "$eu" = principal ] && [ "$(quem_e_a_outra)" = principal ]; then
  fio=$(na_outra 'IDENTIFY_SYSTEM' | cut -d'|' -f2); meu=$(historia_daqui)
  if [ "${meu:-0}" -lt "${fio:-0}" ]; then
    anota_papel parada; eu=parada
    docker compose stop https balanceador silvea1 silvea2 banco >/dev/null 2>&1
  else ruim+=("a máquina antiga está no ar junto com esta: desligue-a"); fi
fi
pecas=(banco silvea1 silvea2 balanceador https)
case $eu in reserva) pecas=(banco) ;; parada) pecas=(); ruim+=("esta máquina está parada. Se a outra já assumiu, rode ./volta.sh nesta") ;; esac
case $eu:$(pega COMPOSE_FILE) in unica:*rele* | principal:*rele*) pecas+=(rele) ;; esac
for s in "${pecas[@]}"; do
  id=$(docker compose ps -q "$s")
  e=$([ -n "$id" ] && docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$id")
  case $e in healthy | running) ;; *) ruim+=("$s está ${e:-fora do ar}") ;; esac
done
onde=$(pega SILVEA_DOMINIO)
# No segundo em que um servidor para, um pedido pode cair no caminho. Só é queda se a porta continua sem responder.
case $eu in unica | principal) curl -fsS -m 10 --retry 2 --retry-delay 3 --retry-all-errors --noproxy '*' -o /dev/null --resolve "painel.$onde:443:127.0.0.1" ${VIGIA_CURL:-} "https://painel.$onde/saude" 2>/dev/null || ruim+=("o https não responde") ;; esac
df -m --output=used,size /var/lib/docker 2>/dev/null | tail -1 | { read -r usado tamanho && anota_medida disco_usado_mb "$usado" && anota_medida disco_total_mb "$tamanho"; }
for onde in "$aqui" /var/lib/docker; do
  uso=$(df --output=pcent "$onde" 2>/dev/null | tr -dc '0-9\n' | tail -1)
  [ "${uso:-0}" -le "$cheio" ] || cheio=$uso
  [ "${uso:-0}" -lt "${VIGIA_DISCO:-85}" ] || { ruim+=("disco com $uso% em uso"); break; }
done
velha() { local t; t=$(cat "$1" 2>/dev/null || echo 0); [ $(($(date +%s) - t)) -gt "$2" ]; }
case $eu in unica | principal)
  [ "$(no_banco -c "select coalesce(last_failed_time > coalesce(last_archived_time, 'epoch') and last_failed_time > now() - interval '10 minutes', false) from pg_stat_archiver" 2>/dev/null)" != t ] ||
    ruim+=("a cópia contínua não está saindo da máquina")
  ! velha .ultima-copia $((26 * 3600)) || ruim+=("sem cópia nova há mais de um dia")
  ! velha .ultima-prova $((8 * 86400)) || ruim+=("há mais de oito dias ninguém prova que a cópia volta")
esac
if [ "$eu" = principal ]; then
  # O que se perderia se esta máquina sumisse agora. Um pico passa; mais de um minuto de atraso é a rede ou o disco de lá.
  r=$(no_banco -c "select case when not ligada then 'a reserva não está recebendo' || case when (select wal_status from pg_replication_slots where slot_name = 'reserva') = 'lost' then ', e já soltei o que guardava para ela' else '' end
      when atraso_s > 60 then 'a reserva está ' || atraso_s || 's atrasada' when atraso_bytes > 256 * 1048576 then 'a reserva está ' || pg_size_pretty(atraso_bytes) || ' atrasada'
      else 'certa' end from estado_da_replica()" 2>/dev/null)
  case $r in certa) ;; "") ruim+=("esta principal está sem reserva") ;; *) ruim+=("$r") ;; esac
fi
if [ "$eu" = reserva ]; then
  if ! recebendo; then
    # Pode ser só a vaga, que a principal solta quando passa do espaço combinado.
    [ "$(quem_e_a_outra)" != principal ] || garante_vaga 2>/dev/null
    espera_receber 15 2>/dev/null || ruim+=("a reserva não está recebendo da principal")
  fi
  # A versão certa já fica baixada aqui: na hora de assumir, sobe a mesma que estava no ar.
  v=$(no_banco -c "select versao from plataforma_pulsos order by minuto desc limit 1" 2>/dev/null); im=$(pega SILVEA_IMAGEM)
  if [ -n "$v" ] && [ "$v" != desenvolvimento ] && [ "$v" != "${im##*:}" ]; then
    if docker image inspect "${im%:*}:$v" >/dev/null 2>&1 || docker pull -q "${im%:*}:$v" >/dev/null 2>&1; then poe SILVEA_IMAGEM "${im%:*}:$v"
    else ruim+=("não consegui baixar a versão que a principal usa"); fi
  fi
fi

batida=$(pega AVISO_BATIDA)
if [ ${#ruim[@]} = 0 ]; then
  marca vigia true "" "$cheio"
  # A última vez em que a reserva estava em dia: se ela cair, é daqui que o painel conta o atraso.
  [ "$eu" != principal ] || marca reserva true
  [ -z "$batida" ] || curl -fsS -m 10 --retry 3 -o /dev/null "$batida"
  diz "Tudo certo."
else
  texto=$(printf '%s\n' "${ruim[@]}")
  marca vigia false "$(printf '%s; ' "${ruim[@]}" | sed 's/; $//')" "$cheio"
  [ -z "$batida" ] || curl -fsS -m 10 --retry 3 -o /dev/null --data-raw "$texto" "$batida/fail"
  printf '%s\n' "$texto" >&2
  exit 1
fi
