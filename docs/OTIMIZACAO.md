# Regras de otimização

Primeiro medir, depois mudar, depois medir de novo. Otimização sem número antes e depois não entra.

## Metas
| O quê | Meta |
|---|---|
| 1200 pessoas ao mesmo tempo, uso normal | leitura p95 até 50 ms, escrita p95 até 100 ms, zero erro |
| Dobro disso | continua de pé, p99 até 500 ms |
| Consulta ao banco | até 5 ms com a clínica cheia |
| Idas ao banco por pedido | no máximo 4, contando abrir e fechar |
| Memória do servidor com 1200 telas abertas | até 300 MB |
| Primeira tela | até 70 KB comprimidos de código, mais a fonte |
| Cada tela depois | até 45 KB comprimidos |
| Site, para abrir | até 25 KB, mais a fonte |
| Site, cada clínica | até 4,5 MB em tela larga e 2,6 MB no celular, só ao chegar perto dela e já aparecendo com os primeiros quadros; as dez imagens paradas, até 700 KB |
| Site, rolagem | a peça anda em todo quadro da tela em qualquer velocidade, também a 80 px por segundo; nenhum quadro muda três vezes mais que os vizinhos |
| Corpo e arcada em 3D | só carregam quando aparecem, e o navegador guarda |
| Toque na tela | resposta visível em até 100 ms, 60 quadros na animação |
| Assistente, sem IA | a frase na tela em até 50 ms e a resposta em até 100 ms; animação nunca soma espera |

## Banco
1. Uma consulta por tela. Junte com `join` ou `jsonb_agg`, nunca um pedido por linha.
2. Todo filtro usa índice que começa por `clinica_id`. Consulta nova leva o `explain (analyze, buffers)` na descrição, com volume de verdade.
3. Com segurança por linha, `like`, trigrama e operador de `jsonb` não usam índice, porque não são leakproof. Busca de texto é por começo de palavra em `collate "C"`, com `>=` e `<`.
4. Não leia o que não vai usar: nada de `select *` em rota. Texto clínico só na tela dele.
5. Junte as escritas de uma ação num comando só, com `with`, quando não atrapalhar a leitura do código.
6. A conexão é o recurso mais caro. Poucas (20 por servidor), usadas por pouco tempo.
7. Ainda por causa da segurança por linha: `coalesce` num filtro também desliga o índice. Escreva `case when a is null then b else a end`. E nunca `case` com um filtro em cada braço: faça uma subconsulta para cada braço.
8. Parte da consulta que só vale para certo cargo entra como `(select $6)`, não `$6`. Um "não" solto apaga os outros filtros do plano, e o Postgres se prepara para ler a tabela toda.
9. Tamanho de página vai escrito no texto (`limit 51`), não como `$n`. Com `$n` o plano não é guardado, e em consulta grande montar o plano custa mais que rodar.
10. Função SQL que devolve um valor roda à parte para cada linha. Se vai numa lista, faça uma que devolve tabela e use `left join lateral`: ela entra no plano de quem chama. Exemplo: `alvo_do_historico`. Se o resultado dela procura em outra tabela, feche com `(select * from f(...) offset 0)`: sem isso a conta entra no filtro e, pela segurança por linha, o índice não serve. O mesmo vale para o começo e o fim do dia tirados de um horário já lido: faça a conta num `cross join lateral (select ... offset 0) dia` e compare com `dia.de` e `dia.ate`.
11. Lista das maiores ou das últimas: escolha os ids primeiro, busque os nomes depois.

