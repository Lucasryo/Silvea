# O produto inteiro

O que a Silvea faz por quem trabalha na clínica, e as decisões que valem para todas as áreas. `PLANO.md` diz a ordem, `API*.md` o contrato.

## Quem usa e o que precisa resolver sem pedir ajuda

| Pessoa | Precisa |
|---|---|
| Recepção | Marcar, remarcar, encaixar, receber quem chega, cobrar, dar recibo e comprovante, trocar o tipo ou o profissional, imprimir agenda e ficha, e **desfazer** qualquer um desses passos |
| Profissional | Ver o que mudou desde a última vez, escrever, prescrever, pedir exame, emitir documento, assinar com o próprio certificado, corrigir sem apagar o que já assinou |
| Enfermagem | Triagem, checagem de infusão, material usado, passagem do turno |
| Financeiro | Caixa, estorno, contas, repasse, recibo, nota, glosa, fechar e **reabrir** o mês com registro |
| Gerência e dona | RDO do dia e do mês, relatórios, nota dos pacientes, quem fez o quê, regras, módulos, equipe |
| Contador | Notas, recibos e movimento do mês num arquivo só |
| Paciente | Link no celular: chegada, pré-consulta, documento, orçamento, comprovante, opinião |
| Nós | Criar clínica, plano, módulos, ajuda, sem ver paciente |

## Desfazer

A reclamação mais comum de clínica é não conseguir voltar um passo. Aqui, **toda ação ou se desfaz, ou diz antes que não se desfaz e o que fazer no lugar**.

1. Depois de cada ação a tela mostra "Desfazer" na hora. Passado esse momento, o passo continua na história do horário, do paciente e do lançamento, com o mesmo botão.
2. Antes de desfazer, a pessoa vê **o que volta, o que fica e o que vai junto**. Nada acontece em cadeia sem aparecer nessa lista.
3. O que depende um do outro se desfaz junto, na ordem certa e numa transação só, se a pessoa aprovar. Exemplo: desfazer a chegada de quem já pagou mostra o pagamento e oferece o estorno.
4. Desfazer também se desfaz (refazer), enquanto ninguém mexeu depois.
5. Nada é apagado: o histórico guarda o que foi feito, quem desfez, quando e por quê.
6. Se alguém mexeu depois, não passa por cima: explica o que mudou e oferece o caminho.

| Peso | Pede | Exemplos |
|---|---|---|
| Leve | um toque | chegada, confirmação, chamada, falta, troca de horário, profissional, sala, tipo ou convênio, encaixe, tarefa, recado, lista de espera |
| Com motivo | motivo | cancelamento, atendimento aberto na pessoa errada, finalizado sem evolução, orçamento fechado ou recusado, uso de estoque, produção, cadastro juntado |
| Forte | PIN e motivo | recebimento, estorno, desconto, repasse fechado, recibo, nota fiscal, documento emitido, receita assinada, desligar pessoa |

**O que por lei não volta** tem saída própria, sempre no mesmo lugar do botão:
- Os modelos e as frases da consulta são os da profissão de quem atende.
- Evolução encerrada: adendo, ou "registrada no paciente errado", que risca com motivo e continua legível para auditoria.
- Receita e documento assinados: cancelar e fazer outro já preenchido com o mesmo conteúdo.
- Nota fiscal: cancelar no prazo do município ou substituir.
- Recibo: cancelar com motivo e emitir outro. O número não se repete.
- Mensagem já enviada ao paciente: o sistema diz que já saiu e prepara a correção.

Quem fez desfaz o próprio passo no mesmo dia. Passo de outra pessoa ou de outro dia pede `DesfazerDosOutros`.

## Papel

Todo documento sai do servidor em PDF, igual na tela, no e-mail, na impressora e na assinatura.
- Uma casa só: `servidor/crates/papel`, com Typst dentro do servidor. Texto de pessoa entra como **dado**, nunca como código do modelo.
- Timbre com a marca Silvea e, da clínica, nome, CNPJ, CNES, endereço, telefone. Rodapé com página, código e QR de conferência. Fonte embutida, PDF marcado para leitor de tela, bom em preto e branco e em papel já timbrado.
- A4, A5 e bobina de 80 mm onde fizer sentido (comprovante, recibo, senha).
- Documento emitido é o arquivo guardado, com o hash dele. Reimprimir devolve o mesmo arquivo.

| Família | Peças |
|---|---|
| Clínico | receita simples, receita de controle especial em duas vias, atestado de afastamento, comparecimento, acompanhante, aptidão, laudo, relatório, pedido de exame, encaminhamento, orientações, termo, folha de infusão, plano da arcada |
| Recepção | comprovante de agendamento, agenda do dia e da semana, ficha do paciente, ficha de atendimento em branco, etiqueta, senha |
| Dinheiro | recibo, segunda via, recibo anual para o imposto de renda, orçamento, demonstrativo de repasse, comprovante de estorno |
| Gestão | RDO, relatórios, histórico |

**Controlados.** O sistema classifica a receita, monta a de controle especial em duas vias e confere quantidade e validade com o que a clínica configurou. Notificação A e B em papel é talonário: o sistema registra o número. A versão eletrônica só vale emitida por sistema ligado ao SNCR da Anvisa (RDC 1.000/2025), então fica desligada até haver essa ligação, e a tela diz isso. Antes de assinar, a tela diz o que a farmácia aceita pelo celular e até que dia. De 04/03/2027 em diante, antibiótico, GLP-1 e controle especial saem em papel, em duas vias para assinar à mão, até a Silvea receber o número da Anvisa.

**Identificação** (Resolução CFM 2.381/2024): nome, CRM com UF, RQE quando houver, nome e CPF do paciente, data, contato e endereço do profissional. Na receita e na prescrição sai também o endereço do paciente, e no animal o nome, o CPF e o endereço do tutor. O que faltar é pedido antes de emitir, uma vez, e fica no cadastro.

## Assinatura com certificado A1

- O profissional envia o arquivo `.pfx` e a senha **uma vez**, no perfil. O servidor abre, confere titular, CPF, validade e cadeia ICP-Brasil, e mostra quem é antes de guardar. A senha do arquivo não é guardada.
- A chave fica cifrada com duas metades: a do servidor (`SILVEA_COFRE`, fora do banco) e o **PIN da pessoa**. Quem tiver só o banco, só o servidor ou os dois sem o PIN não assina. Trocar o PIN sabendo o antigo leva o certificado junto; esqueceu o PIN, envia o certificado de novo.
- Assinar pede o PIN e mostra o documento. Assinar em lote mostra a lista e pede um PIN só.
- PAdES, política AD-RB da ICP-Brasil, com os OIDs de documento de saúde do ITI. O QR segue o guia do validador do ITI.
- Sem certificado, nada muda no trabalho: a folha sai com a linha para assinar à mão e **nunca** diz "assinado digitalmente".
- Certificado vencendo avisa 30, 7 e 1 dia antes. Remover apaga a chave. O que já foi assinado continua válido.
- O certificado da empresa, para nota fiscal, é outro, guardado só com a chave do servidor, e só emite nota.

## Dinheiro do paciente

- **Recibo:** numerado por clínica, sem buraco escondido (cancelado aparece). Pagador pode ser outra pessoa, com CPF. Recibo anual por paciente.
- **Profissional pessoa física:** a Receita Federal exige o Receita Saúde no aplicativo dela. O sistema lista o que falta lançar lá, não finge que lançou.
- **Extrato:** o financeiro pronto no primeiro dia. A clínica solta os extratos dos últimos meses, de quantas contas tiver, e o relatório da maquininha. Em segundos aparece o mês contado como história: quanto sobrou, para onde foi, quem mais pagou, o que volta todo mês, o saldo de cada conta e quanto deve sobrar até o fim do mês. Mês repetido em dois arquivos não conta duas vezes, e dinheiro que só andou entre contas da clínica não é gasto nem receita. O que a Silvea não entende vira uma pergunta por vez, com o porquê, e um gesto só: sim, não ou o número da resposta. A resposta vale para as iguais e para as próximas. Nada entra no caixa antes de a pessoa levar, e o conjunto inteiro volta num passo. Pix de quem tem conta aberta só sugere a conta. Na maquininha, a tela mostra quanto ela ficou, a venda que passou da taxa combinada e o depósito que não caiu. Hoje as linhas chegam por arquivo, por uma porta só; quando houver ligação automática, ela entra por ali. O que devolve: a tarde de quem lançava tudo à mão, e a taxa cobrada a mais. Arquivos fictícios para mostrar: `python ferramentas/extrato_exemplo.py pasta`.
- **Próximos 90 dias:** em que dia vai faltar dinheiro, dito numa frase. Uma linha de água junta o saldo de agora, o que já tem data, as contas que voltam todo mês, o que a maquininha disse que cai e o que costuma entrar e sair, cada parte com a sua origem escrita. As contas ficam penduradas embaixo, no seu dia: puxar uma para o lado mostra na hora se a água volta a cobrir, e as ideias dizem qual conta adiar, até quando, ou de quem receber. Só o botão muda o caixa. Sem saldo, a tela pergunta e não inventa. O convênio que atrasa entra no dia em que costuma pagar. Devolve o susto do dia 5, e tira a planilha de fluxo de caixa de quem dirige.
- **Na saída:** quem terminou a consulta e ainda não pagou aparece com o valor e o botão que recebe, ao lado da agenda, no cartão do celular, em Hoje e ao fechar o dia. Escolher Pix numa conta que já existe mostra o código na hora. Desconto se dá ali mesmo, antes de receber, com o PIN e o motivo. O que o convênio, o pacote, o plano da clínica ou o orçamento fechado cobre não é oferecido de novo, nem no balcão nem no celular da pessoa. Recebeu, o botão de marcar a volta já leva a pessoa e o dia que quem atendeu pediu. Quem abre a ficha para marcar já vê o que a pessoa tem a pagar agora, com o botão.
- **Conta da clínica:** a que volta todo mês se lança uma vez, com quantos meses quiser. Quando chega, quem confirma escreve o valor que veio, e só aquele mês muda. Deixou de existir, esta e as próximas saem num passo, que se desfaz inteiro.
- **Quem deve:** com quem falar hoje e com quem não falar. A fila separa quem prometeu e o dia passou, quem ainda não ouviu nada, quem está dentro do prazo que prometeu e quem alguém chamou há pouco. A mensagem já vem escrita no tom de cada atraso, para a pessoa mudar e mandar do próprio WhatsApp. O combinado se faz ali: um dia, ou parcelas novas no lugar das vencidas, com o mesmo total. Quem veio pagar paga na mesma tela. Depois de três conversas sem acordo a tela para de sugerir mensagem e pede uma decisão. Uma vez por dia, só com a própria pessoa, sem ameaça nem vergonha. Convênio não entra aqui. Devolve o dinheiro que se perde por falta de jeito, e tira a lista de papel de quem cobra.
- **Nota de serviço:** padrão nacional (DPS). Fila com situação clara, tentativa repetida sem nota em dobro, cancelar e substituir. Cada clínica liga com o próprio certificado e confere em teste antes de valer. O IBS e a CBS entram sozinhos no dia certo de cada regime, com a classificação que a Silvea propõe pela profissão, com o porquê, e a gerência confirma com o contador. A nota diz onde foi o atendimento e se a empresa que paga retém o ISS, e os valores vão na pasta do contador.

## RDO e relatórios

