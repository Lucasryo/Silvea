# Entrega

Uma imagem leva o programa e as telas. O servidor nunca recebe o código, e a imagem não tem terminal nem compilador.

```
rua ── https (Caddy) ── balanceador (nginx) ── silvea1 e silvea2 ── Postgres 16 ── depósito fora da máquina
```

| Arquivo | Para que serve |
|---|---|
| `instala.sh` | Máquina nova até o ar, num comando. Pode rodar de novo |
| `painel.sh` | Cria quem entra em `painel.<domínio>`, ou troca a senha |
| `troca.sh` | Troca de versão sem parar, e volta sozinha se a nova não ficar de pé |
| `copia-continua.sh`, `restaura.sh` | A cópia de toda noite, a prova de que ela volta e a volta de verdade |
| `vigia.sh` | A cada 5 minutos confere tudo e avisa quando algo sai do lugar |
| `ensaio.sh` | Faz tudo isso do zero, com depósito de mentira. O GitHub roda a cada mudança (`ensaio.yml`) |
| `docker-compose.yml` | O sistema. Sozinho, serve para homologar |
| `docker-compose.producao.yml`, `Caddyfile`, `Dockerfile.banco`, `pgbackrest.conf` | O que a produção soma: https e cópia contínua |
| `nginx.conf` | Divide as pessoas entre os servidores, mantém as telas ao vivo abertas e segura quem chuta senha |
| `papeis.sh`, `confere.sql` | O papel sem poder com que o servidor entra no banco, e o que uma cópia precisa trazer |
| `copia.sh`, `testa-copia.sh` | Cópia avulsa num arquivo só, para levar a outro lugar |

## De onde vem a imagem
Cada commit na `main` com o CI verde publica `ghcr.io/lucasryo/silvea:<commit>` e `silvea-banco:<commit>` (`.github/workflows/entrega.yml`). A etiqueta `main` aponta para a última. Em servidor de verdade use sempre o commit.

## Pôr no ar
**Antes, tenha em mãos:**
1. Um servidor Ubuntu 24.04 com 4 núcleos, 8 GB de memória e 100 GB de disco SSD, no Brasil. A medida que sustenta esta conta está em `docs/CARGA.md`.
2. Um domínio, com três linhas de DNS do tipo A para o número do servidor: o domínio, `www` e `*`. O `*` serve a toda clínica nova sem mexer de novo. Não crie linha AAAA (IPv6).
3. Um depósito de arquivos no padrão S3, **em outra empresa** que não a do servidor, com um balde fechado, uma chave só para ele e o histórico de versões do balde ligado.
4. Se o pacote no GitHub estiver fechado, uma chave de leitura para `docker login ghcr.io`.

**No servidor:**
```
sudo mkdir -p /opt/silvea && cd /opt/silvea
curl -fsSL https://github.com/Lucasryo/Silvea/archive/refs/heads/main.tar.gz | sudo tar xz --strip-components=2 --wildcards '*/entrega/*'
sudo ./instala.sh
```
Ele pergunta o que falta e faz o resto: fecha as portas que não são https nem ssh, liga as correções automáticas do sistema, sobe tudo, guarda a primeira cópia fora da máquina e agenda as próximas. No fim diz o que falta você fazer. **Guarde o `.env` num cofre de senhas, fora do servidor: sem ele a cópia não abre.**

**Https.** O Caddy tira o certificado de cada clínica no primeiro acesso e renova sozinho. Antes de pedir, pergunta ao servidor (`/atende`) se a clínica existe, então endereço inventado não vira certificado. O emissor aceita umas 50 clínicas novas por semana no mesmo domínio. Todo certificado fica numa lista pública na internet, então o endereço da clínica não é segredo. O domínio sozinho abre a página pública.

**Aviso de queda.** Ponha em `AVISO_BATIDA` um endereço que espera uma batida a cada 5 minutos e avisa por e-mail ou celular quando ela falta (healthchecks.io ou parecido, tolerância de 10 minutos). Fica do lado de fora: avisa mesmo se a máquina inteira cair. O texto nunca leva nome de clínica nem de paciente.

**Só para olhar na sua máquina,** sem https e com as clínicas fictícias, nunca num banco de verdade:
```
cp .env.exemplo .env      # preencha as duas senhas e o cofre
docker compose up -d
docker compose exec -T banco psql -U silvea_dono silvea < ../banco/exemplo.sql
```
Abra `http://lumiar.localhost:8080`.

## Quem cuida das clínicas
`https://painel.seudominio` é o painel da Silvea: clínicas, recursos, cobrança, saúde do sistema, erros, registros, alertas, auditoria e equipe. Em Sistema aparecem os dois servidores, a última cópia, a última prova de que ela volta e o que a vigia achou: os roteiros daqui anotam isso no banco sozinhos. Clínica não pode ter esse endereço. A primeira pessoa nasce por aqui. A senha, de 14 letras ou mais, é digitada e não fica no histórico do terminal:
```
sudo ./painel.sh voce@seudominio 'Seu Nome'
```
Rodar de novo com o mesmo e-mail troca a senha, fecha as sessões dela e zera o segundo fator: é o caminho de quem perdeu o celular e os códigos de reserva. Quem entra aqui alcança todas as clínicas, menos os dados de paciente. O segundo fator é obrigatório: na primeira entrada a tela pede para ligar. Vale também liberar `painel` no nginx só para os endereços de rede da equipe.

