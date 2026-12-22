# Medidas do financeiro

22/12/2026, nesta máquina de 4 núcleos. Banco `silvea_financeiro`, 1,2 GB: 30 clínicas, cada uma com 10 profissionais, 5 mil pacientes e um ano de movimento (31 mil lançamentos, 30 mil atendimentos, 32 mil compromissos, 3 mil orçamentos). `explain (analyze, buffers)` com os comandos do próprio servidor, como `silvea_app`, com os dados em memória.

## Consultas
| O quê | Antes | Depois | O que mudou |
|---|---|---|---|
| Direção: agenda, orçamentos, autorizações e meta | 89 ms | 2,8 ms | índice `compromissos_do_dia` com as colunas da conta e os instantes do período calculados antes |
| Direção: dinheiro de dois meses, 5 mil lançamentos | | 2,5 a 3 ms | sai do índice `lancamentos_por_dia`, sem abrir a tabela |
| Lista de orçamentos, 50 por página | 13 ms | 0,7 ms | corta a página antes de juntar paciente e contatos |
| Quadro de orçamentos, 282 cartões | | 5,4 ms | no limite da meta; são até 400 cartões numa ida |
| Atendimentos do mês da clínica, 2500 linhas | | 4,3 ms | o Rust escolhe a regra e soma |
| Resto do mês do repasse: regras, ajustes, fechamento | | 0,7 ms | uma consulta só |
| Caixa, 100 linhas | | 0,8 ms | |
| Somas do caixa, um mês | | 0,5 ms | |
| Somas do caixa, um ano, 31 mil linhas | | 7 ms | acima da meta de 5 ms, aceito: é rara |
| Autorizações, orçamento inteiro, preços | | até 0,8 ms | |

Com a segurança por linha, comparar a coluna com uma conta de fuso (`at time zone`) dentro do `join` não entra no índice: o banco lê o ano inteiro da clínica. Os instantes prontos num `with ... as materialized` resolvem.

## Servidor inteiro
Um pedido por vez, 200 vezes, pela rede local. Programa com otimização 2, não a versão de entrega.

| O quê | p50 | p95 |
|---|---|---|
| `/direcao` | 5,8 a 6,6 ms | 7,4 ms |
| `/repasses` | 7 ms | 9 ms |
| `/repasses/{id}/linhas` | 6 ms | 7 ms |
| `/orcamentos/quadro`, 169 KB | 7 ms | 9 ms |
| `/orcamentos` | 2,4 ms | 3,2 ms |
| `/caixa`, um mês | 2 ms | 3 ms |
| `/caixa`, um ano | 8 ms | 9 ms |
| Lançar, confirmar, montar e enviar orçamento (100 de cada) | 2 a 3 ms | até 7 ms |
| Fechar orçamento em uma parcela | 3 ms | 43 ms |
| `/direcao`, 20 pessoas juntas | 30 ms | 52 ms, 597 por segundo |

Leitura usa 4 idas ao banco contando abrir e fechar a transação. `/repasses` com linha sem regra usa 5: é o caso raro, e o mês não fecha enquanto ele existir.

## Fechar o mês
Fechar 2500 atendimentos levou 3,7 s na primeira medida, com a fila da clínica presa. A junção com a tabela recém-escrita, ainda sem estatística, escolhia um plano ruim. Com os pares prontos são 100 a 155 ms, já com a conferência do PIN. Enquanto isso, quem confirma pagamento ligado a atendimento na mesma clínica espera.

## Um índice só na agenda
`compromissos_do_dia` passou a levar profissional, situação e fim, e o índice separado da direção saiu. Medido com 10 clínicas de 60 mil compromissos, 600 por semana, três voltas de 25 leituras alternando os dois jeitos:

| Mediana de cada volta | Sem as colunas | Com as colunas |
|---|---|---|
| Agenda do dia | 0,34 ms | 0,34 a 0,36 ms |
| Agenda da semana | 1,5 a 2,1 ms | 1,9 a 2,4 ms |
| Agenda de 6 semanas | 11,5 a 12,7 ms | 12,0 a 12,7 ms |
| Direção, dois períodos de 30 dias | 33 a 37 ms | 3,8 a 4,0 ms |

Contra os dois índices juntos, marcar 20 mil horários caiu de 635 a 670 ms para 504 a 586 ms. O índice sozinho cresce de 7 para 55 MB, porque com colunas a mais o banco não junta chaves iguais. Os dois somavam 62 MB.

## Valor fixo no mês do atendimento
As linhas do mês agora vêm por `mes` ou `mes_feito`, cada um com seu índice: 2739 linhas de uma clínica em 2,3 a 3 ms, as 249 de uma pessoa em 0,4 ms.
