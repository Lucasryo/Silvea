#!/usr/bin/env bash
# Monta o banco com as migrações de antes desta mudança, põe os exemplos de antes e sobe as novas por cima.
# É o que vai acontecer no servidor de verdade. Uso: ANTES=<commit> SILVEA_BANCO=... migra-por-cima.sh
set -euo pipefail
cd "$(dirname "$0")/.."

if ! git cat-file -e "${ANTES:-nada}^{commit}" 2>/dev/null; then
  echo "::notice::Ramo novo, sem commit de antes para comparar."
  exit 0
fi

# banco/no-ar guarda o número da última migração que já foi para um servidor. Dali para trás, nada muda.
no_ar=$(cat banco/no-ar)
editou_fora_do_ar=nao
while read -r arquivo; do
  [ -n "$arquivo" ] || continue
  numero=$(basename "$arquivo" | cut -d_ -f1)
  if [ "$((10#$numero))" -le "$((10#$no_ar))" ]; then
    echo "::error file=$arquivo::Esta migração já está num servidor. Crie outra em vez de mudar esta."
    exit 1
  fi
  editou_fora_do_ar=sim
done < <(git diff --name-only --diff-filter=MDR "$ANTES" HEAD -- banco/migracoes)

if [ "$editou_fora_do_ar" = sim ]; then
  echo "::notice::Uma migração que ainda não foi para servidor nenhum foi reescrita. Não há banco de antes para subir."
  exit 0
fi

pasta=$(mktemp -d)
git archive "$ANTES" banco | tar x -C "$pasta"
psql "$DATABASE_URL" -c "create database ${SILVEA_BANCO##*/}"
SILVEA_MIGRACOES="$pasta/banco/migracoes" servidor/target/release/silvea migrar
psql "$SILVEA_BANCO" -q -v ON_ERROR_STOP=1 -f "$pasta/banco/exemplo.sql"
servidor/target/release/silvea migrar
echo "As migrações novas subiram por cima do banco de $ANTES."
