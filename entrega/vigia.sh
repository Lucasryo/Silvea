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
  case $e in healthy | running) ;; *) ruim+=("$s está fora do ar${e:+: $e}") ;; esac
done
# O banco que cai e volta sozinho em dois segundos parece bem para quem só olha agora, e leva junto os contadores dele.
# Por isso a conta vem do registro da peça, desde a última vez em que se olhou.
vez=$(cat .vigia-vez 2>/dev/null || echo $(($(date +%s) - 300))); date +%s >.vigia-vez
id=$(docker compose ps -q banco)
if [ -n "$id" ]; then
  quedas=$(docker logs --since "$vez" "$id" 2>&1 | grep -c 'all server processes terminated')
  ja=$(docker inspect -f '{{.Id}} {{.RestartCount}}' "$id"); antes=$(cat .vigia-banco 2>/dev/null); echo "$ja" >.vigia-banco
  [ "${antes% *}" != "${ja% *}" ] || [ "${ja#* }" -le "${antes#* }" ] || quedas=$((quedas + ${ja#* } - ${antes#* }))
  [ "$quedas" = 0 ] || ruim+=("o banco caiu e voltou sozinho, $quedas vez(es) desde a última olhada")
  # A fila encheu e o banco soltou o que não conseguia mandar. Só uma cópia nova fecha esse buraco.
  ! docker logs --since "$vez" "$id" 2>&1 | grep 'dropped WAL file' >/dev/null || touch .falta-copia
fi
onde=$(pega SILVEA_DOMINIO)
# No segundo em que um servidor para, um pedido pode cair no caminho. Só é queda se a porta continua sem responder.
case $eu in unica | principal) curl -fsS -m 10 --retry 2 --retry-delay 3 --retry-all-errors --noproxy '*' -o /dev/null --resolve "painel.$onde:443:127.0.0.1" ${VIGIA_CURL:-} "https://painel.$onde/saude" 2>/dev/null || ruim+=("o https não responde") ;; esac
df -m --output=used,size /var/lib/docker 2>/dev/null | tail -1 | { read -r usado tamanho && anota_medida disco_usado_mb "$usado" && anota_medida disco_total_mb "$tamanho"; }
for onde in "$aqui" /var/lib/docker; do
  uso=$(df --output=pcent "$onde" 2>/dev/null | tr -dc '0-9\n' | tail -1)
  [ "${uso:-0}" -le "$cheio" ] || cheio=$uso
  # Com outra frase, o painel sabe que piorou e avisa de novo quem já tinha visto o primeiro.
  [ "${uso:-0}" -lt 95 ] || [ "${VIGIA_DISCO:-85}" = 100 ] || { ruim+=("disco quase cheio: $uso% em uso"); break; }
  [ "${uso:-0}" -lt "${VIGIA_DISCO:-85}" ] || { ruim+=("disco com $uso% em uso"); break; }
done
velha() { local t; t=$(cat "$1" 2>/dev/null || echo 0); [ $(($(date +%s) - t)) -gt "$2" ]; }
sobra=$(livre_mb)
[ "${sobra:-999999}" -ge "${VIGIA_LIVRE_MB:-4096}" ] || ruim+=("sobram só $sobra MB no disco")
# Certificado que não se renova derruba tudo de uma vez, com data marcada. Conta quem foi usado há pouco: o dos outros se
# renova no primeiro acesso. Nome de clínica não sai daqui, só quantas são.
vence() { # nome, dias
  local c; c=$(timeout 10 openssl s_client -connect 127.0.0.1:443 -servername "$1" </dev/null 2>/dev/null | openssl x509 2>/dev/null) || return 1
  [ -n "$c" ] && ! openssl x509 -noout -checkend $(($2 * 86400)) <<<"$c" >/dev/null
}
case $eu in unica | principal)
  prazo=${VIGIA_CERTIFICADO:-10}; d=$(pega SILVEA_DOMINIO); n=0
  for h in "$d" "www.$d" "painel.$d"; do ! vence "$h" "$prazo" || ruim+=("o certificado de $h vence em menos de $prazo dias e não se renovou"); done
  for h in $(no_banco -c "select coalesce(c.dominio, c.slug || '.$d') from clinicas c where c.ativa and exists (select from plataforma_uso_horas u
      where u.clinica_id = c.id and u.hora > now() - interval '2 days') limit 60" 2>/dev/null); do ! vence "$h" "$prazo" || n=$((n + 1)); done
  [ $n = 0 ] || ruim+=("$n clínica(s) com o certificado vencendo em menos de $prazo dias")
esac
# Relógio torto recusa o código do celular de todo mundo. Nos primeiros minutos de ligada, a máquina ainda está acertando.
[ "${VIGIA_RELOGIO:-1}" != 1 ] || [ "$(cut -d. -f1 /proc/uptime)" -lt 900 ] ||
  [ "$(timedatectl show -p NTPSynchronized --value 2>/dev/null)" != no ] || ruim+=("o relógio da máquina não está sendo acertado")
case $eu in unica | principal)
  # Falhou há pouco, há pedaço esperando há mais de três minutos, ou nada sai há dez. O contador zera quando o banco cai, e
  # os arquivos da pasta não: vale o que for pior. O sinal de cada servidor escreve todo minuto, então sempre há o que mandar.
  r=$(no_banco -c "select case when falhou or espera_s > 180 then 'a cópia contínua não está saindo da máquina: ' || fila || ' pedaço(s) esperando, o mais velho há ' || espera_s / 60 || ' min'
      when calada_s > 600 then 'a cópia contínua não está saindo da máquina: nada sai há ' || calada_s / 60 || ' min' else 'certa' end
    from (select coalesce(a.last_failed_time > coalesce(a.last_archived_time, 'epoch') and a.last_failed_time > now() - interval '10 minutes', false) as falhou,
      f.fila, f.espera_s, extract(epoch from now() - greatest(a.last_archived_time, f.saiu, pg_postmaster_start_time()))::int as calada_s
      from pg_stat_archiver a cross join (select count(*) filter (where name like '%.ready') as fila, max(modification) filter (where name like '%.done') as saiu,
        coalesce(extract(epoch from now() - min(modification) filter (where name like '%.ready')), 0)::int as espera_s from pg_ls_archive_statusdir()) f) x
    where current_setting('archive_mode') <> 'off'" 2>/dev/null)
  sai=1; case $r in certa | "") ;; *) sai=0; ruim+=("$r") ;; esac
  if [ -f .falta-copia ]; then
    ruim+=("ficou um buraco na cópia contínua. Uma cópia nova fecha, e ela sai assim que o depósito aceitar")
    # Pela tarefa de toda noite: aqui dentro, uma cópia longa calaria a vigia.
    if [ $sai = 1 ]; then
      if [ "${ENSAIO:-}" != 1 ]; then systemctl start --no-block silvea-copia.service 2>/dev/null || true
      else ./copia-continua.sh diff >/dev/null 2>&1 || true; fi
    fi
  fi
  ! velha .ultima-copia $((26 * 3600)) || ruim+=("sem cópia nova há mais de um dia")
  [ "$(pega PROVA_NA_RESERVA)" != sim ] || [ "$eu" != principal ] || ouve_a_prova_da_reserva
  ! velha .ultima-prova $((8 * 86400)) || ruim+=("há mais de oito dias ninguém prova que a cópia volta")
