#!/usr/bin/env bash
# Fecha a porta da replicação para todo mundo, menos para a outra máquina. O systemd roda antes do Docker, em toda partida.
# O ufw não serve aqui: porta publicada pelo Docker passa na frente dele.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
outra=$(pega REPLICA_OUTRA); porta=$(pega REPLICA_PORTA); porta=${porta:-5433}
rede=$(sed -n 's/.*subnet: \([0-9./]*\).*/\1/p' docker-compose.producao.yml)
regra=(-p tcp -m conntrack --ctorigdstport "$porta" -j SILVEA-REPLICA)
iptables -w -N DOCKER-USER 2>/dev/null || true
iptables -w -N SILVEA-REPLICA 2>/dev/null || true
# Começa fechada: a troca de endereço nunca passa por um instante aberta.
iptables -w -I SILVEA-REPLICA 1 -j DROP
while iptables -w -D SILVEA-REPLICA 2 2>/dev/null; do :; done
if [ -n "$outra" ]; then
  iptables -w -I SILVEA-REPLICA 1 -s "$outra" -j RETURN
  iptables -w -I SILVEA-REPLICA 1 -s "$rede" -j RETURN
fi
iptables -w -C DOCKER-USER "${regra[@]}" 2>/dev/null || iptables -w -I DOCKER-USER 1 "${regra[@]}"
