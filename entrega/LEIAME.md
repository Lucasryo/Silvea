# Entrega

Uma imagem leva o programa e as telas. O servidor nunca recebe o código, e a imagem não tem terminal nem compilador.

```
rua ── https (Caddy) ── balanceador (nginx) ── silvea1 e silvea2 ── Postgres 16 ── depósito fora da máquina
```

| Arquivo | Para que serve |
|---|---|
| `instala.sh` | Máquina nova até o ar, num comando. Pode rodar de novo |
| `painel.sh` | Cria quem entra em `painel.<domínio>`, ou troca a senha |
| `troca.sh` | Troca de versão sem parar, e volta sozinha se a nova não ficar de pé. `troca.sh banco` traz a correção do Postgres |
| `copia-continua.sh`, `restaura.sh` | A cópia de toda noite, a prova de que ela volta e a volta de verdade |
| `vigia.sh` | A cada 5 minutos confere tudo e avisa quando algo sai do lugar |
| `reserva.sh`, `assume.sh`, `volta.sh` | A segunda máquina: nasce, assume, e a antiga volta. Ver Duas máquinas |
| `celula.sh` | Leva uma clínica para o sistema só dela. Ver Uma clínica no banco só dela |
| `ensaio-reserva.sh` | Ensaia as duas máquinas: mata a principal com gente gravando e conta o que se perdeu |
| `ensaio.sh` | Faz tudo isso do zero, com depósito de mentira. O GitHub roda a cada mudança (`ensaio.yml`) |
| `docker-compose.yml` | O sistema. Sozinho, serve para homologar |
| `docker-compose.producao.yml`, `Caddyfile`, `Dockerfile.banco`, `pgbackrest.conf` | O que a produção soma: https e cópia contínua |
| `docker-compose.reserva.yml`, `partida.sh`, `porta.sh`, `replica.sh` | O que as duas máquinas somam: a trava contra duas principais, a porta fechada e o que os roteiros dividem |
| `rele.sh`, `docker-compose.rele.yml` | Opcional: o relé da consulta por vídeo. Ver A consulta por vídeo |
| `nginx.conf` | Divide as pessoas entre os servidores, mantém as telas ao vivo abertas e segura quem chuta senha |
| `papeis.sh`, `confere.sql` | O papel sem poder com que o servidor entra no banco, e o que uma cópia precisa trazer |
| `copia.sh`, `testa-copia.sh` | Cópia avulsa num arquivo só, para levar a outro lugar |

## De onde vem a imagem
Cada commit na `main` com o CI e o Ensaio verdes publica `ghcr.io/lucasryo/silvea:<commit>` e `silvea-banco:<commit>` (`.github/workflows/entrega.yml`). A etiqueta `main` aponta para a última. Em servidor de verdade use sempre o commit.

Para quem cuida do sistema no dia a dia, comece por **A semana de quem cuida**, mais abaixo.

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

**Https.** O Caddy tira o certificado de cada clínica no primeiro acesso e renova sozinho. Antes de pedir, pergunta ao servidor (`/atende`) se a clínica existe, então endereço inventado não vira certificado. O emissor aceita umas 50 clínicas novas por semana no mesmo domínio. Todo certificado fica numa lista pública na internet, então o endereço da clínica não é segredo. O domínio sozinho abre o site.

**Contar à busca que o site existe.** Uma vez, depois de instalar. No Google Search Console, crie uma propriedade do tipo Domínio e prove que ela é sua com a linha TXT que ele pede no DNS: não há arquivo para pôr no servidor. Em Sitemaps, mande `https://seudominio/sitemap.xml`. No Bing Webmaster Tools, importe do Search Console: ele leva a prova e o mapa. O resto anda sozinho: o mapa, o `robots.txt` e o endereço oficial de cada página saem com o seu domínio, e as clínicas, o painel e a abertura pedem para ficar fora da busca. Mudou de domínio, faça de novo.

**Aviso de queda.** São dois, e os dois contam:
- A **batida** fica do lado de fora e avisa mesmo se a máquina inteira cair. É um endereço que espera uma batida a cada 5 minutos e avisa por e-mail ou celular quando ela falta (healthchecks.io ou parecido, tolerância de 10 minutos). `sudo ./instala.sh aviso` pergunta o endereço, manda uma falha de mentira e só dá por certo quando você diz que chegou.
- O **canal** é o do painel, em Alertas, Para onde avisa.