- **RDO** (relatório diário de operações): cada número em Dia e Acumulado, com a definição embaixo. Marcados, atendidos, faltas, cancelamentos, encaixes, ocupação, primeira vez, produção por profissional e tipo, recebido por forma, saiu, saldo, estornos, descontos, a receber, notas, estoque crítico, opinião dos pacientes, o que foi desfeito.
- O dia fecha sozinho de madrugada e guarda a foto. O que mudar depois aparece como "mudou depois do fechamento", com quem e por quê. Ninguém precisa abrir nem fechar caixa.
- Todo relatório usa a mesma forma: filtros, números de topo, tabela com total, definições, e sai em PDF, planilha e CSV. Um número só tem uma conta: a tela, o RDO e o relatório chamam a mesma função.

## Opinião do paciente (NPS)

De 0 a 10 e uma frase, pelo link, depois do atendimento. Uma vez por visita, no máximo uma por mês. Nota até 6 vira tarefa para a gerência no mesmo dia. O profissional vê a própria nota; comentário só com quem tem permissão. Nunca escolher quem recebe o convite pela nota esperada.

## Abrir a clínica sozinho
O convite ou o botão do site leva a pessoa a `abrir.<domínio>`, em três telas: a profissão, que segue num toque; o plano, o nome dela e o da clínica, de onde sai o endereço; e-mail, senha e o aceite. Dali vai direto ao pagamento, e volta com a clínica aberta. Registro no conselho e PIN não travam a compra: a Silvea pede por dentro, antes da primeira assinatura. Fechou no meio, o que já escreveu espera no mesmo aparelho por sete dias, menos a senha e o e-mail. Criou e não pagou, recebe um lembrete por e-mail com o caminho de volta, e o painel mostra onde cada um parou, com um botão para chamar. A foto da profissão escolhida ocupa a tela enquanto a clínica se forma, e no fim a pessoa já está dentro, sem entrar de novo. Quem tocou num plano do site chega com ele escolhido e pode trocar ali; o convite já traz o dele. O botão do e-mail de boas-vindas já confirma o endereço.

### Esqueci a senha
Cada pessoa confirma o próprio e-mail em Minha conta, com um código de seis números e a senha. Quem confirmou e esqueceu a senha recebe um link, escolhe outra e entra na hora, sem depender de ninguém, o que importa mais para quem atende sozinho. Quem não confirmou continua pedindo à gerência. A mensagem não traz nome de pessoa, de clínica nem de paciente. Depende de contratar quem entrega os e-mails: sem isso, nada disto aparece na tela.
- **Horários numa frase:** "Atendo segunda a sexta, das 08:00 às 18:00, com almoço das 12:00 às 13:00." Cada palavra se troca com um toque, e a semana se monta ao lado. Os preços falam do mesmo jeito.
- **Teste:** uma linha no menu diz quantos dias faltam. Quando acaba, nada para sozinho e nenhum dado fica preso: quem decide é uma pessoa da Silvea, depois de avisar, e levar tudo embora continua funcionando.
- **Meu plano:** a situação numa frase, "Teste até 13 de janeiro" ou "O pagamento de 14 de fevereiro não passou". Dali a gerência assina sozinha: o plano de hoje já vem marcado, o que não cabe na equipe diz por quê, e o dia da primeira cobrança aparece antes de pagar. O cartão se digita na página do Stripe, que também guarda os recibos e cancela. A tela só diz que deu certo quando o servidor confirma. Se um pagamento não passa, tudo continua funcionando, e só a gerência lê sobre isso, nunca durante uma consulta. Enquanto a Silvea não ligar a cobrança, a tela mostra só o que o plano dá.
- **Mudar o plano** (pedido do cliente em 30/12/2026): em Meu plano, quem já assina muda de plano ou põe pessoas a mais, e lê antes quanto sai agora, quanto fica por mês e desde quando. Se a mensalidade sobe, vale na hora e o cartão paga só a diferença dos dias que faltam; se o cartão não passa, nada muda. Se desce, vale na próxima cobrança, e até lá dá para desistir. A vaga só abre com o pagamento.
- **O limite conta todas as pessoas com acesso,** recepção também, e quem barra é o banco. Quem bate no limite ao criar um acesso já tem ali o caminho para aumentar o plano.
- **Telas vazias que ensinam:** Hoje, Agenda, Pacientes, Atendimento, Caixa, Relatórios, Direção, Estoque, Orçamentos, Documentos e Retorno mostram um desenho vivo do que vão ser e um botão que dá o primeiro passo. Ver com exemplo escreve nomes inventados só no desenho, nunca nos números da clínica.
- **Primeiro dia:** o horário, os preços e o primeiro paciente, cada um já preenchido para a profissão e confirmado num toque; por fim, o que sai nos papéis, com o registro no conselho. Quem trabalha com equipe tem mais um passo, o de chamar as pessoas. Dá para ir para a agenda a qualquer hora e voltar depois.
- **Da compra ao trigésimo dia** (pedido do cliente em 01/01/2027, desenho em `docs/ONBOARDING.md`): três toques na abertura dizem com quem se trabalha, quem paga e de onde se vem, e o plano, os passos e o menu do primeiro dia saem deles. Quem não atende convênio não lê convênio. Enquanto o pagamento se confirma, a tela já mostra o dia montado e aceita o preço da consulta. Depois, uma consulta de ensaio que não sabe gravar, um cartão só em Hoje com a próxima coisa que vale a pena, os números da clínica nos dias 7, 14 e 30, e cinco cartas, com a saída no pé de cada uma.
- **Chegada, no painel:** onde cada clínica parou e há quantos dias, as três respostas e uma mensagem de WhatsApp pronta para a pessoa da Silvea ajustar. Quem pagou e parou antes do primeiro horário vira alerta.
- **Termos novos:** quando o texto muda, quem cuida do sistema lê em três frases o que ficou diferente e aceita, uma vez, sem parar o trabalho.

Quanto devolve: a clínica que decidiu à noite começa à noite, sem reunião marcada nem ninguém digitando por ela.

## O dia de quem atende, com menos toques

- **O horário de cada um.** Em Configurações, "Horário de quem atende" mostra a semana de cada pessoa numa frase, e um toque muda os dias, as horas e a parada. Quem tem horário próprio fica marcado, e volta ao da clínica com um botão. Também abre pelo nome da pessoa, em Equipe. Mudou a semana da clínica, quem a acompanha muda junto e cada um fica com a sua parada.
- **Férias e folga.** Do primeiro ao último dia numa janela só, com o aviso de quantos horários marcados caem dentro. A agenda fecha para aquela pessoa, e dá para abrir de novo.
- **Repetir a última receita.** Um botão põe todos os remédios da última receita na folha, com desfazer. Nada é emitido: quem receita lê, muda e assina.
- **Retorno sem sair da consulta.** Os prazos comuns são um toque, e o provável já vem escolhido: o que está no texto, o do serviço ou o costume da profissão, que na psicologia e nas terapias é a semana que vem. A Silvea propõe a mesma hora de hoje. Quem cuida da própria agenda marca ali mesmo; com recepção, o horário vai como pedido.
- **Quem vem depois.** Encerrou a consulta, o próximo aparece embaixo, mesmo em quem não tem recepção para marcar a chegada. Quem recebe no balcão já encontra ali o valor da visita.
- **Procurar pelo que se quer fazer.** No Ctrl K, "convidar", "férias", "trocar senha", "modo escuro" ou "secretária" levam direto à janela certa, e o módulo desligado também aparece. Cada um só acha o que pode abrir.
- **O texto entende o jeito curto.** "Pedir hemograma", "prescrever losartana", "RTO 15 dias" e "encaminhado para a fisioterapia" viram o papel, a receita e o retorno já começados. A Silvea só propõe o que está escrito.
- **Assinar tudo no fim do dia.** Um PIN assina a lista. O que não pôde sair fica com o motivo ao lado, e um botão abre o primeiro que ainda precisa de alguém.
- **Repetir um pedido de exame ou encaminhamento.** Quem já levou o mesmo papel tem um botão que traz as respostas dele. Atestado e declaração ficam de fora: são de hoje.
- **O dia da enfermagem.** Quem tem agenda e não escreve prontuário vê o próprio dia em Hoje e diz Chegou, Atender e Terminei com um toque cada.
- **Encerrar à mão no celular.** Receita, retorno, documento e Encerrar ficam no pé da tela, e saem da frente enquanto se escreve.
- **Um PIN encerra a consulta e assina o que sai com ela.** A janela de encerrar lista receita, exame e atestado prontos, com o que vai escrito em cada um, e cada um se desmarca. O que tem alergia, dado faltando ou CID não entra: só se assina na folha dele. Se um papel não sai, a consulta continua aberta e diz por quê.
- **Um remédio por item.** A frase com dois ou mais remédios vira um item para cada, com o jeito de tomar dele. Nome dito sem ficar claro se entra vira pergunta. Se um remédio ainda ficou no jeito de tomar de outro, a receita não assina, diz qual e oferece separar.
- **Remédio que a Silvea não conhece.** Ela pergunta o tipo da receita, sem marcar nenhum. Alergia que ela não conhece aparece com "Não conheço esta alergia: confira você", na ficha e na hora de assinar.
- **O que falta se preenche ali.** Alergia, nascimento, CPF e endereço entram na própria janela, sem sair da consulta.
- **Consulta esquecida.** Duas horas depois do fim, Hoje diz de quem é o atendimento que ficou aberto, em vez de contar horas de atraso.
- **Chegou alguém que atende.** Convidou um profissional, a agenda e o carimbo dele vêm em seguida, com o conselho da casa e o estado dos colegas já escolhidos.
- **O texto não se perde num toque torto.** Em qualquer janela com texto escrito, Esc e clique fora perguntam antes de fechar. O X fecha na hora.
- **Entrada fora do costume.** O mesmo aviso repetido vira um só, com quantas vezes foi, e uma resposta vale para todos.

## Rotinas

O trabalho repetido anda sozinho, com freio. Fica em Regras, no menu da gerência.

- **Escrever em palavras.** "Avise quem não confirmou até as 16h do dia anterior" vira o caminho desenhado. A frase acende onde a Silvea entendeu, e ela diz o que faltou. É por regras, sem fornecedor de fora. Cada pedaço se troca com um toque.
- **Prova no passado.** Antes de ligar, a linha do tempo mostra o que a rotina teria feito em 30 ou 90 dias com os dados da clínica: dia, hora, com quem, e quem teria recebido demais. Nada é gravado.
- **Caminho com mais de um passo.** Espera, confere de novo e para quando a pessoa respondeu ou o horário mudou. São dez prontas: confirmação, falta, horário vago, retorno, orçamento, conta em aberto, aniversário, preparo, resumo do dia seguinte e estoque no fim.
- **Três níveis.** Só mostra, espera o sim, faz sozinha. Dinheiro e preparo nunca passam do segundo.
- **Freios.** Horário de silêncio, limite por pessoa na semana somando tudo, limite por dia, convite só com permissão e um botão que para tudo. Rotina que sai do normal para sozinha e diz por quê.
- **O que a Silvea fez.** Em palavras, com o caso atrás de cada número. Só conta quem confirmou, remarcou ou pagou depois de a mensagem sair, e a tela diz que parte faria isso de qualquer jeito. O que não saiu se desfaz.

- **Na hora de cada um (módulo `hora_do_lembrete`, desligado por padrão).** Quem respondeu em pelo menos três dias diferentes recebe na hora em que costuma responder. Muda a hora, nunca o dia, e respeita o silêncio. Só aprende com o WhatsApp oficial, porque é das respostas que sai a hora.

