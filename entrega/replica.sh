# shellcheck shell=bash
# O que reserva.sh, assume.sh, volta.sh e vigia.sh têm em comum sobre as duas máquinas. Não roda sozinho.
# A pasta `replica` leva o papel desta máquina, quem pode entrar no banco e a chave da ligação cifrada. A chave é a mesma
# nas duas, porque qualquer uma pode virar a principal.
porta_da_replica() { local p; p=$(pega REPLICA_PORTA); echo "${p:-5433}"; }
volume_atual() { local v; v=$(pega VOLUME_DADOS); echo "${v:-silvea_dados}"; }
# O Docker cria a pasta vazia só de alguém olhar: banco é o que tem banco dentro.
tem_banco() {
  docker volume inspect "$(volume_atual)" >/dev/null 2>&1 &&
    docker run --rm -v "$(volume_atual):/d:ro" --entrypoint test "$(pega SILVEA_IMAGEM_BANCO)" -e /d/PG_VERSION
}
numero_de_rede() { [[ ${1:-} =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]] || para "diga o número de rede da outra máquina, como 203.0.113.7"; }
anota_papel() { echo "$1" >replica/papel; chmod 644 replica/papel; }

# Escreve o que muda com o endereço da outra. O 999 é o dono do banco dentro da imagem.
liga_as_duas() {
  local outra=$1; poe REPLICA_OUTRA "$outra"
  cat >replica/ligacao <<F
host=outra port=$(porta_da_replica) user=silvea_replica dbname=postgres passfile=/etc/silvea/senha connect_timeout=5 keepalives_idle=10 keepalives_interval=5 keepalives_count=3 tcp_user_timeout=20000 sslmode=verify-full sslrootcert=/etc/silvea/banco.crt sslcert=/etc/silvea/banco.crt sslkey=/etc/silvea/banco.key
F
  cat >replica/pg_hba.conf <<F
# Escrito pelo reserva.sh. De dentro da máquina, como sempre. De fora, só a outra, cifrado, com a chave e a senha.
local all all trust
host all all 127.0.0.1/32 trust
host all all samenet scram-sha-256
hostssl replication silvea_replica $outra/32 scram-sha-256 clientcert=verify-ca
hostssl postgres silvea_replica $outra/32 scram-sha-256 clientcert=verify-ca
F
  chmod 755 replica; chmod 644 replica/ligacao replica/pg_hba.conf replica/banco.crt
  chown 999:999 replica/banco.key replica/senha; chmod 600 replica/banco.key replica/senha
  case $(pega COMPOSE_FILE) in *reserva*) ;; *) poe COMPOSE_FILE "$(pega COMPOSE_FILE):docker-compose.reserva.yml" ;; esac
}

# Antes de a porta abrir, e antes do Docker em toda partida.
fecha_a_porta() {
  ./porta.sh
  [ "${ENSAIO:-}" != 1 ] || return 0
  cat >/etc/systemd/system/silvea-porta.service <<F
[Unit]
Description=Silvea: porta da replicação só para a outra máquina
Before=docker.service
After=network-pre.target ufw.service
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$aqui/porta.sh
[Install]
WantedBy=multi-user.target
F
  systemctl daemon-reload; systemctl enable -q --now silvea-porta.service
}

# O banco reiniciou por baixo do programa: cada ligação velha dele ainda devolveria um erro a alguém.
renova_programa() { docker compose restart silvea1 silvea2 >/dev/null 2>&1; docker compose up -d --wait; }

# Roda um pedaço de script dentro da imagem do banco, com a pasta `replica` à mão, esteja o banco no ar ou não.
dentro() {
  if [ -n "$(docker compose ps -q --status running banco)" ]; then docker compose exec -T banco bash -euc "$1" - "${@:2}" </dev/null
  else docker compose run --rm --no-deps -T --entrypoint bash banco -euc "$1" - "${@:2}" </dev/null; fi
}
# Pergunta à outra máquina, pela ligação de replicação. Esta língua só entende maiúscula.
na_outra() { dentro 'timeout 15 psql "$(cat /etc/silvea/ligacao) replication=true" -XAtqc "$1"' "$1"; }
quem_e_a_outra() {
  case $(na_outra 'SHOW in_hot_standby' 2>/dev/null) in off) echo principal ;; on) echo reserva ;; *) echo muda ;; esac
}