Sem nenhum dos dois, a vigia não diz "Tudo certo": diz "Sem ninguém para avisar". Com a batida ligada e sem chegar lá fora, também não. O texto nunca leva nome de clínica nem de paciente.

**E-mail que chega.** Sem isto o código de abertura e a senha nova caem no lixo eletrônico, ou nem isso. Antes de ligar a conta de envio no painel, em E-mail, ponha no DNS do domínio que aparece no remetente:

| O quê | Linha | Para quê |
|---|---|---|
| SPF | TXT no próprio domínio: `v=spf1 include:<o que o fornecedor disser> ~all`. Só pode haver uma: se já existe, junte o `include` nela | Diz quem pode mandar em nome do domínio |
| DKIM | A linha, ou as três, que o fornecedor mostra. Copie o nome e o valor inteiros | Assina cada mensagem |
| DMARC | TXT em `_dmarc`: `v=DMARC1; p=none; rua=mailto:voce@seudominio` | Diz o que fazer com quem finge ser você, e manda um resumo por dia |

Espere o fornecedor dizer que conferiu. Mande um teste pelo painel para um Gmail e um Outlook. No Gmail, em Mostrar original, SPF, DKIM e DMARC têm de dizer PASS. Depois faça "esqueci a senha" de ponta a ponta. Passadas duas semanas sem nada estranho no resumo, troque `p=none` por `p=quarantine`.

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

**Começar a vender.** Tudo no painel, com quem é dono, e nesta ordem. Preço nenhum se escreve neste repositório.

1. **E-mail**, em Vender, Stripe e e-mail. Sem ele quem compra não recebe o código. Ver "E-mail que chega", acima.
2. **Dados da empresa**, em Vender, Site: razão social, CNPJ, endereço, e-mail e encarregado. Saem nos termos e no rodapé.
3. **Stripe**, na mesma tela do e-mail, em Ligar. Crie na conta do Stripe o endereço de aviso que a tela mostra, com os avisos que ela lista, e traga o segredo dele e a chave secreta. Comece pela chave de teste. No portal do cliente do Stripe, ligue trocar o cartão, ver as faturas e cancelar no fim do período. Toque em **Provar**: ele confere a chave, os avisos e o portal.
4. **Planos**, em Vender, Planos e cupons: o preço de cada um, quantas pessoas cabem e quanto custa a pessoa a mais. O site muda junto, na visita seguinte.
5. **A porta**, em Vender, Abertura, Abrir sem convite. Escolha o plano, zero dias grátis, quantas clínicas por dia no máximo e as profissões à venda. Ela nasce fechada.
6. **Pronto para vender** mostra o que ainda impede, com o botão que resolve. Só siga com tudo certo.
7. Compre uma vez com o cartão de teste do Stripe. Deu certo, troque as duas senhas do passo 3 pelas de verdade, **Provar** de novo, compre com o seu cartão e devolva pelo painel, em Mensalidades.

Para parar de vender, feche a porta: quem já é cliente não sente. Se algo quebra com a porta aberta, quem chega deixa o contato em vez de ver um erro, e o painel abre um alerta.

**Grafana ou Prometheus.** Crie uma chave em Chaves e aponte para `https://painel.seudominio/api/v1/plataforma/leitura/metricas`, com `Authorization: Bearer`. A chave só lê e tem prazo.

**Cofre.** `SILVEA_COFRE` fecha os segredos do segundo fator e fica fora do banco. Gere com `openssl rand -hex 32` e guarde uma cópia longe do servidor e longe da cópia do banco. Sem ela ninguém entra na plataforma, e quem ligou o segundo fator na clínica precisa ligar de novo. Para trocar, ponha a nova na frente e a antiga depois, com vírgula: a nova fecha, e as duas abrem.

Em banco que já existia antes desta versão, a migração 0048 liga sozinha o papel do painel (`silvea_plataforma`) ao do servidor. Se `migrar` avisar que não pôde, rode com o dono: `grant silvea_plataforma to silvea_servidor;`.

