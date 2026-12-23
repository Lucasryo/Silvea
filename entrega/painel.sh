#!/usr/bin/env bash
# Cria quem entra em painel.<domínio>, ou troca a senha de quem já existe. Uso: painel.sh <e-mail> '<Nome>'
# A senha é digitada aqui e não fica no histórico do terminal.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
na_principal
email=${1:?diga o e-mail}; nome=${2:?diga o nome}
if [ -t 0 ]; then
  read -rsp "Senha, 14 letras ou mais: " a; echo; read -rsp "De novo: " b; echo
  [ "$a" = "$b" ] || para "as duas não são iguais"
else read -r a || [ -n "$a" ]; fi
printf '%s' "$a" | docker compose run --rm --no-deps -T migrar plataforma "$email" "$nome"
diz "Pronto. Entre em https://painel.$(pega SILVEA_DOMINIO). A tela vai pedir para ligar o segundo fator."
