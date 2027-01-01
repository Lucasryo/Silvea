#!/usr/bin/env bash
# Duas máquinas: a principal atende, e a reserva recebe cada gravação na hora, pronta para assumir. Rode com sudo.
#   reserva.sh prepara <número da reserva>     na principal. Fecha a ligação e gera o pacote para levar à outra.
#   reserva.sh cria <número da principal>      na máquina nova, com o reserva.pacote nesta pasta.
#   reserva.sh estado                          em qualquer uma: quem é quem e quanto falta.
#   reserva.sh passa                           na principal: troca combinada. Para tudo sem perder nada, e a reserva assume.
#   reserva.sh retoma                          na principal, se passou a vez e a reserva ainda não assumiu.
#   reserva.sh desliga                         na principal: fica sem reserva e para de guardar para ela.
set -euo pipefail
[ "${1:-}" != cria ] || SEM_ENV=1
. "$(dirname "$0")/comum.sh"
. ./replica.sh
[ "$(id -u)" = 0 ] || para "rode com sudo"
umask 077

prepara() {
  numero_de_rede "${1:-}"
  na_principal
  case $(pega COMPOSE_FILE) in *producao*) ;; *) para "reserva é só para produção. Instale antes com ./instala.sh" ;; esac
  [ "$(no_banco -c "select to_regproc('estado_da_replica') is not null")" = t ] || para "suba antes uma versão mais nova, com ./troca.sh"
  tranca 3600
  mkdir -p replica
  if [ ! -f replica/banco.key ]; then
    # Vale dez anos e só serve para as duas se reconhecerem: ninguém de fora precisa confiar nela.
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 -subj "/CN=outra" \
      -addext "subjectAltName=DNS:outra" -keyout replica/banco.key -out replica/banco.crt 2>/dev/null
    echo "*:*:*:silvea_replica:$(openssl rand -hex 24)" >replica/senha
  fi
  # Entra só para copiar o banco. Das tabelas, só alcança o papel em que conta se a prova da cópia deu certo. As quatro
  # funções são o que o volta.sh usa.
  { echo "\\set senha '$(cut -d: -f5 replica/senha)'"; cat <<'SQL'; } | no_banco >/dev/null
\c postgres
select not exists (select from pg_roles where rolname = 'silvea_replica') as nova \gset
\if :nova
create role silvea_replica login replication nosuperuser nobypassrls connection limit 5;
\endif
set password_encryption = 'scram-sha-256';
select count(*) from pg_settings where name = 'pg_stat_statements.track_utility' \gset
\if :count
set pg_stat_statements.track_utility = off;
\endif
alter role silvea_replica login password :'senha';
grant execute on function pg_ls_dir(text, boolean, boolean), pg_stat_file(text, boolean),
  pg_read_binary_file(text), pg_read_binary_file(text, bigint, bigint, boolean) to silvea_replica;
create table if not exists recado_da_reserva (um boolean primary key default true check (um),
  quando timestamptz not null, certo boolean not null, detalhe text check (length(detalhe) <= 300));
grant select, insert, update on recado_da_reserva to silvea_replica;
SQL
  liga_as_duas "$1"
  anota_papel principal
  fecha_a_porta
  diz "O banco reinicia agora: alguns segundos sem resposta."
  docker compose up -d --no-deps --wait banco
  renova_programa

  local t codigo; t=$(mktemp -d)
  grep -vE '^(AVISO_BATIDA|VOLUME_DADOS|BANCO_MEMORIA|BANCO_CACHE|SILVEA_IMAGEM_ANTERIOR|REPLICA_OUTRA|REPLICA_ESCUTA)=' .env >"$t/env"
  cp replica/banco.crt replica/banco.key replica/senha "$t"
  codigo=${PACOTE_CODIGO:-$(openssl rand -hex 16 | sed 's/..../&-/g; s/-$//')}
  tar cz -C "$t" env banco.crt banco.key senha | CODIGO=$codigo openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -pass env:CODIGO -out reserva.pacote
  rm -rf "$t"
  diz "" "Pronto deste lado. Agora:" \
    "1. Leve $aqui/reserva.pacote para a pasta da Silvea na outra máquina. Ele abre o sistema inteiro: apague dos dois lados depois." \
    "2. Lá, rode: sudo ./reserva.sh cria <o número de rede desta máquina>" \
    "3. Ele pede este código, que não vai junto com o arquivo: $codigo"
}