## Trocar de versão sem parar
```
sudo ./troca.sh <commit>
sudo ./troca.sh volta        # a versão de antes
```
O banco vai primeiro, depois um servidor por vez. Quem está usando não percebe: as telas ao vivo caem num servidor e voltam no outro. Se a versão nova não ficar de pé em 90 segundos, a anterior volta sozinha. As peças das telas da versão que sai ficam 15 dias em `pecas-de-antes`: quem está com a aba aberta continua trabalhando, e a tela avisa que há versão nova.

**Voltar não desfaz a migração**: toda migração aceita a versão que estava no ar (`docs/CONSTRUCAO.md`), então o programa antigo trabalha com o banco novo. Se um dado foi estragado, aí sim é caso de cópia.

**Voltar de versão e depois restaurar uma cópia.** A cópia traz o banco como ele está hoje, com as mudanças da versão mais nova. O `restaura.sh valer` prova primeiro, num banco à parte, se a versão que está no `.env` abre esse banco. Se não abre, ele para **antes** de tirar qualquer coisa do ar e diz o que fazer:

1. `sudo ./troca.sh volta`, ou `sudo ./troca.sh <commit>` com a versão mais nova que já esteve no ar;
2. o mesmo `sudo ./restaura.sh valer` outra vez.

Se algo falha depois, no meio da volta, o banco de antes volta sozinho, com o sistema no ar.

Se o commit mudou algo nesta pasta, baixe a pasta de novo com o comando do começo e rode `sudo ./instala.sh`. O `.env` fica como está.

**Quando a mudança é no banco do `docker-compose`** (ajuste, memória, `init`), não basta reiniciar: a peça precisa nascer de novo. O dado fica no volume e não sai do lugar. De madrugada, porque para por uns 5 segundos:
```
docker compose up -d --wait banco
docker compose restart silvea1 && sleep 15 && docker compose restart silvea2
docker compose exec -T banco cat /proc/1/comm      # docker-init
sudo ./vigia.sh                                    # Tudo certo.
```
Com duas máquinas, faça **primeiro na reserva**: ela não abre se aceitar menos conexões que a principal.

**Correção do Postgres, do Caddy e do nginx.** O Ubuntu se corrige sozinho; estes três, não. O Postgres tem correção umas quatro vezes por ano, e os outros dois, quando aparece falha. Uma vez por mês, de madrugada, porque para o sistema por alguns segundos:
```
docker compose pull https balanceador
sudo ./troca.sh banco <commit>                     # o commit mais novo da main
docker compose up -d --no-deps https balanceador
sudo ./vigia.sh                                    # Tudo certo.
```
O banco tem imagem própria, com o commit no nome, e um nome com commit nunca muda: `docker compose pull banco` não traria nada. Cada commit da `main` monta essa imagem de novo, por cima do Postgres 16 mais corrigido daquele dia. Por isso a correção vem por um commit novo, e o `troca.sh banco` faz o resto: baixa, sobe o banco, religa os dois servidores e diz de que versão para qual foi. Se o banco não abre, a imagem de antes volta. Com duas máquinas, a reserva primeiro. Isto é correção dentro da mesma versão: ir do Postgres 16 para o 17 é outra obra, e não se faz por aqui.

Depois da primeira entrega de verdade, escreva em `banco/no-ar` o número da última migração que subiu. Dali para trás o CI barra qualquer edição.

## De homologação para produção, do zero
Antes da primeira clínica de verdade, recomece com o banco vazio. Depois dela não dá mais. Limpar o que foi teste não serve: o histórico tem selo e não deixa apagar, recibo e nota não podem repetir número, e a cópia guardaria tudo.