Devolve horário que ficaria vazio e tira da recepção a lista diária de quem avisar. O que depende de contrato: sair sozinha pede a conta oficial de WhatsApp da clínica; sem ela, a mensagem fica pronta para um toque.

## Trazer a clínica para dentro

**Mudança de sistema no mesmo dia.** A clínica solta tudo que o sistema antigo exportou, do jeito que veio: ZIP, planilhas, JSON, XML, agenda do Google, contatos, pastas de fotos e PDF. A gota lê, diz o que é cada lista com a certeza à vista e só pergunta o que não dá para saber sozinha. Ao lado, a clínica vai se montando com os nomes e os horários da própria pessoa. Entram pacientes, evoluções (com data e autor de lá, só para ler, nunca como se fossem escritas aqui), alergias e remédios marcados para conferir, horários, contas, fotos e PDF. O que não tem campo vira anotação do paciente. Depois vem a **prova**: cada linha guardada é aberta de novo e comparada com o arquivo, os valores são somados, o que ficou de fora tem motivo, e dez pessoas sorteadas aparecem lado a lado, o arquivo antigo e a ficha nova. Mandar um arquivo mais novo só acrescenta o que mudou, e tudo sai num passo. Para quem ainda não tem o arquivo, há o caminho de cada sistema e a carta pronta ao fornecedor. Devolve: o histórico inteiro, sem contratar ninguém para digitar.

Importar pacientes, agenda e procedimentos de planilha, com prévia, duplicados à vista e **desfazer a importação inteira**. Levar tudo embora quando quiser, em arquivo aberto.

## Assistente
Um lugar no alto do menu para pedir do jeito que se fala: "marca o Lucas dia 18/10, consulta com cardiologista, e emite o comprovante". A Silvea acha a pessoa, quem faz cardiologia e a vaga, marca e abre o comprovante. Módulo `assistente`, ligado, e a clínica pode desligar. Vale para toda profissão e todo cargo, com o que cada um já podia fazer.

- **A gota está em toda tela.** Fica no canto e, num toque, voa para o centro e vira a caixa de pedir. De dentro de uma ficha, já chega falando daquela pessoa. A tela vazia tem só a gota, a caixa, os atalhos da pessoa e três ideias do que pedir naquele dia, num painel de cantos redondos com uma foto da natureza atrás.
- **Atalhos.** Um toque faz de um a cinco pedidos em sequência. A pessoa cria do zero, guarda uma frase que já usou, sem o nome de quem era, ou pega um dos prontos, que mudam com o cargo e a profissão. O que fica em branco é perguntado uma vez só, na hora. Enquanto ela escreve, a folha diz se a Silvea entende aquela frase. Um toque num atalho nunca marca ninguém sozinho: o cartão espera outro toque, a não ser que ela tenha acabado de escrever o que faltava.
- **Do seu jeito.** O fundo (a foto acompanha a hora do dia, uma fixa ou nenhuma), como a Silvea chama a pessoa e Conferir tudo antes. Vale em todo aparelho dela, e ninguém mais vê.
- **Aponta com `@`.** `@` abre as pessoas de hoje, e com o nome procura no cadastro. Quem foi apontado entra pronto no pedido ou na pergunta, sem dúvida entre duas Marias.
- **Quem é, antes da consulta.** "O que preciso saber da Nair?" junta próximo horário, última vinda, alergia, conta vencida, convênio e telefone, só o que o cargo já vê. Também sozinhos: "a Nair deve algo?", "quando o Bruno volta?". O que sai da ficha não fica guardado na conversa.
- **Dúvida de remédio.** "Posso dar amoxicilina para a Nair?" confere alergia e remédio em uso pela mesma regra da receita. "Losartana é controlado?" e "bula da dipirona" mostram o catálogo e o caminho da bula oficial. Só para quem receita remédio. Não diz dose, não cruza um remédio com outro e não diz que pode: quem decide é a pessoa.
- **Pix na conversa.** "Gera o Pix da consulta do Bruno" cria a cobrança e mostra o QR, com copiar e a mensagem pronta para mandar. "Vi o Pix cair" abre o recebimento. No módulo `pix_consulta`, desligado de fábrica, a pessoa paga a consulta particular sozinha pelo link do celular. Quem dá baixa é alguém da clínica, ou o banco dela, quando ligado.
- **O Pix se confirma sozinho.** Em Dados da clínica, a gerência escolhe o banco da clínica numa lista e cola o que ele dá: Mercado Pago e Efí já com o endereço, e Sicredi, Bradesco, Santander, Inter, BTG ou outro no padrão do Banco Central, com o pedido ao gerente já escrito. O código nasce no banco, com o valor travado, e é cancelado quando a pessoa paga de outro jeito, para ela não pagar duas vezes. A Silvea só cria, consulta e cancela cobrança: não manda e não devolve dinheiro, e nada do paciente vai para o banco. No Mercado Pago vale só para o código feito aqui, não para o Pix direto pela chave. Com o QR na tela, a conta fecha segundos depois de cair, na recepção, no Assistente e no celular de quem pagou. Quem paga a menos não trava ninguém: entra o que veio, a conta mostra quanto falta e o código vira o do resto. Quem paga a mais fecha a conta, e a sobra fica de crédito, para usar com um toque na próxima ou devolver. Pago duas vezes ou de conta cancelada vai para uma lista no Caixa, para uma pessoa resolver. Quem pagou direto pela chave, sem o código, aparece em Últimos Pix, e a Silvea já aponta de quem deve ser pelo nome e pelo valor. Se o banco para de responder, a tela avisa e volta a pedir que alguém confira. Devolve: ninguém abre o aplicativo do banco a cada paciente. Tira trabalho da recepção e do financeiro.
- **No teclado.** `@` aponta alguém, `/` abre os atalhos, a seta para cima traz a última frase, Alt N começa outra conversa, e Alt S chama o Assistente de qualquer tela com a gota.
- **Não é bate-papo.** A frase fica com as palavras que ela entendeu sublinhadas. Embaixo o pedido é lido de volta como frase, "Marcar Consulta para Lucas com Dra. Marina, quarta às 10:00", e cada parte se troca num toque. Depois de feito fica o canhoto com foto: dia, hora, quem, com Comprovante, Avisar e Desfazer. O canhoto é vivo: se a agenda muda, ele muda.
- **O que ela faz na hora:** marcar, mudar de horário e lembrete, e só quando a pessoa, o dia e a hora foram ditos, a vaga existe e nada ficou em dúvida. Quem prefere liga "Conferir tudo antes", em Personalizar.
- **O que sempre espera o toque:** desmarcar, mensagem, papel que se assina, dinheiro e estoque. O papel e o dinheiro abrem na tela deles, preenchidos.
- **Ela pergunta o que falta.** Não achou o Lucas: cadastra ali mesmo e segue. Dois cardiologistas: qual? "18/10" já passou neste ano: é no ano que vem?
- **O movimento diz o que está acontecendo.** A frase sai da caixa e vira a fala. Enquanto a Silvea lê, uma gotinha roda em volta da gota; passou de um quarto de segundo, aparece o que ela está fazendo de verdade ("Procurando quem é", "A IA está lendo a sua frase"). A resposta chega por palavras, a gota pousa, e respinga quando algo foi feito. Desfeito, o canhoto se solta. Nenhum movimento segura a resposta, e número nunca conta de zero até o valor. A leitura por IA tem Parar.
- **A conversa continua.** "Muda para as 16h", "com o Davi", "desfaz", "cadê o comprovante", "e amanhã?".
- **Um pedido, muita gente.** "Manda a confirmação para todo mundo de amanhã" mostra a lista, tira quem não deve receber e deixa as mensagens prontas, nos Recados. Nada sai sozinho.
- **Perguntas.** Quanto entrou, quem falta confirmar, quem deve, próximo horário livre: a resposta vem com a lista e o caminho.
- **As conversas ficam guardadas** por 90 dias paradas, e só quem escreveu lê.
- **Com IA (módulo `ia_conversa`, desligado).** Hoje quem lê são regras, no próprio aparelho, sem mandar nada para fora. Quando houver contrato, a IA lê só a frase que as regras não entenderam. Nome de gente vira marca antes de sair, mas um nome que também é palavra comum pode passar: conferir isso na prova. Ela não executa nada, e o cartão diz que foi ela que leu. O fornecedor é trocável: Claude ou qualquer modelo aberto (DeepSeek, Qwen, Mistral, ou um em máquina nossa), e a prova de vinte frases compara acerto, tempo e custo de cada um. Falta: contrato com o fornecedor e prova com ele de verdade.

## Faz para mim
A pessoa escreve ou fala no Ctrl K o que quer, do jeito dela: "atestado de 2 dias pra ela e pede hemograma". Módulo `faz_para_mim`, ligado, e a clínica pode desligar.
- **O que entende:** receita, repetir a última, atestado, comparecimento, exame, encaminhamento, marcar, mudar, desmarcar, retorno, fechar a agenda, receber, despesa, recado, tarefa, aviso de atraso, mensagem, baixa no estoque, ficha e agenda no papel. Por regras, no aparelho: a frase não sai da clínica. Só oferece o que a profissão e o cargo fazem, e o servidor recusa do mesmo jeito.
- **Os campos:** cada um é uma gota que diz de onde veio, "da sua frase", "da última visita", "com você agora", e acende o pedaço da frase. Toca e muda ali. O que falta pergunta. Nome repetido mostra o nascimento. Hora ocupada já traz as vagas perto dela. O que não foi usado da frase aparece.
- **O passo da pessoa:** agenda, recado, tarefa e mensagem pronta acontecem ali, com Desfazer. Receita, documento, dinheiro e estoque abrem na tela certa, preenchidos, e param antes de assinar, emitir, receber ou lançar. Alergia avisa como sempre.
- **A mão:** a gota passa pelos campos da tela que abriu, em cerca de um segundo, e para no que é da pessoa. Qualquer toque termina na hora, e esse primeiro toque nunca aperta o botão final. Com movimento reduzido, tudo já vem preenchido e realçado.
- **Vários pedidos:** a frase com dois pedidos vira fila. Depois do primeiro, uma faixa lembra o que falta.
- **Quem não pode:** quem atende e não mexe na agenda manda o pedido como tarefa para a recepção.
- **Falar:** o botão Falar ou segurar Alt V, com o ditado que já existe e o módulo `ditado`.
- **De novo:** o pedido feito duas vezes vira atalho, só naquele aparelho, sem nome, remédio nem texto.
- **Onde fica:** `web/src/faz`. `entende.ts` lê, `regras.ts` completa e faz, `leitor.ts` é a porta para outro leitor.

## A agenda que responde