cria() {
  numero_de_rede "${1:-}"
  [ "$(papel)" != principal ] || para "esta máquina é a principal"
  [ "${ENSAIO:-}" = 1 ] || ./instala.sh maquina
  if [ -f reserva.pacote ]; then
    local t codigo=${PACOTE_CODIGO:-}; t=$(mktemp -d)
    [ -n "$codigo" ] || read -rp "Código que a principal mostrou: " codigo
    CODIGO=$codigo openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -pass env:CODIGO -in reserva.pacote 2>/dev/null |
      tar xz -C "$t" env banco.crt banco.key senha 2>/dev/null || { rm -rf "$t"; para "o código não abre o pacote"; }
    [ ! -f .env ] || mv .env ".env.antes-$(date +%s)"
    mkdir -p replica; mv "$t/env" .env; mv "$t"/banco.* "$t/senha" replica/; rm -rf "$t"; chmod 600 .env
  fi
  [ -f .env ] && [ -f replica/banco.key ] || para "falta o reserva.pacote nesta pasta. Quem gera é a principal: ./reserva.sh prepara"
  tranca 3600
  mede_memoria
  anota_papel reserva
  liga_as_duas "$1"
  fecha_a_porta
  docker compose --profile volta pull -q --policy missing || para "não deu para baixar as imagens. Se o pacote for fechado: docker login ghcr.io"
  ! tem_banco || para "já existe um banco nesta máquina ($(volume_atual)). Não copio por cima."
  case $(quem_e_a_outra) in
    principal) ;;
    reserva) para "a máquina $1 também é reserva" ;;
    *) na_outra 'IDENTIFY_SYSTEM' || true
      para "não alcancei o banco de $1 na porta $(porta_da_replica). Confira o número, e se o provedor também fecha portas por lá" ;;
  esac
  local antes=$SECONDS
  diz "Copiando o banco inteiro da principal. Ela segue atendendo."
  garante_vaga
  if ! copia_tudo; then docker compose rm -fsv banco >/dev/null 2>&1 || true; docker volume rm -f "$(volume_atual)" >/dev/null; para "a cópia não terminou"; fi
  docker compose up -d --no-deps --wait banco
  espera_receber || para "o banco subiu, mas não está recebendo da principal"
  rm -f reserva.pacote
  date +%s >.ultima-prova
  [ "${ENSAIO:-}" = 1 ] || ./instala.sh vigia
  diz "" "A reserva está no ar e recebendo, em $((SECONDS - antes))s. Ela não atende ninguém até alguém rodar ./assume.sh aqui." "Falta você:" \
    "1. Rode ./instala.sh aviso nesta máquina, com um endereço de batida só dela. Não use o da principal: um cobriria a falta do outro." \
    "2. Baixe para 60 segundos o prazo (TTL) das três linhas de DNS. É ele que diz quanto a troca demora para chegar às clínicas." \
    "3. Ensaie a troca combinada numa noite calma: ./reserva.sh passa na principal, ./assume.sh aqui."
}

estado() {
  local eu; eu=$(papel)
  diz "Esta máquina: $eu"
  [ "$eu" != unica ] || return 0
  diz "A outra ($(pega REPLICA_OUTRA)): $(quem_e_a_outra)"
  case $eu in
    principal) no_banco -c "select coalesce((select case when ligada then 'A reserva está recebendo desde ' || to_char(desde, 'DD/MM HH24:MI') else 'A reserva não está recebendo' end
        || '. Faltam ' || pg_size_pretty(coalesce(atraso_bytes, 0)) || ', e guardo ' || pg_size_pretty(coalesce((select pg_wal_lsn_diff(pg_current_wal_lsn(), restart_lsn) from pg_replication_slots where slot_name = 'reserva'), 0)) || ' para ela.'
        from estado_da_replica()), 'Nenhuma reserva ligada a esta principal.')" ;;
    reserva) recebendo && diz "Recebendo." || diz "Não está recebendo."
      no_banco -c "select 'Última gravação que chegou: ' || to_char(pg_last_xact_replay_timestamp(), 'DD/MM HH24:MI:SS')" ;;
  esac
}