1. No Stripe, cancele toda assinatura de teste e devolva o que foi cobrado. Ele não sabe que o banco recomeçou.
2. Anote o que mora no painel: planos, textos do site, dados da empresa, conta de e-mail, chaves, canais. Em Auditoria, baixe a planilha.
3. Guarde o que existe: `sudo ./copia-continua.sh full`, depois `sudo mkdir -p homologacao && sudo cp .env homologacao/env && sudo ./copia.sh homologacao`, e leve a pasta para fora da máquina.
4. `docker compose stop && docker compose rm -f`. **Nunca `down -v`**, que apaga o banco e os certificados.
5. No `.env`, troque três linhas: `VOLUME_DADOS=silvea_dados_producao`, `COPIA_BALDE` com um balde novo e vazio, e `COPIA_CHAVE` nova (`openssl rand -hex 32`). Guarde o `.env` novo no cofre. O instalador se recusa a criar banco vazio sobre um depósito que já tem cópia: por isso o balde é outro.
6. `sudo rm -f .ultima-copia .ultima-prova && sudo ./instala.sh`, `sudo ./painel.sh voce@seudominio 'Seu Nome'`, e refaça no painel o que anotou.
7. Prove de novo: `sudo ./restaura.sh prova`, `sudo ./instala.sh aviso`, um teste do canal, um e-mail, e uma compra de ponta a ponta com o seu cartão, devolvida no Stripe.

O balde antigo fica fechado por cinco semanas e depois se apaga. Dali em diante, teste só em `entrega/teste` ou noutra máquina.

## Cópia de segurança
Cada escrita do banco sai para o depósito em até um minuto, já cifrada (`COPIA_CHAVE`), também logo depois de o banco reiniciar. Toda noite vai uma cópia, inteira no domingo. Dá para voltar a qualquer minuto das últimas cinco semanas.

**Se o depósito sai do ar,** ou recusa a chave, a clínica não sente: o que há para mandar espera no disco, e a vigia avisa em minutos, com quantos pedaços esperam e há quanto tempo. Quando ele volta, a fila anda sozinha. Passou de 8 GB de fila, o que dá umas oito horas parado, o banco solta o que esperava para não encher o disco. Aí fica um buraco, a vigia diz isso, e uma cópia nova sai sozinha para fechar.

**A prova pede espaço.** Ela põe um banco inteiro ao lado do que está no ar. Se não couber com folga, não começa: avisa e deixa o disco como estava. Com duas máquinas, ponha `PROVA_NA_RESERVA=sim` no `.env` das duas e rode `sudo ./instala.sh vigia` em cada uma: quem prova passa a ser a reserva, e a principal conta o resultado no painel.

| Aconteceu | O que fazer |
|---|---|
| O instalador parou dizendo que a porta 80 ou 443 está em uso | O servidor já veio com outro site no ar, em geral nginx ou apache, e ele diz qual. Remova (`sudo apt remove nginx`) e rode de novo |
| Quer ter certeza de que volta | `sudo ./restaura.sh prova`. Roda sozinha todo domingo. Restaura num banco à parte e confere a separação por clínica, a trava do histórico e se o registro mais novo veio |
| Alguém estragou um dado | `sudo ./restaura.sh valer '2026-12-22 10:15:00-03'`. O sistema para, volta ao minuto escolhido, **para todas as clínicas**, e o banco de antes fica guardado |
| O servidor se perdeu | Máquina nova, a pasta de novo, o `.env` do cofre de senhas, `sudo ./instala.sh`. Ele prepara a máquina, percebe que o depósito tem cópia e para. Então `sudo ./restaura.sh valer` e `sudo ./instala.sh` outra vez |

Estrago de uma pessoa só raramente pede cópia: quase tudo se desfaz pela tela, em Histórico.

A cópia guarda também o que já foi apagado, por até cinco semanas. Conte isso no contrato com a clínica.

## A semana de quem cuida
Uma pessoa dá conta. O sistema avisa do que não pode esperar; isto é o resto.

**Chegou um aviso.** Abra o incidente no painel e toque em **Já vi**: ele para de insistir, e a equipe sabe que alguém soube. Assumir é outra coisa, é dizer que está com você. Sem ninguém dizer que viu, o grave lembra em 30 minutos, depois uma hora, duas, e de quatro em quatro. **Já vi** vale para o que você viu: se piora, ou se aparece outro problema, chega aviso novo. O mesmo problema com outro número não avisa de novo.