**Depois de entrar.** Em Alertas, Para onde avisa, ligue um canal do Slack ou do Discord e mande um teste: sem ele o alerta só aparece com o painel aberto. Em Equipe, ponha uma segunda pessoa como dono. Em Acessos, veja o que ainda falta fechar. `https://painel.seudominio/situacao` é pública e não pede senha: é o endereço para dar às clínicas.

**Grafana ou Prometheus.** Crie uma chave em Chaves e aponte para `https://painel.seudominio/api/v1/plataforma/leitura/metricas`, com `Authorization: Bearer`. A chave só lê e tem prazo.

**Cofre.** `SILVEA_COFRE` fecha os segredos do segundo fator e fica fora do banco. Gere com `openssl rand -hex 32` e guarde uma cópia longe do servidor e longe da cópia do banco. Sem ela ninguém entra na plataforma, e quem ligou o segundo fator na clínica precisa ligar de novo. Para trocar, ponha a nova na frente e a antiga depois, com vírgula: a nova fecha, e as duas abrem.

Em banco que já existia antes desta versão, a migração 0048 liga sozinha o papel do painel (`silvea_plataforma`) ao do servidor. Se `migrar` avisar que não pôde, rode com o dono: `grant silvea_plataforma to silvea_servidor;`.

## Trocar de versão sem parar
```
sudo ./troca.sh <commit>
sudo ./troca.sh volta        # a versão de antes
```
O banco vai primeiro, depois um servidor por vez. Quem está usando não percebe: as telas ao vivo caem num servidor e voltam no outro. Se a versão nova não ficar de pé em 90 segundos, a anterior volta sozinha.

**Voltar não desfaz a migração**: toda migração aceita a versão que estava no ar (`docs/CONSTRUCAO.md`), então o programa antigo trabalha com o banco novo. Se um dado foi estragado, aí sim é caso de cópia.

Se o commit mudou algo nesta pasta, baixe a pasta de novo com o comando do começo e rode `sudo ./instala.sh`. O `.env` fica como está.

**O Postgres** tem correção umas quatro vezes por ano. Troque de madrugada, porque para o sistema por alguns segundos: `docker compose pull banco https balanceador && docker compose up -d`.

Depois da primeira entrega de verdade, escreva em `banco/no-ar` o número da última migração que subiu. Dali para trás o CI barra qualquer edição.

## Cópia de segurança
Cada escrita do banco sai para o depósito em até um minuto, já cifrada (`COPIA_CHAVE`). Toda noite vai uma cópia, inteira no domingo. Dá para voltar a qualquer minuto das últimas cinco semanas.

| Aconteceu | O que fazer |
|---|---|
| Quer ter certeza de que volta | `sudo ./restaura.sh prova`. Roda sozinha todo domingo. Restaura num banco à parte e confere a separação por clínica, a trava do histórico e se o registro mais novo veio |
| Alguém estragou um dado | `sudo ./restaura.sh valer '2026-12-22 10:15:00-03'`. O sistema para, volta ao minuto escolhido, **para todas as clínicas**, e o banco de antes fica guardado |
| O servidor se perdeu | Máquina nova, a pasta de novo, o `.env` do cofre de senhas, `sudo ./instala.sh`. Ele prepara a máquina, percebe que o depósito tem cópia e para. Então `sudo ./restaura.sh valer` e `sudo ./instala.sh` outra vez |

Estrago de uma pessoa só raramente pede cópia: quase tudo se desfaz pela tela, em Histórico.

A cópia guarda também o que já foi apagado, por até cinco semanas. Conte isso no contrato com a clínica.

## O que olhar
- `sudo ./vigia.sh` diz numa linha se está tudo certo, ou o que não está. `systemctl list-timers 'silvea-*'` mostra as tarefas.
- `docker compose exec silvea1 /silvea pronto` responde se está atendendo. `/pronto` por dentro da rede mostra memória, vagas, fila de entrada e conexões. De fora ele não existe.
- Aviso `recusei pedidos por lotação` no registro: passou do que a máquina aguenta.
- O registro não leva nome, texto clínico nem endereço de busca. Mantenha assim ao mudar o `nginx.conf`.

## O que esta entrega não faz
É uma máquina só: se ela cair, a clínica para até ela voltar ou até a cópia subir em outra. Duas máquinas e banco repetido ao vivo fazem sentido quando houver clínica que não pode esperar uma hora, e o desenho já aceita (`docs/ARQUITETURA.md`).
