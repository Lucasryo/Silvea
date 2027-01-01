#!/usr/bin/env bash
# A cópia de toda noite, para o depósito fora da máquina. Entre uma e outra, cada escrita do banco já vai sozinha.
# Uso: copia-continua.sh [full|diff|incr]. Sem dizer, é inteira no domingo e só a diferença nos outros dias.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
na_principal
tranca 3600
tipo=${1:-$([ "$(date +%u)" = 7 ] && echo full || echo diff)}
guarda --type="$tipo" backup || { marca copia false "a cópia $tipo não terminou"; para "a cópia $tipo não terminou"; }
date +%s >.ultima-copia
rm -f .falta-copia
marca copia true "$tipo"
diz "Cópia $tipo guardada fora da máquina."
