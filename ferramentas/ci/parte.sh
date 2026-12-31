#!/usr/bin/env bash
# Diz ao cargo quais crates cada máquina da CI compila e testa. Cada uma compila só o seu e o que ele usa.
# A última leva todo o resto: crate novo entra nela sozinho, e nenhum fica sem teste.
# As listas somam perto do mesmo tempo de compilar e rodar. Se uma máquina passar muito das outras, mude um crate de lugar.
# Uso: cargo nextest run $(ferramentas/ci/parte.sh 1)
set -euo pipefail
listas=(
  "assinatura clinico documentos ia nutricao recibos relatorios veterinaria"
  "agenda apoio financeiro ligacoes planilha video"
  "comercial identidade nucleo operacao papel plataforma"
)
n=${1:?diga a parte}
if [ "$n" -le "${#listas[@]}" ]; then
  printf -- '-p %s ' ${listas[n - 1]}
else
  [ "$n" -eq $((${#listas[@]} + 1)) ] || { echo "só há $((${#listas[@]} + 1)) partes" >&2; exit 1; }
  printf -- '--workspace '
  printf -- '--exclude %s ' ${listas[*]}
fi
