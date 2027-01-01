#!/usr/bin/env bash
# Ensaio das duas máquinas, do zero, aqui dentro: dois sistemas inteiros, cada um com sua rede e seu endereço, e um depósito.
# Mata a principal com gente gravando, assume, conta linha por linha o que se perdeu, traz a antiga de volta e desfaz tudo
# numa troca combinada. Uso: ensaio-reserva.sh <imagem do sistema> <imagem do banco>. Nunca rode num servidor de verdade.
set -euo pipefail
imagem=${1:?diga a imagem do sistema}; banco=${2:?diga a imagem do banco}
raiz=$(cd "$(dirname "$0")/.." && pwd)
[ -z "$(docker volume ls -q --filter name=silvea)" ] || { echo "Já existe Silvea nesta máquina. Não ensaio por cima." >&2; exit 1; }
casa=$(mktemp -d); A=$casa/a; B=$casa/b; mkdir "$A" "$B"
ea=192.0.2.1; eb=192.0.2.2; d=ensaio.test; l=lumiar.$d
export ENSAIO=1 SIM=1 VIGIA_DISCO=100 VIGIA_LIVRE_MB=0 VIGIA_RELOGIO=0 VIGIA_CERTIFICADO=0 PROVA_FOLGA_MB=0 PACOTE_CODIGO=ensaio COMPOSE_PROGRESS=quiet
fim() {
  local r=$? m
  kill "${ouve:-}" 2>/dev/null || true; touch "$casa/chega"; wait 2>/dev/null || true
  [ $r = 0 ] || { iptables -w -t nat -S; nft list table ip ensaio_saida; echo '== quem usa 80 e 443'; ss -tuanp '( sport = :80 or sport = :443 )'; } >&2 || true
  for m in "$A" "$B"; do
    cd "$m" || continue
    [ $r = 0 ] || { echo "== $m"; docker compose ps -a; docker compose logs --tail 25 banco silvea1; } >&2 || true
    docker compose --profile volta down -v --remove-orphans >/dev/null 2>&1 || true
  done
  docker rm -fv silvea-deposito >/dev/null 2>&1 || true
  docker volume ls -q --filter name=silvea | xargs -r docker volume rm -f >/dev/null || true
  docker image rm -f ensaio:um >/dev/null 2>&1 || true
  nft delete table ip ensaio_saida 2>/dev/null || true
  entre -D 2>/dev/null || true; ip link del ensaio-rua 2>/dev/null || true
  ip netns del ensaio-rua 2>/dev/null || true
  ip addr del $ea/32 dev lo 2>/dev/null || true; ip addr del $eb/32 dev lo 2>/dev/null || true
  iptables -w -D DOCKER-USER -p tcp -m conntrack --ctorigdstport 5433 -j SILVEA-REPLICA 2>/dev/null || true
  iptables -w -F SILVEA-REPLICA 2>/dev/null || true; iptables -w -X SILVEA-REPLICA 2>/dev/null || true
  rm -rf "$casa"; exit $r
}
trap fim EXIT
passo() { printf '\n== %s (%ss)\n' "$*" "$SECONDS"; }
ok() { if [ "$2" = "$3" ]; then echo "ok: $1"; else echo "FALHOU: $1 (esperava $3, veio $2)" >&2; exit 1; fi; }
tem() { if grep -q "$3" <<<"$2"; then echo "ok: $1"; else echo "FALHOU: $1 (esperava \"$3\", veio: $2)" >&2; exit 1; fi; }
# `em A comando`: roda dentro da pasta daquela máquina, com as funções dos roteiros à mão.
em() { local m=$1; shift; ( cd "$m"; export VIGIA_CURL="--cacert $m/ca.crt"; . ./comum.sh; . ./replica.sh; "$@" ); }
sql() { local m=$1; shift; em "$m" no_banco -c "$*"; }