- **Repetir:** dentro de Marcar, uma vez ou toda semana, a cada 2 ou a cada 4, em um ou mais dias da semana, por vezes ou até um dia. Antes de gravar, cada data aparece numa faixa por mês: a que cabe é um número quieto, a do feriado ou do horário cheio chama e se troca ali mesmo pelos livres mais perto, uma por uma. Mudar ou cancelar vale só para este, daqui em diante ou para todos, com a mesma prévia. No último da série, um toque continua.
- **Encaixe:** o dia numa linha, com quem espera a mais e quantos minutos, e os três pontos em que pesa menos. A gerência diz em Salas quantos encaixes por dia cada um recebe; acima disso, só ela põe.
- **Marcar curto:** quem tocou num horário já disse o dia, a hora e com quem. A janela pede o paciente e o serviço, e o resto vira uma linha, com quando termina, a sala, uma vez só e sem recado. Mudar abre tudo. O aviso de horário cheio, de fora do expediente e de convênio nunca fica escondido. Pelo botão Marcar, sem hora tocada, tudo vem à vista. A ficha que a pessoa acabou de criar vem sugerida por 15 minutos, só para ela.
- **Com quem se fala:** ao escolher a pessoa em Marcar, aparece se ela já tem horário, a última visita e as faltas do ano. São fatos para ajudar: nada barra. O horário que ela já tem pode vir para o novo lugar num toque.
- **Quem faltou:** a Silvea oferece três horários parecidos com o de costume e a mensagem pronta, sem cobrança.
- **Confirmação com memória:** uma fila só, igual em todos os computadores, com quem pediu, quando e por onde. Quem não quer mensagem só recebe ligação, e o servidor recusa. Passou da hora limite, a pessoa sobe na fila e alguém decide: nada sai da agenda sozinho.
- **A vaga que não se perde:** quem desmarca ou muda de dia deixa uma vaga à vista de toda a equipe até alguém preencher, fechar ou a hora passar. Ela tem dono, prazo de resposta e recusa. A espera guarda dias, parte do dia e com quanto aviso a pessoa vem, e quem serve aparece primeiro.
- **Onde vaza:** a semana por hora, com o tempo vazio, a falta, o que desmarcou em cima da hora e o atraso. Tocar numa hora mostra a conta e quem da espera pode vir na próxima vez em que ela estiver livre. Em reais, só para quem vê dinheiro, e o vazio é uma estimativa pelo que a hora atendida rendeu.

## Régua de recursos

O cliente escolheu o salte.app como referência de recurso e acabamento. Lido no site deles em 22/12/2026 e de novo em 25/12/2026. A estrutura da UI segue a deles; cor, texto e marca são nossos, e nenhum arquivo ou imagem de lá entra aqui.

| Lá existe | Aqui | Onde queremos passar na frente |
|---|---|---|
| Agenda, confirmação, espera por vaga | pronto, com série toda semana, encaixe com limite e vaga que fica à vista até alguém resolver | desfazer completo, encaixe que diz quanto atrasa os outros, vaga com dono e prazo, e o mapa de onde a agenda vaza |
| Painel de chamadas, recepção | pronto | chega pelo celular, sem totem |
| Caixa, cobrança, boleto, Pix, nota, repasse | pronto, com extrato conferido por arquivo. Falta emitir uma nota de verdade | conta do repasse aberta linha a linha, os próximos 90 dias numa linha de água, com quem falar hoje e com quem não falar |
| Prontuário, consulta transcrita, hipóteses durante a consulta | pronto. A transcrição espera o fornecedor | a frase vira ação na margem, a conta clínica sai ao lado dela, e a pessoa vê de onde saiu cada linha |
| Funil, retorno, campanhas, caixa de entrada, automações | pronto, sem envio sozinho até o contrato do WhatsApp | a mesma pessoa do contato à consulta, e a rotina mostra o que teria feito no passado antes de ligar |
| Plano da clínica com carteirinha | pronto, e pacotes de sessões | cálculo do que foi usado, à vista do paciente |
| Pedido de exame e laudo pronto | pronto. A imagem direto do aparelho falta provar num aparelho real | resultado vira linha no tempo |
| Tudo que a IA fez, com motivo, demora e custo | pronto | desfazer também o que a IA fez |
| Conversar com o sistema por uma IA de fora | pronto em Ligar uma IA. Falta provar com cada programa, num endereço https | o que ela quer mudar espera uma pessoa, e volta com um toque |
| Pedir por frase e a tela se preencher | pronto em Faz para mim | por regras, sem mandar nada para fora |
| Consulta por vídeo | pronto. Falta provar em aparelho e rede reais | a pessoa toca no corpo em 3D onde dói e mostra no vídeo |
| Contas clínicas com dado do prontuário | pronto, com a fonte à vista | cada profissão com as suas, e dado velho avisado |
| Troca de sistema | pronto em Trazer a clínica para dentro. Falta provar com arquivo real | confere tudo antes, e volta inteiro |
| Tela escura | pronto em Minha conta: Clara, Escura ou Como o aparelho | a folha, o exame e o vídeo não mudam de cor |
| Bula e protocolo com fonte | a fazer, depende de base com licença | |
| Modelo de documento ajustado por frase | pronto em Documentos, no lápis do modelo | por regras, a mudança aparece riscada e marcada na própria folha, e o que a norma pede não sai |
| Segundo fator, aparelhos, PIN, permissão por cargo | pronto | certificado A1 que nem nós conseguimos usar |

### Consulta falada
Com consentimento do paciente registrado antes de gravar, e um sinal visível enquanto grava. O texto sai separado por quem falou e vira rascunho para a evolução, um parágrafo por assunto, cada frase ligada ao trecho de onde veio. Nada entra na evolução sem a pessoa aceitar. O som nunca é guardado: vira texto num servidor da própria instalação e some na hora. O texto da conversa some sete dias depois de encerrar o atendimento, ou trinta dias depois se ele ficar aberto, e dá para apagar na hora.
O que chama atenção na conversa ("disse que o remédio não adiantou, e na outra consulta contou que dorme mal") aparece como **lembrete com a fonte**, nunca como diagnóstico.

### IA
Um lugar só, `servidor/crates/ia`, com o fornecedor atrás de uma porta trocável e a chave fora do banco. Sem chave, o que é por regra continua funcionando e a tela não promete o que não há. Cada pedido grava quem pediu, o que foi visto, a sugestão, o que a pessoa fez com ela, o tempo e o custo, com teto por clínica. Três níveis por assunto: só sugere, prepara e espera o sim, faz sozinha (nunca para o que é clínico nem para dinheiro). Vai para fora só o mínimo, sem nome nem CPF, e só com o módulo ligado pela clínica.
O que volta é conferido por regra antes de a pessoa ver: número que ninguém disse, "não" que sumiu, palavra que não estava na conversa e linha sem origem vêm marcados e desligados. O fornecedor pode reter o que recebe por até 30 dias; a tela diz isso antes de ligar, e o contrato de dados passa por advogado antes da primeira clínica.

**O prontuário diz quando a IA ajudou.** A pessoa aceitou linhas do rascunho, o atendimento guarda na mesma gravação de onde a IA partiu (anotações ou conversa ouvida), quantas linhas entraram e quando a pessoa conferiu. Sem essa resposta do servidor o texto não entra. Tirou o texto, a marca sai. Encerrou, ninguém muda mais, e ela faz parte do resumo que tranca o prontuário. Aparece embaixo do texto, na leitura, na consulta anterior, no papel e na ficha que o paciente leva. O que foi escrito à mão não diz nada.
Contar ao paciente é um toque, no cartão da ajuda ou ao encerrar, com uma frase pronta para dizer. Quem deixou a consulta ser ouvida já sabe, porque a pergunta diz que é uma inteligência artificial. O registro vale para todas as profissões. O lembrete de contar só aparece na área médica, porque é a Resolução CFM 2.454/2026 que pede (artigos 4 e 11), e nunca segura o encerramento. Isto ajuda quem atende a cumprir a parte dela: não dizer em lugar nenhum que a Silvea cumpre a norma por alguém.

### Comercial
Contato que chega (WhatsApp, site, indicação) vira cartão num funil com valor por etapa; quem marca vira paciente sem redigitar. Recuperação de falta, retorno vencido, orçamento parado e aniversário são listas do dia com a mensagem pronta. Só recebe campanha quem autorizou, e sair leva um toque.

### Modelo ajustado por frase
Quem arruma os modelos escreve ou dita "tira o CID", "troca paciente por cliente", "põe a data no alto", "acrescenta que precisa de acompanhante" ou "deixa mais curto o último parágrafo". O que sai fica riscado e o que entra fica marcado na própria folha, com o porquê embaixo da linha, uma mudança por vez: aceitar, ajustar ou recusar. É por regras (`web/src/documentos/ajuste.ts`), no aparelho, e o que elas não sabem a tela diz, sem inventar texto. Campo entre colchetes entra ou sai inteiro, e o que se preenche sozinho não vira texto. Em folha que segue norma (`da_norma`), o texto da norma não sai por frase, e a troca nele avisa. Encurtar só troca jeito comprido de dizer por um curto de mesmo sentido. Nada vale antes de Guardar modelo, e o que foi guardado volta pelo Desfazer.

### Serviços e preços
Uma tela no menu de toda clínica, em Dinheiro. Em cima, o que tem hora marcada: duração, preço, quanto dá por hora, cor na agenda, preparo e quem faz, com preço próprio se precisar. Embaixo, o que se cobra à parte, com sugestões da profissão. Se o mesmo serviço está com dois preços, a tela avisa e iguala. Reajustar mostra cada preço de antes e de depois, e só então grava, num passo que volta inteiro. A recepção consulta e não muda.

**Consulta de gastro não é consulta de ortopedia.** Cada serviço tem nome, especialidade, quem faz e preço, e o preço pode mudar de uma pessoa para outra. Em Serviço novo, escrever "Consulta de gastro" já escolhe a especialidade e quem a tem. No Marcar, até seis serviços ficam à vista, cada um com tempo e preço; com mais, a pessoa escreve "gastro" e um toque escolhe o serviço e quem faz. Escolher o profissional primeiro mostra o que ele faz. Quem paga vem da ficha e se troca ali, também para particular só desta vez, e o preço acompanha: o da pessoa ou o combinado com o convênio. O valor que a recepção diz é o que chega ao Caixa, ao Pix e ao orçamento. No Assistente, "marca uma consulta de gastro com o Davi" acha o serviço, e quando cabe mais de um ele pergunta. Devolve a consulta cobrada pelo preço errado, e tira da recepção a tabela de cabeça.

**Quanto custa abrir a porta**, dentro de Serviços e preços, só para quem vê o dinheiro. Cada gota é um atendimento do mês: as primeiras pagam a casa, e só as de cor deixam algo. A média sai do caixa dos últimos três meses inteiros, e a pessoa escreve por cima do que o caixa não sabe: aluguel, equipe, contas. A tela diz quanto custa a hora de sala, quantos atendimentos pagam o mês e em que dia isso acontece. Três réguas respondem na hora: mais atendimentos, outro preço médio, outro gasto. Na lista de serviços, o preço que não paga o próprio tempo avisa abaixo de quanto se perde. É uma conta por média: o que se cobra à parte não tem tempo próprio e não entra. Devolve o serviço vendido no prejuízo sem ninguém saber.

### Convênios
O dinheiro de cada convênio é uma linha com paradas: feito, enviado, pago, e um desvio para o que foi negado. O trilho engrossa onde há mais dinheiro parado, e embaixo de cada parada está o que emperrou, com o prazo. Quando o atendimento acaba, ele entra sozinho em Feito, com o serviço e o preço combinado, e a sessão desce da autorização; desfazer o fim desfaz tudo. O que o sistema não sabe cobrar ele pergunta uma vez, e aprende. Enviar, receber e negar são em lote, no mouse ou no teclado. A ficha guarda os prazos do contrato, o que cada serviço pede e o preço com o dia em que começa. A recepção é avisada ao marcar e na chegada, e quem atende, antes de encerrar: carteirinha vencida, senha que falta, última sessão. O que foi negado vira fila por dias que faltam, com a carta de contestação começada só com o que está registrado, quantas vezes aquele motivo já aconteceu e quanto voltou. O que veio a menos cai na mesma fila sozinho. Clínica só particular não vê nada disto. Não transmite guia eletrônica: marca o que a pessoa entregou.

