#!/usr/bin/env bash
# Ensaio geral da produção, do zero, com https e depósito de cópias de mentira na própria máquina.
# Instala, entra na clínica, troca de versão com gente usando, recusa versão ruim, perde o depósito, volta no tempo e perde
# a máquina.
# Uso: ensaio.sh <imagem do sistema> <imagem do banco>. Precisa das portas 80 e 443 livres em 127.0.0.1. Nunca rode num servidor de verdade.
set -euo pipefail
imagem=${1:?diga a imagem do sistema}; banco=${2:?diga a imagem do banco}
raiz=$(cd "$(dirname "$0")/.." && pwd)
[ -z "$(docker volume ls -q --filter name=silvea_)" ] || { echo "Já existe Silvea nesta máquina. Não ensaio por cima." >&2; exit 1; }
casa=$(mktemp -d); find "$raiz/entrega" -maxdepth 1 -type f ! -name .env -exec cp -t "$casa" {} +; cd "$casa"
# Aqui o disco e o relógio são os de quem ensaia, e o certificado de mentira vale doze horas.
export ENSAIO=1 SIM=1 VIGIA_DISCO=100 VIGIA_LIVRE_MB=0 VIGIA_RELOGIO=0 VIGIA_CERTIFICADO=0 PROVA_FOLGA_MB=0
fim() {
  local r=$?
  [ $r = 0 ] || { docker compose ps -a; docker compose logs --tail 25 banco https balanceador silvea1 silvea2; } >&2 || true
  kill "${gente:-}" "${ouve:-}" 2>/dev/null || true
  docker compose --profile volta down -v --remove-orphans >/dev/null 2>&1 || true
  docker volume ls -q --filter name=silvea_ | xargs -r docker volume rm -f >/dev/null || true
  docker image rm -f ensaio:um ensaio:dois ensaio:velha ensaio:ruim "${banco%:*}:outra" "${banco%:*}:estranha" >/dev/null 2>&1 || true
  rm -rf "$casa"; exit $r
}
trap fim EXIT
passo() { printf '\n== %s (%ss)\n' "$*" "$SECONDS"; }
ok() { if [ "$2" = "$3" ]; then echo "ok: $1"; else echo "FALHOU: $1 (esperava $3, veio $2)" >&2; exit 1; fi; }

