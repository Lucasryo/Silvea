#!/usr/bin/env bash
# Troca de versão sem parar a clínica.
#   troca.sh <commit>   sobe esta versão, um servidor por vez. Se ela não ficar de pé, a anterior volta sozinha.
#   troca.sh volta      volta para a versão que estava antes.
# O banco novo aceita o programa antigo: voltar nunca mexe nos dados.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
qual=${1:?diga o commit, ou volta}
na_principal
tranca 600
atual=$(pega SILVEA_IMAGEM)
if [ "$qual" = volta ]; then
  nova=$(pega SILVEA_IMAGEM_ANTERIOR); [ -n "$nova" ] || para "não há versão anterior anotada"
else
  nova="${atual%:*}:$qual"
fi
[ "$nova" != "$atual" ] || para "esta versão já é a que está no ar"

# Um servidor recebe todo mundo enquanto o outro troca. O balanceador descobre sozinho.
sobe() {
  poe SILVEA_IMAGEM "$1"
  docker compose up -d --no-deps --wait --wait-timeout 90 silvea1 &&
    sleep 4 && docker compose up -d --no-deps --wait --wait-timeout 90 silvea2
}
# Quem está com a tela aberta ainda vai pedir peças da versão que sai. Elas ficam aqui por 15 dias, e o programa novo as
# entrega quando não tem. Sem isto a tela aberta perde o que ainda não tinha baixado.
guarda_pecas() {
  local c novas; c=$(docker compose ps -q silvea1) && [ -n "$c" ] || return 1
  novas=$(mktemp -d ./.pecas.XXXXXX) && docker cp "$c:/web/pecas/." "$novas/" >/dev/null 2>&1 &&
    find "$novas" -type f -exec touch {} + && mkdir -p pecas-de-antes && cp -a "$novas/." pecas-de-antes/ &&
    chmod -R a+rX pecas-de-antes && find pecas-de-antes -type f -mtime +15 -delete
  local r=$?; rm -rf "${novas:-.pecas.nada}"; return $r
}
# Cada versão baixada fica no disco, e ninguém tirava. Saem as de mais de 7 dias, menos a que está no ar e a de voltar.
limpa_versoes() {
  docker image ls --filter "reference=${nova%:*}" --filter until=168h --format '{{.Repository}}:{{.Tag}}' |
    grep -vxF -e "$nova" -e "$atual" -e "${nova%:*}:<none>" | xargs -r docker image rm >/dev/null 2>&1 || true
}
docker image inspect "$nova" >/dev/null 2>&1 || docker pull -q "$nova" || para "não achei a imagem $nova"
if [ "$qual" != volta ]; then
  SILVEA_IMAGEM=$nova docker compose run --rm --no-deps -T migrar </dev/null || para "o banco não aceitou a versão nova. Quem está no ar continua como estava."
fi
guarda_pecas || diz "Aviso: não guardei as peças da versão que sai. Quem está com a tela aberta pode ter de atualizar a página."
if sobe "$nova"; then
  poe SILVEA_IMAGEM_ANTERIOR "$atual"
  marca troca true "$([ "$qual" = volta ] && echo 'Voltou para' || echo 'Subiu') ${nova##*:}"
  limpa_versoes
  diz "No ar: $nova. Para voltar: ./troca.sh volta"
else
  diz "A versão nova não ficou de pé. Voltando para $atual."
  docker compose logs --tail 15 silvea1 >&2 || true
  sobe "$atual" || para "a anterior também não subiu. Veja docker compose ps"
  marca troca false "a versão ${nova##*:} não ficou de pé e a anterior voltou"
  para "a versão $nova foi recusada, e $atual continua no ar"
fi