ip addr add $ea/32 dev lo; ip addr add $eb/32 dev lo
# Quem sai de uma máquina chega na outra com o endereço dela, como na rua.
# Corrente própria, que roda antes da do Docker: ele põe a dele no topo sempre que refaz uma rede.
sai() {
  nft add table ip ensaio_saida; nft add chain ip ensaio_saida rua '{ type nat hook postrouting priority 90; }'
  nft add rule ip ensaio_saida rua ip saddr "$1" ip daddr "$2" snat to "$3"
}
# As duas se alcançam, e as duas alcançam o depósito, que mora na rede padrão do Docker. Entre redes ele barra.
entre() {
  iptables -w "$1" DOCKER-USER -s 10.77.0.0/24 -d 10.78.0.0/24 -j ACCEPT; iptables -w "$1" DOCKER-USER -s 10.78.0.0/24 -d 10.77.0.0/24 -j ACCEPT
  local r; for r in 10.77.0.0/24 10.78.0.0/24; do
    iptables -w "$1" DOCKER-USER -s $r -o docker0 -j ACCEPT; iptables -w "$1" DOCKER-USER -d $r -i docker0 -j ACCEPT
  done
}
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=deposito -addext "subjectAltName=DNS:deposito.$d" -keyout "$casa/chave.pem" -out "$casa/raiz.pem" 2>/dev/null
chmod 755 "$casa"; chmod 644 "$casa"/*.pem
docker tag "$imagem" ensaio:um
docker run -d --name silvea-deposito -p 192.0.2.1:9443:443 -v "$casa:/c:ro" -v silvea_deposito:/guardado -e ROOT_ACCESS_KEY=ensaio -e ROOT_SECRET_KEY=ensaioensaio \
  ghcr.io/versity/versitygw:latest --port :443 --cert /c/raiz.pem --key /c/chave.pem --region br posix /guardado >/dev/null
docker exec silvea-deposito mkdir -p /guardado/copias
for m in "$A" "$B"; do
  e=$ea; [ "$m" = "$A" ] || e=$eb
  find "$raiz/entrega" -maxdepth 1 -type f ! -name .env -exec cp -t "$m" {} +
  cat >"$m/docker-compose.ensaio.yml" <<F
services:
  banco: &raiz
    environment: { PGBACKREST_REPO1_STORAGE_CA_FILE: /raiz.pem, PGBACKREST_REPO1_STORAGE_PORT: "9443" }
    volumes: ["$casa/raiz.pem:/raiz.pem:ro"]
    extra_hosts: ["deposito.$d:$ea"]
  volta: *raiz
  # Cada uma no endereço dela e em 127.0.0.1. A máquina que roda o ensaio pode ter programa dela na 443 de outro endereço.
  https: { ports: !override ["127.0.0.1:80:80", "127.0.0.1:443:443", "$e:80:80", "$e:443:443"] }
F
done
# A segunda finge ser outra máquina: nomes, volumes e rede próprios.
sed -i 's/silvea_dados/silveab_dados/g; s/silvea_volta/silveab_volta/g; s/10\.77\.0\./10.78.0./g; s/^name: silvea$/name: silveab/' "$B"/*.sh "$B"/*.yml "$B/nginx.conf"
sed -i 's/${REPLICA_ESCUTA:-0.0.0.0}/'$eb/ "$B/docker-compose.reserva.yml"
cp "$A/.env.exemplo" "$A/.env"
# Quem espera a batida das duas, do lado de fora.
python3 - >/dev/null 2>&1 <<'F' &
import http.server
class Ouve(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        s.rfile.read(int(s.headers.get("content-length") or 0))
        s.send_response(200); s.send_header("content-length", "0"); s.end_headers()
    do_POST = do_GET
http.server.ThreadingHTTPServer(("127.0.0.1", 8219), Ouve).serve_forever()
F
ouve=$!
prepara_env() {
  poe AVISO_BATIDA http://127.0.0.1:8219/batida
  poe SILVEA_IMAGEM ensaio:um; poe SILVEA_IMAGEM_BANCO "$banco"; poe SILVEA_DOMINIO $d; poe AVISO_EMAIL ensaio@$d
  poe COPIA_ENDERECO deposito.$d; poe COPIA_REGIAO br; poe COPIA_BALDE copias; poe COPIA_USUARIO ensaio; poe COPIA_SEGREDO ensaioensaio
  poe SILVEA_CERTIFICADO local_certs; poe COMPOSE_FILE docker-compose.yml:docker-compose.producao.yml:docker-compose.ensaio.yml
  poe BANCO_MEMORIA 256MB; poe BANCO_CACHE 512MB; poe REPLICA_ESCUTA $ea; poe REPLICA_GUARDA 64MB
}
em "$A" prepara_env

passo "Uma máquina no ar"
(cd "$A" && ./instala.sh) | tail -8
raiz_https() { docker compose cp https:/data/caddy/pki/authorities/local/root.crt ca.crt >/dev/null 2>&1; }
em "$A" raiz_https
em "$A" no_banco <"$raiz/banco/exemplo.sql" >/dev/null
SENHA=$(sed -n '1s/.*senha `\([^`]*\)`.*/\1/p' "$raiz/banco/exemplo.sql")
entra() { curl -s -m 15 --noproxy '*' --cacert "$1/ca.crt" --resolve "$l:443:127.0.0.1" -o /dev/null -w '%{http_code}' https://$l/api/v1/entrar -c "$casa/bolo" \
  -H 'content-type: application/json' -H 'x-silvea: 1' --data "{\"email\":\"bia@lumiar.exemplo\",\"senha\":\"$SENHA\"}"; }
