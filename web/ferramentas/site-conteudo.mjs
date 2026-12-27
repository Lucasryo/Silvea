/**
 * O que o site diz. Cada profissão tem texto próprio: página repetida não serve a quem lê nem à busca.
 * Só entra o que a Silvea faz hoje, dito por alto. Sem número de cliente, depoimento ou preço.
 */
export const PROFISSOES = [
  {
    id: 'medica', area: 'medica', caminho: 'clinica-medica', nome: 'Clínica médica', fala: 'medicina',
    titulo: 'Sistema para clínica médica e consultório',
    lema: 'Olhe para a pessoa.',
    abre: 'A tela acompanha a consulta sem pedir a sua atenção. O que precisa de papel sai pronto para assinar.',
    dia: [
      ['Antes', 'O dia já chega montado', 'Quem vem, a que horas e o que ficou pendente da última vez.'],
      ['Durante', 'Escreva do seu jeito', 'Um campo livre para escrever ou ditar. Sem formulário no meio da conversa.'],
      ['Depois', 'A pessoa sai com tudo', 'Receita, atestado e pedido de exame em PDF, e o retorno já marcado.'],
    ],
    avisos: [['Retorno marcado', 'quinta, 09:30'], ['Receita assinada', 'pronta em PDF']],
    perguntas: [
      ['Serve para consultório com um médico só?', 'Sim. Quem atende sozinho recebe o sistema sem o que só faz sentido com equipe.'],
      ['Dá para assinar com certificado digital?', 'Sim, com certificado A1. Sem certificado, o documento sai com a linha para assinar à mão.'],
    ],
  },
  {
    id: 'odontologia', area: 'odonto', caminho: 'odontologia', nome: 'Odontologia', fala: 'odontologia',
    titulo: 'Sistema para dentista e clínica odontológica',
    lema: 'Explicar é mostrar.',
    abre: 'Quem senta na cadeira entende antes de decidir. O plano e o orçamento andam juntos.',
    dia: [
      ['Antes', 'A cadeira sem buraco', 'A agenda mostra o que está livre e quem está esperando por uma vaga.'],
      ['Durante', 'O plano à vista', 'O que será feito, em quantas visitas, explicado para quem vai pagar e sentir.'],
      ['Depois', 'Orçamento que não se perde', 'O que foi apresentado continua à vista até a pessoa responder.'],
    ],
    avisos: [['Orçamento aprovado', '3 visitas'], ['Presença confirmada', 'amanhã, 14:00']],
    perguntas: [
      ['A Silvea faz orçamento odontológico?', 'Sim. O orçamento sai do plano de tratamento, e o recebimento fica ligado a ele.'],
      ['Precisa de computador potente?', 'Não. A Silvea abre no navegador do computador, do tablet e do celular.'],
    ],
  },
  {
    id: 'veterinaria', area: 'veterinaria', caminho: 'veterinaria', nome: 'Veterinária', fala: 'veterinária',
    titulo: 'Sistema para clínica veterinária',
    lema: 'Ele não fala. Você entende.',
    abre: 'O paciente é o animal, o contato é o tutor, e a história de cada um fica inteira.',
    dia: [
      ['Antes', 'Cada bicho com a sua história', 'O que já aconteceu, o que está por vencer e quem é o tutor.'],
      ['Durante', 'Conta feita na hora', 'Dose por peso e o registro da consulta no mesmo lugar.'],
      ['Depois', 'O tutor não esquece', 'Vacina e retorno ficam na fila de quem avisar.'],
    ],
    avisos: [['Vacina do Paçoca', 'vence terça'], ['Tutor confirmou', 'sexta, 10:00']],
    perguntas: [
      ['A ficha é do animal ou do tutor?', 'Do animal. Os contatos e o pagamento são do tutor, que pode ter vários animais.'],
      ['Serve para clínica com internação?', 'Sim. Internação e cirurgia fazem parte das ferramentas de veterinária.'],
    ],
  },
  {
    id: 'nutricao', area: 'nutricao', caminho: 'nutricao', nome: 'Nutrição', fala: 'nutrição',
    titulo: 'Sistema para nutricionista',
    lema: 'Comida de verdade, na vida de verdade.',
    abre: 'O plano sai do consultório e cabe na rotina de quem vai segui-lo.',
    dia: [
      ['Antes', 'O caminho de cada pessoa', 'Medidas e conversas anteriores lado a lado.'],
      ['Durante', 'O plano montado junto', 'Refeições e trocas do jeito que a pessoa come.'],
      ['Depois', 'No bolso de quem segue', 'O plano e a lista de compras abrem no celular, por um link.'],
    ],
    avisos: [['Plano no celular', 'link pronto'], ['Retorno em 30 dias', 'já na agenda']],
    perguntas: [
      ['Atendo grupos e empresas. Serve?', 'Sim. Há lugar para turmas de academia e para a visita técnica em empresa de alimento.'],
      ['Preciso de recepção para usar?', 'Não. Para quem atende só, a Silvea nasce sem recepção, recados nem salas.'],
    ],
  },
  {
    id: 'psicologia', area: 'psicologia', caminho: 'psicologia', nome: 'Psicologia', fala: 'psicologia',
    titulo: 'Sistema para psicólogo e clínica de psicologia',
    lema: 'O que é dito na sala fica na sala.',
    abre: 'Sessões, recibos e documentos em ordem, com um espaço que só quem escreveu abre.',
    dia: [
      ['Antes', 'A semana em uma olhada', 'Quem vem, quem confirmou e o horário que ficou vago.'],
      ['Durante', 'Só a escuta', 'O registro espera o fim da sessão, sem formulário aberto no meio.'],
      ['Depois', 'Anotação que é sua', 'Há uma parte do registro que só o autor abre.'],
    ],
    avisos: [['Sessão confirmada', 'hoje, 16:00'], ['Recibo emitido', 'em PDF']],
    perguntas: [
      ['Outras pessoas da clínica leem minhas anotações?', 'A anotação sigilosa só abre para quem a escreveu. Ela não vai para o papel nem para a busca.'],
      ['O sistema mostra receita de remédio?', 'Não. Psicólogo não prescreve remédio, e a Silvea de psicologia não tem receita.'],
    ],
  },
  {
    id: 'fisioterapia', area: 'fisioterapia', caminho: 'fisioterapia', nome: 'Fisioterapia', fala: 'fisioterapia',
    titulo: 'Sistema para fisioterapeuta e clínica de fisioterapia',
    lema: 'Um pouco mais longe a cada sessão.',
    abre: 'As sessões contadas e o avanço que a pessoa sente, agora também à vista.',
    dia: [
      ['Antes', 'Sabe em que sessão está', 'A de hoje, as que faltam e quem está acabando.'],
      ['Durante', 'O avanço registrado', 'Dor, movimento e força comparados com o começo.'],
      ['Depois', 'O que fazer em casa', 'A pessoa marca pelo celular o que fez entre uma sessão e outra.'],
    ],
    avisos: [['Sessão 7 de 10', 'faltam 3'], ['Presença confirmada', 'amanhã, 08:00']],
    perguntas: [
      ['Dá para vender pacote de sessões?', 'Sim. A conta mostra o que foi pago, o que foi feito e o que falta.'],
      ['Funciona no tablet, ao lado da maca?', 'Sim. A Silvea abre no navegador e se ajusta ao tamanho da tela.'],
    ],
  },
  {
    id: 'fonoaudiologia', area: 'fono', caminho: 'fonoaudiologia', nome: 'Fonoaudiologia', fala: 'fonoaudiologia',
    titulo: 'Sistema para fonoaudiólogo',
    lema: 'Toda voz encontra o seu lugar.',
    abre: 'Do primeiro som à conversa inteira, cada sessão deixa a próxima mais clara.',
    dia: [
      ['Antes', 'Onde a última parou', 'O que foi trabalhado e o que ficou combinado.'],
      ['Durante', 'Mostrar ajuda a explicar', 'Desenho da boca e da garganta para a família entender.'],
      ['Depois', 'Treino que continua', 'O que fazer em casa vai para o celular de quem cuida.'],
    ],
    avisos: [['Sessão confirmada', 'quarta, 10:30'], ['Para casa', 'link pronto']],
    perguntas: [
      ['Atendo crianças. Os pais acompanham?', 'O que é para fazer em casa abre pelo celular, por um link que a clínica manda.'],
      ['Serve para quem atende só?', 'Sim. A Silvea nasce no tamanho de quem atende sozinho e cresce se a equipe crescer.'],
    ],
  },
  {
    id: 'terapia-ocupacional', area: 'terapia_ocupacional', caminho: 'terapia-ocupacional', nome: 'Terapia ocupacional', fala: 'terapia ocupacional',
    titulo: 'Sistema para terapeuta ocupacional',
    lema: 'Abotoar a camisa. De novo.',
    abre: 'As pequenas coisas que devolvem o dia, acompanhadas uma a uma.',
    dia: [
      ['Antes', 'A rotina de cada pessoa', 'O que ela quer voltar a fazer, escrito e à vista.'],
      ['Durante', 'A casa entra na sessão', 'Cômodo por cômodo, o risco e o combinado.'],
      ['Depois', 'A família sabe o próximo passo', 'O combinado segue para o celular.'],
    ],
    avisos: [['Retorno marcado', 'segunda, 15:00'], ['Rotina da semana', 'link pronto']],
    perguntas: [
      ['Atendo em domicílio. Funciona no celular?', 'Sim. A Silvea abre no navegador do celular e pode ser instalada nele.'],
      ['O sistema tem coisas de médico no meio?', 'Não. Cada profissão tem o seu menu e as suas palavras.'],
    ],
  },
  {
    id: 'estetica', area: 'estetica', caminho: 'estetica', nome: 'Estética', fala: 'estética',
    titulo: 'Sistema para clínica de estética',
    lema: 'A pele muda devagar.',
    abre: 'Cuidado acompanhado com calma, com o que foi aplicado sempre registrado.',
    dia: [
      ['Antes', 'O histórico à mão', 'O que já foi feito, quando e com o quê.'],
      ['Durante', 'Ponto, produto e lote', 'O registro de cada aplicação fica no desenho.'],
      ['Depois', 'Fotos que comparam', 'A mesma foto, visita a visita, lado a lado.'],
    ],
    avisos: [['Sessão 3 de 6', 'faltam 3'], ['Pagamento recebido', 'recibo em PDF']],
    perguntas: [
      ['Dá para registrar o lote do que apliquei?', 'Sim. Produto, lote e quantidade ficam no registro da aplicação.'],
      ['O sistema promete resultado ao cliente?', 'Não. Ele registra e compara. Quem avalia e decide é o profissional.'],
    ],
  },
  {
    id: 'podologia', area: 'podologia', caminho: 'podologia', nome: 'Podologia', fala: 'podologia',
    titulo: 'Sistema para podólogo e clínica de podologia',
    lema: 'Tudo se apoia aqui.',
    abre: 'Do primeiro passo ao próximo retorno, cada pé com a sua história.',
    dia: [
      ['Antes', 'Quem volta e por quê', 'O que ficou para olhar de novo já aparece.'],
      ['Durante', 'Marque no lugar certo', 'Cada achado no desenho do pé, até sarar.'],
      ['Depois', 'O retorno não se perde', 'A próxima visita sai marcada.'],
    ],
    avisos: [['Retorno em 15 dias', 'já na agenda'], ['Presença confirmada', 'sábado, 09:00']],
    perguntas: [
      ['Serve para atendimento em casa?', 'Sim. A Silvea abre no celular, onde você estiver com internet.'],
      ['Preciso de conselho profissional para abrir?', 'Não. Na podologia o registro em conselho não é pedido.'],
    ],
  },
];

