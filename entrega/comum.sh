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
#   marca <copia|prova|vigia|troca|batida> <true|false> [detalhe] [numero]
marca() {
  # O banco da reserva só lê: quem conta dela é a principal.
  case $(papel) in reserva | parada) return 0 ;; esac
  local detalhe=${3:-}
  no_banco -v nome="$1" -v certo="$2" -v detalhe="${detalhe:0:900}" -v numero="${4:-}" >/dev/null 2>&1 <<'SQL' || true
insert into plataforma_marcas (nome, quando, certo, detalhe, numero)
values (:'nome', now(), :'certo', nullif(:'detalhe', ''), nullif(:'numero', '')::int)
on conflict (nome) do update set quando = excluded.quando, certo = excluded.certo, detalhe = excluded.detalhe, numero = excluded.numero;
SQL
}
# O que a máquina sabe de si e o banco não: o painel mostra quando o disco enche.
anota_medida() {
  case $(papel) in reserva | parada) return 0 ;; esac
  no_banco -c "insert into plataforma_maquina (nome, numero) values ('$1', $2) on conflict (nome) do update set numero = excluded.numero, quando = now()" >/dev/null 2>&1 || true
}
# O aviso que não depende do painel nem do banco. Sem texto é a batida de que está tudo bem; com texto, o que foi.
# Falso é que não há para onde, ou que não chegou.
bate() {
  local b r=0; b=$(pega AVISO_BATIDA); [ -n "$b" ] || return 1
  if [ -n "${1:-}" ]; then curl -fsS -m 10 --retry 3 --retry-all-errors -o /dev/null --data-raw "$1" "$b/fail" 2>/dev/null || r=1
  else curl -fsS -m 10 --retry 3 --retry-all-errors -o /dev/null "$b" 2>/dev/null || r=1; fi
  if [ $r = 0 ]; then marca batida true; else marca batida false "o endereço de AVISO_BATIDA não respondeu"; fi
  return $r
}
# Quanto sobra no disco do Docker, em MB.
livre_mb() { df -m --output=avail /var/lib/docker 2>/dev/null | tail -1 | tr -dc '0-9'; }
# Com duas máquinas, cada uma sabe quem é: principal, reserva ou parada. Sem par, `unica`.
papel() { cat replica/papel 2>/dev/null || echo unica; }
na_principal() {
  case $(papel) in unica | principal) ;; *) para "isto se faz na principal, e esta máquina está como $(papel). Veja ./reserva.sh estado" ;; esac
}
guarda() { docker compose exec -T -u postgres banco pgbackrest --stanza=silvea "$@"; }

# Um quarto da memória para o banco, e a conta de quanto o sistema guarda em volta dele.
mede_memoria() {
  local mb; mb=$(awk '/MemTotal/ { print int($2 / 1024) }' /proc/meminfo)
  [ "$mb" -ge 3500 ] || para "a máquina tem $mb MB de memória. O mínimo é 4 GB, e o certo é 8."
  [ "$mb" -ge 7500 ] || diz "Aviso: $mb MB de memória. Serve para começar, mas o certo é 8 GB."
  [ -n "$(pega BANCO_MEMORIA)" ] || { poe BANCO_MEMORIA "$((mb / 4))MB"; poe BANCO_CACHE "$((mb * 5 / 8))MB"; }
}

# Um de cada vez: a cópia da noite não pode encontrar uma troca de versão no meio.
tranca() {
  exec 9>"$aqui/.trava"
  flock -w "${1:-0}" 9 || para "outro script da Silvea está rodando agora. Espere ele terminar."
}
