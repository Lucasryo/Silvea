#!/usr/bin/env bash
# Volta a cópia que está fora da máquina.
#   restaura.sh prova                          prova que volta, num banco à parte. Não encosta no que está no ar.
#                                              Com PROVA_NA_RESERVA=sim no .env das duas, quem prova é a reserva.
#   restaura.sh valer                          volta tudo o que foi guardado, até o último minuto.
#   restaura.sh valer '2026-12-22 10:15:00-03' volta ao minuto escolhido. O que veio depois sai do ar.
# Valer sempre prova antes, pede confirmação e não apaga o banco atual: ele fica no volume antigo.
set -euo pipefail
. "$(dirname "$0")/comum.sh"
modo=${1:-}; quando=${2:-}
case $modo in prova | valer) ;; *) para "diga prova ou valer. Veja o começo deste arquivo." ;; esac
alvo=()
[ -z "$quando" ] || alvo=(--type=time "--target=$quando" --target-action=promote)
eu=$(papel); fora=$(pega PROVA_NA_RESERVA)
if [ "$modo" = prova ] && [ "$fora" = sim ] && [ "$eu" = principal ]; then diz "Quem prova a cópia é a reserva."; exit 0; fi
if [ "$modo" = prova ] && [ "$eu" = reserva ]; then . ./replica.sh; else na_principal; fi
tranca 3600
# Na reserva o banco só lê: quem fica sabendo é a principal.
conta_a_prova() { if [ "$eu" = reserva ]; then conta_para_a_principal "$@"; else marca prova "$@"; fi; }

# Espera o banco terminar de repor tudo e abrir para escrita.
espera() {
  local servico=$1 i
  for ((i = 0; i < 7200; i++)); do
    [ "$(docker compose exec -T "$servico" psql -qAtX -U silvea_dono -d silvea -c 'select pg_is_in_recovery()' 2>/dev/null)" != f ] || return 0
    [ -n "$(docker compose ps -q --status running "$servico")" ] || { docker compose logs --tail 20 "$servico" >&2; return 1; }
    sleep 1
  done
  return 1
}

no_ar=$(docker compose ps -q --status running banco)
ultimo=""
if [ -n "$no_ar" ] && [ "$eu" = reserva ]; then
  # O que chegou aqui pela ligação pode ainda não ter chegado ao depósito: cobra o que já teve tempo.
  ultimo=$(no_banco -c "select max(quando) from auditoria where quando < now() - interval '10 minutes'")
elif [ -n "$no_ar" ]; then
  # O último registro que existe agora precisa estar na cópia. `check` manda o que falta e espera chegar lá.
  ultimo=$(no_banco -c "select max(quando) from auditoria")
  guarda check
fi

# Enquanto a prova não chega ao fim, sair é ter falhado: o painel fica sabendo.
limpa() { docker compose rm -fsv volta >/dev/null 2>&1 || true; docker volume rm -f silvea_volta >/dev/null 2>&1 || true; }
trap 'limpa; conta_a_prova false "a cópia não voltou inteira"' EXIT
limpa
# A prova põe um banco inteiro ao lado do que está no ar. Encher o disco para provar a cópia pararia a clínica.
tamanho=$(docker compose run --rm --no-deps -T -u postgres --entrypoint pgbackrest volta --stanza=silvea --output=json info </dev/null 2>/dev/null |
  grep -o '"repository":{[^}]*},"size":[0-9]*' | tail -1 | grep -o '[0-9]*$' || true)
[ -n "$tamanho" ] || para "não consegui abrir o depósito de cópias"
# O banco, um quinto de folga, os 2 GB que ele usa para repor o que veio depois da cópia e mais 2 GB para quem está no ar.
precisa=$((tamanho / 1048576 * 12 / 10 + ${PROVA_FOLGA_MB:-4096})); sobra=$(livre_mb)
if [ "${sobra:-0}" -lt "$precisa" ]; then
  trap 'limpa' EXIT
  conta_a_prova false "sem espaço para provar: precisa de $precisa MB e sobram $sobra"
  bate "A cópia não foi provada: precisa de $precisa MB livres e sobram $sobra." || true
  para "a cópia não foi provada, e o disco ficou como estava: precisa de $precisa MB livres e sobram $sobra"
fi
diz "Trazendo a cópia para um banco à parte."
docker compose --profile volta run --rm --no-deps -T volta pgbackrest --stanza=silvea "${alvo[@]}" restore </dev/null
docker compose --profile volta up -d --no-deps volta
espera volta || para "a cópia não abriu"
docker compose exec -T volta psql -qX -v ON_ERROR_STOP=1 -U silvea_dono -d silvea <confere.sql
if [ -z "$quando" ] && [ -n "$ultimo" ]; then
  tem=$(docker compose exec -T volta psql -qAtX -U silvea_dono -d silvea -c "select max(quando) >= '$ultimo' from auditoria")
  [ "$tem" = t ] || para "a cópia voltou, mas sem o registro mais novo ($ultimo)"
fi
limpa
trap - EXIT
date +%s >.ultima-prova
conta_a_prova true
diz "A cópia volta."
[ "$modo" = valer ] || exit 0

if [ "${SIM:-}" != 1 ]; then
  diz "" "Agora valendo: o sistema sai do ar, e a clínica volta a ${quando:-o último minuto guardado}."
  read -rp "Escreva VOLTAR para seguir: " r
  [ "$r" = VOLTAR ] || para "nada mudou"
fi
antigo=$(pega VOLUME_DADOS); antigo=${antigo:-silvea_dados}
novo="silvea_dados_$(date +%Y%m%d%H%M%S)"
docker compose stop https balanceador silvea1 silvea2 >/dev/null 2>&1 || true
# Ao parar, o banco manda para o depósito o que ainda não tinha ido.
docker compose stop -t 300 banco
volta_atras() { poe VOLUME_DADOS "$antigo"; para "não deu. O banco antigo está no volume $antigo: docker compose up -d volta tudo como estava"; }
poe VOLUME_DADOS "$novo"
docker compose run --rm --no-deps -T -u postgres banco pgbackrest --stanza=silvea "${alvo[@]}" restore </dev/null || volta_atras
docker compose up -d --no-deps banco || volta_atras
espera banco || volta_atras
no_banco <confere.sql || volta_atras
docker compose up -d --wait
guarda --type=full backup
date +%s >.ultima-copia
marca copia true full
marca prova true
diz "No ar com o banco da cópia. O anterior continua guardado no volume $antigo."
[ "$(papel)" != principal ] || diz "A reserva ficou com a história de antes. Rode ./volta.sh nela, para copiar de novo."
diz "Quando tiver certeza de que não precisa dele: docker volume rm $antigo"