**Da consulta à guia, sem digitar duas vezes.** A Silvea faz o controle de convênio: a guia de consulta e a de serviço saem preenchidas, com o número, a carteirinha, quem atende, o código e o valor. "Para digitar" põe as guias de um convênio em fila e copia um campo por vez, na ordem da guia, e um toque marca como digitada e abre a próxima. O papel serve para conferir e assinar, uma guia ou o maço com a soma na frente, e o que vai sair em branco é dito antes, com o caminho para consertar. O envio e o pedido de senha ainda são feitos no portal da operadora, e a tela diz isso. O imposto que o convênio retém se informa em porcentagem na ficha dele: a conta aparece ao receber, entra à parte em Impostos, e não vira recusa nem baixa o repasse.

**O convênio é um cadastro, não uma palavra.** Na ficha, no Marcar e na espera, ele se escolhe numa lista: Particular e os da clínica. A carteirinha se preenche ali mesmo. Cada convênio tem a sua página, com o extrato do mês ou dos doze meses, linha por linha, as consultas feitas por ele, as regras e o cadastro. O que ficou só escrito em ficha antiga aparece junto no alto, com o convênio que a Silvea acha que é, e se liga de uma vez, com volta. O extrato mostra o que já foi cobrado e ainda não sai em planilha.

Quanto devolve: o que deixaria de ser cobrado, o que venceria sem contestação e o que foi pago a menos sem ninguém notar. Quanto tira de trabalho: a planilha do faturamento.

### Pacotes de sessões
Módulo opcional de psicologia, fisioterapia, fonoaudiologia, terapia ocupacional, estética, odontologia e nutrição. Dez sessões por um preço, com validade e parcelas no caixa. Cada pacote é uma fita com uma casa por sessão, que mostra a dívida dos dois lados: o que foi pago e ainda não atendido, e o que foi atendido e ainda não pago. O atendimento encerrado gasta uma sessão sozinho, do pacote que vence primeiro, e reabrir devolve. No balcão, a visita coberta não é cobrada de novo. Se a pessoa para, a conta do que devolver já está feita, pelo preço da sessão dentro do pacote; se o contrato diz outra coisa, vale o contrato. É diferente do Clube, que é mensal, e dos Tratamentos, que só contam. Devolve a sessão dada de graça por engano, e tira o cartãozinho carimbado da gaveta. Quem atendeu recebe o repasse de cada sessão, pelo preço dela no pacote, quando a parcela que a cobre entra. A visita que a pessoa pagou avulsa, ou que o plano da clínica cobre, não gasta sessão.

### Plano da clínica
A clínica vende o próprio plano: o que inclui, preço por mês, carência, dependentes, carteirinha no celular com QR, uso à vista, cobrança mensal prevista no caixa, recebida na própria janela da pessoa, e cancelamento com a conta feita. Não é plano de saúde: a tela e o termo dizem isso, e um advogado confere antes de vender.

### O que o material deles ensinou

O cliente mandou 18 vídeos e 60 imagens do Salte. Os arquivos ficam fora do repositório, porque não são nossos. O que levamos é a ideia, refeita do nosso jeito:

- **Encerrar em dois passos.** Serviço e valor, depois o material usado, com aviso de estoque baixo na mesma linha. Aqui: o rodapé do atendimento já traz tudo preenchido, e cada item se desfaz.
- **Consulta falada com prova.** Cada fala tem o minuto. Cada ponto do resumo aponta para o minuto de onde saiu, e existe a lista "ficou sem resposta". Tocar no ponto mostra a fala.
- **Aviso da IA que não atrapalha.** Um cartão por vez, no ponto da decisão, que se dispensa ou se guarda, com o total no rodapé.
- **Ditar a evolução (no ar).** O médico fala e o texto entra na caixa, com vírgula, ponto e nova linha ditos em voz alta. Quem ouve é o navegador: neste computador quando ele sabe, senão no serviço de voz dele (Google no Chrome, Microsoft no Edge). A pessoa é avisada antes da primeira vez, e a clínica desliga no módulo `ditado`.
- **Documento já rascunhado no fim da consulta.** Evolução, receita, atestado, encaminhamento e pedido de exame em rascunho, marcados para revisar, e um lugar só para entregar: celular do paciente, imprimir ou baixar.
- **Resposta clínica com fonte.** Sem fonte, ela diz que não sabe. Bula e protocolo abrem no trecho citado.
- **Automação em palavras (no ar).** A pessoa escreve o que quer e o caminho se desenha, com teste no passado antes de ligar. Ver Rotinas.
- **Recibo e mensagem do jeito da clínica.** Texto e acabamento, vendo o papel de verdade ao lado.
- **Repasse em três passos.** Escolher, conferir sozinho e confirmar com código, com comprovante para cada pessoa.
- **Vários de uma vez.** Marcar linhas abre uma barra com as ações e o desfazer do conjunto.
- **Primeiro dia guiado.** Tela vazia que ensina, com dado de exemplo marcado como exemplo e fácil de tirar.

O que não levamos: robôs com rosto, azul com brilho colorido, e a promessa de "piloto automático". Na clínica quem decide é a pessoa.

**Vídeo.** Os deles vão de 35 a 70 segundos: problema em uma frase, a marca, três ou quatro cenas de tela real bem de perto, uma ação da IA aprovada por uma pessoa, a troca de sistema sem dor e o endereço. O nosso tem 50 segundos: o que hoje é uma clínica, um objeto por vez (a hora, o telefone, o carimbo, o café frio), tudo cabe numa gota, a gota abre no dia de quem atende, a pessoa fala e a Silvea escreve, ela sugere e a pessoa decide, o corpo e os dentes em 3D, o papel, as áreas, e o erro que se desfaz. Refaz-se em `ferramentas/filme`: `telas.js` captura o sistema, `cena3d.py` faz o 3D, `voz.py` a narração (ElevenLabs), `som.py` a trilha e `grava.js` junta (com `CORTE=em-pe` sai em pé).

## Um sistema para cada profissão
Na venda, a Silvea escolhe no painel o tipo da clínica e o jeito de trabalhar, sozinha ou com equipe. Quem entra já encontra o menu, o Hoje, a consulta, as palavras e os documentos da própria profissão. Clínica com mais de uma área mostra a cada pessoa a dela, e ao balcão o que é de todas. Contrato em `API-AREAS.md`.

A consulta tem tudo dentro, em partes no alto da folha. Cada parte já diz, em duas palavras, o que tem: a pessoa lê a consulta inteira sem abrir nada.
- **Nutrição:** o corpo em 3D muda enquanto a medida entra, e compara com as visitas anteriores. Em Comeu ontem, a nutricionista escreve ou dita do jeito que a pessoa conta, e a comida cai na mesa com a conta feita. O plano se monta por refeição, com trocas, receitas e compras no celular do paciente. 596 alimentos da TACO, com a fonte à vista. Fora do consultório, Grupos cuida da turma da academia e Empresas guarda a visita técnica, com o que falta acertar e até quando. A visita fecha com o PIN de quem assina.
- **Veterinária:** o cão e o gato em 3D ao lado da consulta. Arrastar a barriga muda o escore de 1 a 9, com o que se vê e o que se sente em cada nota, e tocar no corpo marca o achado. Mostra órgãos, ossos e os pontos de aplicação, com porte pequeno, médio ou grande. O tutor e os animais dele, peso com curva e dose por quilo. Vacina, vermífugo e antipulgas ficam numa linha só, com a mensagem pronta. A cirurgia tem a conferência antes de começar e a ficha da anestesia. A internação mostra o que falta fazer agora em cada box. Quando o animal morre, os horários e avisos dele saem.
- **Psicologia:** anotação sigilosa à parte do prontuário e o mapa das relações, que nasce de uma linha escrita, como "mãe Rosa, 61, próxima". No tempo junta humor, escalas e sessões. O sistema só abre a anotação e o mapa para quem escreveu, e no banco eles ficam cifrados. Quem tivesse o banco e a chave do cofre juntos conseguiria ler: não prometer mais que isso. Prescrições leva a prática, a orientação e o encaminhamento para uma folha com PIN e papel. Remédio não entra: a lei da profissão não dá esse ato ao psicólogo, e o servidor recusa nome e dose.
- **Fisioterapia, fonoaudiologia e terapia ocupacional:** sessões contadas, a medida de cada vez, exercícios para casa com o que foi feito. Na fono, o corte da boca à garganta mostra a gota descendo no tempo de cada consistência da IDDSI, e guarda o que foi liberado e onde sobrou. Na terapia ocupacional, a casa em 3D tem cada cômodo com os riscos dele: tocar marca, o ajuste já vem sugerido, e o que foi resolvido sai do desenho.
- **Estética e podologia:** mapa de aplicação com produto, lote, dose e teto, e antes e depois com a foto anterior transparente na câmera, para acertar o ângulo. Estética não receita remédio.
- **Chegada no celular:** a pessoa avisa que chegou e vê a vez. O texto muda com a clínica: quem não tem recepção é quem fica sabendo, consulta por vídeo diz que não precisa sair de casa, e o tutor abre com o fim do próprio telefone.
- **Para casa:** exercício, tarefa, diário ou cuidado vão por link, a pessoa marca o que fez, e a consulta seguinte abre com a resposta.

Quanto devolve: abre clínicas que hoje usam papel ou sistema de médico adaptado, e cada uma compra o sistema dela, não um genérico.

## O que a Silvea confere antes de gravar
Regras que valem na tela e no servidor.
- **Profissão.** Em clínica de duas profissões, quem atende lê e muda só o prontuário da sua. Alergia e o que a enfermagem registra são de todos.
- **Alergia.** Todo mundo que atende e a enfermagem registram. Ela aparece na ficha, na janela do horário e no box da internação, e o cuidado que cita a alergia pede conferência.
- **Nome.** Nome que ninguém tem não vira o parecido: a Silvea diz que não achou, mostra os parecidos e espera o toque.
- **Dia.** Chegou, faltou e atender existem só no dia do horário. Fora do expediente, o botão diz Marcar mesmo assim.
- **Dinheiro.** Veio menos, o resto fica numa conta aberta; veio mais, vira crédito. Desconto é aprovado por outra pessoa e, se só há uma que aprova, a tela e o histórico dizem isso. Atendimento sem conta não soma: aparece à parte, com a lista.
- **Número.** Peso, sinal e temperatura estranhos pedem confirmação, e o impossível é recusado. Leitura errada se corrige com motivo, e as duas ficam.
- **Papel.** Hora, data, dias e CPF impossíveis não saem. Receita de animal leva espécie, raça, sexo e o último peso, e diz que espécie e dose não são conferidas.
- **Encerrar.** Ficha preenchida e não guardada segura o encerramento até a pessoa guardar ou descartar.
- **Pessoa errada.** O atendimento leva o que nasceu nele, inclusive a boca, dente por dente. O que tem vida própria fica, e a tela diz o que conferir.
- **Cargo.** Trocar o cargo tira os acessos a mais, a não ser que a gerência diga que ficam.