| Quando | O que fazer | Está certo se |
|---|---|---|
| Segunda, 10 minutos | No painel: Alertas, e Sistema. No servidor: `sudo ./vigia.sh` | Nada aberto sem dono, a prova de domingo verde, o disco abaixo de 75%, e a vigia diz "Tudo certo." |
| Segunda | E-mail e cobrança, no painel | Nenhum erro parado na fila |
| Quarta, 5 minutos | Erros, no painel | O que é novo tem dono, ou foi resolvido |
| Todo mês | Correção do Postgres, do Caddy e do nginx, de madrugada. Um teste do canal e `sudo ./instala.sh aviso` | A vigia diz "Tudo certo.", e os dois avisos chegaram no celular |
| Todo mês | `test -f /var/run/reboot-required && echo reiniciar` | Não escreve nada: o Ubuntu reinicia sozinho às 4h40 quando precisa |
| A cada três meses | Perca a máquina de mentira: máquina alugada por uma hora, a pasta, o `.env` do cofre, `sudo ./instala.sh`, `sudo ./restaura.sh prova`. **Nunca `valer`** com a de verdade no ar | "A cópia volta.", e você sabe quanto tempo levou |
| Mudou o `.env` | Cópia nova no cofre de senhas | A do cofre é igual à do servidor |

**O que a vigia diz, e o que fazer**

| Ela diz | O que fazer |
|---|---|
| o banco caiu e voltou sozinho | `docker compose logs banco --since 1h`. Uma vez, anote. Repetiu no dia, chame quem conserta |
| a cópia contínua não está saindo da máquina | Veja se o depósito está no ar, se a conta está paga e se a chave vale. A clínica segue trabalhando |
| ficou um buraco na cópia contínua | Nada: a cópia nova já foi pedida. Se continua no dia seguinte, `sudo ./copia-continua.sh diff` |
| sobram só tantos MB no disco | `docker system df`. Fila de cópia parada é a causa mais comum. Não apague nada do volume do banco |
| o certificado vence em menos de dez dias | `docker compose logs https --since 24h`. Quase sempre é o DNS que mudou, ou a porta 80 fechada. Vale para o domínio, o `www` e o `painel`: se é o do `www`, confira a linha dele no DNS |
| a batida não chegou em AVISO_BATIDA | O endereço mudou, a conta de lá fechou, ou a máquina está sem saída. `sudo ./instala.sh aviso` |
| disco quase cheio | É urgente: cheio, o banco para de gravar. `docker system df`, e disco maior no provedor |
| o relógio da máquina não está sendo acertado | `sudo systemctl restart systemd-timesyncd`. Relógio torto recusa o código do celular de todo mundo |
| Sem ninguém para avisar | `sudo ./instala.sh aviso` |

**Não pode morar só na cabeça de alguém:** em que empresa está o servidor e em qual está o depósito, quem tem a chave do ssh, onde está o `.env`, e que versão é a de voltar. Duas pessoas sabem, e está escrito no cofre.

## O que olhar
- `sudo ./vigia.sh` diz numa linha se está tudo certo, ou o que não está. `systemctl list-timers 'silvea-*'` mostra as tarefas.
- `docker compose exec silvea1 /silvea pronto` responde se está atendendo. `/pronto` por dentro da rede mostra memória, vagas, fila de entrada e conexões. De fora ele não existe.
- Aviso `recusei pedidos por lotação` no registro: passou do que a máquina aguenta.
- Recusa `espere_a_vez` nos registros do painel é de uma clínica só, que pediu muitos relatórios juntos. A tela dela espera e pede de novo sozinha. Não é falta de máquina.
- O registro não leva nome, texto clínico nem endereço de busca. Mantenha assim ao mudar o `nginx.conf`.

## Duas máquinas
A segunda fica em outro prédio, de preferência de outra empresa, do mesmo tamanho da primeira. Recebe cada gravação na hora e não atende ninguém. Quando sair de uma para duas, e o que cai em cada caso: `docs/ARQUITETURA.md`, Quantas máquinas.

**Criar.** Na principal, `sudo ./reserva.sh prepara <número da reserva>`. O banco reinicia, alguns segundos. Ele gera o `reserva.pacote`, fechado com um código que aparece na tela: leve o arquivo com `scp`, e o código por outro caminho. Na máquina nova, com esta pasta baixada, `sudo ./reserva.sh cria <número da principal>`. Se o provedor também fecha portas pelo painel dele, abra lá a 5433 só entre as duas, nos dois sentidos.