d=ensaio.test
openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=deposito -addext "subjectAltName=DNS:deposito.$d" -keyout chave.pem -out raiz.pem 2>/dev/null
chmod 644 chave.pem
# A primeira versão tem uma peça que a segunda não tem, como em toda troca de verdade.
mkdir peca; echo 'de antes' >peca/velha.js
printf 'FROM %s\nCOPY velha.js /web/pecas/velha.js\n' "$imagem" | docker build -q --load -t ensaio:um -f - peca >/dev/null
# E a segunda tem uma migração que a primeira não conhece.
mkdir depois; cp "$raiz"/banco/migracoes/*.sql depois/; echo 'create table ensaio_de_depois (id int);' >depois/9999_de_depois.sql
printf 'FROM %s\nCOPY . /migracoes\nENV SILVEA_MIGRACOES=/migracoes\n' "$imagem" | docker build -q --load -t ensaio:dois -f - depois >/dev/null
# Uma que não serve no banco de agora: conhece uma mudança mais nova que a 9999, e não a 9999.
mkdir velha; cp "$raiz"/banco/migracoes/*.sql velha/; echo 'select 1;' >velha/99999_de_outra_historia.sql
printf 'FROM %s\nCOPY . /migracoes\nENV SILVEA_MIGRACOES=/migracoes\n' "$imagem" | docker build -q --load -t ensaio:velha -f - velha >/dev/null
# Uma versão que sobe e nunca diz que está pronta.
printf 'FROM %s\nHEALTHCHECK --interval=2s --retries=3 CMD ["/nao-existe"]\n' "$imagem" | docker build -q --load -t ensaio:ruim - >/dev/null
cat >docker-compose.ensaio.yml <<F
services:
  deposito:
    image: ghcr.io/versity/versitygw:latest
    command: [--port, ":443", --cert, /c/raiz.pem, --key, /c/chave.pem, --region, br, posix, /guardado]
    environment: { ROOT_ACCESS_KEY: ensaio, ROOT_SECRET_KEY: ensaioensaio }
    volumes: ["$casa:/c:ro", "deposito:/guardado"]
    networks: { default: { aliases: [deposito.$d] } }
  banco: &raiz
    environment: { PGBACKREST_REPO1_STORAGE_CA_FILE: /raiz.pem }
    volumes: ["$casa/raiz.pem:/raiz.pem:ro"]
  volta: *raiz
  # Só aqui dentro: a máquina que roda o ensaio pode ter programa dela na 443 de outro endereço.
  https: { ports: !override ["127.0.0.1:80:80", "127.0.0.1:443:443"] }
volumes: { deposito: { name: silvea_deposito } }
F
cp .env.exemplo .env
. ./comum.sh
poe SILVEA_IMAGEM ensaio:um; poe SILVEA_IMAGEM_BANCO "$banco"; poe SILVEA_DOMINIO $d; poe AVISO_EMAIL ensaio@$d
poe COPIA_ENDERECO deposito.$d; poe COPIA_REGIAO br; poe COPIA_BALDE copias; poe COPIA_USUARIO ensaio; poe COPIA_SEGREDO ensaioensaio
poe SILVEA_CERTIFICADO local_certs; poe COMPOSE_FILE docker-compose.yml:docker-compose.producao.yml:docker-compose.ensaio.yml
for c in SENHA_DONO SENHA_SERVIDOR SILVEA_COFRE COPIA_CHAVE; do poe $c "$(openssl rand -hex 32)"; done
# Quem espera a batida do lado de fora: uma linha por aviso que chega.
python3 - >batidas.txt 2>/dev/null <<'F' &
import http.server
class Ouve(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        t = s.rfile.read(int(s.headers.get("content-length") or 0)).decode()
        print(s.path, t.replace("\n", "; "), flush=True)
        s.send_response(200); s.send_header("content-length", "0"); s.end_headers()
    do_POST = do_GET
http.server.ThreadingHTTPServer(("127.0.0.1", 8219), Ouve).serve_forever()
F
ouve=$!; poe AVISO_BATIDA http://127.0.0.1:8219/batida
docker compose up -d deposito
docker compose exec -T deposito mkdir -p /guardado/copias

passo "Instalar"
./instala.sh
docker compose cp https:/data/caddy/pki/authorities/local/root.crt ca.crt >/dev/null
export VIGIA_CURL="--cacert $casa/ca.crt"
pede() { local h=$1; shift; curl -s -m 15 --noproxy '*' --cacert ca.crt --resolve "$h:443:127.0.0.1" --resolve "$h:80:127.0.0.1" "$@"; }
st() { local h=$1 u=$2; shift 2; pede "$h" -o /dev/null -w '%{http_code}' "$@" "$u" || true; }

passo "Https"
no_banco <"$raiz/banco/exemplo.sql" >/dev/null
l=lumiar.$d
ok "a clínica abre" "$(st $l https://$l/)" 200
ok "o painel abre" "$(st painel.$d https://painel.$d/plataforma/)" 200
ok "http vira https" "$(st $l http://$l/)" 308
ok "endereço inventado não ganha certificado" "$(st nada.$d https://nada.$d/)" 000
ok "o domínio abre o site" "$(st $d https://$d/)$(st $d https://$d/planos/)$(st $d https://$d/nao-existe)" 200200404
ok "o site diz o próprio endereço" "$(pede $d https://$d/ | grep -cF "rel=\"canonical\" href=\"https://$d/\"")" 1
ok "o mapa do site também" "$(pede $d https://$d/sitemap.xml | grep -cF "<loc>https://$d/</loc>")" 1
ok "a clínica fica fora da busca, e o site não" "$(pede $l -I https://$l/ | grep -ci '^x-robots-tag: noindex')$(pede $d -I https://$d/ | grep -ci '^x-robots-tag')" 10
ok "números de dentro não saem" "$(st $l https://$l/pronto)$(st $l "https://$l/atende?domain=$l")" 404404
ok "o navegador é obrigado a usar https" "$(pede $l -I https://$l/ | grep -ci strict-transport-security)" 1

entra() { st $l https://$l/api/v1/entrar -c bolo -H 'content-type: application/json' -H 'x-silvea: 1' --data "{\"email\":\"bia@lumiar.exemplo\",\"senha\":\"$SENHA\"}"; }
SENHA=$(sed -n '1s/.*senha `\([^`]*\)`.*/\1/p' "$raiz/banco/exemplo.sql")
ok "a recepção entra" "$(entra)" 204
printf 'senha-de-ensaio-1' | ./painel.sh dona@$d 'Dona do Ensaio' >/dev/null 2>&1
ok "o painel exige o segundo fator" "$(pede painel.$d https://painel.$d/api/v1/plataforma/entrar -H 'content-type: application/json' -H 'x-silvea: 1' \
  --data "{\"email\":\"dona@$d\",\"senha\":\"senha-de-ensaio-1\"}" | grep -o '"falta":"ligar"')" '"falta":"ligar"'
