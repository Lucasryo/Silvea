#!/usr/bin/env bash
# Roda os testes como se hoje fosse outro dia: um Postgres descartável e o comando, os dois com o relógio no mesmo lugar.
# É assim que aparece a conta que só erra à noite, no dia 1º, no dia 31 ou em 29 de fevereiro, antes de o dia chegar.
#
#   ferramentas/ci/noutra-data.sh todas cargo nextest run --locked -p financeiro      todas as datas da lista
#   ferramentas/ci/noutra-data.sh '*-31 23:30' cargo test --locked -p financeiro      só esta
#   ferramentas/ci/noutra-data.sh '2027-03-04 12:00' cargo test --locked -p recibos   um dia escrito inteiro
#
# A hora é de Brasília, e `*` é a próxima vez que esse dia acontece. Precisa da libfaketime, do Postgres 16 e do gcc: o
# relógio do Postgres é o nosso, relogio.c, porque com a libfaketime os prazos dele não disparam.
# SEM_BANCO=sim não sobe o Postgres, para os testes das telas. PORTA_DO_RELOGIO troca a porta, 5599.
# Passa por todas as datas mesmo que uma falhe, diz quais falharam e sai com 1.
set -euo pipefail

# O dia, a hora e por que ele está aqui.
DATAS=(
  '*-01 10:00|dia 1º, de manhã'
  '*-15 12:00|dia 15, com o mês da assinatura no meio'
  '*-31 23:30|dia 31, tarde da noite: em Greenwich já é o mês seguinte'
  '*-* 23:10|hoje às 23h: em Greenwich já é amanhã'
  '12-31 23:40|a última noite do ano'
  '02-29 12:00|29 de fevereiro'
  '03-01 00:20|1º de março, logo depois da meia-noite'
  '03-04 12:00|4 de março'
)

[ $# -ge 2 ] || { sed -n '2,14s/^# \{0,1\}//p' "$0"; exit 2; }
quais=$1
shift
cd_de=$PWD
raiz=$(cd "$(dirname "$0")/../.." && pwd)
TZ_DAQUI=America/Sao_Paulo
falso=$(compgen -G '/usr/lib/*/faketime/libfaketimeMT.so.1' | head -n 1) || { echo 'Falta a libfaketime: apt-get install faketime' >&2; exit 2; }

# A próxima vez que o dia acontece, com o ano. Sempre adiante: com o relógio para trás, uma espera às vezes não acorda.
proxima() {
  local dia=${1% *} hora=${1#* } n d
  if [[ $dia =~ ^[0-9]{4}- ]]; then echo "$1"; return; fi
  for ((n = 0; n < 3000; n++)); do
    d=$(TZ=$TZ_DAQUI date -d "$(TZ=$TZ_DAQUI date +%F) 12:00 $n days" +%F)
    # shellcheck disable=SC2053
    if [[ ${d:5} == $dia && "$d $hora" > "$(TZ=$TZ_DAQUI date '+%F %H:%M')" ]]; then echo "$d $hora"; return; fi
  done
  echo "nunca acontece: $1" >&2
  return 1
}

pasta=$(mktemp -d /dev/shm/silvea-relogio.XXXXXX)
banco=/usr/lib/postgresql/16/bin
porta=${PORTA_DO_RELOGIO:-5599}
# O Postgres não roda como root: na máquina do agente ele vai com o usuário dele.
como=()
[ "$(id -u)" != 0 ] || { como=(runuser -u postgres --); chown postgres "$pasta"; }
# Sem gravar no disco a cada passo, só a parada inteira guarda o molde: a de emergência perderia as últimas migrações.
para() { [ ! -f "$pasta/dados/postmaster.pid" ] || "${como[@]}" "$banco/pg_ctl" -D "$pasta/dados" -m "$1" -w stop >/dev/null 2>&1 || true; }
trap 'para immediate; rm -rf "$pasta"' EXIT

sobe() {
  para fast
  "${como[@]}" env "$@" "$banco/pg_ctl" -D "$pasta/dados" -w -l "$pasta/registro" -o "-p $porta -k $pasta -c max_connections=400" start >/dev/null ||
    { cat "$pasta/registro" >&2; exit 2; }
}

# Um banco que não cumpre prazo deixa vermelho, sem defeito, todo teste que espera um: melhor parar e dizer.
confere_o_relogio() {
  local certo prazo
  certo=$(psql "$DATABASE_URL" -Atc "select abs(extract(epoch from now() - timestamp '$1' at time zone '$TZ_DAQUI')) < 120")
  prazo=$(psql "$DATABASE_URL" -v VERBOSITY=sqlstate -Atc "set statement_timeout = '200ms'" -c 'select pg_sleep(3)' 2>&1 || true)
  [ "$certo" = t ] || { echo "O relógio do banco não foi para $1." >&2; exit 2; }
  [[ $prazo == *57014* ]] || { echo 'Com este relógio, o prazo de comando do banco não dispara.' >&2; exit 2; }
}

if [ "${SEM_BANCO:-}" != sim ]; then
  "${como[@]}" "$banco/initdb" -D "$pasta/dados" -U silvea_admin -A trust -E UTF8 --locale=C.UTF-8 --no-sync >/dev/null
  cc -Wall -Werror -O2 -shared -fPIC -o "$pasta/relogio.so" "$raiz/ferramentas/ci/relogio.c"
  chmod 644 "$pasta/relogio.so"
  sobe TZ=UTC
  export DATABASE_URL=postgres://silvea_admin:dev@localhost:$porta/postgres
  DESCARTAVEL=sim "$raiz/ferramentas/ci/molde.sh"
fi

[ "$quais" = todas ] || DATAS=("$quais|pedida")
ruins=()
resumo=''
for linha in "${DATAS[@]}"; do
  quando=$(proxima "${linha%%|*}") por=${linha#*|}
  desvio=$(($(TZ=$TZ_DAQUI date -d "$quando" +%s) - $(date +%s)))
  # O relógio que só conta para a frente fica o de verdade: é dele que saem as esperas.
  relogio=(LD_PRELOAD="$falso" FAKETIME="$(printf '%+d' "$desvio")s" FAKETIME_DONT_FAKE_MONOTONIC=1)
  echo "::group::$quando, $por"
  if [ "${SEM_BANCO:-}" != sim ]; then
    sobe TZ=UTC LD_PRELOAD="$pasta/relogio.so" RELOGIO_ANDA="$desvio"
    confere_o_relogio "$quando"
    # O banco de um teste que caiu fica de pé, para se olhar. Aqui ninguém olha, e a próxima data começa limpa.
    psql "$DATABASE_URL" -Atc "select format('drop database %I;', datname) from pg_database where datname like '\_sqlx%'" |
      psql "$DATABASE_URL" -q -c 'drop schema if exists _sqlx_test cascade' -f - >/dev/null 2>&1 || true
  fi
  cd "$cd_de"
  if env "${relogio[@]}" "$@"; then como_foi=passou; else como_foi=caiu; ruins+=("$quando"); fi
  echo '::endgroup::'
  echo "$quando, $por: $como_foi"
  resumo+="| $quando | $por | $como_foi |"$'\n'
done
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then printf '| Data | Por quê | Testes |\n|---|---|---|\n%s' "$resumo" >>"$GITHUB_STEP_SUMMARY"; fi
if [ ${#ruins[@]} -gt 0 ]; then
  echo "::error::Estes testes, ou o produto, erram em: ${ruins[*]}. Refaça com: ferramentas/ci/noutra-data.sh '${ruins[0]}' <comando>"
  exit 1
fi
