#!/usr/bin/env bash
# A reserva vira a principal. Rode na reserva: sudo ./assume.sh
#
# Nunca roda sozinho, de propósito. Daqui de dentro não dá para saber se a principal morreu ou se foi só a rede entre as
# duas que caiu. Se ela estiver viva e esta também abrir, as clínicas gravam metade em cada uma, e juntar prontuário
# partido em dois não tem conserto. Uma pessoa confere em um minuto; a máquina erraria calada.
#
# Três perguntas antes de abrir, e nenhuma tem atalho: a principal responde? ela ainda manda cópia para o depósito,
# que as duas enxergam por caminhos diferentes? a pessoa confirma que ela está parada?
set -euo pipefail
. "$(dirname "$0")/comum.sh"
. ./replica.sh
comeco=$SECONDS
[ "$(id -u)" = 0 ] || para "rode com sudo"
[ "$(papel)" = reserva ] || para "só a reserva assume, e esta máquina está como $(papel)"
tranca 600
[ "$(no_banco -c 'select pg_is_in_recovery()')" = t ] || para "o banco daqui não está como reserva. Veja docker compose ps"
outra=$(pega REPLICA_OUTRA); d=$(pega SILVEA_DOMINIO)

viva() {
  [ "$(quem_e_a_outra)" = muda ] || { echo "o banco dela responde"; return 0; }
  # Máquina que some sem se despedir deixa a ligação aberta deste lado por uns 30 segundos.
  local i; for ((i = 0; i < 45; i++)); do recebendo || break; sleep 1; done
  ! recebendo || { echo "o banco dela ainda manda gravação para cá"; return 0; }
  # Mesmo com o banco no chão, programa no ar é máquina que pode voltar a gravar.
  ! curl -ksS --noproxy '*' -m 5 -o /dev/null --resolve "painel.$d:443:$outra" "https://painel.$d/saude" 2>/dev/null || { echo "o https dela responde"; return 0; }
  return 1
}
recusa_se_viva() {
  local porque; ! porque=$(viva) || para "a principal ($outra) está viva: $porque." \
    "Se quer trocar mesmo assim, rode nela: sudo ./reserva.sh passa. Se não consegue entrar nela, desligue pelo painel do provedor."
}
no_deposito() { guarda --output=json info 2>/dev/null | grep -o '"max":"[0-9A-F]*"' | sort | tail -1; }

diz "1 de 4. Conferindo se a principal está mesmo parada."
recusa_se_viva
combinado=$(no_banco -c "select coalesce((select detalhe = 'passou a vez' from plataforma_marcas where nome = 'reserva'), false)")
ultima=$(no_banco -c "select to_char(pg_last_xact_replay_timestamp(), 'DD/MM/YYYY HH24:MI:SS')")
idade() { no_banco -c "select extract(epoch from clock_timestamp() - pg_last_xact_replay_timestamp())::int"; }
guardado=$(no_deposito); visto=$SECONDS
[ -n "$guardado" ] || para "não alcanço o depósito das cópias. Pode ser esta máquina que está isolada, e não a principal." \
  "Confira a rede daqui. Sem o depósito não tenho como saber se a principal segue viva."

if [ "$combinado" = t ]; then diz "Troca combinada: a principal parou por conta própria e entregou tudo."
else
  diz "A última gravação que chegou aqui foi às $ultima, há $(idade)s." \
    "O que a principal confirmou depois disso, e não chegou, não aparece ao assumir. O ./volta.sh, na antiga, diz exatamente o que foi."
  if [ "${SIM:-}" != 1 ]; then
    diz "" "Confira no painel do provedor que a máquina $outra está DESLIGADA, e não só fora do ar para você."
    read -rp "Escreva A ANTIGA ESTA PARADA para seguir: " r
    [ "$r" = "A ANTIGA ESTA PARADA" ] || para "nada mudou"
  fi
  # Viva, ela grava o pulso de cada minuto e manda para o depósito a cada minuto: em dois, um arquivo novo aparece lá.
  # Se a última gravação daqui já tem três minutos, isso já teria chegado. Antes disso, espera.
  [ "$(idade)" -ge 180 ] || diz "Olhando se ela ainda manda cópia para o depósito. Leva até dois minutos."
  while :; do
    [ "$(no_deposito)" = "$guardado" ] || para "a principal continua mandando cópia para o depósito: ela está viva, só não fala com esta máquina."
    [ "$(idade)" -lt 180 ] && [ $((SECONDS - visto)) -lt 130 ] || break
    sleep 5
  done
  recusa_se_viva
fi

diz "2 de 4. Abrindo o banco daqui para escrita."
anota_papel principal
[ "$(no_banco -c 'select pg_promote(true, 120)')" = t ] || { anota_papel reserva; para "o banco não abriu. Nada mudou. Veja docker compose logs banco"; }
no_banco <confere.sql >/dev/null
no_banco -c "delete from plataforma_marcas where nome = 'reserva'"

diz "3 de 4. Subindo o programa."
docker compose up -d --wait --wait-timeout 180
marca troca true "A reserva assumiu. Última gravação recebida: $ultima"
[ "${ENSAIO:-}" = 1 ] || ./instala.sh tarefas
eu=$(curl -4fsS -m 5 https://ifconfig.me 2>/dev/null || true)
diz "" "No ar em $((SECONDS - comeco))s. As clínicas chegam aqui quando o DNS mudar:" \
  "   $d      A   ${eu:-<número desta máquina>}" "   www.$d  A   ${eu:-<número desta máquina>}" "   *.$d    A   ${eu:-<número desta máquina>}" \
  "O certificado de cada endereço nasce no primeiro acesso, uns segundos." ""
diz "4 de 4. Conferindo a cópia contínua, que agora sai daqui."
no_banco -c checkpoint
guarda check
flock -u 9
./copia-continua.sh diff || para "o sistema está no ar, mas a cópia não saiu. Rode ./copia-continua.sh"
diz "" "Falta você:" "1. Mude o DNS. Quando ele virar: docker compose restart https" \
  "2. Não ligue a antiga sem olhar. Se ela ligar, o banco dela se recusa a abrir. Rode nela: sudo ./volta.sh" \
  "3. Até lá não há reserva: se esta cair, a volta é pela cópia."
