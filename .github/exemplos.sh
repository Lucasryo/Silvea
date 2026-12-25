#!/usr/bin/env bash
# Põe no banco todas as clínicas de exemplo, uma por profissão, com o dia parado no meio da manhã.
# O exemplo é das 10h. A máquina roda a qualquer hora: aqui as clínicas moram no fuso em que agora são dez e pouco.
# Uso: .github/exemplos.sh endereço-do-banco. O servidor já migrou esse banco.
set -euo pipefail
banco=${1:?diga o banco}
cd "$(dirname "$0")/../banco"
h=$((10 - 10#$(date -u +%H)))
[ "$h" -ge -12 ] || h=$((h + 24))
# Nestes nomes o sinal é ao contrário: Etc/GMT+9 está nove horas atrás.
fuso="Etc/GMT$(printf '%+d' $((-h)))"
for f in exemplo exemplo-historia exemplo-areas exemplo-para-casa exemplo-nutricao-fora exemplo-veterinaria-funda exemplo-contas exemplo-dinheiro; do
  sed "s#America/Sao_Paulo#$fuso#g" "$f.sql" | psql "$banco" -q -v ON_ERROR_STOP=1 -f - >/dev/null
done
psql "$banco" -q -v ON_ERROR_STOP=1 -c "update clinicas set fuso = '$fuso'"
[ -z "${GITHUB_ENV:-}" ] || echo "FUSO=$fuso" >>"$GITHUB_ENV"
echo "Exemplos no fuso $fuso, onde agora são $(TZ=$fuso date +%H:%M)."
