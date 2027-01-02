# Da compra ao trigésimo dia

Como uma clínica chega à Silvea e segue sozinha. O que cada tela faz está em `docs/PRODUTO.md`, e as rotas, em `docs/API.md`.

## A ideia
Não há lista de tarefas. A Silvea faz três perguntas, monta o primeiro dia com as respostas e, depois, mostra **uma coisa por vez, na hora em que ela serve**. Nada se marca à mão: cada marco se reconhece pelo que aconteceu na clínica. O que não interessa se dispensa num toque e não volta. No fim do primeiro mês tudo isto some, e fica a Ajuda.

O desenho segue o que dá certo hoje: levar ao primeiro resultado de verdade em vez de passear pelas telas, mostrar a cada cargo só o que é dele, trazer os pacientes antes de configurar e ter gente por perto na primeira semana.

## As três respostas
| Pergunta | Respostas | O que muda |
|---|---|---|
| Quem trabalha com você? | Só eu, eu e uma secretária, uma equipe | O plano que vem marcado, o jeito da clínica, as salas e o passo da equipe |
| Quem paga a consulta? | O paciente, o convênio, os dois | O passo do convênio, e se convênio aparece no primeiro dia |
| De onde você vem? | Começando agora, de outro sistema | Quem vem de outro sistema traz os pacientes antes de tudo |

- São três toques, numa tela só, na abertura. Médico com secretária entra como equipe, e a tela diz por quê.
- Clínica criada pelo painel responde ao entrar pela primeira vez. Dá para mudar a resposta enquanto o primeiro dia durar.
- Enquanto o pagamento se confirma, a página mostra o primeiro dia que as respostas montaram e aceita o preço da consulta: dito ali, o passo dos preços já aparece pronto, com o valor à vista. O endereço e o documento ditos na compra também já vêm escritos no passo do papel (`web/src/primeiro/compra.ts`).
- A hora da clínica vem do estado dito na compra, e os feriados nacionais já nascem fechados: ninguém pergunta.
- A resposta também marca o plano: fica o que a pessoa escolheu de propósito, se couber, e senão o menor que cabe (`planoPara`, em `web/src/primeiro/respostas.ts`). O contrário não vale: o plano nunca muda a resposta. "Só eu" num plano maior continua "só eu", e num plano em que a equipe não cabe a tela avisa e espera a pessoa escolher.
- Na tela do acesso, a compra pede o WhatsApp e diz para quê: uma pessoa da Silvea ajuda quem parou. Ele aparece em Chegada.
- Tudo mora no servidor: outro dia, em outro aparelho, continua de onde parou.

## Primeiro dia
Um passo por vez, já preenchido, para confirmar num toque: trazer os pacientes (só quem vem de outro sistema), horário, preços, convênio (só quem atende), equipe (só quem tem), primeiro horário marcado e o que sai no papel. **Meta: do pagamento ao primeiro horário em menos de 10 minutos e no máximo 15 toques**, no celular também. Clínica com planilha, secretária e um segundo médico: até 20 toques.

O menu do primeiro dia só tem o que se usa (`web/src/primeiro/enxuto.ts`): o resto continua na busca, e volta inteiro com a primeira consulta encerrada ou na segunda semana. Convênio só aparece para quem atende: quem disse particular não o vê nem depois, até cadastrar um.

Na planilha de pacientes nada se perde e nada se inverte. Toda aba com gente é lida, e a que ficou de fora aparece com o motivo antes de confirmar. A linha de título antes do cabeçalho é pulada. Coluna que não tem campo entra na ficha em "Trouxe do outro sistema", com o nome inteiro e o texto dela, e só quem lê prontuário abre: a recepção vê apenas o que a coluna e o valor provam ser do cadastro. Coluna que a Silvea não reconhece vira pergunta de um toque antes de confirmar (Alergia, Remédio, Saúde, Cadastro, Deixar só guardado), e uma resposta pode valer para todas. Cabeçalho em duas linhas é lido junto. Título, total e cabeçalho repetido não viram paciente: ficam na lista, com o motivo. Célula que fala de alergia, reação ou "não pode", venha da coluna que vier, entra como "pode ser alergia, confira", e nunca como remédio em uso. Só se junta sozinho com CPF igual, ou nome e nascimento iguais; o que parece repetido pergunta antes, e nascimento diferente são duas pessoas. Célula vazia quer dizer que ninguém perguntou, nunca que não tem. O convênio escrito na planilha se liga sozinho ao da lista quando o nome é o mesmo. No passo do papel, o telefone é opcional, e o campo que falta diz o que falta.