# Cada vez que uma reserva assume, a história ganha um número novo. Entre duas principais, vale a do número maior.
historia_daqui() {
  local n; n=$(no_banco -c "select left(pg_walfile_name(pg_current_wal_lsn()), 8)" 2>/dev/null)
  if [ -n "$n" ]; then echo $((16#$n)); else dentro 'pg_controldata "$PGDATA"' 2>/dev/null | sed -n "s/^Latest checkpoint's TimeLineID: *//p"; fi
}

# A vaga é o que faz a principal guardar o que a reserva ainda não levou. Se a principal soltou a vaga por falta de
# espaço, faz outra: o que faltar no meio vem da cópia contínua.
garante_vaga() {
  case $(na_outra 'READ_REPLICATION_SLOT reserva') in physical\|?*) return 0 ;; esac
  na_outra 'DROP_REPLICATION_SLOT reserva' >/dev/null 2>&1 || true
  na_outra 'CREATE_REPLICATION_SLOT reserva PHYSICAL RESERVE_WAL' >/dev/null
}

# Copia o banco inteiro da outra para o volume vazio desta, confere arquivo por arquivo e deixa como reserva.
copia_tudo() {
  local teto; teto=$(pega REPLICA_TETO)
  # shellcheck disable=SC2016
  dentro '
    [ ! -e "$PGDATA/PG_VERSION" ] || { echo "a pasta do banco não está vazia" >&2; exit 1; }
    chown postgres:postgres "$PGDATA"; chmod 700 "$PGDATA"
    gosu postgres pg_basebackup -d "$(cat /etc/silvea/ligacao)" -D "$PGDATA" -X stream -S reserva --checkpoint=fast --max-rate="$1"
    gosu postgres pg_verifybackup -q "$PGDATA"
    gosu postgres touch "$PGDATA/standby.signal"' "${teto:-60M}"
}

recebendo() { [ "$(no_banco -c "select coalesce((select status from pg_stat_wal_receiver), '')" 2>/dev/null)" = streaming ]; }
espera_receber() {
  local i
  for ((i = 0; i < ${1:-600}; i++)); do ! recebendo || return 0; sleep 1; done
  docker compose logs --tail 15 banco >&2
  return 1
}

# A reserva não escreve no banco da clínica. O que ela tem a dizer fica num papel só dela, no banco `postgres` da principal,
# que o reserva.sh prepara. A vigia da principal lê e passa para o painel.
#   conta_para_a_principal <true|false> [detalhe]
conta_para_a_principal() {
  local roteiro; roteiro=$(cat <<'F'
psql "$(cat /etc/silvea/ligacao)" -XqAt -v ON_ERROR_STOP=1 -v certo="$1" -v detalhe="$2" <<'SQL'
insert into recado_da_reserva (um, quando, certo, detalhe) values (true, now(), :'certo', nullif(:'detalhe', ''))
on conflict (um) do update set quando = excluded.quando, certo = excluded.certo, detalhe = excluded.detalhe;
SQL
F
)
  dentro "$roteiro" "$1" "${2:-}" || diz "A prova terminou, mas não consegui contar à principal." >&2
}
ouve_a_prova_da_reserva() {
  local r quando certo detalhe
  r=$(docker compose exec -T banco psql -qAtX -U silvea_dono -d postgres \
    -c "select extract(epoch from quando)::bigint, certo, coalesce(detalhe, '') from recado_da_reserva" 2>/dev/null) || return 0
  IFS='|' read -r quando certo detalhe <<<"$r"
  [ -n "$quando" ] && [ "$quando" -gt "$(cat .prova-ouvida 2>/dev/null || echo 0)" ] || return 0
  echo "$quando" >.prova-ouvida
  if [ "$certo" = t ]; then echo "$quando" >.ultima-prova; marca prova true "na reserva"; else marca prova false "$detalhe"; fi
}
