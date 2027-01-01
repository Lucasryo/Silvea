#!/usr/bin/env bash
# Põe a Silvea no ar numa máquina nova, Ubuntu 24.04, 4 núcleos e 8 GB. Rode como administrador: sudo ./instala.sh
# Pode rodar de novo quantas vezes precisar: o que já está feito ele não refaz, e nunca apaga dado.
# Para não perguntar nada, preencha o .env antes (modelo em .env.exemplo).
set -euo pipefail
SEM_ENV=1; . "$(dirname "$0")/comum.sh"
[ "$(id -u)" = 0 ] || para "rode com sudo"

# Aqui se fecham portas, se reinicia o Docker e se liga o reinício de madrugada: nada disso pode cair em outro sistema.
sozinha() {
  command -v docker >/dev/null || return 0
  local outros; outros=$(docker ps --format '{{.Names}}' 2>/dev/null | grep -v '^silvea' | sort | paste -sd ' ' || true)
  [ -z "$outros" ] || para "esta máquina já roda outro sistema ($outros). A Silvea precisa de uma só dela. Nada foi mudado aqui."
}

maquina() {
  . /etc/os-release
  [ "$ID" = ubuntu ] && [ "${VERSION_ID%%.*}" -ge 24 ] || para "este roteiro foi provado no Ubuntu 24.04, e aqui é $PRETTY_NAME"
  sozinha
  diz "1 de 5. Preparando a máquina."
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq docker.io docker-compose-v2 ufw unattended-upgrades curl openssl util-linux >/dev/null
  timedatectl set-timezone America/Sao_Paulo
  # Só entram https e quem administra. A porta do ssh é a que estiver em uso, para ninguém ficar do lado de fora.
  local p; for p in $(sshd -T 2>/dev/null | awk '$1 == "port" { print $2 }' | sort -u); do ufw allow "$p/tcp" >/dev/null; done
  ufw allow OpenSSH >/dev/null 2>&1 || ufw allow 22/tcp >/dev/null
  ufw allow 80/tcp >/dev/null; ufw allow 443 >/dev/null
  ufw --force enable >/dev/null
  # Correção de segurança entra sozinha. Se precisar reiniciar, é de madrugada, e tudo volta sozinho.
  cat >/etc/apt/apt.conf.d/52silvea <<'F'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
Unattended-Upgrade::Automatic-Reboot "true";
Unattended-Upgrade::Automatic-Reboot-Time "04:40";
F
  # Registro com tamanho limitado: sem isto ele cresce até encher o disco.
  if [ ! -f /etc/docker/daemon.json ]; then
    mkdir -p /etc/docker; echo '{ "log-driver": "local" }' >/etc/docker/daemon.json; systemctl restart docker
  fi
  systemctl enable -q --now docker
}

pergunta() { # chave, frase, segredo
  [ -z "$(pega "$1")" ] || return 0
  local r=""
  [ -t 0 ] || para "falta $1 no .env"
  if [ "${3:-}" ]; then read -rsp "$2: " r; echo; else read -rp "$2: " r; fi
  [ -n "$r" ] || para "sem $1 não dá para seguir. Rode de novo quando tiver."
  poe "$1" "$r"
}
gera() { [ -n "$(pega "$1")" ] || poe "$1" "$(openssl rand -hex "$2")"; }

ajustes() {
  diz "2 de 5. Endereço, senhas e depósito das cópias."
  umask 077
  [ -f .env ] || cp .env.exemplo .env
  chmod 600 .env
  [ "$(pega SILVEA_DOMINIO)" != localhost ] || poe SILVEA_DOMINIO ""
  pergunta SILVEA_DOMINIO "Domínio da Silvea, sem www (exemplo.com.br)"
  pergunta AVISO_EMAIL "E-mail que recebe aviso de certificado"
  pergunta COPIA_ENDERECO "Endereço do depósito de cópias, sem https (br-se1.magaluobjects.com)"
  pergunta COPIA_REGIAO "Região do depósito (br-se1)"
  pergunta COPIA_BALDE "Nome do balde das cópias"
  pergunta COPIA_USUARIO "Chave de acesso do depósito"
  pergunta COPIA_SEGREDO "Segredo do depósito (não aparece ao digitar)" 1
  gera SENHA_DONO 24; gera SENHA_SERVIDOR 24; gera SILVEA_COFRE 32; gera COPIA_CHAVE 32
  poe SILVEA_COOKIE_SEGURO true
  case $(pega COMPOSE_FILE) in *producao*) ;; *) poe COMPOSE_FILE docker-compose.yml:docker-compose.producao.yml ;; esac
  mede_memoria
}