passa() {
  [ "$(papel)" = principal ] || para "só a principal passa a vez"
  tranca 600
  [ "$(no_banco -c "select ligada from estado_da_replica()")" = t ] || para "a reserva não está recebendo. Passar agora perderia gravação."
  [ "$(quem_e_a_outra)" = reserva ] || para "não consegui falar com a reserva"
  if [ "${SIM:-}" != 1 ]; then
    diz "O sistema sai do ar agora, e só volta quando alguém rodar ./assume.sh na reserva."
    read -rp "Escreva PASSAR para seguir: " r; [ "$r" = PASSAR ] || para "nada mudou"
  fi
  docker compose stop https balanceador silvea1 silvea2 >/dev/null 2>&1
  # Esta linha é a última coisa que a reserva recebe. É por ela que o assume.sh sabe que foi combinado.
  marca reserva true "passou a vez"
  local i r=""
  for ((i = 0; i < 60; i++)); do r=$(no_banco -c "select atraso_bytes = 0 from estado_da_replica()"); [ "$r" != t ] || break; sleep 1; done
  [ "$r" = t ] || { docker compose up -d --wait; marca reserva true; para "a reserva não alcançou em um minuto. Continuo no ar."; }
  anota_papel parada
  docker compose stop -t 300 banco >/dev/null 2>&1
  diz "Parei, com tudo entregue. Agora, na reserva: sudo ./assume.sh" "Se desistir antes disso: sudo ./reserva.sh retoma"
}

retoma() {
  [ "$(papel)" = parada ] || para "esta máquina está como $(papel), não há o que retomar"
  tranca 600
  case $(quem_e_a_outra) in
    principal) para "a outra já assumiu. Para esta voltar como reserva: ./volta.sh" ;;
    muda) diz "A outra máquina não responde, então não sei se ela assumiu. Se assumiu, voltar aqui cria duas histórias diferentes."
      read -rp "Se tem certeza de que não assumiu, escreva ELA NAO ASSUMIU: " r; [ "$r" = "ELA NAO ASSUMIU" ] || para "nada mudou" ;;
  esac
  anota_papel principal
  docker compose up -d --wait || { anota_papel parada; docker compose stop >/dev/null 2>&1; para "não voltou. Veja docker compose logs banco"; }
  marca reserva true
  diz "De volta ao ar como principal."
}

desliga() {
  na_principal; [ "$(papel)" = principal ] || para "esta máquina não tem reserva"
  tranca 600
  if [ "${SIM:-}" != 1 ]; then
    diz "O banco reinicia, alguns segundos sem resposta. A outra máquina, se existir, fica com um banco velho: apague lá."
    read -rp "Escreva SEM RESERVA para seguir: " r; [ "$r" = "SEM RESERVA" ] || para "nada mudou"
  fi
  poe COMPOSE_FILE "$(pega COMPOSE_FILE | sed 's/:docker-compose.reserva.yml//')"
  docker compose up -d --no-deps --wait banco
  renova_programa
  no_banco -c "select pg_drop_replication_slot(slot_name) from pg_replication_slots where slot_name = 'reserva' and not active" >/dev/null
  no_banco -c "delete from plataforma_marcas where nome = 'reserva'"
  no_banco -c "alter role silvea_replica nologin"
  poe REPLICA_OUTRA ""; rm -f replica/papel
  ./porta.sh
  diz "Sem reserva. Se esta máquina cair, a volta é pela cópia, com ./restaura.sh."
}

case ${1:-} in
  prepara | cria | passa | retoma | desliga | estado) "$@" ;;
  *) para "diga prepara, cria, estado, passa, retoma ou desliga. Veja o começo deste arquivo." ;;
esac
