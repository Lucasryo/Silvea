# Da compra ao trigésimo dia

Como uma clínica chega à Silvea e segue sozinha. O que cada tela faz está em `docs/PRODUTO.md`, e as rotas, em `docs/API.md`.

## A ideia
Não há lista de tarefas. A Silvea faz três perguntas, monta o primeiro dia com as respostas e, depois, mostra **uma coisa por vez, na hora em que ela serve**. Nada se marca à mão: cada marco se reconhece pelo que aconteceu na clínica. O que não interessa se dispensa num toque e não volta. No fim do primeiro mês tudo isto some, e fica a Ajuda.

O desenho segue o que dá certo hoje: levar ao primeiro resultado de verdade em vez de passear pelas telas, mostrar a cada cargo só o que é dele, trazer os pacientes antes de configurar e ter gente por perto na primeira semana.

## As três respostas
| Pergunta | Respostas | O que muda |
|---|---|---|
| Quem trabalha com você? | Só eu, eu e uma secretária, uma equipe | O plano, o jeito da clínica, as salas e o passo da equipe |
| Quem paga a consulta? | O paciente, o convênio, os dois | O passo do convênio, e se convênio aparece no primeiro dia |
| De onde você vem? | Começando agora, de outro sistema | Quem vem de outro sistema traz os pacientes antes de tudo |

- São três toques, numa tela só, na abertura. Médico com secretária entra como equipe, e a tela diz por quê.
- Clínica criada pelo painel responde ao entrar pela primeira vez. Dá para mudar a resposta enquanto o primeiro dia durar.
- Enquanto o pagamento se confirma, a página mostra o primeiro dia que as respostas montaram e aceita o preço da consulta: dito ali, o passo dos preços já aparece pronto, com o valor à vista. O endereço e o documento ditos na compra também já vêm escritos no passo do papel (`web/src/primeiro/compra.ts`).
- A hora da clínica vem do estado dito na compra, e os feriados nacionais já nascem fechados: ninguém pergunta.
- A resposta também escolhe o plano: fica o que a pessoa já tinha escolhido, se couber, e senão o menor que cabe (`planoPara`, em `web/src/primeiro/respostas.ts`).
- Tudo mora no servidor: outro dia, em outro aparelho, continua de onde parou.

## Primeiro dia
Um passo por vez, já preenchido, para confirmar num toque: trazer os pacientes (só quem vem de outro sistema), horário, preços, convênio (só quem atende), equipe (só quem tem), primeiro horário marcado e o que sai no papel. **Meta: do pagamento ao primeiro horário em menos de 10 minutos e no máximo 15 toques**, no celular também.

O menu do primeiro dia só tem o que se usa (`web/src/primeiro/enxuto.ts`): o resto continua na busca, e volta inteiro com a primeira consulta encerrada ou na segunda semana. Convênio só aparece para quem atende: quem disse particular não o vê nem depois, até cadastrar um.

A planilha de pacientes não perde coluna calada: o que não entra aparece por nome antes de confirmar e no fim. Alergia e remédio em uso vão para a ficha com o aviso de conferir, e coluna que fala de alergia, remédio ou convênio só fica de fora com um sim. Célula vazia quer dizer que ninguém perguntou, nunca que não tem. O convênio escrito na planilha se liga sozinho ao da lista quando o nome é o mesmo. No passo do papel, o telefone é opcional, e o campo que falta diz o que falta.

Depois, a **consulta de ensaio**: chegar, escrever, receitar e receber com um paciente inventado. Ela não chama o servidor, leva o selo de ensaio do começo ao fim e fecha num toque. A recepção ensaia só chegar e receber. Mora em `/ensaio`, e o teste cobra que a tela não saiba falar com o servidor.

## Primeira semana
Um cartão só, em Hoje. Quem escolhe é `web/src/primeiro/vez.ts`, na ordem do que mais trava:

| O que mostra | Para quem | Quando |
|---|---|---|
| Continuar o primeiro dia | Gerência | Até o primeiro horário marcado |
| Criar o PIN, pôr o registro | Quem assina | Até existir |
| Consulta de ensaio | Quem atende e a recepção | Até encerrar a primeira consulta de verdade |
| Conferir o papel | Quem assina | Saiu a primeira receita e falta endereço ou documento |
| A primeira guia de convênio | Quem cuida das guias | Há guia pronta de um atendimento de verdade, até digitar a primeira no portal da operadora |
| Fechar o dia | Quem recebe | Fim do dia, com dinheiro recebido, até fechar o primeiro |
| Chamar a equipe | Gerência | Três consultas encerradas e uma pessoa só |
| Entrada em dois passos | Gerência | Terceiro dia em diante |

## Dias 7, 14 e 30
No mesmo cartão, a gerência vê o que a clínica já fez, em números que só ela vê, e **uma** sugestão do que ligar agora, escolhida pelo que ainda não usa. Depois do dia 45 não há mais cartão.

## Cartas
| Carta | Quando | Botão |
|---|---|---|
| Boas-vindas | O pagamento entrou | A clínica |
| Dia 1 | Dia seguinte, de manhã | O passo em que parou |
| Dia 3 | Só se ainda não marcou ninguém | O passo em que parou |
| Dia 7 e dia 30 | Só para e-mail confirmado | Hoje, com os números |

Vão só para quem abriu a clínica, sem nome nem número dela. Toda carta tem um link que para as próximas num toque, sem entrar. Contam no teto de e-mails do dia, e a carta que perdeu o sentido não sai.

## Do lado da Silvea
Em Chegada, o painel mostra em que passo cada clínica está, há quanto tempo ninguém mexe nela e as três respostas, sem nada de paciente. Ao lado, uma mensagem pronta de WhatsApp para a pessoa da Silvea ler, ajustar e mandar. Quem pagou e não marcou ninguém em três dias vira alerta.

## Ajuda
Toda tela daqui tem Falar com a Silvea, e a mensagem já começa dizendo em que passo a pessoa está.
