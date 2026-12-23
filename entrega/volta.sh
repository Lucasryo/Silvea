#!/usr/bin/env bash
# A máquina que ficou para trás volta como reserva da que assumiu. Rode na antiga: sudo ./volta.sh
# Serve também para a reserva que se perdeu da principal, depois de uma volta no tempo ou de semanas desligada.
#
# Antes de mexer, conta o que esta máquina tinha confirmado e a outra nunca recebeu. Nada disso se apaga: se houver, a
# cópia vem para um lugar novo, o banco daqui fica guardado, e as ações perdidas saem numa lista para alguém refazer.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
. ./replica.sh
umask 077
comeco=$SECONDS
[ "$(id -u)" = 0 ] || para "rode com sudo"
eu=$(papel)
[ "$eu" != unica ] || para "esta máquina não tem par. Para criar uma reserva: ./reserva.sh"
tranca 600
[ "$(quem_e_a_outra)" = principal ] || para "a outra máquina ($(pega REPLICA_OUTRA)) não responde como principal. Sem isso não há de quem copiar."

volume=$(volume_atual)
sql='psql -XAtq -v ON_ERROR_STOP=1 -U silvea_dono -d silvea'
# Partiram em que ponto? A linha do tempo da outra diz onde ela largou a desta.
fio=""; partiu=""
if tem_banco; then
  dentro 'pg_controldata "$PGDATA"' >.controle || para "não consegui ler o banco desta máquina"
  fio=$(sed -n "s/^Latest checkpoint's TimeLineID: *//p" .controle); rm -f .controle
  dela=$(na_outra 'IDENTIFY_SYSTEM' | cut -d'|' -f2)
  if [ "$dela" -gt "$fio" ]; then partiu=$(na_outra "TIMELINE_HISTORY $dela" | sed 's/^[^|]*|//' | awk -v t="$fio" '$1 == t { print $2 }' | tail -1)
  elif [ "$eu" = principal ]; then para "as duas estão na mesma história. Isto não devia acontecer: não mexo."; fi
fi

diz "Parando o que estiver no ar aqui."
anota_papel parada
docker compose stop https balanceador silvea1 silvea2 >/dev/null 2>&1 || true
docker compose stop -t 300 banco >/dev/null 2>&1 || true

perdidas=0; copia_nova=1
if [ -n "$partiu" ] && [ "$eu" != reserva ]; then
  # Cada gravação confirmada aqui depois do ponto em que as duas se separaram. Limpeza automática do banco também conta.
  # shellcheck disable=SC2016
  dentro 'gosu postgres pg_waldump -p "$PGDATA/pg_wal" -t "$1" -s "$2" -r Transaction 2>/dev/null | grep " COMMIT " || true' "$fio" "$partiu" >.perdidas
  perdidas=$(wc -l <.perdidas); copia_nova=0
fi

if [ "$perdidas" -gt 0 ]; then
  copia_nova=1
  lista="perdidas-$(date +%Y%m%d%H%M%S).tsv"
  diz "Esta máquina confirmou até $perdidas gravações que a outra não recebeu, entre $(sed -n '1s/.*COMMIT \([0-9-]* [0-9:]*\).*/\1/p' .perdidas) e $(sed -n '$s/.*COMMIT \([0-9-]* [0-9:]*\).*/\1/p' .perdidas) (hora UTC)."
  xids=$(sed 's/.*tx: *\([0-9]*\),.*/\1/' .perdidas | paste -sd,)
  # Abre o banco antigo sozinho, sem rede e sem cópia, só para ler o histórico dessas gravações.
  # shellcheck disable=SC2016
  dentro '
    rm -f "$PGDATA/postmaster.pid"
    gosu postgres pg_ctl -D "$PGDATA" -w -t 300 -l /tmp/registro -o "-clisten_addresses= -carchive_mode=off -cwal_log_hints=on -cshared_preload_libraries=pg_stat_statements" start >/dev/null || { cat /tmp/registro >&2; exit 1; }
    '"$sql"' -F "	" -c "select a.quando, c.slug, a.usuario_id, a.acao, a.alvo, a.alvo_id from auditoria a join clinicas c on c.id = a.clinica_id
      where a.xmin::text::bigint = any(string_to_array(\$l\$$1\$l\$, \$l\$,\$l\$)::bigint[]) order by a.quando" || true
    gosu postgres pg_ctl -D "$PGDATA" -w -m fast stop >/dev/null' "$xids" >"$lista" || diz "Não consegui listar as ações. O banco antigo está guardado."
  diz "Ações do histórico entre elas: $(wc -l <"$lista"). Estão em $aqui/$lista, com clínica, pessoa e o que foi. Só números internos, sem nome."
fi
rm -f .perdidas

garante_vaga
if [ $copia_nova = 0 ]; then
  diz "Nada se perdeu. Alinhando só o que mudou."
  # Banco que caiu precisa fechar direito antes. A marca de `wal_log_hints` tem que continuar, ou o pg_rewind recusa.
  # shellcheck disable=SC2016
  dentro '
    estado=$(pg_controldata "$PGDATA" | sed -n "s/^Database cluster state: *//p")
    case $estado in "shut down" | "shut down in recovery") ;; *) gosu postgres postgres --single -D "$PGDATA" -cwal_log_hints=on -carchive_mode=off -cshared_preload_libraries=pg_stat_statements template1 </dev/null >/dev/null ;; esac
    # O pedaço da história de antes da separação pode já não estar aqui. Nesse caso vem da cópia contínua.
    echo "restore_command = '"'pgbackrest --stanza=silvea archive-get %f %p'"'" >/tmp/busca.conf; chmod 644 /tmp/busca.conf
    gosu postgres pg_rewind -c --config-file=/tmp/busca.conf -D "$PGDATA" --source-server="$(cat /etc/silvea/ligacao)" 2>&1
    rm -rf "$PGDATA"/pg_replslot/*
    gosu postgres touch "$PGDATA/standby.signal"' || { diz "Não alinhou. Copio inteiro."; copia_nova=1; }
fi
if [ $copia_nova = 1 ]; then
  novo="silvea_dados_$(date +%Y%m%d%H%M%S)"
  docker compose rm -fsv banco >/dev/null 2>&1 || true
  poe VOLUME_DADOS "$novo"
  diz "Copiando o banco inteiro da principal. Ela segue atendendo."
  garante_vaga
  copia_tudo || { docker volume rm -f "$novo" >/dev/null 2>&1 || true; poe VOLUME_DADOS "$volume"; para "a cópia não terminou. O banco de antes continua no volume $volume."; }
fi
anota_papel reserva
docker compose up -d --no-deps --wait banco
espera_receber || para "o banco subiu, mas não está recebendo da principal"
date +%s >.ultima-prova
[ "${ENSAIO:-}" = 1 ] || ./instala.sh vigia
diz "Esta máquina é a reserva e está recebendo, em $((SECONDS - comeco))s."
[ $copia_nova = 0 ] || [ "$volume" = "$(volume_atual)" ] ||
  diz "O banco de antes está no volume $volume. Quando ninguém mais precisar dele: docker volume rm $volume"
diz "Para ela voltar a ser a principal, numa noite calma: ./reserva.sh passa na outra, e ./assume.sh aqui."
