# Teste de carga: 1200 pessoas ao mesmo tempo

22/12/2026, commit `a0cd051`, programa final. Máquina de 4 núcleos e 15 GB que rodava ao mesmo tempo o servidor, o Postgres, o próprio teste e a compilação de outra parte do projeto. Um servidor só, 20 conexões no banco.

Banco: 30 clínicas, 150 mil pacientes, 410 mil horários, 301 mil atendimentos, 1,4 GB. Tudo inventado.

| Situação | Pedidos por segundo | Leitura p95 (meta 50) | Escrita p95 (meta 100) | Aviso ao vivo p95 | Erros | Memória (meta 300) |
|---|---|---|---|---|---|---|
| Dia normal: um pedido a cada 5 a 10 s | 175 | 4,2 ms | 22,5 ms | 8,0 ms | 0 | 183 MB |
| Correria: cinco vezes mais rápido | 865 | 8,3 ms | 15,6 ms | 13,6 ms | 0 | 255 MB |

p95 é o tempo em que 95 de cada 100 pedidos já tinham voltado. O mais lento é assinar com PIN (p95 de 37 a 92 ms), pesado de propósito: é o que protege o PIN se alguém copiar o banco.

## Todo mundo entrando no mesmo segundo
1200 de 1200 dentro em 10,9 s, sem recusa. A última pessoa esperou 9,9 s. Quem já estava trabalhando não sentiu: p95 de 2,2 ms.
Mais núcleos encurtam essa espera na mesma proporção. Baixar o custo da senha também encurtaria, e não vamos fazer isso.

## O que este teste não prova
- Rede de verdade, https e celular: tudo correu dentro da mesma máquina.
- Financeiro, operação, documentos, arcada e infusão: ainda não estão na mistura.
- Horas seguidas de uso. Cada rodada durou 40 segundos depois da chegada.
- Hospedagem escolhida. Refaça lá antes de abrir para clínicas.

## Refazer
```
carga semear
carga rodar
carga rodar --ritmo 5
carga rodar --so entrar
```
