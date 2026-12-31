#!/usr/bin/env bash
# Ensaio geral da produção, do zero, com https e depósito de cópias de mentira na própria máquina.
# Instala, entra na clínica, troca de versão com gente usando, recusa versão ruim, volta no tempo e perde a máquina.
# Uso: ensaio.sh <imagem do sistema> <imagem do banco>. Precisa das portas 80 e 443 livres em 127.0.0.1. Nunca rode num servidor de verdade.
set -euo pipefail
imagem=${1:?diga a imagem do sistema}; banco=${2:?diga a imagem do banco}
raiz=$(cd "$(dirname "$0")/.." && pwd)
[ -z "$(docker volume ls -q --filter name=silvea_)" ] || { echo "Já existe Silvea nesta máquina. Não ensaio por cima." >&2; exit 1; }
casa=$(mktemp -d); find "$raiz/entrega" -maxdepth 1 -type f ! -name .env -exec cp -t "$casa" {} +; cd "$casa"
export ENSAIO=1 SIM=1 VIGIA_DISCO=100
fim() {
  local r=$?
  [ $r = 0 ] || { docker compose ps -a; docker compose logs --tail 25 banco https balanceador silvea1 silvea2; } >&2 || true
  kill "${gente:-}" 2>/dev/null || true
  docker compose --profile volta down -v --remove-orphans >/dev/null 2>&1 || true
  docker volume ls -q --filter name=silvea_ | xargs -r docker volume rm -f >/dev/null || true
  docker image rm -f ensaio:um ensaio:dois ensaio:ruim >/dev/null 2>&1 || true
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
docker tag "$imagem" ensaio:dois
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
kill $gente; wait $gente 2>/dev/null || true
ok "ninguém ficou sem resposta em $(wc -l <gente.txt) pedidos" "$(grep -vc '^200$' <(sed '$d' gente.txt) || true)" 0
wait $vivo; ok "a tela ao vivo recebe por https" "$([ -s vivo.txt ] && echo sim)" sim

passo "Cópia de toda noite, prova e vigia"
./copia-continua.sh diff
./restaura.sh prova
ok "a vigia diz que está tudo certo" "$(./vigia.sh)" "Tudo certo."
ok "o painel fica sabendo de tudo" "$(no_banco -c "select string_agg(nome || case when certo then '' else ' falhou' end, ', ' order by nome) from plataforma_marcas")" "copia, prova, troca, vigia"
# O sinal sai uma vez por minuto: espera o primeiro de cada servidor depois da troca, e olha só o último de cada um.
quais() { no_banco -c "select string_agg(servidor || ' ' || versao, ', ' order by servidor) from (select distinct on (servidor) servidor, versao from plataforma_pulsos order by servidor, minuto desc) x"; }
for _ in $(seq 26); do [ "$(quais)" != "silvea1 um, silvea2 um" ] || break; sleep 5; done
ok "cada servidor diz quem é e que versão roda" "$(quais)" "silvea1 um, silvea2 um"
docker compose stop -t 1 silvea2 >/dev/null 2>&1
ok "a vigia percebe um servidor parado" "$(./vigia.sh 2>&1 || true)" "silvea2 está fora do ar"
docker compose up -d --wait >/dev/null 2>&1

passo "Alguém estraga um dado: voltar ao minuto de antes"
sleep 2; antes=$(no_banco -c "select now()"); sleep 2
no_banco -c "update clinicas set nome = 'ESTRAGO' where slug = 'lumiar'"
./restaura.sh valer "$antes"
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
