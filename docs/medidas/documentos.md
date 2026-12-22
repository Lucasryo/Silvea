# Medidas de documentos, arcada e infusão

Banco de prova: Postgres 16 local com os ajustes de fábrica, máquina de 4 núcleos dividida com outros trabalhos (carga entre 7 e 13 durante as medidas). Uma clínica com 20 mil pacientes, 200 mil documentos, 100 mil links, 50 mil avisos do paciente (500 esperando), 100 mil folhas de infusão (30 abertas, 4 itens cada), 200 mil checagens e 80 mil versões de arcada.

## Consultas
`auto_explain` nas consultas que o servidor fez de verdade, como `silvea_app`. Meta: até 5 ms.

| Consulta | Tempo | Blocos | Índice |
|---|---|---|---|
| Documentos, primeira página e as seguintes | 0,3 ms | 221 | `documentos_do_dia` |
| Documentos de um dia de 50 dias atrás | 0,8 ms | 389 | `documentos_do_dia` |
| Documentos por situação | 0,4 ms | 258 | `documentos_por_situacao` |
| Documentos para a recepção | 0,3 ms | 246 | `documentos_do_balcao` e `documentos_do_balcao_por_situacao` |
| Documentos do paciente | 0,1 ms | 53 | `documentos_do_paciente` |
| Avisos do paciente, com a anotação de leitura | 1,2 ms, e 5,2 ms numa das medidas | 262 | `avisos_na_fila` |
| Folha de infusão | 0,1 ms | 24 | chave primária |
| Sala com 30 folhas, com alergias e checagens | 1,7 ms | 635 | `infusoes_abertas` |
| Versões da arcada | 0,1 ms | 65 | chave primária |
| Abrir o link com a data | 0,1 ms | 14 | chave primária |
| Enviar a pré-consulta | 0,4 ms | 27 | `aviso_aberto`, `avisos_do_assunto` |

O que a medida mudou:
- `?situacao=rascunho` e `?situacao=cancelado` liam os 200 mil documentos: 84 a 94 ms. O índice por situação resolveu.
- A recepção filtrando por `assinado`, que ela quase não tem, levava 140 ms. O índice só do balcão resolveu.
- Enviar a pré-consulta lia 1.182 blocos, 6,9 ms, para achar aviso já conferido. Com `avisos_do_assunto`, 27 blocos.
- O preço: seis índices em `documentos`, 65 MB para 200 mil linhas.

## De ponta a ponta
10 pessoas pedindo sem pausa, programa otimizado, 10 conexões, contando o cliente em Python. 2.400 pedidos por rota; 1.200 na sala e nos avisos. Metas: leitura p95 até 50 ms, escrita até 100 ms.

| Rota | p50 | p95 | p99 |
|---|---|---|---|
| `GET /documentos` | 6,1 ms | 13,2 ms | 17,9 ms |
| `GET /documentos?paciente_id` | 4,1 ms | 10,3 ms | 14,5 ms |
| `GET /infusoes/{id}` | 4,6 ms | 11,0 ms | 16,2 ms |
| `GET /infusoes/sala` | 14,2 ms | 25,9 ms | 30,5 ms |
| `GET /pacientes/{id}/arcada` | 3,2 ms | 9,4 ms | 13,4 ms |
| `GET /avisos` | 7,9 ms | 14,8 ms | 19,7 ms |
| `PUT /pacientes/{id}/arcada` | 4,4 ms | 11,0 ms | 14,1 ms |
| `POST /documentos` | 6,6 ms | 15,1 ms | 52,4 ms |
| `POST /infusoes/{id}/checagens` | 7 a 11 ms | 14 a 84 ms | 17 a 90 ms |

A checagem foi medida em sete rodadas de 60 pedidos. A tabela mostra seis; a primeira, logo depois de ligar o servidor, deu p95 de 652 ms, fora da meta. Não se repetiu e a causa não foi encontrada.

Sem otimização, a sala deu p95 de 84,5 ms: compare sempre com o programa otimizado.