ok "a recepção entra" "$(entra "$A")" 204
sql "$A" "create table ensaio_linhas (n int primary key, conta text not null)"

passo "Nasce a reserva"
(cd "$A" && ./reserva.sh prepara $eb) | tail -8
# A porta é conferida com gente vindo de fora de verdade: outra rede, que entra pela mesma regra que a internet.
ip netns add ensaio-rua; ip link add ensaio-rua type veth peer name rua netns ensaio-rua
ip addr add 198.51.100.1/24 dev ensaio-rua; ip link set ensaio-rua up
ip -n ensaio-rua addr add 198.51.100.9/24 dev rua; ip -n ensaio-rua addr add 198.51.100.10/24 dev rua
ip -n ensaio-rua link set rua up; ip -n ensaio-rua route add default via 198.51.100.1
bate() { ip netns exec ensaio-rua timeout 4 python3 -c 'import socket,sys; socket.create_connection((sys.argv[1], 5433), 3, (sys.argv[2], 0))' $ea "$1" 2>/dev/null && echo abre || echo fecha; }
ok "a porta não abre para um estranho" "$(bate 198.51.100.10)" fecha
em "$A" poe REPLICA_OUTRA 198.51.100.9; (cd "$A" && ./porta.sh)
ok "abre só para o endereço combinado" "$(bate 198.51.100.9) $(bate 198.51.100.10)" "abre fecha"
em "$A" poe REPLICA_OUTRA $eb; (cd "$A" && ./porta.sh)
entre -I
cp "$A/.env" "$B/.env"; (cd "$B" && docker compose run --rm --no-deps -T --entrypoint true https </dev/null)
sai 10.77.0.0/24 10.78.0.0/24 $ea; sai 10.78.0.0/24 10.77.0.0/24 $eb
# O Docker até o 28 atende por um programa dele quem vem de outra rede da mesma máquina, e o endereço de origem se perde.
# Entre duas máquinas isso não existe: sem estas linhas, o pedido segue pela regra que a internet usa.
while r=$(iptables -w -t nat -S DOCKER | grep -m1 -E '^-A DOCKER -i br-[^ ]+ -j RETURN$'); do
  # shellcheck disable=SC2086
  iptables -w -t nat ${r/-A/-D}
done
cp "$A/reserva.pacote" "$B/"
tem "sem o código certo o pacote não abre" "$(cd "$B" && PACOTE_CODIGO=errado ./reserva.sh cria $ea 2>&1 || true)" "não abre o pacote"
(cd "$B" && ./reserva.sh cria $ea) | tail -8
tem "sem batida própria, a reserva não aprova" "$(cd "$B" && ./vigia.sh 2>&1 || true)" "Sem ninguém para avisar"
em "$B" poe AVISO_BATIDA http://127.0.0.1:8219/reserva
ok "a principal sabe que ela está em dia" "$(sql "$A" "set role silvea_plataforma; select ligada, atraso_s, atraso_bytes < 1048576 from estado_da_replica()" | tail -1)" "t|0|t"
ok "a ligação é cifrada" "$(sql "$A" "select version from pg_stat_ssl s join pg_stat_replication r using (pid)")" TLSv1.3
ok "a vigia das duas diz que está tudo certo" "$(cd "$A" && VIGIA_CURL="--cacert $A/ca.crt" ./vigia.sh) $(cd "$B" && ./vigia.sh)" "Tudo certo. Tudo certo."

passo "A reserva prova a cópia no lugar da principal"
em "$A" poe PROVA_NA_RESERVA sim; em "$B" poe PROVA_NA_RESERVA sim
ok "a principal não gasta o disco dela" "$(cd "$A" && ./restaura.sh prova)" "Quem prova a cópia é a reserva."
(cd "$B" && ./restaura.sh prova) | tail -2
sql "$A" "delete from plataforma_marcas where nome = 'prova'"; rm -f "$A/.prova-ouvida"
(cd "$A" && VIGIA_CURL="--cacert $A/ca.crt" ./vigia.sh)
ok "e a principal conta no painel o que ela achou" "$(sql "$A" "select certo from plataforma_marcas where nome = 'prova'")" t