## No aparelho
A Silvea se instala pelo navegador, sem loja, no Android, no iPhone, no iPad e no computador. Cada clínica instala a sua, com o nome dela.
- **Convite:** no celular, uma faixa no alto, uma vez só. Depois fica no menu da pessoa e na busca. Onde o navegador sabe instalar é um botão; no iPhone, três passos.
- **Sem internet:** no lugar do erro do navegador, uma página nossa que volta sozinha para onde a pessoa estava. Nada é guardado para usar sem rede, de propósito: computador de recepção é de todo mundo.
- **Versão nova:** quem deixa aberto por dias vê uma faixa com Atualizar. Nunca recarrega sozinha.
- **Papel no iPhone instalado:** lá a página não imprime, e um PDF aberto na janela prende a pessoa. O papel vai para a folha do aparelho, que abre, imprime e guarda (`nucleo/envio.ts`).
- **Aplicativo do Android, para quem atende:** o dia nativo com Atender, abrir com a digital, papel, câmera e ditado do aparelho; o resto são as telas de sempre por dentro. Ainda não está na loja. Ver `docs/ANDROID.md`.

## O que muda por lei, avisado antes
O Hoje da gerência traz uma linha com o que muda e em que dia, só para a clínica que ainda tem algo a fazer: confirmar a classificação de IBS e CBS da nota, saber que a receita com retenção passa a sair em papel, trocar o certificado da empresa, renovar um papel que vence em 30 dias. A linha some quando é resolvida. As datas moram num lugar só, `nucleo/src/prazos.rs`.

## Consulta por vídeo
Módulo desligado por padrão, em medicina, odontologia, nutrição, veterinária, psicologia, fisioterapia, fonoaudiologia e terapia ocupacional. O vídeo é parte da consulta aberta, não outra janela nem outro programa.

- **O paciente** abre o mesmo endereço em que confirma e avisa que chegou. Confere quem é, vê e ouve a si mesmo antes, lê o combinado da profissão, diz em que cidade e bairro está e entra. Não instala nada. Espera vendo a própria câmera e sabendo quem vai atender.
- **Quem atende** vê na lista do dia que a pessoa já está na sala. O vídeo fica ao lado da evolução, vai para qualquer canto e cresce num gesto. Mudar de tela não derruba a conversa, e encerrar o vídeo não encerra o atendimento.
- **O que só existe aqui.** O paciente toca no corpo em 3D, no celular dele, onde dói, e a marca aparece no corpo da consulta para quem atende aceitar. Quem atende mostra a peça em 3D, uma imagem da ficha ou a tela, e o paciente vê girar ao vivo. A foto da lesão sai da câmera do celular em qualidade de foto, não do vídeo, e só entra na ficha com o sim do paciente àquela foto.
- **Rede ruim.** A qualidade desce sozinha, até ficar só o som, e volta a subir. Se a internet cai ou troca de wifi para 4G, a conversa se refaz sozinha. Se a rede não deixa, a tela diz isso, com o telefone ao lado, e não culpa a pessoa.
- **O que fica.** Nada é gravado. No prontuário ficam o texto que a pessoa leu e aceitou, a hora, onde disse estar, o começo e o fim. Sai no papel do atendimento.
- **Quem entra.** Só quem tem o link daquele horário e conferiu quem é, e só quem atende. Um aparelho de cada lado. A sala abre 30 minutos antes e acaba com o atendimento.

**O que cada conselho pede**, lido na fonte em 25/12/2026: Lei 14.510/2022, CFM 2.314/2022, CFO-SEC 278/2025, CFN 760/2023, CFMV 1.465/2022, CFP 9/2024, COFFITO 619/2025 e CFFa 580/2020. O combinado que o paciente lê muda com a profissão, em `servidor/crates/video/src/termo.rs`. Na veterinária, sem consulta presencial registrada, quem atende escreve o motivo. Estética e podologia não entram: não achamos regra própria. A tela não diz que a clínica está em dia com o conselho: isso falta um advogado conferir, junto com o cadastro que alguns conselhos pedem do profissional e, na medicina, o registro da empresa que oferece a plataforma.

**Os caminhos.** Imagem e som vão direto de um aparelho ao outro, cifrados. Não usamos servidor de terceiro nem para achar endereço: quem cuidasse dele saberia quem fala com qual clínica e quando. Por isso a clínica em rede separada do paciente precisa do nosso relé (`entrega/rele.sh`).

## Vigilância em dia
Temperatura por turno, validades, roteiros e esterilização num lugar só. Cada anotação leva segundos e o que saiu da faixa vira ocorrência com o que foi feito. No atendimento, o pacote esterilizado fica ligado ao paciente. Quando o fiscal chega, a pasta sai pronta em PDF. Módulos `vigilancia` e `esterilizacao`. Nutrição, psicologia, fono e terapia ocupacional têm só os papéis que vencem, no módulo `papeis_em_dia`: registro no conselho, CNES, alvará, seguro e certificado.

## Ligações da clínica
Chaves com alcance e prazo, API aberta (`INTEGRAR.md`), avisos assinados para outro sistema com nova tentativa sozinha, agenda no Google, na Apple ou no Outlook por endereço secreto, botão de marcar no site da clínica e WhatsApp oficial quando houver conta. Cada ligação mostra se está funcionando e a última conversa. Nenhuma ligação com banco por enquanto.

**A Ponte** é um programa pequeno que fica num computador do consultório e liga ultrassom, raio-x, tomógrafo, endoscópio, ECG e o PACS à Silvea. O paciente do dia aparece no aparelho, e a imagem cai sozinha no prontuário. Só fala para fora, sem abrir porta no roteador. Se a internet cai, as imagens esperam no disco e saem quando ela volta. Pareia com um código de 8 letras, e Testar diz em palavras o que está errado. Ver `docs/PONTE.md`.

**Ligar uma IA.** Módulo opcional. A clínica liga a IA que já usa (Claude, ChatGPT, Cursor ou outra que fale MCP) e pergunta à agenda, ao cadastro e ao caixa sem abrir tela. A gerência escolhe o que ela alcança e como age, e vê na hora o que cada frase faria. O que a IA quer mudar vira um pedido: aparece em Hoje e no sino para quem poderia fazer aquilo, com o antes, o depois e o dia em volta; a pessoa aprova, ajusta ou recusa, e pode desfazer. Só depois do ensaio o pedido chega a alguém, então ninguém aprova o que não daria certo. Prontuário não sai em nenhum modo. Devolve o tempo de procurar e digitar, sem entregar a agenda a um robô.

## Contas da consulta
Módulo `calculos`, desligado por padrão até um profissional de saúde ler, para médica, nutrição, veterinária e fisioterapia. Contrato em `API-AREAS.md`.
- **A conta nasce da frase.** Quem escreve "creatinina 1,4" ou "DUM 10/08" na evolução vê o resultado pronto na margem, ao lado da palavra. Ninguém procura calculadora.
- **A mesa.** Na parte Contas, os números da ficha ficam uma vez só no alto, cada um com a origem e o dia. Trocar um refaz todas as contas embaixo, e o digitado vai para a ficha com um toque.
- **Aberta**, a conta mostra o resultado, a faixa que a fonte publica com a gota no lugar, a fórmula, a referência com endereço e a ressalva. Número antigo avisa há quanto tempo é; o que falta é pedido pelo nome, nunca vira zero.
- **Pôr no texto** escreve a frase com os números e a fonte, e se desfaz. Informa a faixa publicada: não diagnostica nem indica conduta.
- **Na médica:** filtração do rim (com a linha de todos os exames da ficha), depuração de creatinina, IMC, superfície corporal, semanas da gestação e parto provável, por menstruação e por ultrassom. **Na nutrição:** IMC com a faixa da idade e a energia do dia da criança. **Na fisioterapia:** caminhada de 6 minutos com o previsto para brasileiros e os batimentos no exercício. **Na veterinária:** superfície corporal e energia em repouso de cão e gato.
- **O que devolve:** a conta que levava um site e uma cópia à mão sai sozinha, com a fonte escrita no prontuário.

A curva de crescimento da OMS continua fora: a licença das tabelas não deixa usar em produto pago sem autorização por escrito.

## Exames de imagem
Módulo `imagens`, desligado por padrão, para médica, odonto, veterinária e fisioterapia. Contrato em `docs/API-IMAGENS.md`.
- **Pedir** é escolher duas palavras na consulta. O nome aparece na lista do aparelho, e a imagem volta para a ficha sem ninguém digitar nada.
- **Só casa sozinho pelo número do nosso pedido.** O resto espera em Chegou sem dono, com quem parece ser e por quê, e a pessoa liga com um toque. Trocar e soltar têm volta.
- **Linha do tempo:** cada exame no dia em que foi feito, e embaixo a mesma medida visita a visita. Tocar abre o palco, que nasce da gota naquele ponto.
- **O visor** roda no navegador: brilho, zoom, giro, inverter, filme na velocidade do aparelho, distância, ângulo, área com média e nota. A visita anterior fica ao lado e anda junto. Sem escala do aparelho ele diz "sem escala", nunca inventa milímetro. A medida entra na evolução como frase, com um toque. É para consulta, não é estação de laudo, e a tela diz isso.
- **Ligar aparelhos**, dentro de Ligações: o caminho da imagem desenhado, código para a Ponte, aceitar aparelho (preso ao endereço de onde falou), PACS, pasta vigiada e Testar em palavras.
- **O que devolve:** ninguém redigita nome no aparelho nem procura exame em outro computador, e a comparação com a visita passada leva um toque.