confere_endereco() {
  local d n eu; d=$(pega SILVEA_DOMINIO); eu=$(curl -4fsS -m 5 https://ifconfig.me 2>/dev/null || true)
  for n in "$d" "www.$d" "painel.$d"; do
    local ip; ip=$(getent ahostsv4 "$n" | awk 'NR == 1 { print $1 }' || true)
    if [ -z "$ip" ]; then diz "Aviso: $n ainda não aponta para lugar nenhum. O https só nasce quando apontar."
    elif [ -n "$eu" ] && [ "$ip" != "$eu" ]; then diz "Aviso: $n aponta para $ip, e esta máquina é $eu."; fi
  done
}

# Servidor alugado às vezes já vem com nginx ou apache. Melhor saber antes de baixar tudo, e pelo nome.
portas() {
  [ -z "$(docker compose ps -q --status running https 2>/dev/null)" ] || return 0
  local onde p usa quem; while read -r onde p; do
    # Só é choque se for o mesmo endereço, ou se um dos dois quer todos. Quem escuta só em IPv6 não atrapalha.
    usa=$(ss -Hltunp "sport = :$p" | awk -v onde="$onde" '{ a = $5; sub(/:[0-9]+$/, "", a); sub(/%.*/, "", a) }
      a == "*" || a == "0.0.0.0" || a == "[::]" || a == onde || (onde == "0.0.0.0" && a !~ /^\[/)')
    [ -n "$usa" ] || continue
    quem=$(grep -oP 'users:\(\("\K[^"]+' <<<"$usa" | sort -u | paste -sd ' ' || true)
    para "a porta $p já está em uso por ${quem:-outro programa}. Desligue ou remova o que a ocupa e rode ./instala.sh de novo."
  done < <(docker compose config https | awk '{ gsub(/"/, "") } /mode: ingress/ { h = "0.0.0.0" } $1 == "host_ip:" { h = $2 }
    $1 == "published:" && ($2 == 80 || $2 == 443) { print h, $2 }' | sort -u)
}

sobe() {
  portas
  diz "3 de 5. Baixando e subindo o banco."
  # Só o que falta: trocar de versão é assunto do troca.sh.
  docker compose --profile volta pull -q --policy missing ||
    para "não deu para baixar as imagens. Se o pacote for fechado, entre antes com: docker login ghcr.io"
  local v; v=$(pega VOLUME_DADOS); v=${v:-silvea_dados}
  if ! docker volume inspect "$v" >/dev/null 2>&1; then
    # Máquina nova com depósito cheio é máquina perdida voltando. Criar um banco vazio aqui atrapalharia a volta.
    local tem; tem=$(docker compose run --rm --no-deps -T -u postgres --entrypoint pgbackrest volta --stanza=silvea --output=json info </dev/null) ||
      para "não consegui abrir o depósito de cópias. Confira endereço, balde, chave e segredo no .env"
    if grep -q '"label"' <<<"$tem"; then
      docker volume rm -f silvea_volta >/dev/null 2>&1 || true
      para "este depósito já tem cópia da Silvea. Para trazer de volta: ./restaura.sh valer. Depois rode ./instala.sh de novo."
    fi
    docker volume rm -f silvea_volta >/dev/null 2>&1 || true
  fi
  docker compose up -d --wait banco
  diz "4 de 5. Primeira cópia fora da máquina."
  guarda stanza-create
  guarda check
  if [ ! -f .ultima-copia ]; then guarda --type=full backup; date +%s >.ultima-copia; fi
  # A primeira prova é no domingo. Até lá a vigia não reclama.
  [ -f .ultima-prova ] || date +%s >.ultima-prova
  docker compose up -d --wait
}

unidade() { # nome, quando, comando
  cat >"/etc/systemd/system/silvea-$1.service" <<F
[Unit]
Description=Silvea: $1
After=docker.service
Requires=docker.service
[Service]
Type=oneshot
WorkingDirectory=$aqui
ExecStart=$aqui/$3
F
  cat >"/etc/systemd/system/silvea-$1.timer" <<F
[Unit]
Description=Silvea: $1
[Timer]
OnCalendar=$2
Persistent=true
[Install]
WantedBy=timers.target
F
}
tarefas() {
  unidade copia "*-*-* 02:10:00 America/Sao_Paulo" "copia-continua.sh"
  unidade prova "Sun *-*-* 05:20:00 America/Sao_Paulo" "restaura.sh prova"
  unidade vigia "*:0/5" "vigia.sh"
  systemctl daemon-reload
  systemctl enable -q --now silvea-copia.timer silvea-prova.timer silvea-vigia.timer
}

# Quem avisa se a máquina inteira cair tem de estar fora dela. Pergunta uma vez, e prova na hora: aviso que nunca chegou
# a ninguém só se descobre no dia em que faz falta.
aviso() {
  local b="" r
  if [ -z "$(pega AVISO_BATIDA)" ]; then
    [ -t 0 ] || return 1
    diz "" "Quem avisa você se esta máquina parar? Crie, fora daqui, um vigia que espera uma batida a cada 5 minutos e chama" \
      "no celular quando ela falta (healthchecks.io e parecidos), e cole o endereço dele. O LEIAME.md conta como."
    read -rp "Endereço da batida (Enter deixa para depois): " b
    [ -n "$b" ] || return 1
    case $b in https://* | http://*) poe AVISO_BATIDA "${b%/}" ;; *) diz "Isto não é um endereço: precisa começar com https://"; return 1 ;; esac
  fi
  bate "Prova da Silvea: se você está lendo isto, o aviso chega." || {
    # Endereço errado, recém-digitado, não fica: na próxima vez ele pergunta de novo.
    [ -z "$b" ] || poe AVISO_BATIDA ""
    diz "O endereço não respondeu: ${b:-o de AVISO_BATIDA, no .env}. Confira e rode de novo: ./instala.sh aviso"; return 1; }
  if [ -t 0 ]; then
    read -rp "Mandei um aviso de prova. Chegou no seu celular? (s/n) " r
    bate || true
    [ "$r" = s ] || { diz "Falta ligar o celular ou o e-mail lá no vigia de fora. Depois prove de novo: ./instala.sh aviso"; return 1; }
  else bate || true; fi
  diz "Alguém recebe o aviso."
}

# A reserva usa só um pedaço daqui: preparar a máquina, e depois a vigia. Quando assume, liga as tarefas todas.
case ${1:-} in
  maquina) maquina; exit 0 ;;
  vigia) unidade vigia "*:0/5" "vigia.sh"; unidade prova "Sun *-*-* 05:20:00 America/Sao_Paulo" "restaura.sh prova"
    systemctl daemon-reload; systemctl enable -q --now silvea-vigia.timer
    systemctl disable -q --now silvea-copia.timer silvea-prova.timer 2>/dev/null || true
    # Quem prova a cópia toda semana pode ser a reserva, que tem disco e memória sobrando.
    [ "$(pega PROVA_NA_RESERVA)" != sim ] || systemctl enable -q --now silvea-prova.timer; exit 0 ;;
  aviso) aviso || exit 1; exit 0 ;;
  tarefas) tarefas; exit 0 ;;