Quem fala com quem: a ligação é cifrada, cada lado confere a chave do outro, há usuário só para isto, e a porta 5433 só responde ao endereço da outra máquina. O Docker abre porta por cima do `ufw`, por isso quem fecha é o `porta.sh`, antes do Docker em toda partida.

| Aconteceu | O que fazer |
|---|---|
| A principal caiu e não volta logo | No painel do provedor, confira que ela está **desligada**. Na reserva: `sudo ./assume.sh`. Mude o DNS |
| A antiga ligou de novo | Nada a temer: o banco dela se recusa a abrir enquanto a outra for a principal. Nela: `sudo ./volta.sh` |
| Trocar de propósito, para manutenção | Na principal: `sudo ./reserva.sh passa`. Na reserva: `sudo ./assume.sh`. Nada se perde. Desistiu no meio: `sudo ./reserva.sh retoma` |
| A vigia diz que a reserva não está recebendo | A rede ou a máquina de lá. Ao voltar ela se acerta sozinha, mesmo depois de dias, buscando o que faltou no depósito |
| Voltou no tempo com `restaura.sh valer` | A reserva ficou com a história de antes. Nela: `sudo ./volta.sh` |
| Não vai mais ter reserva | `sudo ./reserva.sh desliga` |

**Por que não troca sozinha.** De dentro da reserva, principal morta e rede cortada são a mesma coisa. Se a principal estiver viva e a reserva abrir, as clínicas gravam metade em cada uma, e prontuário partido em dois não se junta. O `assume.sh` pergunta à principal, olha no depósito se ela ainda manda cópia, e pede que alguém escreva que ela está parada. Se responder qualquer sinal de vida, não assume, e não há opção para forçar. Trocar sozinho com segurança pede uma terceira máquina para desempatar: fica para quando dois minutos de gente decidindo custarem mais que ela.

**O que se perdeu.** O `assume.sh` diz a hora da última gravação que chegou. O `volta.sh`, na antiga, dá a conta exata: quantas gravações ela confirmou e a outra não recebeu, e um arquivo `perdidas-...tsv` com clínica, pessoa, ação e hora de cada uma, para alguém refazer. Nesse caso o banco antigo inteiro fica guardado, e a cópia vem para um lugar novo.

**Cuidados.** Cada máquina tem o seu `AVISO_BATIDA`: com o mesmo endereço, uma encobre a falta da outra. A versão nova sobe só na principal, com `./troca.sh`, e a vigia da reserva baixa a mesma. Correção do Postgres: primeiro na reserva, depois na principal. Mudou esta pasta: baixe nas duas. Mudou o `.env` de uma: mude o da outra. Ensaie a troca combinada a cada seis meses.

## Uma clínica no banco só dela
A célula é o mesmo programa em outra máquina, com um banco que só tem aquela clínica. Vale por contrato ou por tamanho (`docs/ARQUITETURA.md`). O endereço dela não muda, e nada no roteamento geral muda: uma linha de DNS com o nome da clínica vale mais que a linha `*`, e o endereço passa a apontar para a célula.

1. **DNS da célula:** `celula1.seudominio`, `www.celula1.seudominio` e `*.celula1.seudominio`, do tipo A, para a máquina nova. O painel dela fica em `painel.celula1.seudominio`.
2. **Instalar:** a pasta, `sudo ./instala.sh`, com `celula1.seudominio` no domínio e um **balde de cópias só dela**. Fixe em `SILVEA_IMAGEM` o mesmo commit do sistema geral.
3. **Cofre:** no `.env` da célula, `SILVEA_COFRE=<a nova>,<a do sistema geral>`, e `docker compose up -d`. A segunda abre os segredos que a clínica já tinha guardado. Isto leva a chave geral para a célula: só faça em máquina nossa. Em máquina da clínica, deixe só a nova, e cada pessoa liga de novo o segundo fator e o certificado.
4. **Parar de gravar:** no painel geral, suspenda a clínica com o motivo. Ela segue lendo tudo. Baixe antes o prazo do DNS dela para 60 segundos.
5. **Levar:** no sistema geral, `sudo ./celula.sh tira lumiar | ssh celula 'cd /opt/silvea && sudo ./celula.sh poe lumiar.seudominio'`. Uma foto só, cada tabela conferida linha por linha do outro lado. Se algo faltar, nada é gravado.
6. **Virar:** no painel da célula, reative a clínica. No DNS, crie `lumiar.seudominio` do tipo A para a célula. O certificado nasce no primeiro acesso.
7. **Depois:** a clínica continua suspensa no geral, como garantia. O prazo para apagar lá está no contrato, e quem apaga é uma pessoa.