No passo do convênio, os que a planilha cita pelo nome de sempre já vêm marcados, e um toque tira. Quem só atende por convênio e seguiu sem preço diz ali também quanto a consulta custa sem convênio: o valor do convênio é guardado no serviço, e sem serviço com preço ele se perderia.

Dar acesso a quem atende e pô-lo na agenda é uma janela só: o registro no conselho entra junto com o nome e o e-mail, o motivo que a tela já sabe vem escrito ao lado do PIN, e copiar o recado fecha a janela. Se o plano encher no meio, o que se escreveu fica guardado na aba, e ao sair de Meu plano a tela oferece continuar. Quem só atende por um convênio já tem ele marcado na ficha nova.

Na primeira consulta de quem veio de outro sistema, ao lado de "Primeira vez aqui" aparecem os remédios que usava, as alergias a conferir e a última evolução (`web/src/pacientes/Trouxe.svelte`).

Depois, a **consulta de ensaio**: chegar, escrever, receitar e receber com um paciente inventado. Ela não chama o servidor, leva o selo de ensaio do começo ao fim e fecha num toque. A recepção ensaia só chegar e receber. Mora em `/ensaio`, e o teste cobra que a tela não saiba falar com o servidor.

## Primeira semana
Um cartão só, em Hoje. Quem escolhe é `web/src/primeiro/vez.ts`, na ordem do que mais trava:

| O que mostra | Para quem | Quando |
|---|---|---|
| Continuar o primeiro dia | Gerência | Até o primeiro horário marcado |
| Criar o PIN, pôr o registro | Quem assina | Até existir |
| Consulta de ensaio | Quem atende e a recepção | Até encerrar a primeira consulta de verdade |
| Conferir o papel | Quem assina | Saiu a primeira receita e falta endereço ou documento |
| A primeira guia de convênio | Quem cuida das guias | Há guia pronta de um atendimento de verdade, até digitar a primeira no portal da operadora. Passados dois dias, desce para o fim da fila e não tapa o resto |
| Fechar o dia | Quem recebe | Fim do dia, com dinheiro recebido, até fechar o primeiro |
| Chamar a equipe | Gerência | Três consultas encerradas e uma pessoa só |
| Entrada em dois passos | Gerência | Terceiro dia em diante |

## Dias 7, 14 e 30
No mesmo cartão, a gerência vê o que a clínica já fez, em números que só ela vê, e **uma** sugestão do que ligar agora, tirada do que ainda não usa. Cada dia tem as suas (`sugestao`, em `vez.ts`):

| Dia | Assunto | Na ordem |
|---|---|---|
| 7 | A porta | Entrada em dois passos, paciente marcando sozinho |
| 14 | O dinheiro | Guia esperando há uma semana, Pix do banco, primeiro fechamento do caixa |
| 30 | A equipe e os números | Acesso de quem ainda não tem, relatórios |

O que já se usa não aparece, e o recusado não volta: nem em outro marco, nem como cartão solto. Sem o que sugerir, ficam os números. Quem só atende por convênio não ouve de Pix nem de caixa. Depois do dia 45 não há mais cartão.

## Cartas
| Carta | Quando | Botão |
|---|---|---|
| Boas-vindas | O pagamento entrou | A clínica |
| Dia 1 | Dia seguinte, de manhã | O passo em que parou. Com horário marcado, o ensaio, só para quem ainda não ensaiou |
| Dia 3 | Só se ainda não marcou ninguém | O passo em que parou |
| Dia 7 e dia 30 | Só para e-mail confirmado | Hoje, com os números |

Vão só para quem abriu a clínica, sem nome nem número dela. Toda carta tem um link que para as próximas num toque, sem entrar. Contam no teto de e-mails do dia, e a carta que perdeu o sentido não sai.

## Do lado da Silvea
Em Chegada, o painel mostra em que passo cada clínica está, há quanto tempo ninguém mexe nela e as três respostas, sem nada de paciente. Ao lado, uma mensagem pronta de WhatsApp para a pessoa da Silvea ler, ajustar e mandar. Quem pagou e não marcou ninguém em três dias vira alerta. Quem só atende por convênio chega com a primeira consulta encerrada: a operadora paga semanas depois, e isso não é estar parado.

## Ajuda
Toda tela daqui tem Falar com a Silvea, e a mensagem já começa dizendo em que passo a pessoa está.