esac
na_principal

# O ensaio roda numa máquina que já tem Docker e não pode mexer nela.
[ "${ENSAIO:-}" = 1 ] || maquina
ajustes
confere_endereco
sobe
diz "5 de 5. Tarefas que rodam sozinhas."
[ "${ENSAIO:-}" = 1 ] || tarefas
avisa=1; aviso || avisa=0
d=$(pega SILVEA_DOMINIO)
diz "" "No ar: https://$d e https://painel.$d" "" \
  "Falta você:" \
  "1. Guarde uma cópia do arquivo $aqui/.env num cofre de senhas, fora desta máquina. Sem ele a cópia não abre." \
  "2. Crie quem entra no painel: ./painel.sh seu@email 'Seu Nome'"
[ $avisa = 1 ] || diz "3. Ninguém recebe aviso se isto parar. Não atenda clínica assim: rode ./instala.sh aviso. Ver LEIAME.md."
[ "${ENSAIO:-}" = 1 ] || ! sshd -T 2>/dev/null | grep -i '^passwordauthentication yes' >/dev/null ||
  diz "" "Aviso: esta máquina aceita senha no ssh, e robôs tentam o dia inteiro. Entre com chave e ponha" \
    "PasswordAuthentication no em /etc/ssh/sshd_config.d/00-silvea.conf"
