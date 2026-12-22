# Entrega

Uma imagem leva o programa e as telas. O servidor nunca recebe o código, e a imagem não tem terminal nem compilador.

```
https ── balanceador (nginx) ── silvea1 e silvea2 ── Postgres 16
```

| Arquivo | Para que serve |
|---|---|
| `Dockerfile` | Monta as telas, o programa e a imagem final, que não roda como administrador |
| `docker-compose.yml` | Homologação: o desenho de produção numa máquina só |
| `nginx.conf` | Divide as pessoas entre os servidores, mantém as telas ao vivo abertas e segura quem chuta senha |
| `papeis.sh` | Cria o papel sem poder com que o servidor entra no banco |
| `copia.sh`, `testa-copia.sh` | Cópia de segurança e a prova de que ela volta |

## De onde vem a imagem
Cada commit na `main` com o CI verde publica `ghcr.io/lucasryo/silvea:<commit>` (`.github/workflows/entrega.yml`). A etiqueta `main` aponta para a última. Em servidor de verdade use sempre o commit.

## Subir pela primeira vez
```
cd entrega
cp .env.exemplo .env      # troque as duas senhas e o endereço
docker compose up -d
docker compose ps         # silvea1 e silvea2 precisam estar healthy
```
O serviço `migrar` prepara o banco e termina; os servidores só ligam depois dele. Para testar com as clínicas fictícias, nunca num banco de verdade:
```
docker compose exec -T banco psql -U silvea_dono silvea < ../banco/exemplo.sql
```
Abra `http://lumiar.localhost:8080`.

**Https.** O cookie de sessão só anda em https (`SILVEA_COOKIE_SEGURO=true`). Ponha na frente o balanceador da hospedagem, ou os certificados no `nginx.conf`. O certificado precisa valer para `*.seudominio`, porque cada clínica tem o próprio endereço. Não exponha a porta 8081: é o balanceador que segura conexão lenta e tentativa de senha. Se houver outro balanceador antes do nginx, configure `set_real_ip_from`, senão o limite de tentativas conta todo mundo como uma pessoa só.

## Quem cuida das clínicas
`https://painel.seudominio` é a plataforma: cria clínica, muda plano e suspende. Clínica não pode ter esse endereço. A primeira pessoa nasce por aqui, com a senha (14 letras ou mais) pela entrada padrão, para não ficar no histórico do terminal:
```
docker compose run --rm -T migrar plataforma voce@seudominio 'Seu Nome' < arquivo-com-a-senha
```
Rodar de novo com o mesmo e-mail troca a senha, fecha as sessões dela e zera o segundo fator: é o caminho de quem perdeu o celular e os códigos de reserva. Quem entra aqui alcança todas as clínicas, menos os dados de paciente. O segundo fator é obrigatório: na primeira entrada a tela pede para ligar. Vale também liberar `painel` no nginx só para os endereços de rede da equipe.

**Cofre.** `SILVEA_COFRE` fecha os segredos do segundo fator e fica fora do banco. Gere com `openssl rand -hex 32` e guarde uma cópia longe do servidor e longe da cópia do banco. Sem ela ninguém entra na plataforma, e quem ligou o segundo fator na clínica precisa ligar de novo. Para trocar, ponha a nova na frente e a antiga depois, com vírgula: a nova fecha, e as duas abrem.

Em banco que já existia antes desta versão, a migração 0048 liga sozinha o papel do painel (`silvea_plataforma`) ao do servidor. Se `migrar` avisar que não pôde, rode com o dono: `grant silvea_plataforma to silvea_servidor;`.

## Trocar de versão sem parar
Troque `SILVEA_IMAGEM` no `.env` pelo commit novo e siga a ordem:
```
docker compose pull
docker compose run --rm migrar                 # 1. banco primeiro
docker compose up -d --no-deps silvea1         # 2. um servidor
docker compose ps silvea1                      #    espere healthy
docker compose up -d --no-deps silvea2         # 3. o outro
```
Ao desligar, o servidor fecha as telas ao vivo na hora e elas voltam no outro sozinhas. O que já começou termina em até 10 segundos.

Depois da primeira entrega de verdade, escreva em `banco/no-ar` o número da última migração que subiu. Dali para trás o CI barra qualquer edição.

## Voltar à versão anterior
Ponha o commit anterior em `SILVEA_IMAGEM` e repita os passos 2 e 3. **Não desfaça a migração**: toda migração aceita a versão que estava no ar (`docs/CONSTRUCAO.md`), então o programa antigo trabalha com o banco novo. Se um dado foi estragado, aí sim é caso de cópia de segurança.

## Cópia de segurança
```
./copia.sh /caminho/das/copias        # gera silvea-<data>.dump
./testa-copia.sh /caminho/arquivo.dump
```
- Todo dia, fora do horário da clínica, e guardada **fora desta máquina**, cifrada. Tem dado de saúde.
- `testa-copia.sh` restaura num banco à parte, confere as tabelas, o isolamento entre clínicas e a trava do histórico, e apaga. Rode toda semana. Cópia que nunca voltou não conta como cópia.
- A cópia diária perde até um dia de trabalho. Para clínica de verdade, some a gravação contínua do Postgres (WAL), que perde no máximo minutos. Banco gerenciado já traz isso; em máquina própria, `pgBackRest`.

Para restaurar valendo: pare os servidores, restaure num banco novo com o mesmo comando do `testa-copia.sh`, confira, troque o endereço do banco no `docker-compose.yml` e ligue. Não restaure por cima do banco atual: ele é a prova do que aconteceu.

## O que olhar
- `docker compose exec silvea1 /silvea pronto` responde se está atendendo. `/pronto` por dentro da rede mostra memória, vagas, fila de entrada e conexões. De fora ele não existe.
- Aviso `recusei pedidos por lotação` no registro: passou do que a máquina aguenta.
- O registro não leva nome, texto clínico nem endereço de busca. Mantenha assim ao mudar o `nginx.conf`.

## O que falta decidir
Não há servidor de verdade, então a entrega para na imagem publicada: nada sobe sozinho. Quando a hospedagem estiver escolhida, os passos de "Trocar de versão" viram o fim do `entrega.yml`, num ambiente do GitHub com aprovação de uma pessoa.
