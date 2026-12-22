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
| Corpo e arcada em 3D | só carregam quando aparecem, e o navegador guarda |
| Toque na tela | resposta visível em até 100 ms, 60 quadros na animação |

## Banco
1. Uma consulta por tela. Junte com `join` ou `jsonb_agg`, nunca um pedido por linha.
2. Todo filtro usa índice que começa por `clinica_id`. Consulta nova leva o `explain (analyze, buffers)` na descrição, com volume de verdade.
3. Com segurança por linha, `like`, trigrama e operador de `jsonb` não usam índice, porque não são leakproof. Busca de texto é por começo de palavra em `collate "C"`, com `>=` e `<`.
4. Não leia o que não vai usar: nada de `select *` em rota. Texto clínico só na tela dele.
5. Junte as escritas de uma ação num comando só, com `with`, quando não atrapalhar a leitura do código.
6. A conexão é o recurso mais caro. Poucas (20 por servidor), usadas por pouco tempo.

## Servidor
1. Sessão, clínica e módulos ficam em memória. Mudança avisa por evento `cache`; a validade de 60 segundos é só rede de segurança.
2. Aviso ao vivo é um por mudança: cada servidor lê uma vez e entrega a todas as telas da clínica.
3. Passou do limite, recusa rápido com 503 e `Retry-After`. Fila sem fim derruba todo mundo.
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
