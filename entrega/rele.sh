#!/usr/bin/env bash
# Liga, confere e desliga o relé da consulta por vídeo. Uso: rele.sh liga [número da máquina] | confere | desliga
set -euo pipefail
. "$(dirname "$0")/comum.sh"
# Cada consulta usa até quatro destas portas.
de=49160; ate=49959
soma=docker-compose.rele.yml

escreve_conf() {
  local fora=$1 dentro=$2 t; t=$(mktemp ./rele.conf.XXXXXX)
  {
    printf 'listening-port=3478\nlistening-ip=%s\nrelay-ip=%s\n' "$dentro" "$dentro"
    if [ "$fora" = "$dentro" ]; then printf 'external-ip=%s\n' "$fora"; else printf 'external-ip=%s/%s\n' "$fora" "$dentro"; fi
    printf 'min-port=%s\nmax-port=%s\nrealm=%s\nstatic-auth-secret=%s\n' "$de" "$ate" "$(pega SILVEA_DOMINIO)" "$(pega SILVEA_RELE_SEGREDO)"
    # A senha vale quatro horas e quem a faz é o servidor da Silvea, para quem já entrou na sala.
    printf '%s\n' use-auth-secret fingerprint stale-nonce=600 user-quota=12 total-quota=700 max-bps=500000
    # Sem https próprio: o que passa já vai cifrado de ponta a ponta, e a porta 443 é das clínicas.
    printf '%s\n' no-cli no-tls no-dtls no-tcp-relay no-multicast-peers no-rfc5780 no-stun-backward-compatibility no-software-attribute
    printf '%s\n' log-file=stdout simple-log
    # Ninguém usa o relé para bater em porta de dentro: nem da máquina, nem da rede do Docker, nem do provedor.
    local r; for r in 0.0.0.0-0.255.255.255 10.0.0.0-10.255.255.255 100.64.0.0-100.127.255.255 127.0.0.0-127.255.255.255 \
      169.254.0.0-169.254.255.255 172.16.0.0-172.31.255.255 192.0.0.0-192.0.0.255 192.168.0.0-192.168.255.255 \
      198.18.0.0-198.19.255.255 224.0.0.0-255.255.255.255 ::1 fc00::-fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff \
      fe80::-febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff; do printf 'denied-peer-ip=%s\n' "$r"; done
    # Dois celulares pelo relé se falam pelo número de dentro da própria máquina, quando ela tem um.
    [ "$fora" = "$dentro" ] || printf 'allowed-peer-ip=%s\n' "$dentro"
  } >"$t"
  # Lê só o programa do relé, que não é root.
  chmod 400 "$t"; [ "$(id -u)" != 0 ] || chown 65534:65534 "$t"
  mv -f "$t" rele.conf
}

liga() {
  [ "$(id -u)" = 0 ] || para "rode com sudo"
  [ -n "$(pega SILVEA_DOMINIO)" ] || para "instale antes com ./instala.sh"
  local fora dentro
  fora=${1:-$(curl -4fsS -m 5 https://ifconfig.me 2>/dev/null || true)}
  [[ $fora =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]] || para "não descobri o número desta máquina na internet. Diga: ./rele.sh liga 200.1.2.3"
  dentro=$(ip -4 route get 1.1.1.1 | sed -n 's/.* src \([0-9.]*\).*/\1/p')
  [ -n "$(pega SILVEA_RELE_SEGREDO)" ] || poe SILVEA_RELE_SEGREDO "$(openssl rand -hex 32)"
  poe SILVEA_RELE "turn:$(pega SILVEA_DOMINIO):3478?transport=udp,turn:$(pega SILVEA_DOMINIO):3478?transport=tcp"
  escreve_conf "$fora" "${dentro:-$fora}"
  case $(pega COMPOSE_FILE) in *rele*) ;; *) poe COMPOSE_FILE "$(pega COMPOSE_FILE):$soma" ;; esac
  ufw allow 3478 >/dev/null; ufw allow "$de:$ate/udp" >/dev/null
  docker compose up -d --force-recreate rele
  # Um por vez: quem está usando não percebe.
  docker compose up -d --no-deps --wait silvea1; docker compose up -d --no-deps --wait silvea2
  confere
  diz "Se o provedor também fecha portas pelo painel dele, abra lá a 3478 (tcp e udp) e de $de a $ate (udp)."
}

# Faz o que dois celulares fariam: pede uma vaga de cada lado, com senha de verdade, e manda pacote de um ao outro.
confere() {
  docker compose exec -T rele turnutils_uclient -y -c -m 2 -n 20 -l 200 -W "$(pega SILVEA_RELE_SEGREDO)" -u confere "$(pega SILVEA_DOMINIO)" 2>&1 |
    grep -q 'Total lost packets 0 ' && diz "O relé está repassando." || para "o relé não repassou. Veja: docker compose logs rele"
}

desliga() {
  [ "$(id -u)" = 0 ] || para "rode com sudo"
  docker compose rm -sf rele
  poe COMPOSE_FILE "$(pega COMPOSE_FILE | sed "s/:$soma//")"; poe SILVEA_RELE ""; poe SILVEA_RELE_SEGREDO ""
  ufw delete allow 3478 >/dev/null; ufw delete allow "$de:$ate/udp" >/dev/null; rm -f rele.conf
  docker compose up -d --no-deps --wait silvea1; docker compose up -d --no-deps --wait silvea2
  diz "Desligado. O vídeo continua, só entre aparelhos que se alcançam sozinhos."
}

case ${1:-} in
  liga) tranca; liga "${2:-}" ;;
  confere) confere ;;
  desliga) tranca; desliga ;;
  *) para "uso: rele.sh liga [número da máquina] | confere | desliga" ;;
esac
