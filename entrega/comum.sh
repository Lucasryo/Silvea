# shellcheck shell=bash
# O que os scripts daqui têm em comum. Não roda sozinho.
aqui=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
cd "$aqui" || exit 1
diz() { printf '%s\n' "$@"; }
para() { printf 'Parei: %s\n' "$*" >&2; exit 1; }
[ -f .env ] || [ "${SEM_ENV:-}" = 1 ] || para "falta o .env. Comece por ./instala.sh"

# Lê e troca uma linha do .env sem executar o que está escrito nele.
pega() { sed -n "s/^$1=//p" .env | tail -1; }
poe() {
  local t; t=$(mktemp ./.env.XXXXXX)
  CHAVE=$1 VALOR=$2 awk 'BEGIN { k = ENVIRON["CHAVE"]; v = ENVIRON["VALOR"] }
    index($0, k "=") == 1 { if (!foi) print k "=" v; foi = 1; next } { print } END { if (!foi) print k "=" v }' .env >"$t"
  chmod 600 "$t"; mv "$t" .env
}
no_banco() { docker compose exec -T banco psql -qAtX -v ON_ERROR_STOP=1 -U silvea_dono -d silvea "$@"; }
# Anota no banco o que aconteceu aqui, para o painel mostrar. Nunca derruba quem chamou.
#   marca <copia|prova|vigia|troca> <true|false> [detalhe] [numero]
marca() {
  local detalhe=${3:-}
  no_banco -v nome="$1" -v certo="$2" -v detalhe="${detalhe:0:900}" -v numero="${4:-}" >/dev/null 2>&1 <<'SQL' || true
insert into plataforma_marcas (nome, quando, certo, detalhe, numero)
values (:'nome', now(), :'certo', nullif(:'detalhe', ''), nullif(:'numero', '')::int)
on conflict (nome) do update set quando = excluded.quando, certo = excluded.certo, detalhe = excluded.detalhe, numero = excluded.numero;
SQL
}
guarda() { docker compose exec -T -u postgres banco pgbackrest --stanza=silvea "$@"; }

# Um de cada vez: a cópia da noite não pode encontrar uma troca de versão no meio.
tranca() {
  exec 9>"$aqui/.trava"
  flock -w "${1:-0}" 9 || para "outro script da Silvea está rodando agora. Espere ele terminar."
}