## Servidor
1. Sessão, clínica e módulos ficam em memória. Mudança avisa por evento `cache`; a validade de 60 segundos é só rede de segurança.
2. Aviso ao vivo é um por mudança: cada servidor lê uma vez e entrega a todas as telas da clínica.
3. Passou do limite, recusa rápido com 503 e `Retry-After`. Fila sem fim derruba todo mundo.
   Antes disso vem a vez de cada clínica (`nucleo/src/limites.rs`): em cada servidor, os pedidos dela que correm juntos ocupam no máximo três de cada cinco ligações com o banco (12 das 20 de costume), e os que leem um período inteiro, uma de cada cinco (4). Assim sobram sempre ligações para as vizinhas. Os outros esperam até 3 segundos na fila dela. Rota nova que lê meses de dados ou monta arquivo entra em `LE_MUITO`: `silvea/src/muros/peso.rs` pede cada rota de leitura a uma clínica de um ano de trabalho, conta as linhas lidas no banco e acusa a que ficou de fora.
4. Senha de quem está entrando usa metade dos núcleos no máximo e tem fila própria. PIN e senha de quem já entrou têm uma vaga separada.
5. Resposta que não mudou: `ETag` e 304.
6. Clonar `Arc` é livre. Clonar texto em caminho quente, não.

## Telas
1. A mudança aparece na hora e o servidor confirma depois. Recusou, volta e explica.
2. Aviso ao vivo troca só o cartão que mudou, nunca a lista inteira.
3. Texto clínico salva sozinho 800 ms depois da última tecla, um pedido por vez.
4. Anime só `transform` e `opacity`. Nada de `box-shadow` ou `height` em movimento.
5. Lista com mais de 100 linhas desenha só o que aparece.
6. Tela em segundo plano para de desenhar 3D e fecha o que não usa.

## Medir com 1200 pessoas
Precisa de Postgres 16 com a configuração de `entrega/docker-compose.yml` e uns 6 GB livres. A máquina tem que estar parada: com outra coisa compilando, o número não vale.

```
cd servidor
cargo build --release -p silvea -p carga
psql postgres://silvea_admin:dev@localhost/postgres -c 'create database carga'
export SILVEA_BANCO=postgres://silvea_admin:dev@localhost/carga SILVEA_COOKIE_SEGURO=false
target/release/silvea migrar
target/release/carga semear                     # 30 clínicas, 5000 pacientes e 6 meses em cada
target/release/silvea > /tmp/servidor.log &
target/release/carga rodar                      # 1200 pessoas e 120 celulares, 40 s
target/release/carga rodar --ritmo 2            # o dobro de pedidos
target/release/carga rodar --so entrar          # todo mundo entrando no mesmo segundo
```

`carga rodar` sai com erro quando passa da meta. Semeie no mesmo dia em que mede: a agenda de hoje, o balcão e os celulares são do dia em que o banco nasceu. Rodar `semear` de novo só renova as sessões e os links.

Para conferir o roteiro sem ocupar a máquina: `carga semear --clinicas 2 --pacientes 2000 --meses 3` e `carga rodar --clinicas 2 --pessoas 50 --pacientes 2000 --segundos 60 --ritmo 4`. Com duas clínicas todos os cargos aparecem.

O que cada cargo faz está em `mistura`, em `servidor/carga/src/rodar.rs`. Rota nova de uso diário entra lá.

## A prova de 1200 pessoas
Medida em 22/12/2026, com 30 clínicas, 150 mil pacientes, 414 mil horários, 309 mil lançamentos e os 1.968 remédios do catálogo (2 GB de banco).

| | Uso normal | Dobro do ritmo |
|---|---|---|
| Pedidos por segundo | 193 | 386 |
| Leitura p95 e p99 | 7,5 e 21 ms | 6,6 e 20 ms |
| Escrita p95 e p99 | 12 e 53 ms | 18 e 48 ms |
| Pior pedido | 77 ms | 72 ms |
| Erros | 0 em 7.726 | 0 em 15.453 |
| Aviso até a tela dos outros, p95 | 8,1 ms | 8,8 ms |
| Memória do servidor no pico | 284 MB | 324 MB |
| Núcleos gastos: servidor e banco | 0,19 e 0,33 | 0,40 e 0,56 |

Todo mundo entrando no mesmo segundo: as 1200 dentro em 18,5 s, metade em até 5,2 s. O servidor pediu para 27 voltarem depois, e voltaram. Quem já trabalhava ficou em 3,8 ms de p95. A escrita mais lenta é assinar com PIN, porque conferir o PIN é caro de propósito.

