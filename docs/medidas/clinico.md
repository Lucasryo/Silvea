# Medidas do clínico

Banco de prova: Postgres 16 local com os ajustes de fábrica, máquina de 4 núcleos dividida com outros trabalhos. Clínica com 20 mil pacientes, 100 mil atendimentos de 3 KB e 50 mil receitas, mais duas clínicas menores no mesmo banco. O texto é sorteado de poucas palavras e comprime bem (3 KB viram 1,25 KB): texto de verdade deve ocupar mais.

## Consultas
`explain (analyze, buffers)` como `silvea_app`, com `app.clinica` definido. Meta: até 5 ms.

| Consulta | Tempo | Blocos | Índice |
|---|---|---|---|
| Tela do atendimento, com a anotação de leitura, a frio | 1,5 ms | 189 | chave primária |
| Rascunho | 0,3 ms | 49 | chave primária |
| Linha do tempo | 0,5 ms | 34 | `atendimentos_do_paciente`, `receitas_do_paciente` |
| Receita com alergias e o que está em uso | 0,1 ms | 17 | chave primária, `alergia_ativa` |
| Busca de medicamento | sem banco | 0 | memória do servidor |

## Salvamento automático
Um dia simulado: 400 consultas, 40 ao mesmo tempo, 60 salvamentos cada, com o texto crescendo até 3 KB e `checkpoint` a cada 2400.

| | WAL por salvamento | Atualização HOT | Tabela principal |
|---|---|---|---|
| Antes: texto, marcas e exame juntos | 1750 B | 86% | 352 MB |
| Só a parte que mudou | 1715 B | 87% | 352 MB |
| Só a parte que mudou, `fillfactor` 90 | 1680 B | 88% | 352 MB |
| **Ficou**: isso e `toast_tuple_target` 256 | **1380 a 1430 B** | **100%** | **47 MB**, e 296 MB de texto à parte |

- Mandar só a parte que mudou quase não ajuda sozinho. Vale junto com o texto fora da linha, porque aí a marca que não mudou não é regravada.
- `fillfactor` de 50 a 80 aumentava a tabela em 33% a 100% e não baixava mais o WAL.
- O preço: a linha do tempo lê mais blocos para buscar o começo de cada texto. Com 5 consultas, 17 blocos e 0,18 ms viraram 56 blocos e 0,30 ms.
- **Rascunho não publica evento.** `NOTIFY` põe em fila o fechamento de todas as transações: com 20 conexões salvando, 6500 por segundo viram 770.
- Rascunho também não grava histórico: abrir, ler, encerrar e emendar gravam.

## De ponta a ponta
10 pessoas pedindo sem pausa, programa sem otimização de compilação, 8000 pedidos em 3,4 s, contando o cliente em Python.

| Rota | p50 | p95 | p99 |
|---|---|---|---|
| `PUT /atendimentos/{id}/rascunho` | 4,2 ms | 7,9 ms | 11,8 ms |
| `GET /atendimentos/{id}` | 3,7 ms | 7,0 ms | 9,9 ms |
| `GET /pacientes/{id}/linha` | 4,1 ms | 7,4 ms | 10,5 ms |
| `GET /medicamentos?busca` | 1,7 ms | 4,0 ms | 7,4 ms |

## Idas ao banco, contando abrir e fechar
Ler, salvar rascunho, criar e gravar receita: 3. Abrir, encerrar e emendar: 3 ou 4. Assinar receita: 5, porque trava o paciente antes de reler as alergias. O PIN soma as dele.