export const PERGUNTAS = [
  ['O que é a Silvea?', 'A Silvea é um sistema de gestão para clínicas e consultórios no Brasil. Cada profissão tem o seu: menu, palavras, consulta e documentos são os de quem atende.'],
  ['Como faço para começar?', 'Escolha a sua profissão e abra a clínica pelo próprio site: nome, quem atende e o acesso. Em algumas fases a entrada é por pedido, e uma pessoa da Silvea responde pelo WhatsApp.'],
  ['Serve para quem atende sozinho?', 'Sim. Quem atende sozinho recebe um sistema sem o que só faz sentido com equipe.'],
  ['Dá para trazer os dados que já tenho?', 'Sim. Planilhas e arquivos que o sistema antigo exporta podem ser trazidos, com conferência antes e a possibilidade de desfazer.'],
  ['E se eu quiser sair?', 'Os seus dados saem com você, em arquivo aberto.'],
  ['Preciso instalar alguma coisa?', 'Não. A Silvea abre no navegador do computador, do tablet e do celular, e pode ser instalada no aparelho por ele, se você quiser.'],
  ['Quanto custa?', 'O valor depende do tamanho da equipe e é combinado antes de qualquer compromisso.'],
  ['A Silvea cuida da LGPD por mim?', 'Nenhum sistema cuida sozinho. A clínica continua responsável pelos dados dos seus pacientes. A Silvea ajuda com acesso por cargo, histórico de quem fez o quê e separação entre clínicas.'],
];

export const PLANOS = [
  ['Essencial', 'Até 5 pessoas', 'Para o consultório e a clínica que está começando.'],
  ['Clínica', 'Até 25 pessoas', 'Para a equipe com recepção, quem atende e gerência.'],
  ['Rede', 'Sem limite de pessoas', 'Para quem tem uma operação maior.'],
];

/** O que o sistema protege, em frases que se conferem no código. */
export const GARANTIAS = [
  ['Cada clínica separada', 'O que é de uma clínica não aparece para outra. A separação é conferida pelo próprio banco de dados.'],
  ['Acesso por cargo', 'Cada pessoa alcança o que o trabalho dela pede, e nada além.'],
  ['Histórico de tudo', 'Fica registrado quem fez o quê, e quando. O que dá para desfazer, desfaz.'],
  ['PIN no que não volta', 'Ação sem volta pede PIN e motivo antes de acontecer.'],
  ['A gente não lê prontuário', 'O painel com que a Silvea opera não abre paciente, prontuário nem agenda.'],
  ['Os dados são seus', 'Você leva tudo embora quando quiser, em arquivo aberto.'],
  ['Decisão é de gente', 'A tecnologia sugere e mostra o porquê. Quem decide e assina é o profissional.'],
];