esac
[ "$eu" != reserva ] || [ "$(pega PROVA_NA_RESERVA)" != sim ] || ! velha .ultima-prova $((8 * 86400)) || ruim+=("há mais de oito dias esta reserva não prova que a cópia volta")
if [ "$eu" = principal ]; then
  # O que se perderia se esta máquina sumisse agora. Um pico passa; mais de um minuto de atraso é a rede ou o disco de lá.
  r=$(no_banco -c "select case when not ligada then 'a reserva não está recebendo' || case when (select wal_status from pg_replication_slots where slot_name = 'reserva') = 'lost' then ', e já soltei o que guardava para ela' else '' end
      when atraso_s > 60 then 'a reserva está atrasada: ' || atraso_s || ' segundos' when atraso_bytes > 256 * 1048576 then 'a reserva está atrasada: ' || pg_size_pretty(atraso_bytes)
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

# Um aviso que ninguém recebe é o mesmo que não avisar. Vale a batida, ou um canal do painel que já tenha recebido algo.
if [ -z "$(pega AVISO_BATIDA)" ] && [ "$eu" != parada ]; then
  [ "$(no_banco -c "select exists (select from plataforma_canais where ativo and ultimo_em is not null and ultimo_erro is null)" 2>/dev/null)" = t ] ||
    ruim+=("Sem ninguém para avisar: rode ./instala.sh aviso")
fi

# A batida que não chega não avisa de nada: quem espera por ela do lado de fora acha que a máquina caiu, ou nem existe mais.
if [ ${#ruim[@]} = 0 ] && [ -n "$(pega AVISO_BATIDA)" ] && ! bate; then
  ruim+=("a batida não chegou em AVISO_BATIDA: confira o endereço com ./instala.sh aviso"); calada=1
fi

if [ ${#ruim[@]} = 0 ]; then
  marca vigia true "" "$cheio"
  # A última vez em que a reserva estava em dia: se ela cair, é daqui que o painel conta o atraso.
  [ "$eu" != principal ] || marca reserva true
  diz "Tudo certo."
else
  texto=$(printf '%s\n' "${ruim[@]}")
  marca vigia false "$(printf '%s; ' "${ruim[@]}" | sed 's/; $//')" "$cheio"
  [ -n "${calada:-}" ] || bate "$texto" || [ -z "$(pega AVISO_BATIDA)" ] || texto+=$'\n'"a batida não chegou em AVISO_BATIDA: confira o endereço com ./instala.sh aviso"
  printf '%s\n' "$texto" >&2
  exit 1
fi