## Painel da Silvea
Para quem vende e cuida do sistema, em `painel.<domínio>`, com segundo fator obrigatório. Não enxerga paciente, prontuário nem agenda.
- **O menu** vai do negócio ao técnico: Clínicas, Vender, Dinheiro, Equipe e, no fim, Técnico. Erros, registros e servidores não dividem lugar com quem paga e quem compra.
- **Clínicas:** quem precisa de alguém vem primeiro, e a lista diz se cada uma pagou. A ficha abre respondendo três coisas: se está em dia, quem usa e o que falta. Logo embaixo, a um toque, o que mais se faz: dar desconto, liberar um recurso, dar lugar a mais uma pessoa, avisar na tela dela e chamar no WhatsApp. Depois vêm uso dos últimos 14 dias, contato, anotações e tudo o que já foi feito.
- **Pronto para vender:** uma linha por coisa que a compra pelo site precisa (porta, preço dos planos, preço da pessoa a mais, cobrança ligada, a chave do Stripe respondendo e com todas as permissões, e-mail, conversa e dados da empresa), com o botão que resolve. O que impede a compra vem primeiro. Abrir a tela pergunta ao Stripe se a chave serve, sem mudar nada lá. Se a porta está aberta e a compra não funciona, a Visão geral avisa no alto.
- **Abertura:** o convite com plano, área, prazo e como se paga (antes de entrar, com dias grátis ou combinado à parte), pronto para o WhatsApp. O caminho de quem abriu mostra onde cada um parou, da profissão à primeira consulta, sem dado de paciente. A porta para quem não tem convite nasce fechada, e só o dono mexe nela: por pedido, com fila para aprovar, ou aberta. Quem tem dias grátis aparece pelo que falta, com o botão de avisar, estender ou virar cliente.
- **Recursos:** cada recurso mostra uma gota por clínica: cheia usa, vazia pode e não usa, traço está fora. Dá para liberar em todas, aos poucos ou parar com motivo, e antes de confirmar aparece quem ganha e quem perde. Numa clínica só, dá para dar, tirar ou emprestar até um dia.
- **Planos:** o plano mora num lugar só, em Planos e cupons: preço, pessoas, recursos, quem está nele, quanto traz por mês, se aparece no site, em que ordem e com qual em destaque. Mudou aqui, mudou no site, com a figura de como ficou logo abaixo. Plano à venda sem preço entra na fila da Visão geral. O cartão aparece como fica enquanto se escreve, e antes de guardar se lê quais clínicas perdem e quais ganham cada recurso. Quem não cuida de cobrança vê, e não muda.
- **Quem já está no plano não perde nada por surpresa:** diminuir o limite, tirar um recurso ou subir o preço deixa quem já estava com o que tinha, e a janela diz quem são. Dá para mudar para todas, dizendo. O que melhora vale para todas, na hora. A ficha mostra o que ficou de antes, com o botão de passar a clínica para o plano de agora, e trocar de plano também passa. Quem assina pelo cartão paga o que assinou até trocar de plano, suba ou desça o preço. Quem marcou uma troca fica com o preço, o limite e os recursos que leu ao marcar, mesmo que o plano mude antes do dia. Quando a mudança apaga o que alguma clínica guardava, não há Desfazer.
- **Trocar o plano de uma clínica:** escolher mostra antes o que muda, do preço ao cartão, e só vale depois de confirmar. Cada opção diz quantos recursos vêm a mais ou a menos, e o plano em que a equipe não cabe não se escolhe. O que o plano não leva some do menu, das telas e dos ajustes, e continua em Módulos, com Quero usar.
- **Pedido:** a gerência toca em Quero usar no que o plano não leva, e o pedido chega aqui com um botão que libera 14 dias.
- **Cobrança:** quem pagou, quem venceu e quanto entrou, com o lembrete pronto para o WhatsApp. Quem diz que recebeu é uma pessoa, menos em quem assina pelo Stripe, que cobra e avisa sozinho.
- **Assinaturas:** quem espera uma decisão vem primeiro. Quando o Stripe não responde três vezes seguidas, a tela diz por quê, o que isso faz com a clínica e onde se acerta. Depois de sete dias sem pagar, uma pessoa pode marcar a clínica para ficar só para leitura: escreve o que ela vai ler, vale na madrugada, e dá para desistir. Se o pagamento entra antes, nada acontece; se entra depois, tudo volta sozinho. Aqui também se acerta um valor diferente do contrato, se confere na hora e se para de cobrar. O desconto com prazo volta sozinho ao preço cheio, no Stripe também. Troca de plano que a clínica marcou aparece aqui com o dia, e enquanto ela espera o painel não muda o plano nem o valor.
- **Pessoa a mais:** cada plano diz quanto custa por mês cada pessoa além do limite, ou não vende. Mudar esse preço vale para quem comprar dali em diante.
- **Cupons** (pedido do cliente em 30/12/2026): um código dá porcentagem ou reais a menos por alguns meses, com prazo e número de clínicas se quiser. A pessoa digita ao abrir a conta ou em Meu plano, ou chega por link. Ela vê antes quanto paga, por quanto tempo e quanto fica depois. O painel mostra quem usou. Parar um cupom não tira o desconto de quem já assinou. Quem digita segura a vaga por 7 dias, ou até 7 dias depois dos dias grátis; quem assina fica com ela.
- **Site, em Promoções** (pedido do cliente em 30/12/2026): a faixa no alto e a janela de entrada se ligam no painel, com texto, prazo e cupom. Só o dono mexe. Cupom que não vale mais tira o anúncio do ar sozinho.
- **Visão geral:** abre dizendo o que pede alguém, na ordem do que custa mais: o que caiu, a compra parada, quem não paga, chamados, quem quer entrar, chegadas travadas. Cada linha leva ao lugar que resolve. Depois, quanto entrou no mês, quanto falta entrar e quanto vai entrar no próximo. A parte técnica fica embaixo. A gota mostra quantos minutos de falha ainda cabem no mês para cumprir 99,9%.
- **Sistema:** de uma hora a trinta dias, com uma gota em cada mudança que a equipe fez. Caminhos mostra o que pesa, o que falha e o que piorou contra a semana passada. Disponibilidade guarda noventa dias e cada versão. Banco e tarefas mostra o que roda sozinho e o que travou.
- **Erros:** cada um vem em português: o que é, o que a clínica sente, o que fazer e o botão que leva lá. O registro técnico fica embaixo, para copiar. Busca demorada no banco fica numa linha fechada no fim, e não abre alerta nem conta como defeito. O mesmo defeito é uma linha só, venha do servidor, da tela de alguém ou de tarefa de fundo, com quantas vezes, em quais clínicas e desde que versão. Alguém pega, resolve ou ignora, e o resolvido que acontece de novo volta sozinho.
- **Registros:** cada pedido que falhou, demorou ou foi recusado, e uma amostra dos normais, por 14 dias. Arrastar no gráfico recorta o tempo, e dá para ver ao vivo. A pessoa lê na tela dela um código de oito letras, e o código acha o pedido. O registro de acesso que a lei manda guardar por 6 meses é outro, e nenhuma tela mostra: ver `ARQUITETURA.md`.
- **Alertas:** o sistema confere as regras a cada minuto, abre o incidente, avisa no Slack, no Discord ou em outro sistema, e fecha quando o sinal some. A equipe escreve o que sabe, e escolhe o que as clínicas leem em `/situacao`.
- **Auditoria:** cada linha leva o selo da anterior. Se alguém mexer no banco por fora, Conferir a corrente diz em qual linha. Levar planilha também fica escrito.
- **Acessos:** as travas que faltam fechar, quem da Silvea está dentro agora, de onde vêm as senhas erradas e que clínicas usam o código no celular.
- **Chaves:** ligam o Grafana, um cofre de auditoria ou uma planilha. Só leem, têm prazo e cortam na hora.
- **Uso:** pessoas por dia em cada clínica, quem caiu, quem parou e quem está para passar do plano. Embaixo, o sinal de senha dividida: o mesmo acesso em dois computadores ao mesmo tempo, em vários dias. Só a conta, sem dizer de quem, para uma pessoa conversar. Nada é bloqueado.
- **Papéis:** dono, operação, atendimento, financeiro e leitura. Todos veem o painel, cada um muda só a sua parte.
- **Ctrl K:** um campo acha tela, clínica, recurso, erro e código de pedido.
- **Avisar:** recado no alto da tela de todas ou de uma, com prazo para sumir.
- **Receita:** o mês contado como história: com quanto começou, o que entrou, o que se perdeu e onde chegou, com cada número abrindo quem está por trás. Mais quem fica, atraso, previsão e gastos nossos.
- **Implantação e chamados:** os passos de cada clínica nova, com o que o próprio sistema já confere sozinho, e a fila de pedidos de ajuda com prazo, conversa e o contexto da clínica ao lado. A gerência pede ajuda de dentro da tela dela e recebe a resposta ali.
- **Saúde das clínicas:** uma nota de 0 a 100 com as seis partes à vista. Quem está para sair aparece antes de sair.
- **Limites:** quanto cada plano leva de pessoas, espaço, mensagens, IA e chamadas da API, e quem está perto do teto.
- **Desenvolvedor:** entregas de aviso que falharam, uso da API aberta, versões e migrações no ar.
- **Estrutura:** o desenho das máquinas, o que cada uma tem de folga e há quanto tempo a cópia foi feita.

Quanto devolve: vender o recurso a quem já pediu, parar um defeito sem tirar o sistema do ar, e saber do problema antes de a clínica ligar.

## O site
Decisão do cliente em 27/12/2026, no lugar da imersão em 3D, que ficou feia: o site é branco, claro, com paisagens, conteúdo, números e planos, com o acabamento do salte.app como régua e o caminho até abrir a clínica. No mesmo dia ele recusou a frase "o sistema da clínica que fala" com a profissão trocando, e pediu a IA, as coisas boas do sistema e a diferença entre os planos.

Por enquanto, o site conta só o que já funciona. Ele fala do Assistente, e a IA que ouve a consulta, organiza as anotações ou liga Claude e ChatGPT volta ao texto quando estiver ligada e provada. É decisão da Nina em 27/12/2026, que o cliente ainda pode mudar, e não apaga o pedido dele.

