#!/usr/bin/env bash
# Corre dentro do banco, antes de cada partida, quando há duas máquinas. Depois passa a vez ao Postgres.
# É a trava contra duas principais: a antiga que religa sozinha, depois de a reserva assumir, fica no chão.
set -u
if [ "${1:-}" = postgres ]; then
  eu=$(cat /etc/silvea/papel 2>/dev/null)
  if [ ! -f "$PGDATA/PG_VERSION" ]; then
    echo "Não subo: esta máquina tem par e o banco está vazio. A cópia vem com reserva.sh ou volta.sh." >&2
    sleep 20; exit 1
  fi
  if [ ! -f "$PGDATA/standby.signal" ]; then
    if [ "$eu" != principal ]; then
      echo "Não subo: esta máquina está anotada como ${eu:-sem papel}, e o banco abriria para escrita." >&2
      sleep 20; exit 1
    fi
    outra=$(timeout 15 psql "$(cat /etc/silvea/ligacao) replication=true" -XAtqc 'SHOW in_hot_standby' 2>/dev/null)
    if [ "$outra" = off ]; then
      echo "Não subo: a outra máquina já é a principal. Para esta voltar como reserva: ./volta.sh" >&2
      sleep 20; exit 1
    fi
  fi
  set -- "$@" -chba_file=/etc/silvea/pg_hba.conf \
    -cssl=on -cssl_min_protocol_version=TLSv1.3 -cssl_ca_file=/etc/silvea/banco.crt \
    -cssl_cert_file=/etc/silvea/banco.crt -cssl_key_file=/etc/silvea/banco.key \
    "-cprimary_conninfo=$(cat /etc/silvea/ligacao) application_name=reserva" -cprimary_slot_name=reserva \
    "-crestore_command=pgbackrest --stanza=silvea archive-get %f %p" \
    -cwal_sender_timeout=30s -cwal_receiver_timeout=30s -cwal_log_hints=on "-cmax_slot_wal_keep_size=${REPLICA_GUARDA:-8GB}"
fi
exec docker-entrypoint.sh "$@"