# A foto de todas as tabelas, linha por linha, menos o que o próprio servidor escreve a cada minuto e ao desligar.
foto() { em "$1" no_banco <<'SQL'
select format('select %L, count(*), md5(coalesce(string_agg(md5(t::text), %L order by md5(t::text)), %L)) from %I t', relname, '', '', relname)
from pg_class where relnamespace = 'public'::regnamespace and relkind = 'r' and relpersistence = 'p' and relname not like 'plataforma%' and relname not in ('registros_de_acesso', 'acessos_juntos') and relname not like '\_%' order by relname \gexec
SQL
}
igual() { # espera a reserva repetir tudo e compara as duas
  local i a b; for ((i = 0; i < 20; i++)); do a=$(foto "$A"); b=$(foto "$B"); [ "$a" != "$b" ] || break; sleep 1; done
  ok "$1: $(wc -l <<<"$a") tabelas e $(awk -F'|' '{ n += $2 } END { print n }' <<<"$a") linhas iguais nas duas" "$(md5sum <<<"$a")" "$(md5sum <<<"$b")"
}
igual "a reserva é a principal"

passo "A rede entre as duas cai, e a principal segue viva"
tem "não assume com a principal respondendo" "$(cd "$B" && ./assume.sh 2>&1 || true)" "está viva: o banco dela responde"
corta() { # a reserva deixa de ver a principal, e o depósito continua à vista das duas
  local r; for r in "OUTPUT -p tcp -m conntrack --ctorigdst $ea --ctorigdstport 443" "DOCKER-USER -s 10.78.0.0/24 -d 10.77.0.0/24" "DOCKER-USER -s 10.77.0.0/24 -d 10.78.0.0/24"; do
    # shellcheck disable=SC2086
    if [ "$1" = sim ]; then iptables -w -I $r -j DROP; else iptables -w -D $r -j DROP; fi
  done
}
corta sim
tem "quem denuncia é o depósito" "$(cd "$B" && ./assume.sh 2>&1 || true)" "continua mandando cópia para o depósito"
corta nao
em "$B" espera_receber 60; ok "nada mudou, e ela volta a receber" "$(em "$B" papel)" reserva

passo "A principal morre com gente gravando"
grava() { seq "$1" 1000000 | sed "s/.*/insert into ensaio_linhas values (&, md5('&')) returning n;/" | docker exec -i silvea-banco-1 psql -qAtX -U silvea_dono silvea >"$casa/confirmadas" 2>/dev/null || true; }
grava 1 & gente=$!
sleep 4
# O pior caso: a ligação some um instante antes da máquina, e o que se confirma nesse instante não chega.
corta sim; sleep 1
sql "$A" "insert into auditoria (clinica_id, id, acao, alvo) select id, gen_random_uuid(), 'ensaio', 'so-na-antiga' from clinicas where slug = 'lumiar'"
sleep 1
docker ps -q --filter "name=^silvea-(banco|silvea1|silvea2|balanceador|https)-" | xargs docker kill >/dev/null; morreu=$SECONDS
corta nao
wait $gente || true
(cd "$B" && ./assume.sh) | tail -14
echo "Da queda ao ar: $((SECONDS - morreu))s, com a cópia nova já no depósito."
em "$B" raiz_https
ok "a recepção entra pela reserva" "$(entra "$B")" 204
confirmadas=$(grep -c . "$casa/confirmadas"); chegaram=$(sql "$B" "select count(*) from ensaio_linhas")
ok "o que chegou não tem buraco nem linha estragada" "$(sql "$B" "select coalesce(max(n), 0) = count(*) and bool_and(conta = md5(n::text)) from ensaio_linhas")" t
echo "Confirmadas na antiga: $confirmadas. Chegaram na reserva: $chegaram. Perdidas: $((confirmadas - chegaram))."
[ $((confirmadas - chegaram)) -gt 0 ] || { echo "FALHOU: o ensaio queria perder alguma coisa" >&2; exit 1; }