ok "a busca responde" "$(st $l "https://$l/api/v1/pacientes?busca=Nair" -b bolo)" 200
{ timeout 24 curl -sN --noproxy '*' --cacert ca.crt --resolve "$l:443:127.0.0.1" -b bolo https://$l/api/v1/ao-vivo >vivo.txt || true; } &
vivo=$!

# Quem adivinha link troca o endereço de rede que diz ter. Tem que contar como uma pessoa só.
seq 90 | xargs -P 20 -I{} curl -s -m 15 --noproxy '*' --cacert ca.crt --resolve "$l:443:127.0.0.1" -o /dev/null -w '%{http_code}\n' \
  -H 'X-Forwarded-For: 9.9.9.{}' -H 'X-Real-IP: 9.9.8.{}' "https://$l/api/v1/p/adivinho{}" >chutes.txt || true
ok "chute em série é segurado, mesmo fingindo ser outro" "$(grep -q '^429$' chutes.txt && echo sim)" sim

passo "Trocar de versão com gente usando"
( while :; do st $l https://$l/api/v1/eu -b bolo; echo; done >gente.txt ) & gente=$!
./troca.sh dois
ok "a versão mudou" "$(docker inspect -f '{{.Config.Image}}' "$(docker compose ps -q silvea1)" "$(docker compose ps -q silvea2)" | sort -u)" ensaio:dois
ok "quem não fechou a tela ainda recebe a peça da versão de antes" "$(st $l https://$l/pecas/velha.js)" 200
if ./troca.sh ruim 2>/dev/null; then ok "versão ruim é recusada" aceita recusada; fi
ok "a que estava continua" "$(docker inspect -f '{{.Config.Image}}' "$(docker compose ps -q silvea1)" "$(docker compose ps -q silvea2)" | sort -u)" ensaio:dois
./troca.sh volta
ok "o banco ficou com a migração que esta versão não conhece" "$(no_banco -c "select max(version) from _sqlx_migrations")" 9999
kill $gente; wait $gente 2>/dev/null || true
ok "ninguém ficou sem resposta em $(wc -l <gente.txt) pedidos" "$(grep -vc '^200$' <(sed '$d' gente.txt) || true)" 0
wait $vivo; ok "a tela ao vivo recebe por https" "$([ -s vivo.txt ] && echo sim)" sim

passo "A correção do Postgres chega pela imagem do banco"
docker tag "$banco" "${banco%:*}:outra"; docker tag ensaio:um "${banco%:*}:estranha"
if ./troca.sh banco estranha 2>/dev/null; then ok "imagem que não é do banco é recusada" aceita recusada; fi
ok "e o banco continua com a dele" "$(docker inspect -f '{{.Config.Image}}' "$(docker compose ps -q banco)")" "$banco"
./troca.sh banco outra
ok "o banco roda a imagem pedida" "$(docker inspect -f '{{.Config.Image}}' "$(docker compose ps -q banco)")" "${banco%:*}:outra"
ok "e a clínica entra" "$(entra)" 204
ok "nenhum servidor ficou ligado ao banco de antes" "$(docker compose ps --format '{{.Service}} {{.Health}}' silvea1 silvea2 | sort | xargs)" "silvea1 healthy silvea2 healthy"

passo "Cópia de toda noite, prova e vigia"
./copia-continua.sh diff
if PROVA_FOLGA_MB=99999999 ./restaura.sh prova 2>/dev/null; then ok "sem espaço, a prova não começa" começou recusou; fi
ok "e o disco fica como estava" "$(docker volume ls -q --filter name=silvea_volta)$(no_banco -c "select detalhe from plataforma_marcas where nome = 'prova' and not certo" | grep -c 'sem espaço')" 1
./restaura.sh prova
ok "a vigia diz que está tudo certo" "$(./vigia.sh)" "Tudo certo."
ok "e a batida chega lá fora" "$(tail -1 batidas.txt | tr -d ' ')" /batida
poe AVISO_BATIDA ""
ok "sem ninguém para avisar, ela não aprova" "$(./vigia.sh 2>&1 || true)" "Sem ninguém para avisar: rode ./instala.sh aviso"
poe AVISO_BATIDA http://127.0.0.1:1/batida
ok "a batida que não chega não passa por certa" "$(if ./vigia.sh 2>/dev/null; then echo passou; else echo "saiu com $?"; fi)" "saiu com 1"
ok "e o painel sabe qual é o problema" "$(no_banco -c "select detalhe from plataforma_marcas where nome = 'vigia' and not certo" | grep -c 'a batida não chegou')" 1
poe AVISO_BATIDA http://127.0.0.1:8219/batida; ./vigia.sh >/dev/null
ok "o painel fica sabendo de tudo" "$(no_banco -c "select string_agg(nome || case when certo then '' else ' falhou' end, ', ' order by nome) from plataforma_marcas")" "batida, copia, prova, troca, vigia"
# Limpeza, fechamento do dia, avisos: cada uma roda com o papel do painel, que não alcança tudo. Aqui é onde isso aparece.
ok "nenhuma tarefa de fundo falhou" "$(no_banco -c "select coalesce(string_agg(distinct nome, ', '), 'nenhuma') from plataforma_tarefas where not certo")" nenhuma
# O sinal sai uma vez por minuto: espera o primeiro de cada servidor depois da troca, e olha só o último de cada um.
quais() { no_banco -c "select string_agg(servidor || ' ' || versao, ', ' order by servidor) from (select distinct on (servidor) servidor, versao from plataforma_pulsos order by servidor, minuto desc) x"; }
for _ in $(seq 26); do [ "$(quais)" != "silvea1 um, silvea2 um" ] || break; sleep 5; done
ok "cada servidor diz quem é e que versão roda" "$(quais)" "silvea1 um, silvea2 um"
docker compose stop -t 1 silvea2 >/dev/null 2>&1
ok "a vigia percebe um servidor parado" "$(./vigia.sh 2>&1 | cut -d: -f1 || true)" "silvea2 está fora do ar"
docker compose up -d --wait >/dev/null 2>&1

passo "O depósito some, e depois recusa a chave"
fila() { no_banco -c "select count(*) from pg_ls_archive_statusdir() where name like '%.ready'"; }
desde=$(date +%s)
( while :; do st $l "https://$l/api/v1/pacientes?busca=Nair" -b bolo; echo; sleep .1; done >gente.txt ) & gente=$!
for como in some recusa; do
  if [ $como = some ]; then docker compose stop -t 1 deposito >/dev/null 2>&1
  else sed -i 's/ROOT_SECRET_KEY: ensaioensaio/ROOT_SECRET_KEY: outraoutraoutra/' docker-compose.ensaio.yml; docker compose up -d --no-deps deposito >/dev/null 2>&1; fi
  for _ in $(seq 9); do no_banco -c "select pg_switch_wal()" >/dev/null; sleep 10; done
  ok "a vigia avisa que a cópia não sai" "$(./vigia.sh 2>&1 | grep -o 'a cópia contínua não está saindo da máquina')" "a cópia contínua não está saindo da máquina"
  ok "e o aviso chega lá fora" "$(tail -1 batidas.txt | grep -c '^/batida/fail .*cópia contínua')" 1
done
sed -i 's/ROOT_SECRET_KEY: outraoutraoutra/ROOT_SECRET_KEY: ensaioensaio/' docker-compose.ensaio.yml; docker compose up -d --no-deps deposito >/dev/null 2>&1
for _ in $(seq 24); do [ "$(./vigia.sh 2>/dev/null)" != "Tudo certo." ] || break; sleep 5; done
ok "ele volta, a fila anda e a vigia se cala" "$(./vigia.sh 2>&1 || true) $(fila)" "Tudo certo. 0"
kill $gente; wait $gente 2>/dev/null || true
ok "o banco não caiu nenhuma vez" "$(docker compose logs banco --since "$desde" 2>&1 | grep -c 'all server processes terminated' || true)" 0
ok "ninguém ficou sem resposta em $(wc -l <gente.txt) pedidos" "$(grep -vc '^200$' <(sed '$d' gente.txt) || true)" 0

passo "O banco reinicia: a cópia continua saindo a cada minuto"
docker compose restart banco >/dev/null 2>&1; volta=$SECONDS
saiu() { no_banco -c "select last_archived_time > pg_postmaster_start_time() from pg_stat_archiver" 2>/dev/null || true; }
while [ "$(saiu)" != t ] && [ $((SECONDS - volta)) -lt 300 ]; do no_banco -c "select pg_logical_emit_message(true, 'ensaio', 'x')" >/dev/null 2>&1 || true; sleep 2; done
ok "o primeiro pedaço saiu em $((SECONDS - volta))s" "$([ $((SECONDS - volta)) -le 90 ] && echo sim)" sim

passo "Alguém estraga um dado: voltar ao minuto de antes"
sleep 2; antes=$(no_banco -c "select now()"); sleep 2
no_banco -c "update clinicas set nome = 'ESTRAGO' where slug = 'lumiar'"
# Com uma versão que não abre este banco, a recusa vem antes de parar qualquer coisa, e o sistema nem sente.
poe SILVEA_IMAGEM ensaio:velha; volume=$(pega VOLUME_DADOS); pecas=$(docker compose ps -q | sort)
if ./restaura.sh valer "$antes" 2>recusa.txt; then ok "versão que não serve no banco da cópia" aceita recusada; fi
ok "ela diz qual comando falta" "$(grep -c './troca.sh <commit>' recusa.txt)" 1
ok "nada parou, e o banco é o mesmo" "$(docker compose ps -q --status running | sort) $(pega VOLUME_DADOS)" "$pecas $volume"
ok "a recepção continua entrando" "$(entra)" 204
poe SILVEA_IMAGEM ensaio:um
./restaura.sh valer "$antes"
ok "a versão de antes aceitou o banco de depois, e disse isso" "$(docker compose logs migrar 2>&1 | grep 'versão mais nova' >/dev/null && echo sim)" sim
ok "o dado de antes voltou" "$(no_banco -c "select count(*) from clinicas where nome = 'ESTRAGO'")" 0
ok "a recepção entra de novo" "$(entra)" 204

passo "A máquina inteira se perde"
no_banco -c "update clinicas set nome = 'Lumiar do fim' where slug = 'lumiar'"
guarda check
docker compose rm -fsv https balanceador silvea1 silvea2 migrar banco >/dev/null 2>&1
docker volume ls -q --filter name=silvea_ | grep -v deposito | xargs docker volume rm >/dev/null
poe VOLUME_DADOS ""; rm -f .ultima-*
if ./instala.sh; then ok "não cria banco vazio por cima da cópia" criou recusou; fi
./restaura.sh valer
./instala.sh
docker compose cp https:/data/caddy/pki/authorities/local/root.crt ca.crt >/dev/null
ok "voltou até o último registro" "$(no_banco -c "select nome from clinicas where slug = 'lumiar'")" "Lumiar do fim"
ok "a recepção entra na máquina nova" "$(entra)" 204

passo "O que ficou escrito"
docker compose stop -t 1 balanceador >/dev/null 2>&1; st $l "https://$l/api/v1/pacientes?busca=Nair" -b bolo >/dev/null
ok "nenhum registro leva nome de paciente" "$(docker compose logs 2>&1 | grep -ci 'nair' || true)" 0
passo "Ensaio inteiro certo"
