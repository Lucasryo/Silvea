# Arquitetura

## O desenho
```
navegador ── CDN (arquivos das telas) 
    └── balanceador ── servidor Silvea (Rust) × 2 ── Postgres 16 principal ── cópia pronta para assumir
```
- **Um programa, dividido em áreas.** Vários programas pequenos custariam rede e operação sem ganho neste tamanho.
- **Um banco para todas as clínicas, separado por linha.** O endereço diz a clínica, a transação diz ao Postgres, e a segurança por linha filtra. Um banco por clínica só se um contrato ou o tamanho exigir: é a célula, com o mesmo programa.
- **Sem Redis e sem fila externa.** Memória do próprio servidor e `LISTEN/NOTIFY` do Postgres bastam. É menos peça para cair.
- **Dois programas na mesma máquina** não são por velocidade: são para trocar versão e perder um deles sem parar a clínica. Contra perder a máquina há a reserva.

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

**Registro de acesso.** O artigo 15 do Marco Civil da Internet (Lei 12.965/2014) manda guardar por seis meses o dia, a hora e o endereço de rede de quem usa o sistema. Mora em `registros_de_acesso`, à parte de tudo acima: uma linha por conta, endereço e hora, com o primeiro e o último pedido, sem dizer o que foi pedido. Nenhum programa lê, nem o painel: o servidor só acrescenta e apaga o que venceu. Quem lê é o dono do banco, e só para cumprir ordem da Justiça. A polícia, a autoridade administrativa e o Ministério Público podem pedir para guardar por mais tempo sem ordem, e em sigilo: copie as linhas para fora antes de vencerem. Entregar, só com a ordem. Cada leitura fica anotada, como pede o Decreto 8.771/2016, artigo 13: quem leu, quando, por quanto tempo e qual arquivo saiu. Cada pessoa lê com o próprio acesso ao banco.

```sql
select u.nome, u.email, r.rede, r.primeira, r.ultima
from registros_de_acesso r join usuarios u on u.clinica_id = r.clinica_id and u.id = r.usuario_id
where r.clinica_id = '...' and r.usuario_id = '...' and r.hora between '...' and '...' order by r.hora;
```

Um servidor só, o que pegar a vez no banco, confere as regras de alerta e avisa os canais. Quem avisa de fora quando a máquina cai continua sendo a batida da vigia.

## Quantas máquinas
Nem um servidor por clínica, nem um para cada coisa. Um sistema geral, uma reserva em outro prédio e a cópia numa terceira empresa.

```
                     ┌── máquina 1, principal: https, balanceador, silvea1, silvea2, Postgres
DNS *.seudominio ────┤              │ cada gravação, cifrada, na hora
                     └── máquina 2, reserva: o mesmo, com o banco só recebendo e o programa parado
                                    │
     as duas escrevem ou leem ──── depósito em outra empresa: cópia de toda noite e cada escrita, em até um minuto
DNS clinica.seudominio ─── célula: o mesmo desenho, só para aquela clínica, quando o contrato ou o tamanho pedir
```

**Por que não um servidor por clínica.** Trinta clínicas e 1200 pessoas gastaram meio núcleo na prova de `docs/OTIMIZACAO.md`. Trinta máquinas dariam trinta bancos para corrigir, copiar, vigiar e trocar de versão, quase todos parados. A separação por linha é conferida pelo banco em toda leitura, e há teste de vizinho em cada rota.

### Os degraus
| Degrau | O que é | Quando sair dele |
|---|---|---|
| 1 | Uma máquina e a cópia fora | Quando houver clínica que não pode esperar a volta pela cópia. É o primeiro contrato que prometa voltar em menos de duas horas, ou a quinta clínica, o que vier antes |
| 2 | Principal e reserva | É onde se fica por muito tempo. Sair quando o processador da principal passar de 50% por 15 minutos no pico das 8h, ou chegar a uns 800 pedidos por segundo. Uma máquina de 4 núcleos atendeu 865 com leitura em 8 ms (`docs/CARGA.md`), o ritmo de umas 6 mil pessoas |
| 3 | As mesmas duas, maiores | O dobro de núcleos e de memória antes de repartir. Sair quando 16 núcleos não bastarem |
| 4 | Banco numa máquina e programa em outras | Só aqui o programa ganha máquina própria. Na prova o banco gastou uma vez e meia o que o programa gastou, então é ele que fica com a maior |
| Célula | O degrau 1 ou 2 só para uma clínica | Contrato que exija banco separado, ou clínica com mais de 300 pessoas ao mesmo tempo: um quarto do que foi medido, e o pico dela viraria o de todas |
| Ouvido | A transcrição em máquina própria | Quando a primeira clínica ligar a consulta falada de verdade. Placa de vídeo, só quando a fila passar de 15 segundos no processador, que é o tamanho de cada pedaço de som |

As duas horas, a quinta clínica, os 50%, os 16 núcleos, as 300 pessoas e os 15 segundos são decisão nossa, não medida. O resto saiu das provas, em máquina dividida e sem internet no meio: refaça na hospedagem escolhida.