passo "A energia volta na antiga"
docker start silvea-banco-1 silvea-silvea1-1 silvea-silvea2-1 >/dev/null; sleep 6
tem "o banco dela se recusa a abrir" "$(docker logs --tail 5 silvea-banco-1 2>&1)" "a outra máquina já é a principal"
tem "a vigia dela apaga o resto" "$(cd "$A" && ./vigia.sh 2>&1 || true)" "esta máquina está parada"
ok "nada no ar na antiga" "$(docker ps -q --filter "name=^silvea-(banco|silvea1|silvea2|balanceador|https)-" | wc -l)" 0
(cd "$A" && ./volta.sh) | tee "$casa/volta"
n=$(sed -n 's/.*confirmou até \([0-9]*\) grav.*/\1/p' "$casa/volta")
# Uma linha do histórico e as da gente. O pulso e a limpeza do próprio banco podem somar umas poucas.
ok "a conta do que se perdeu bate" "$([ "$n" -gt $((confirmadas - chegaram)) ] && [ "$n" -le $((confirmadas - chegaram + 20)) ] && echo sim)" sim
ok "e diz qual ação do histórico foi" "$(cut -f2,4,5 "$A"/perdidas-*.tsv)" "$(printf 'lumiar\tensaio\tso-na-antiga')"
igual "a antiga virou reserva"
ok "a vigia das duas diz que está tudo certo" "$(cd "$B" && VIGIA_CURL="--cacert $B/ca.crt" ./vigia.sh) $(cd "$A" && ./vigia.sh)" "Tudo certo. Tudo certo."

passo "Troca combinada, de volta para a primeira"
(cd "$B" && ./reserva.sh passa && ./reserva.sh retoma) | tail -1
ok "desistir no meio volta ao ar" "$(entra "$B")" 204
antes=$(foto "$B"); parou=$SECONDS
(cd "$B" && ./reserva.sh passa); (cd "$A" && ./assume.sh) | tail -13
echo "Fora do ar na troca combinada: menos de $((SECONDS - parou))s, com a cópia nova já no depósito."
em "$A" raiz_https
ok "nada se perdeu" "$(md5sum <<<"$antes")" "$(foto "$A" | md5sum)"
ok "a recepção entra" "$(entra "$A")" 204
# A segunda ainda escreve um pouco de história própria e cai de mau jeito, sem confirmar gravação de ninguém.
# shellcheck disable=SC2016
em "$B" dentro 'gosu postgres pg_ctl -D "$PGDATA" -w -l /tmp/r -o "-clisten_addresses= -carchive_mode=off -cwal_log_hints=on -cshared_preload_libraries=pg_stat_statements" start >/dev/null
  psql -XqU silvea_dono silvea -c checkpoint -c "select pg_logical_emit_message(false, \$\$x\$\$, \$\$y\$\$)" -c checkpoint >/dev/null; kill -9 $(head -1 "$PGDATA/postmaster.pid")' || true
(cd "$B" && ./volta.sh 2>&1) | tee "$casa/volta"
tem "nada se perdeu desta vez" "$(cat "$casa/volta")" "Nada se perdeu"
tem "a segunda alinha sem copiar tudo" "$(grep -v "Copio inteiro" "$casa/volta")" "pg_rewind: Done"
igual "a segunda voltou a ser reserva"

passo "A reserva some por dias, e o disco da principal não enche"
(cd "$B" && docker compose stop banco >/dev/null 2>&1)
tem "a vigia avisa" "$(cd "$A" && VIGIA_CURL="--cacert $A/ca.crt" ./vigia.sh 2>&1 || true)" "a reserva não está recebendo"
sql "$A" "select count(pg_logical_emit_message(false, 'ensaio', repeat(md5(random()::text), 32768))) from generate_series(1, 250)" >/dev/null
sql "$A" "select pg_switch_wal()" >/dev/null; sql "$A" checkpoint
ok "passou do combinado, a principal solta" "$(sql "$A" "select ligada, (select wal_status from pg_replication_slots) from estado_da_replica()")" "f|lost"
(cd "$B" && docker compose up -d --no-deps --wait banco)
r=""; for i in 1 2 3 4 5 6 7 8; do r=$(cd "$B" && ./vigia.sh 2>&1) && break; sleep 5; done
ok "a reserva se refaz pela cópia contínua, sozinha" "$r" "Tudo certo."
igual "depois de dias fora"
passo "A principal volta no tempo, e a reserva precisa acompanhar"
antes=$(sql "$A" "select now()"); sleep 2
sql "$A" "update clinicas set nome = 'ESTRAGO' where slug = 'lumiar'"
(cd "$A" && ./restaura.sh valer "$antes") | tail -3
ok "o dado de antes voltou na principal" "$(sql "$A" "select count(*) from clinicas where nome = 'ESTRAGO'")" 0
(cd "$B" && ./volta.sh) | tail -2
igual "a reserva acompanhou"

passo "Ficar sem reserva"
(cd "$A" && ./reserva.sh desliga)
ok "a principal segue atendendo" "$(entra "$A")" 204
ok "e o painel sabe que não há reserva" "$(sql "$A" "select count(*) from estado_da_replica()") $(em "$A" papel)" "0 unica"
passo "Ensaio da reserva inteiro certo"
