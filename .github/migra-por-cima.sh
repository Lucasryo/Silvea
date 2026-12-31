#!/usr/bin/env bash
# Monta o banco com as migrações de antes desta mudança, enche com os exemplos de antes (o dia e os dois meses de
# passado) e sobe as novas por cima. É o que vai acontecer no servidor de verdade: a migração chega com dado lá.
# Uso: ANTES=<commit> DATABASE_URL=... SILVEA_BANCO=... migra-por-cima.sh
set -euo pipefail
cd "$(dirname "$0")/.."
silvea=${SILVEA_PROGRAMA:-servidor/target/release/silvea}

# Sem o commit de antes não há prova, e passar calado parece prova.
if ! git cat-file -e "${ANTES:-nada}^{commit}" 2>/dev/null; then
  echo "::error::O commit de antes (${ANTES:-nenhum}) não existe aqui. Traga o histórico inteiro ou diga outro em ANTES."
  exit 1
fi
# A main pode ter andado depois que o ramo saiu: o antes deste ramo é de onde ele saiu.
ANTES=$(git merge-base "$ANTES" HEAD)

# O primeiro envio do produto para a main vem por cima do protótipo, que não tinha banco.
if [ -z "$(git ls-tree "$ANTES" -- banco/migracoes)" ]; then
  echo "::notice::O commit de antes não tinha banco. Não há o que subir por cima."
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
trap 'rm -rf "$pasta"' EXIT
git archive "$ANTES" banco | tar x -C "$pasta"

roda() { psql "$SILVEA_BANCO" -q -v ON_ERROR_STOP=1 -f "$1" >/dev/null; }
linhas() {
  psql "$SILVEA_BANCO" -At -F ' ' -v ON_ERROR_STOP=1 -c "select tablename, (xpath('/row/n/text()',
    query_to_xml(format('select count(*) as n from %I', tablename), false, true, '')))[1]::text::bigint
    from pg_tables where schemaname = 'public' and tablename <> '_sqlx_migrations' order by tablename collate \"C\""
}

psql "$DATABASE_URL" -c "create database ${SILVEA_BANCO##*/}"
SILVEA_MIGRACOES="$pasta/banco/migracoes" "$silvea" migrar
roda "$pasta/banco/exemplo.sql"
[ ! -f "$pasta/banco/exemplo-historia.sql" ] || roda "$pasta/banco/exemplo-historia.sql"
linhas > "$pasta/antes"

SILVEA_MIGRACOES=banco/migracoes "$silvea" migrar
linhas > "$pasta/depois"

# Migração que tira linha de propósito diz de qual tabela, numa linha dela: `-- tira linhas de <tabela>`.
novas=$(git diff --name-only --diff-filter=A "$ANTES" HEAD -- banco/migracoes)
sumiu=nao
while read -r tabela eram; do
  sao=$(awk -v t="$tabela" '$1 == t { print $2 }' "$pasta/depois")
  [ "${sao:-0}" -lt "$eram" ] || continue
  # shellcheck disable=SC2086
  [ -n "$novas" ] && grep -qx -- "-- tira linhas de $tabela" $novas && continue
  echo "::error::A migração nova tirou linhas de $tabela: eram $eram, ficaram ${sao:-nenhuma, a tabela saiu}."
  sumiu=sim
done < "$pasta/antes"
[ "$sumiu" = nao ] || exit 1

# Os exemplos de agora também entram por cima dos de antes, como em quem já desenvolve com o banco cheio.
roda banco/exemplo.sql
roda banco/exemplo-historia.sql
echo "As migrações novas subiram por cima do banco de $ANTES, com $(awk '{ n += $2 } END { print n }' "$pasta/antes") linhas dentro."