**Disco e memória.** Trinta clínicas com seis meses de história ocuparam 2 GB, uns 130 MB por clínica por ano, sem contar exame e foto anexados. Os anexos é que enchem disco: olhe a tela Estrutura, que diz em quantos dias enche.

### O que cai em cada falha
| Falha | Quem sente | Quanto se perde | Em quanto tempo volta |
|---|---|---|---|
| Um dos dois programas cai | Ninguém. A tela ao vivo passa para o outro | Nada | Na hora |
| A reserva cai | Ninguém. A vigia avisa em até 5 minutos | Nada | Sozinha, ao religar. Até 8 GB de escrita ela busca na principal, e daí para trás no depósito |
| A principal cai | Todas as clínicas | De 0 a 3 gravações em 8 quedas medidas com umas mil por segundo. O dia a dia tem dezenas | O tempo de alguém decidir, mais até 3 minutos do roteiro, mais 1 minuto do DNS |
| A rede entre as duas cai, e a principal cai depois | Todas | Até uns 2 minutos: sem a ligação direta, a reserva busca no depósito o que a principal manda a cada minuto. A vigia avisa em até 5 minutos | O mesmo |
| Troca combinada, para manutenção | Todas, de madrugada | Nada | Uns 30 segundos, mais o DNS |
| Alguém estraga um dado | A clínica dele | O que o Desfazer não alcançar. A reserva não ajuda: ela repete o estrago em segundos | Volta pela cópia, para o minuto escolhido |
| As duas máquinas se perdem | Todas | Até 1 minuto | O tempo de uma máquina nova e de baixar a cópia. Ainda não medido na hospedagem de verdade |
| O depósito cai | Ninguém | Nada, enquanto uma das máquinas viver | A escrita espera na principal, até 8 GB. A vigia avisa |
| IA ou ouvido caem | Quem estava usando a ajuda | Nada | O trabalho segue sem ela |

### Como isso foi medido
`entrega/ensaio-reserva.sh`, em 22/12/2026, dois sistemas completos numa máquina de 4 núcleos dividida com outras tarefas. A cada passo, 128 tabelas comparadas linha por linha entre as duas.

- **Pior caso, de propósito:** a rede some, a principal continua confirmando por uns 2 segundos e então morre. O roteiro contou como perdidas as mesmas gravações que faltavam na reserva, e listou a ação do histórico que estava entre elas.
- **Queda comum:** 8 mortes seguidas da principal com 4 ligações gravando sem parar. Seis vezes não faltou nada, duas vezes faltaram 3. O banco voltou a aceitar escrita em 0,25 a 0,5 s, e a máquina antiga se realinhou em uns 3 s, sem copiar tudo. As duas estavam na mesma máquina: numa queda de energia de verdade, o que estava no fio também se perde.
- **De onde vem o tempo do `assume.sh`:** 130 dos 170 segundos são espera de propósito, olhando se a principal ainda manda cópia ao depósito. Se a última gravação que chegou já tem três minutos, ele não espera.
- **Primeira cópia:** 1 GB em 20 s, no teto de 60 MB por segundo.

O que não foi medido: duas máquinas em prédios diferentes, internet de verdade entre elas, DNS mudando e a volta pela cópia com o banco grande.

### O que foi decidido e por quê
- **A reserva confirma depois, não junto.** Se a principal esperasse a reserva para confirmar cada gravação, não se perderia nada, mas a clínica pararia toda vez que a reserva ou a rede entre elas parasse. Seriam duas máquinas para cair em vez de uma.
- **Quem troca é gente.** O motivo está em `entrega/LEIAME.md`. A trava contra duas principais não depende de ninguém lembrar: a antiga pergunta à outra antes de abrir, e a vigia derruba a de história mais velha se as duas se encontrarem.
- **A reserva não atende leitura.** Relatório lendo dela esconderia que a principal passou do ponto, e no dia da troca faltaria máquina.
- **IA por fornecedor, ouvido nosso.** Nenhuma placa de vídeo até o volume justificar.

## Quando crescer
1. Até umas 5 mil pessoas: o degrau 2, com máquina maior no degrau 3.
2. Relatório e painel da direção pesando no pico: uma segunda cópia do banco, só para leitura. A reserva continua só reserva.
3. Histórico passando de 100 milhões de linhas: dividir por mês.
4. Escrita acima de 1000 por segundo: trocar `NOTIFY` por um canal próprio, porque ele faz fila no fechamento da transação.
5. Clínica muito grande: vai para a célula. O roteiro está em `entrega/LEIAME.md`.

## O que ainda precisa de decisão
- Onde hospedar as duas máquinas, em prédios diferentes: a medida e o roteiro estão em `entrega/LEIAME.md`. Dado de saúde pede contrato de tratamento de dados e cópia de segurança testada; Brasil de preferência.
- Assinatura digital ICP-Brasil para receita e prontuário sem papel.
- O repositório é público. Código de produto pago costuma ficar em repositório privado.
