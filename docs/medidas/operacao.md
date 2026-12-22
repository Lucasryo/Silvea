# Medidas da operação, dos acessos e da plataforma

22/12/2026, numa máquina de 4 núcleos dividida com outros programas. Banco `silvea_operacao`: 12 clínicas com volume e mais 600 vazias, 1,3 GB. Cada clínica cheia tem 40 pessoas, 3 mil pacientes, 13 mil compromissos, 150 itens de estoque com 60 mil movimentos, 40 mil recados em 20 canais, 15 mil tarefas, 21 mil mensagens, mil orçamentos e 40 regras com 20 versões cada.

## Consultas
A mais demorada de cada rota, com `auto_explain`, pelo servidor e com o papel `silvea_app`. Mediana de 8 a 16 vezes. O "depois" dos acessos e a plataforma são de uma vez só, com `explain (analyze, buffers)` e o papel de cada um (`silvea_app` e `silvea_plataforma`). Meta: 5 ms.

| O quê | Tempo | Nota |
|---|---|---|
| Painel da gerência | 4,6 ms | Perto da meta: é a que mais junta coisa (orçamentos, mensagens, avisos, tarefas). O pior caso foi 5,3 ms |
| Estoque, 150 itens com uso de 30 dias | 4,3 ms | O índice `usos_recentes` traz só o uso. O pior caso foi 6,5 ms |
| Regras, 40 com histórico | 3,8 ms | |
| Conversas, 20 canais | 3,2 ms | A conta de novos para em 100 |
| Mural | 1,2 ms | |
| Acessos, 40 dentro | 17,5 ms antes, 1,5 ms depois | Lia o histórico inteiro de cada pessoa. Agora há índice só das entradas, e olha as 30 últimas |
| Um canal, tarefas, mensagens, movimentos | menos de 1 ms | |
| Plataforma, 50 de 614 clínicas | 5,7 ms | Um pouco acima: conta gente e módulos clínica por clínica. Aceito, porque é a equipe do Silvea que abre |

## Rotas
Uma pessoa por vez, pela rede local, versão de entrega, 50 pedidos de cada. Meta de p95: 50 ms na leitura, 100 ms na escrita.

| Rota | p50 | p95 | Tamanho sem compressão |
|---|---|---|---|
| Painel da gerência | 7,7 ms | 9,7 ms | 3 KB |
| Painel da recepção | 2,6 ms | 4,6 ms | 2,5 KB |
| Painel de quem atende | 1,6 ms | 2,5 ms | 2 KB |
| Estoque | 5,6 ms | 7,4 ms | 131 KB |
| Conversas | 4,5 ms | 6,4 ms | 55 KB |
| Regras | 5,6 ms | 6,5 ms | 83 KB |
| Acessos | 2,4 ms | 3,2 ms | 17 KB |
| Tarefas abertas, 200 | 2,3 ms | 3,2 ms | 77 KB |
| Um canal, movimentos, mural, mensagens, marca, horários, ajustes | até 2,5 ms | até 3,4 ms | |
| Plataforma, lista | 7,1 ms | 9,6 ms | 34 KB |
| Usar um item do estoque | 2,1 ms | 3,2 ms | |
| Mandar recado, criar tarefa, testar regra | até 1,7 ms | até 3 ms | |

## Muita gente junta
Painel, estoque, conversas e tarefas em 12 clínicas, sem pausa entre um pedido e outro, por 10 segundos. Nenhum erro.

| Pedidos ao mesmo tempo | Por segundo | p50 | p95 |
|---|---|---|---|
| 16 | 898 | 17 ms | 34 ms |
| 40 | 1154 | 34 ms | 55 ms |

Com 40 a máquina está no limite, e o programa que pede, em Python, divide os núcleos com o servidor. Para comparar, 1200 pessoas com um pedido a cada 5 a 10 segundos dão cerca de 160 por segundo. A medida que vale para a meta é a de `docs/CARGA.md`, que ainda não inclui estas rotas.
