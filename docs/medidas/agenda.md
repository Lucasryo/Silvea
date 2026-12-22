# Medidas da agenda

22/12/2026, nesta máquina de 4 núcleos, com outros programas compilando ao lado. Banco `silvea_agenda`: 30 clínicas parecidas, cada uma com 20 mil pacientes e 60 mil compromissos (600 mil e 1,8 milhão no total, 2,4 GB). `explain (analyze, buffers)` como `silvea_app`, com `app.clinica` definido.

## Consultas
| O quê | Antes | Depois | O que mudou |
|---|---|---|---|
| Agenda da semana, 600 compromissos | 18,2 ms com `jsonb_agg`, 5,8 ms com `json_agg` | 2,7 ms | o banco devolve linhas e o Rust monta o JSON |
| Agenda do dia, 120 compromissos | | 0,7 ms | |
| Agenda de 6 semanas, 3600 compromissos | | 12 a 13 ms | acima da meta de 5 ms, aceito: é rara e fica em memória |
| Equipe, salas, tipos e bloqueios da semana | | 0,7 ms | uma consulta só |
| Bloqueios da semana | 0,12 ms | 0,05 ms | índice pelo fim, não pelo início |
| Busca `maria` | 33 ms juntando e ordenando, 41 ms com `like` | 0,3 ms | a palavra guarda o nome: a página sai do índice em ordem |
| Busca `maria silva` | 6,3 ms | 1,7 ms | quem tem a segunda palavra é juntado uma vez |
| Busca `maria zz`, ninguém | 9,2 ms | 0,4 ms | o mesmo |
| Lista inteira, telefone, CPF, página no fundo | | até 0,3 ms | mesmo índice, sem `offset` |
| Ficha com o próximo horário | | 0,04 ms | |
| Vagas em 7 dias | | 0,7 + 0,5 ms | duas consultas e conta em Rust |
| Marcar, com choque, bloqueio e chaves | | 2,1 ms | |

Os números valem com plano próprio e com plano genérico: as conexões guardam o comando.

## Servidor inteiro
Pedidos pela rede local, versão de entrega, 20 conexões no banco.

| O quê | Resultado |
|---|---|
| Semana fora da memória, um pedido por vez | p50 9 ms, p95 17 ms |
| Semana em memória, 40 juntos | 5253 por segundo, p95 12 ms, 290 KB cada (46 KB com brotli) |
| Semana que não mudou, 304 | 39 mil por segundo, p95 1,5 ms |
| 1200 pedindo a semana no mesmo instante | todos atendidos, 30 leituras no banco, p95 764 ms |
| 1200 marcações em 30 clínicas com 1200 telas abertas | 419 por segundo, p95 132 ms, zero erro, 48 mil de 48 mil avisos entregues |
| Do pedido até a última das 40 telas da clínica | p50 12 ms, p95 25 ms |
| Memória com 1200 telas abertas | 243 MB antes, 87 MB depois (servidor recém-ligado); 179 MB depois da carga toda |
| Acesso cortado direto no banco, sem aviso | tela fechada em 13 s na medida, 40 s no pior caso |

A memória por tela ia quase toda para a tabela de rotas, que o axum refazia a cada conexão. `into_make_service` em `silvea/src/main.rs` resolve.

O cliente do teste é um programa só, em Python, e divide os núcleos com o servidor e o banco: nos testes com muita gente junta, parte da demora é dele. A medida que vale para a meta é a de `docs/CARGA.md`.

## Duas pessoas no mesmo horário
A regra de choque sozinha deixa dois pedidos juntos travarem um ao outro, e o banco só desfaz depois de 1 segundo. Por isso marcar, mudar de lugar e bloquear entram numa fila por clínica (`fila_da_agenda`), que dura a transação. Oito conexões disputando os mesmos horários de uma clínica por 8 segundos:

| | Travas cruzadas | Tentativas | Espera média |
|---|---|---|---|
| Só a regra de choque | 27 | 4039 | 18,7 ms |
| Com a fila | 0 | 20354 | 3,1 ms |