Para voltar atrás antes de alguém gravar na célula: apague a linha de DNS e reative no geral. A sessão de cada pessoa vai junto: ninguém precisa entrar de novo por causa da mudança.

Antes de a célula virar rotina, faltam três coisas no programa: o painel geral saber que a clínica mora em outra máquina, para não mostrá-la como suspensa, juntar a situação das células numa tela só, e o domínio da célula não mostrar uma segunda cópia do site. Até lá, não mande o mapa do site da célula à busca. Com uma ou duas, dá para viver sem.

## A consulta por vídeo
Imagem e som vão direto do aparelho do paciente para o de quem atende, cifrados, e não passam pelos nossos servidores nem ficam gravados. O servidor só apresenta um ao outro. O módulo nasce desligado, e a clínica liga em Configurações.

**Por que um relé.** Celular em 4G e computador em rede de prédio quase nunca se alcançam sozinhos. O relé é a máquina que repassa os pacotes, já cifrados, quando o caminho direto não existe. **Sem ele o vídeo só funciona na mesma rede ou quando os dois lados têm IPv6**, e a tela diz isso quando não consegue. Para atender de verdade, ligue:
```
sudo ./rele.sh liga
```
Ele gera o segredo, abre a porta 3478 e a faixa de 49160 a 49959 (udp), sobe o coturn e faz uma ligação de teste. Se o provedor também fecha portas pelo painel dele, abra lá as mesmas. `./rele.sh confere` testa de novo, e `sudo ./rele.sh desliga` volta atrás.

- **Nenhum servidor de terceiro.** Existem endereços públicos e de graça que ajudam um aparelho a achar o outro. Não usamos: quem cuida deles ficaria sabendo o endereço de rede do paciente e a hora em que ele fala com a clínica.
- **Quem usa.** Só quem já entrou numa sala: a senha é feita na hora pelo servidor, com o segredo do `.env`, e vence em quatro horas. O relé recusa endereço de dentro da máquina e da rede dela.
- **Quanto pesa.** Uma consulta de 30 minutos pelo relé passa perto de 1 GB, contando os dois sentidos, na entrada e na saída. Olhe a franquia de tráfego do provedor. Processador quase não usa.
- **Onde não chega.** Rede de empresa que só deixa sair pela porta 443 continua sem vídeo: essa porta é das clínicas. Se aparecer, o relé vai para uma máquina só dele, com a 443.
- **Duas máquinas.** O relé é de cada uma. Ligue nas duas com o mesmo `SILVEA_RELE_SEGREDO`: o endereço é o do domínio, então ele muda junto com o DNS.

## A IA e o ouvido
A IA é um fornecedor atrás de uma porta trocável: `SILVEA_IA_CHAVE` e `SILVEA_IA_MODELO`, e `SILVEA_IA_ENDERECO` quando for modelo aberto. O endereço diz em que país a frase é lida: dado de clínica não vai para fora sem a cláusula que a LGPD pede, e nunca para um fornecedor que treina com ele. Antes de escolher ou trocar, rode a prova das vinte frases (`servidor/crates/ia/tests/prova.rs`): ela diz acerto, tempo e custo. O ouvido, que transforma som em texto, é um `whisper-server` nosso, em `SILVEA_OUVIDO`. Ele pode morar em máquina própria, e deve, assim que alguém usar de verdade: transcrever ocupa o processador inteiro e deixaria a agenda lenta. O endereço precisa ser da rede particular entre as duas máquinas, ou `https`: o que passa ali é consulta gravada. Se ele cair, só o ditado gravado para.