- **A frase é "Você pede. A Silvea faz."**, e o topo prova na hora: o Assistente recebe um pedido, lê e responde, em seis cenas. É a demonstração da casa, com nomes inventados e aviso na tela.
- **A pessoa escreve o próprio pedido.** Na inicial e em Assistente, quem lê é o leitor de dentro do sistema (`faz/entende` e `pergunta/entende`), com a clínica de exemplo dos testes. A tela diz o que ele entendeu, se faria na hora ou esperaria, e pergunta o que faltou. Não há resposta com número inventado, e nada sai do navegador. O código (`web/src/vitrine/experimenta.ts`, 26 KB) desce quando a caixa chega perto ou é tocada. Sem ele, fica a lista de pedidos.
- **A ordem da inicial é a da dúvida:** é para mim, como é, o que muda no meu dia, como eu mudo, é seguro, quanto custa. A comparação é só com papel e planilha, e nunca com outro sistema. No telefone, o que repete outra página vai escrito, sem desenho, e a lista de guias mora em `/guias/` e no rodapé.
- **Como é a mudança**, por de onde a pessoa vem: outro sistema, planilha, caderno e Google Agenda (`MUDANCA`, em `site-conteudo.mjs`). Cada passo foi feito na tela de mudança, com arquivo inventado, antes de ser escrito. Sistema nenhum é citado pelo nome.
- **A profissão escolhida acompanha a pessoa.** De uma página de profissão para Planos, Assistente ou Segurança ela vai no endereço (`?area=`), e todo botão de assinar a leva. O site não guarda isso no aparelho: a página de privacidade diz o que ele guarda.
- **O link mandado numa conversa mostra a profissão:** cada uma tem o cartão dela em `web/public/compartilhar`, 1200 por 630, com a mesma peça da página. Mudou o título de uma profissão, o cartão se refaz.
- **Nenhum pedido do site é inventado.** `web/src/vitrine/promessas.test.ts` passa cada frase pelo motor de verdade, com a permissão do cargo, e confere os planos com os módulos do servidor. Frase nova no site que a Silvea não entende quebra o teste.
- **Cada profissão mostra a peça dela**, fotografada do próprio sistema por `ferramentas/vitrine_pecas.js`, e tem a sua foto (pedido do cliente em 27/12/2026): quem vê reconhece o trabalho. A foto em pé, `web/src/vitrine/oficios`, está no menu, em Outras profissões, no dia dela e na abertura; a paisagem fica atrás do Assistente, no alto da página. Origem e licença em `web/src/vitrine/pecas/ORIGEM.md`; o crédito do BodyParts3D fica no pé de toda página.
- **O que se conta:** o Assistente e o limite dele, a vaga que abriu, o Pix, a consulta sem formulário, o celular do paciente, em que dia a clínica se paga, a assinatura, o convênio e o Desfazer. Como cada coisa funciona por dentro fica de fora, porque concorrente também lê.
- **O celular é um aparelho de verdade**, desenhado em CSS (`.fone`), com as telas do link do paciente: a presença, a vez e o papel ou o Para casa. Nome, papel e tarefa são os da profissão da página (`casa`, em `site-conteudo.mjs`), e o texto da consulta passa pelo motor do prontuário no teste. Psicologia e estética não mostram remédio.
- **Outras profissões** é um passador de ponta a ponta: setas, dedo, mouse puxando e a linha âmbar que mostra onde se está. Barra de rolagem do navegador não aparece.
- **Fale ou arraste:** a frase e a agenda são a mesma coisa. A Rosa sai do horário dela, a vaga aparece com quem espera por ela, e a cena acaba no pedido do topo da página. Dura menos de cinco segundos e para no primeiro toque. Dá para arrastar, usar as setas ou trocar a palavra na frase. Sem movimento ou sem código, a resposta já está na tela. Código em `web/src/vitrine/arrasta.ts`.
- **Movimento só onde explica:** nada se repete sozinho por mais de cinco segundos sem botão de parar. No guia de faltas, as barras crescem juntas até o resultado sem lembrete, e o âmbar mostra o que ele acrescenta. A foto da lista vira o alto do guia, e a gota do índice acompanha a leitura.
- **Peso:** a inicial abre com até 25 KB de HTML, estilo e código, fora letras e fotos. O que só as outras páginas usam fica em `web/src/vitrine/dentro.css`, e a cena de arrastar desce quando chega perto. Nome de classe de cena vale só dentro dela (`.mesa .volta`).
- **Sete dias para desistir** (pedido do cliente em 30/12/2026): não gostou, a Silvea devolve tudo. Quem devolve é uma pessoa, no painel, com código e motivo: a cobrança para antes, e só então o dinheiro volta. Se alguém devolve direto no Stripe a única mensalidade, a cobrança para sozinha.
- **Uma profissão de cada vez:** o painel diz quais a compra pelo site aceita. Nas outras, a página continua contando o que o sistema faz, e no lugar de comprar guarda o e-mail de quem quer ser avisado. Convite abre qualquer uma.
- **A nota da mensalidade:** quem compra diz o CPF ou CNPJ e o endereço antes de pagar. O painel lista o que falta emitir em cada mês, com os dados prontos para copiar, e guarda o número. Quem emite é uma pessoa.
- **Preço que sobe avisa 30 dias antes**, como está nos termos, por e-mail e em Meu plano, no cartão e fora dele.
- **Termos e privacidade** (pedido do cliente em 30/12/2026): `/termos/` e `/privacidade/`, com o texto em `web/src/vitrine/termos.json` e `privacidade.json`. O aceite de quem abre a clínica usa o mesmo arquivo: mudou uma palavra, mude a versão. Dado da empresa que falta fica nulo em `empresa.json`, nunca inventado. São minutas, à espera de um advogado.
- **O site é claro sempre**, com o aparelho no escuro ou não (`color-scheme: only light`). Campo novo diz a cor do fundo e a da letra.
- **Páginas:** a inicial, Assistente, três de sistema, uma por profissão, Segurança, Planos e os guias. O texto mora em `web/ferramentas/site-conteudo.mjs`, `web/ferramentas/site-sistemas.mjs` e `web/ferramentas/site-guias.mjs`, e `web/ferramentas/site.mjs` escreve o HTML antes de cada build. O que ele escreve não vai para o repositório.
- **O painel manda no site** (pedido do cliente em 31/12/2026): nome, tamanho, preço, pessoa a mais, recurso, frase, ordem e destaque de cada plano saem do painel, em Planos e cupons. Mudou lá, mudam junto os cartões, a comparação, as frases que falam de plano em qualquer página, os dados para a busca, o `llms.txt`, a abertura e Meu plano, na visita seguinte. Ninguém escreve número de pessoas nem nome de plano à mão numa página: pede o pedaço com `agora()`, de `web/ferramentas/site-agora.mjs`, e `planos.test.ts` barra o que escapar.
- **Como chega à página:** o build deixa marcado cada lugar que o painel manda, com um texto de reserva dentro, e `servidor/silvea/src/vitrine.rs` escreve por cima antes de entregar. O desenho mora num lugar só, `web/ferramentas/site-planos.mjs`: a prévia do painel usa o mesmo, e `planos-prova.json` cobra que os dois escrevam igual. `web/src/vitrine/no-site.json` só aparece se o banco não responder desde que o servidor subiu.
- **Os planos com que a Silvea nasceu:** Essencial 1 pessoa, Clínica até 3, Rede até 10 (pedido do cliente em 30/12/2026), com a divisão aprovada em 27/12/2026. A conta é de todas as pessoas com acesso, e a recepção também conta. A promessa que continua é que a clínica recebe o que o site mostra: `servidor/silvea/src/planos.rs` muda um plano, lê a comparação do site e pede uma rota de cada recurso. Recurso novo na divisão só entra se o servidor recusa sem ele.
- **Dados da Silvea** (pedido do cliente em 31/12/2026): razão social, CNPJ, endereço, e-mail, encarregado e o WhatsApp de quem atende se escrevem no painel, em Site, e só o dono muda. Alimentam o rodapé, os termos, a privacidade e a conversa. Vazio não aparece, e nada se inventa. `web/src/vitrine/empresa.json` e `contato.ts` são a reserva.
- **Plano que sai do site** não se compra mais, e quem está nele continua. Cabem até quatro lado a lado.
- **Botão e cartão têm cor** (pedido do cliente em 27/12/2026): no branco, linha cinza some. O botão de assinar é sempre âmbar cheio, em todos os planos. O segundo botão e o cartão de plano levam a borda âmbar de 2 px.
- **Botões:** o de começar leva a `abrir.<domínio>/abrir/?area=...`, que já começa no segundo passo. No cartão de um plano, leva também `plano=`, e com promoção, `cupom=`: a abertura chega com os dois escolhidos. Entrar pede o endereço da clínica, no computador e no menu do celular, e aceita o nome, o endereço inteiro ou o link colado. Endereço sem clínica volta para lá. O número de Conversar mora em `web/src/vitrine/contato.ts`.
- **Porta:** o que o visitante vê ao abrir depende do painel. Fechada, só quem tem convite; por pedido, deixa o contato; aberta, a pessoa escolhe o plano, preenche a clínica, paga no Stripe e entra (pedido do cliente em 30/12/2026, no lugar do teste grátis). Convite pode ter dias grátis ou cobrança combinada à parte.
- Só entra número e promessa que dá para provar. Sem cliente, depoimento ou porcentagem inventados. O preço, a faixa e a janela de entrada vêm do painel e nunca se escrevem no repositório, que é público: sem resposta, a página mostra a frase que já tem. Nota fiscal fica de fora até a primeira sair de verdade.
- **Artigos** (pedido do cliente em 29/12/2026): cada tema da lista-mestra tem o seu endereço em `/guias/`. O que é pergunta própria tem página; o que repete outra leva a ela por 301, em `web/ferramentas/site-desvios.mjs`. O texto mora em `web/ferramentas/artigos/`, um arquivo por grupo de profissão, e a paisagem de cada um nasce em `ferramentas/vitrine_artigos.py`. O cliente decidiu, no mesmo dia, que os artigos são escritos e conferidos aqui, sem esperar leitura de advogado nem de profissional de saúde. Por isso: norma só entra lida no texto oficial, com o endereço no fim da página (`fontes`); artigo de cuidado (`saude`) organiza registro, conversa e retorno, nunca traz dose, técnica, conduta, intervalo nem sinal de alerta, e diz na página que a decisão é de quem atende; tela da Silvea só se cita se existe no código. `artigos.test.ts` barra frase repetida, artigo com a palavra trocada, preço e enfeite, e `busca.test.ts` cobra que todo desvio caia numa página que existe.
- **Uma busca por página** (pedido do cliente em 29/12/2026): quem procura um sistema vem antes de qualquer artigo. `/sistema-para-clinicas/` é a casa com equipe, `/sistema-para-consultorios/` é quem atende sozinho, `/sistema-para-fisioterapeuta/` é o autônomo e `/sistema-para-fisioterapia/` é a clínica. A inicial fica com o nome Silvea. Texto de uma não se repete na outra, e `busca.test.ts` cobra.
- **Endereço limpo:** `/sistema-para-clinica-odontologica/`, só no domínio principal. `servidor/silvea/src/site.rs` põe o domínio nas páginas ao subir, leva o endereço antigo ao novo (`/odontologia/` também) e responde 404 de verdade ao que não existe. Clínica, painel e abertura pedem para ficar fora da busca em toda resposta: link de paciente que escapa não vira resultado. No domínio, a tela do sistema nunca aparece: `/hoje`, `/plataforma`, `/c/...` e arquivo que não existe são 404 com a página `nao-achei`. Fora o site, só `/situacao`, os ícones e as peças respondem ali. `/abrir` e o antigo `/vitrine/...` levam por 301, sempre para o nosso domínio.
- **Para a busca:** título até 62 letras e descrição até 165, um de cada por página, endereço oficial, mapa do site, imagem de prévia e dados estruturados ligados entre si. A mesma pergunta não é marcada em duas páginas. `web/src/vitrine/busca.test.ts` cobra tudo isto.
- **Para resposta de IA:** `/llms.txt` traz o que a Silvea é e a resposta de cada guia. O robô de IA pode ler o site inteiro.
- **Guias:** doze, com a pergunta como título e a resposta logo abaixo, entre 40 e 65 palavras. Cada regra foi lida no texto da norma, com o link no fim da página e o dia em que foi conferida. Dizem o que a lei pede, nunca que a Silvea cumpre por alguém. Faltam a leitura de advogado e de profissional de saúde. Prazo que o sistema também usa sai do mesmo número.
- **Quem está por trás:** o autor dos guias é a Silvea, sem pessoa inventada. Página Sobre só com nome, CNPJ e endereço de verdade.
- A letra dos títulos, Funnel Display, é só do site e da abertura. Paisagens CC0, com origem em `web/src/vitrine/fotos/ORIGEM.md`; fotos das profissões do Pexels, com origem e licença em `web/src/vitrine/oficios/ORIGEM.md`. Cada guia tem a foto do assunto dele, nunca paisagem (pedido do cliente em 27/12/2026): a farmacêutica que lê o celular, a cadeira vazia, o armário trancado. A origem está em `web/src/vitrine/guias/ORIGEM.md`, e guia novo entra com a dele em `ferramentas/vitrine_guias.py`.

## Migrações

O próximo número livre é o que vem depois do último arquivo em `banco/migracoes/`. O que falta na sequência ficou livre e não se usa.


## O que mostrar em dois minutos
O que faz uma clínica trocar de sistema. Cada item cabe numa demonstração curta.
1. **O retorno aparece sozinho.** Uma tela mostra, por mês, horário vago que foi preenchido pela espera, falta que virou remarcação, orçamento parado que fechou e retorno que voltou, cada linha com o caso atrás do número. Só conta o que saiu de uma ação feita no sistema, e a conta fica à vista.
2. **Nada é para sempre.** Toque em Desfazer, no alto de qualquer tela, e veja tudo o que foi feito, por quem, e desfaça ali: chegada, cancelamento, estorno, troca, tipo, nota, recibo.
3. **Instalação em um dia.** Traga a planilha do sistema antigo, confira o que entrou, desfaça se errou. A clínica vê o próprio dia montado antes de acabar a reunião.
4. **A recepção para de digitar.** Paciente faz a ficha no celular, chega lendo um código e a sala é chamada na televisão, sem mostrar nome completo.
5. **O médico sai com tudo pronto.** Fala, revisa, assina uma vez com o certificado dele, e receita, atestado e pedido saem juntos.
6. **Quanto cada atendimento deixa.** Preço menos taxa, repasse e material, por hora de sala. A dona descobre em uma tela qual procedimento paga a conta e qual só ocupa horário.
7. **O contador recebe uma pasta só.** Notas, recibos e movimento do mês num arquivo, com a lista do que ainda falta para fechar.
8. **Clínica pequena não é clínica pela metade.** A dona que também atende tem agenda, prontuário e dinheiro no mesmo acesso, e receita no primeiro dia: os remédios já vêm da lista da Anvisa, com a folha certa de cada um.
9. **Ninguém sai sem pagar por esquecimento.** Quem foi atendido e não tem nada no caixa aparece no Hoje de quem recebe.
