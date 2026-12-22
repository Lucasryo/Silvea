# Arquitetura

## O desenho
```
navegador ── CDN (arquivos das telas) 
    └── balanceador ── servidor Silvea (Rust) × 2 ── Postgres 16 principal ── cópia pronta para assumir
```
- **Um programa, dividido em áreas.** Vários programas pequenos custariam rede e operação sem ganho neste tamanho.
- **Um banco para todas as clínicas, separado por linha.** O endereço diz a clínica, a transação diz ao Postgres, e a segurança por linha filtra. Um banco por clínica só se um contrato exigir: o mesmo programa atende.
- **Sem Redis e sem fila externa.** Memória do próprio servidor e `LISTEN/NOTIFY` do Postgres bastam. É menos peça para cair.
- **Dois servidores** não são por velocidade: são para trocar versão e perder uma máquina sem parar a clínica.

## A conta de 1200 pessoas
Pessoa em clínica faz um pedido a cada 5 a 10 segundos. São 120 a 240 pedidos por segundo, com pico de umas 5 vezes isso às 8h. O que pesa não é a conta, é:

| Aperto | Saída |
|---|---|
| 1200 telas abertas esperando novidade | uma conexão leve por tela, sem ocupar banco nem vaga |
| 1200 pessoas não podem ser 1200 conexões no Postgres | 20 conexões por servidor, usadas por milissegundos |
| Todas entrando às 8h, e senha é conta pesada | fila própria, com metade dos núcleos |
| Um horário mudou e 40 telas pedem de novo | o servidor lê uma vez e entrega pronto a todas |
| Pico acima do previsto | recusa rápida, e a tela tenta de novo sozinha |

O resultado medido está em `docs/CARGA.md`.

## Como se vigia
Cada servidor escreve um pulso por minuto no banco: pedidos, falhas, recusas, tempo da maioria, telas e conexões. Só contas, nunca endereço pedido, pessoa ou texto. A falha leva o desenho da rota. Os roteiros de `entrega/` anotam a última cópia, a última prova, a vigia e a troca de versão. A tela Sistema do painel junta tudo. 

Fora do pulso, três coisas ficam escritas. Medida de cada rota por hora, em faixas de tempo, de todos os pedidos. Registro de cada pedido que falhou, demorou, foi recusado ou esbarrou em lotação, e um em cada tantos normais, por 14 dias. E o erro agrupado pela origem, pelo lugar e pelo texto já limpo. Antes de gravar, `nucleo::diario` tira do texto o que está entre aspas e os números, para nome, CPF e telefone não chegarem ao painel. Tudo isso junta na memória e vai ao banco em lote: o pedido da pessoa não espera, e se o banco cair a fila tem tamanho máximo.

Um servidor só, o que pegar a vez no banco, confere as regras de alerta e avisa os canais. Quem avisa de fora quando a máquina cai continua sendo a batida da vigia.

## Quando crescer
1. Até umas 5 mil pessoas: mais processador no banco e mais um servidor.
2. Relatório e painel da direção: cópia de leitura.
3. Histórico passando de 100 milhões de linhas: dividir por mês.
4. Escrita acima de 1000 por segundo: trocar `NOTIFY` por um canal próprio, porque ele faz fila no fechamento da transação.
5. Clínica muito grande: vai para um banco só dela, com o mesmo programa.

## O que ainda precisa de decisão
- Onde hospedar: a medida e o roteiro estão em `entrega/LEIAME.md`. Dado de saúde pede contrato de tratamento de dados e cópia de segurança testada; Brasil de preferência.
- Assinatura digital ICP-Brasil para receita e prontuário sem papel.
- O repositório é público. Código de produto pago costuma ficar em repositório privado.