O que este número não diz: carga, um servidor e o banco dividiam a mesma máquina, de 4 núcleos (Xeon a 2,1 GHz) e 15 GB, sem mais nada rodando. Não havia internet, https nem o balanceador no caminho, e o banco cabia inteiro na memória. A corrida dura 40 segundos: não prova um dia inteiro. No dobro do ritmo a memória passa dos 300 MB.

A corrida mostrou o histórico da clínica em 32 ms, lendo 30 mil páginas ou mais por pedido. Com o conserto da regra 10 do banco são 250 páginas, e a consulta cai de 6 para menos de 1 ms. Esse conserto veio depois da corrida: a rota inteira não foi medida de novo.

## O que já foi medido
Uma clínica com 105 mil horários, 81 mil lançamentos, 211 mil linhas de histórico e 180 mil passos. Tempo da rota inteira, servidor sem otimização, máquina dividida: serve para comparar antes e depois, não como meta.

| Rota | Antes | Depois |
|---|---|---|
| `GET /auditoria` | 42 ms | 7 ms |
| `GET /passos?paciente_id` | 54 ms | 3 ms |
| `GET /pacientes/{id}/movimentos`, recepção | 29 ms | 4 ms |
| `GET /caixa/maiores`, um ano recebido | 203 ms | 44 ms |
| `GET /retorno`, de setembro a dezembro | caía aos 5 s | 113 a 360 ms |
| `GET /pacientes/{id}/pagamentos` | 437 ms | 10 ms |
| `GET /relatorios/producao`, o mês | 137 ms | 4 ms |
| `GET /relatorios/convenios`, o mês | 71 ms | 4 ms |
| `GET /relatorios/equipe`, o mês | 81 ms | 8 ms |
| `GET /relatorios/receita_saude`, o mês | 150 ms | 23 ms |

### O Assistente, do Enter à resposta
Medido em 25/12/2026 com `node ferramentas/assistente.js`, na mesma máquina do servidor, sem internet no caminho: some a ida e volta da rede da clínica. Celular simples é o processador quatro vezes mais lento (`LENTO=4`). A resposta conta quando o texto inteiro está na tela; as palavras terminam de assentar até meio segundo depois, e já dá para ler e tocar.

| | Computador, antes e depois das animações | Celular simples, antes e depois |
|---|---|---|
| Abrir a tela pela primeira vez | 74 e 76 ms | 301 e 300 ms |
| Pergunta | 30 e 34 ms | 82 e 87 ms |
| Pedido que se confere | 30 e 39 ms | 109 e 171 ms |
| Pedido que falta algo, com vagas da agenda | 31 e 42 ms | 237 e 235 ms |
| Quadros por segundo | 59 e 59 | 52 e 51 |
| Memória da aba depois de 16 frases | 6,7 e 7,1 MB | 6,7 e 7,0 MB |
| Desceu ao abrir, com foto e dados | 112 e 114 KB | igual |

No celular simples, o pedido que busca vagas passa da meta. São quatro voltas de cada frase: diferença de poucos milissegundos é ruído. Com IA o tempo é o do fornecedor, em segundos, e ainda não foi medido com um de verdade.

### A mudança de sistema, inteira
20 mil pacientes e 200 mil evoluções num ZIP (134 MB de texto aberto), servidor sem otimização, na mesma máquina do banco e com outros programas compilando ao lado. Mede de novo com `cargo test -p cadastro --test cadastro mudanca_grande -- --ignored --nocapture`.

| Passo | Tempo |
|---|---|
| Ler e conferir cada linha | 157 s |
| Entrar e provar, abrindo tudo de novo | 184 s |
| Desfazer tudo | 131 s |

Enquanto isso, uma pessoa procurava paciente e gravava a cada 100 ms, na mesma clínica: metade em até 30 ms, 99 em cada 100 em até 146 ms, a pior em 152 ms. Nenhuma recusa.
