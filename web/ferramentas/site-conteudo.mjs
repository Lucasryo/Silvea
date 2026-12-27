/**
 * O que o site diz. Cada profissão tem texto próprio: página repetida não serve a quem lê nem à busca.
 * Só entra o que a Silvea faz hoje. Sem número de cliente, depoimento ou preço. Toda frase de pedido passa pelo
 * leitor de verdade em `src/vitrine/promessas.test.ts`: o site não mostra o que o Assistente não entende.
 */
export const TESTE = 14;

/* Um pedido de demonstração. Na frase, o que fica entre colchetes é o que o Assistente sublinha. */
const feito = (diz, dia, hora, quem, linha, botoes = ['Comprovante', 'Avisar', 'Desfazer']) => ({ tipo: 'feito', diz, dia, hora, quem, linha, botoes });
const cartao = (frase, botao, nota, texto = '') => ({ tipo: 'cartao', frase, botao, nota, texto });
const lista = (titulo, linhas, botao, sub = '', alerta = false) => ({ tipo: 'lista', titulo, linhas, botao, sub, alerta });
const pix = (quem, valor, linha) => ({ tipo: 'pix', quem, valor, linha });
const cena = (rotulo, quem, frase, pensa, ...resp) => ({ rotulo, quem, frase, pensa, resp });
const PIN = 'Você confere e emite com o seu PIN.';

export const CENAS = [
  cena('Mudar um horário', 'recepcao', 'Muda a [Rosa Amaral] para [quinta às 15h]', 'Procurando quem é',
    feito('Rosa está no horário novo.', 4, '15:00', 'Rosa Amaral', 'Retorno, Dra. Marina Falcão', ['Comprovante', 'Avisar Rosa', 'Desfazer'])),
  cena('Conferir alergia', 'medica', 'Posso dar amoxicilina para a Nair Coelho?', 'Olhando a ficha',
    lista('Nair tem alergia registrada a penicilina.', [['Alergia', 'Penicilina'], ['Amoxicilina', 'é da mesma família']], 'Abrir a bula na Anvisa', 'Quem decide é você.', true)),
  cena('Preparar papéis', 'medica', 'Atestado [de 2 dias] para o [Bruno Lacerda] e pede [hemograma]', 'Separando os dois pedidos',
    cartao('Atestado para [Bruno Lacerda] de [2 dias]', 'Levar para o papel', PIN), cartao('Pedido de exame para [Bruno Lacerda] com [hemograma]', 'Levar para o papel', PIN)),
  cena('Cobrar no Pix', 'recepcao', 'Gera o Pix da consulta do [Bruno Lacerda]', 'Olhando a conta',
    pix('Bruno Lacerda', 'R$ 280,00', 'Consulta de hoje, às 11:00')),
  cena('Saber quem falta', 'recepcao', 'Quem falta confirmar amanhã?', 'Olhando a agenda',
    lista('3 horários sem confirmação amanhã.', [['Ângela Moura', '10:00, Dra. Marina'], ['Lívia Monteiro', '10:30, Enf. Paula'], ['Igor Matos', '11:00, Dr. Davi']], 'Abrir Agenda')),
  cena('Avisar do atraso', 'medica', 'Vou atrasar [20 minutos]', 'Vendo quem está esperando',
    cartao('Avisar que atrasou [20 min] para [Recepção]', 'Avisar', 'Vai para a equipe, não para quem espera.', 'Vou atrasar 20 minutos. Os próximos são Bruno Lacerda, 11:00, e Selma Duarte, 14:00.')),
];

/** O que cada um pede, com o que acontece. */
export const PEDIDOS = [
  { quem: 'Recepção', chave: 'recepcao', frases: [
    ['Muda a Rosa Amaral para quinta às 15h', 'Muda na hora e entrega o comprovante novo.'],
    ['Manda a confirmação para todo mundo de amanhã', 'As mensagens ficam escritas. Você tira quem não deve receber.'],
    ['Próximo horário livre do Dr. Davi', 'Mostra as vagas. Um toque marca.'],
    ['Gera o Pix da consulta do Bruno', 'O QR aparece com o valor certo e a mensagem pronta.'],
    ['Desmarca a Selma de amanhã', 'Espera o seu sim, e a vaga fica à vista.'],
  ] },
  { quem: 'Quem atende', chave: 'medica', frases: [
    ['O que preciso saber da Nair?', 'Alergia, última vinda e convênio, antes de ela entrar.'],
    ['Atestado de 2 dias para o Bruno e pede hemograma', 'Dois papéis prontos, à espera do seu PIN.'],
    ['Repete a última receita da Rosa', 'A receita abre preenchida para você conferir e assinar.'],
    ['Encaminha o Caio para o cardiologista', 'O encaminhamento abre no nome dele.'],
    ['Vou atrasar 20 minutos', 'A recepção recebe o recado com quem está esperando.'],
  ] },
  { quem: 'Financeiro', chave: 'financeiro', frases: [
    ['Quanto entrou este mês?', 'O total e de onde veio.'],
    ['Quem deve?', 'Cada conta vencida, com o dia e o valor.'],
    ['Lança despesa de 350 reais de material', 'Só entra no caixa depois do seu toque.'],
    ['Recebi 200 no pix da Nair', 'O recebimento abre preenchido.'],
    ['Quanto saiu na semana passada?', 'O total, conta por conta.'],
  ] },
  { quem: 'Gerência', chave: 'dona', frases: [
    ['Quem faltou esta semana?', 'A lista, com dia, hora e quem ia atender.'],
    ['Bloqueia a agenda do Dr. Davi sexta à tarde', 'Mostra o que muda antes de fechar.'],
    ['O que está acabando no estoque?', 'O que repor primeiro.'],
    ['Me lembra de ligar para o laboratório amanhã', 'Vira tarefa na hora.'],
    ['Imprime a agenda de amanhã', 'Sai no papel, pronta para o balcão.'],
  ] },
];

export const CONTROLE = [
  ['Faz na hora', 'Só o que volta com um toque.', ['Marcar', 'Mudar de horário', 'Criar lembrete']],
  ['Prepara e espera você', 'Abre preenchido e para antes do fim.', ['Receita, atestado e exame', 'Cobrança e despesa', 'Mensagem ao paciente', 'Baixa no estoque']],
  ['Nunca faz', 'Não por falta de jeito. Por regra.', ['Dizer dose ou diagnóstico', 'Assinar no seu lugar', 'Pagar ou dar desconto sozinho']],
];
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
    tem: [
      ['Corpo em 3D', 'Marque onde dói e mostre o órgão enquanto explica.'],
      ['Contas que nascem da frase', 'Escreveu creatinina 1,4: a filtração do rim aparece ao lado, com a fonte.'],
      ['Alergia e remédio repetido', 'O aviso vem antes da assinatura, com o motivo.'],
      ['Exames no tempo', 'Cada resultado vira uma linha que mostra a direção.'],
      ['Imagem direto do aparelho', 'O ultrassom e o raio-x abrem na ficha certa.'],
    ],
    cenas: [CENAS[1], CENAS[2], CENAS[0]],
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
    tem: [
      ['A boca em 3D', 'Abre na tela, dente a dente. A pessoa vê antes de decidir.'],
      ['Caminhos com preço', 'Cada dente mostra o que dá para fazer e quanto sai.'],
      ['O plano na linha do tempo', 'Arraste e veja a boca mudar a cada visita.'],
      ['Orçamento com volta', 'O que ficou sem resposta vira lista de quem chamar.'],
      ['Material rastreado', 'Do pacote esterilizado ao paciente, com ciclo e validade.'],
    ],
    cenas: [
      cena('Marcar', 'dentista', 'Marca [limpeza] para o [Raul Pimenta] na [quinta às 14h]', 'Procurando uma vaga', feito('Raul está marcado.', 4, '14:00', 'Raul Pimenta', 'Limpeza, Dra. Tainá Rocha')),
      cena('Preparar papéis', 'dentista', 'Atestado de comparecimento para o [Raul Pimenta]', 'Olhando a visita de hoje', cartao('Comparecimento para [Raul Pimenta]', 'Levar para o papel', PIN)),
      cena('Ver quem deve', 'dentista', 'Quem deve?', 'Olhando as contas', lista('2 contas venceram sem pagar.', [['Teresa Nunes', 'venceu ontem'], ['Úrsula Viana', 'venceu há 6 dias']], 'Abrir Caixa')),
    ],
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
    tem: [
      ['Cão e gato em 3D', 'Toque no corpo e marque o achado. O tutor entende na hora.'],
      ['Dose por quilo', 'A conta sai com o peso de hoje, ao lado da receita.'],
      ['Prevenção numa linha', 'Vacina, vermífugo e antipulgas, com a mensagem ao tutor pronta.'],
      ['Internação por box', 'O próximo cuidado de cada um, e o atrasado na frente.'],
      ['Cirurgia e anestesia', 'Conferência antes de começar e a ficha pronta no fim.'],
    ],
    cenas: [
      cena('Marcar', 'veterinaria', 'Marca [vacina] para o [Paçoca] na [sexta às 10h]', 'Procurando uma vaga', feito('Paçoca está marcado.', 5, '10:00', 'Paçoca', 'Vacina, Dra. Yara Monte', ['Comprovante', 'Avisar o tutor', 'Desfazer'])),
      cena('Preparar a receita', 'veterinaria', 'Repete a última receita do [Paçoca]', 'Olhando a ficha', cartao('Receita para [Paçoca], igual à [última]', 'Levar para a receita', 'Assinar é com você.')),
      cena('Saber quem vem', 'veterinaria', 'Quem vem amanhã?', 'Olhando a agenda', lista('3 animais amanhã.', [['Paçoca', '09:00, vacina'], ['Mingau', '10:30, retorno'], ['Bidu', '15:00, consulta']], 'Abrir Agenda')),
    ],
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
    tem: [
      ['O corpo muda com a medida', 'Em 3D, comparado com as visitas anteriores.'],
      ['Comeu ontem', 'Escreva como a pessoa conta. A comida cai na mesa com a conta feita.'],
      ['596 alimentos da tabela TACO', 'Com a fonte à vista em cada um.'],
      ['Plano e compras no celular', 'Refeições, trocas e a lista do mercado, por um link.'],
      ['Grupos e visitas técnicas', 'A turma da academia e a empresa de alimento, no mesmo sistema.'],
    ],
    cenas: [
      cena('Marcar', 'nutri', 'Marca [retorno] para a [Clara Dias] na [terça às 9h]', 'Procurando uma vaga', feito('Clara está marcada.', 2, '09:00', 'Clara Dias', 'Retorno, Lia Prado')),
      cena('Pedir exame', 'nutri', 'Pede [ferritina e vitamina D] para a [Clara Dias]', 'Olhando a ficha', cartao('Pedido de exame para [Clara Dias] com [ferritina e vitamina D]', 'Levar para o papel', PIN)),
      cena('Achar uma vaga', 'nutri', 'Próximo horário livre', 'Olhando a agenda', lista('O próximo é amanhã, às 08:00.', [['Amanhã, às 08:00', 'primeira consulta'], ['Amanhã, às 14:00', 'retorno'], ['Amanhã, às 16:30', 'retorno']], 'Abrir Agenda')),
    ],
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
    tem: [
      ['Mapa das relações', 'Escreva "mãe Rosa, 61, próxima" e o desenho nasce.'],
      ['Só você lê', 'A anotação sigilosa fica à parte e só abre para quem escreveu.'],
      ['Escalas e humor no tempo', 'O caminho da pessoa numa linha, sessão a sessão.'],
      ['Entre sessões', 'A prática combinada vai por link, e a resposta espera você.'],
      ['Sessão por vídeo', 'Dentro da consulta, sem instalar nada e sem gravar.'],
    ],
    cenas: [
      cena('Marcar', 'psicologa', 'Marca [sessão] para o [André Lima] na [terça às 16h]', 'Procurando uma vaga', feito('André está marcado.', 2, '16:00', 'André Lima', 'Sessão, Inara Veiga')),
      cena('Declarar presença', 'psicologa', 'Declaração de comparecimento para o [André Lima]', 'Olhando a sessão de hoje', cartao('Comparecimento para [André Lima]', 'Levar para o papel', PIN)),
      cena('Fechar um horário', 'psicologa', 'Bloqueia minha agenda [sexta à tarde]', 'Vendo quem está marcado', cartao('Fechar a sua agenda na [sexta], [à tarde]', 'Fechar', 'Ninguém marcado nesse horário. Dá para desfazer.')),
    ],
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
    tem: [
      ['Corpo em 3D', 'Mostre o osso e a articulação enquanto explica.'],
      ['Sessões contadas', 'A de hoje, as faltas e quem está acabando.'],
      ['Dor e movimento medidos', 'Cada visita comparada com a primeira.'],
      ['Para casa', 'Os exercícios vão por link, e a pessoa marca o que fez.'],
      ['Pacotes', 'O que foi pago, o que foi feito e o que devolver se parar.'],
    ],
    cenas: [
      cena('Marcar', 'fisio', 'Marca [sessão] para o [Otávio Reis] na [quarta às 8h]', 'Procurando uma vaga', feito('Otávio está marcado.', 3, '08:00', 'Otávio Reis', 'Sessão, Caetano Brito')),
      cena('Mudar um horário', 'fisio', 'Muda o [Otávio Reis] para [quinta às 9h]', 'Procurando quem é', feito('Otávio está no horário novo.', 4, '09:00', 'Otávio Reis', 'Sessão, Caetano Brito')),
      cena('Ver quem faltou', 'fisio', 'Quem faltou esta semana?', 'Olhando a agenda', lista('2 faltas nesta semana.', [['Selma Duarte', 'segunda, 09:00'], ['Pedro Vidal', 'quarta, 14:45']], 'Abrir Agenda')),
    ],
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
    tem: [
      ['Boca e garganta por dentro', 'O corte mostra o que cada parte faz, para a família entender.'],
      ['Cada consistência no seu tempo', 'O que já foi liberado e onde sobrou, guardado a cada sessão.'],
      ['Fala e deglutição', 'Uma ficha da profissão, sem campo de outra.'],
      ['Treino para casa', 'Vai por link para quem cuida, e volta marcado.'],
      ['Sessões contadas', 'A de hoje, as que faltam e quem está acabando.'],
    ],
    cenas: [
      cena('Marcar', 'sessao', 'Marca [sessão] para a [Alice Rocha] na [quarta às 10h30]', 'Procurando uma vaga', feito('Alice está marcada.', 3, '10:30', 'Alice Rocha', 'Sessão, com você')),
      cena('Encaminhar', 'sessao', 'Encaminha a [Alice Rocha] para o [otorrino]', 'Olhando a ficha', cartao('Encaminhar [Alice Rocha] para [otorrino]', 'Levar para o papel', PIN)),
      cena('Saber quem vem', 'sessao', 'Quem vem amanhã?', 'Olhando a agenda', lista('3 sessões amanhã.', [['Alice Rocha', '09:00'], ['Davi Moreira', '10:00'], ['Lúcia Prates', '14:00']], 'Abrir Agenda')),
    ],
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
    tem: [
      ['A casa por cômodos', 'Em 3D, com o risco de cada um e o ajuste sugerido.'],
      ['Atividades do dia', 'Vestir, comer, tomar banho: o que voltou e o que falta.'],
      ['Combinado para casa', 'Vai por link para a família, e volta marcado.'],
      ['Sessão por vídeo', 'Dentro da consulta, sem instalar nada e sem gravar.'],
      ['Sessões contadas', 'A de hoje, as que faltam e quem está acabando.'],
    ],
    cenas: [
      cena('Marcar', 'sessao', 'Marca [sessão] para o [Olavo Pires] na [segunda às 15h]', 'Procurando uma vaga', feito('Olavo está marcado.', 1, '15:00', 'Olavo Pires', 'Sessão, com você')),
      cena('Declarar presença', 'sessao', 'Declaração de comparecimento para o [Olavo Pires]', 'Olhando a sessão de hoje', cartao('Comparecimento para [Olavo Pires]', 'Levar para o papel', PIN)),
      cena('Achar uma vaga', 'sessao', 'Tem vaga na quinta?', 'Olhando a agenda', lista('3 horários livres na quinta.', [['08:00', 'sessão'], ['11:00', 'sessão'], ['16:00', 'sessão']], 'Abrir Agenda')),
    ],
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
    tem: [
      ['Mapa de aplicação', 'Ponto, produto, lote e quantidade no desenho.'],
      ['Teto por sessão', 'A soma aparece enquanto você marca.'],
      ['Antes e depois no mesmo ângulo', 'A foto anterior fica transparente na câmera para acertar.'],
      ['Pacotes', 'Quantas faltam, o que falta pagar e o que devolver se parar.'],
      ['Termo assinado no celular', 'O combinado antes do procedimento, com registro.'],
    ],
    cenas: [
      cena('Marcar', 'estetica', 'Marca [limpeza de pele] para a [Bruna Sales] na [sexta às 11h]', 'Procurando uma vaga', feito('Bruna está marcada.', 5, '11:00', 'Bruna Sales', 'Limpeza de pele, Dra. Noemi Prata')),
      cena('Cobrar no Pix', 'estetica', 'Gera o Pix da [Bruna Sales]', 'Olhando a conta', pix('Bruna Sales', 'R$ 180,00', 'Limpeza de pele, hoje')),
      cena('Ver o que entrou', 'estetica', 'Quanto entrou esta semana?', 'Somando o caixa', lista('R$ 4.320 nesta semana.', [['Pix', 'R$ 2.160'], ['Cartão', 'R$ 1.740'], ['Dinheiro', 'R$ 420']], 'Abrir Caixa')),
    ],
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
    tem: [
      ['Mapa do pé', 'Cada calo, fissura e unha no lugar certo, até sarar.'],
      ['Fotos em série', 'A mesma foto, visita a visita, lado a lado.'],
      ['Material rastreado', 'Do pacote esterilizado ao atendimento, com validade.'],
      ['Cuidado para casa', 'O combinado vai por link, e a pessoa marca o que fez.'],
      ['Retorno que não some', 'Quem não marcou a volta aparece na lista.'],
    ],
    cenas: [
      cena('Marcar', 'sessao', 'Marca a [Neusa Prado] [sábado às 9h]', 'Procurando uma vaga', feito('Neusa está marcada.', 6, '09:00', 'Neusa Prado', 'Sessão, com você')),
      cena('Lembrar', 'sessao', 'Me lembra de [repor as lâminas] [amanhã]', 'Anotando', feito('Anotado para amanhã.', 2, '08:00', 'Repor as lâminas', 'Lembrete, só para você', ['Desfazer'])),
      cena('Ver quem deve', 'sessao', 'Quem deve?', 'Olhando as contas', lista('1 conta venceu sem pagar.', [['Neusa Prado', 'venceu ontem']], 'Abrir Caixa')),
    ],
    perguntas: [
      ['Serve para atendimento em casa?', 'Sim. A Silvea abre no celular, onde você estiver com internet.'],
      ['Preciso de conselho profissional para abrir?', 'Não. Na podologia o registro em conselho não é pedido.'],
    ],
  },
];

export const PERGUNTAS = [
  ['O que é a Silvea?', 'A Silvea é um sistema com inteligência artificial para clínicas e consultórios no Brasil. Junta agenda, consulta, documentos, dinheiro e equipe, e tem uma versão própria para cada uma de dez profissões da saúde.'],
  ['O que a IA da Silvea faz?', 'Você escreve ou fala o que precisa, e o Assistente marca, muda de horário, responde perguntas sobre a clínica e prepara receita, atestado, exame, cobrança e mensagem. O que se assina, se paga ou se manda espera a sua confirmação.'],
  ['A IA pode errar ou decidir por mim?', 'O pedido volta escrito como frase, para você conferir, e cada parte se troca com um toque. Ela não diz dose nem diagnóstico, não assina e não recebe. O que ela faz sozinha é só o que se desfaz.'],
  ['Serve para quem atende sozinho?', 'Sim. Quem atende sozinho recebe um sistema sem recepção, recados nem salas. Se a equipe crescer, o sistema cresce junto.'],
  ['Dá para trazer os dados que já tenho?', 'Sim. Planilhas, contatos, agenda, fotos e PDF que o sistema antigo exporta podem ser trazidos. A Silvea confere linha por linha, mostra o que ficou de fora e deixa desfazer a importação inteira.'],
  ['Preciso instalar alguma coisa?', 'Não. A Silvea abre no navegador do computador, do tablet e do celular, e pode ser instalada no aparelho por ele, se você quiser. O paciente também não baixa nada: recebe um link.'],
  ['Como funciona o teste?', `São ${TESTE} dias com a sua clínica de verdade. Quando acaba, nada some: você decide se segue, e os seus dados continuam podendo sair.`],
  ['Quanto custa?', 'O valor depende do plano e do tamanho da equipe, e é combinado com você antes de qualquer compromisso.'],
  ['E se eu quiser sair?', 'Os seus dados saem com você, em arquivo aberto, em qualquer plano.'],
  ['A Silvea cuida da LGPD por mim?', 'Nenhum sistema cuida sozinho. A clínica continua responsável pelos dados dos seus pacientes. A Silvea ajuda com acesso por cargo, histórico de quem fez o quê e separação entre clínicas.'],
];

/** Só da página do Assistente. */
export const PERGUNTAS_IA = [
  PERGUNTAS[1], PERGUNTAS[2],
  ['O que sai da clínica quando a IA é usada?', 'Os pedidos do dia a dia são lidos no próprio aparelho. Quando a frase é difícil e a clínica ligou a IA, vai só a frase, com nomes trocados por marcas. A clínica escolhe se liga.'],
  ['A consulta é gravada?', 'O som não é guardado. Ouvir a consulta é opcional, pede o sim do paciente antes e mostra um sinal enquanto ouve. A conversa vira rascunho, e só entra no prontuário o que você aceitar.'],
  ['Preciso decorar comandos?', 'Não. Escreva como falaria com alguém da equipe. Se faltar o dia ou houver duas Marias, o Assistente pergunta.'],
];

/** Os planos. `mais` é o que o cartão mostra; a tabela inteira está em `COMPARA`. */
export const PLANOS = [
  { nome: 'Essencial', tamanho: 'Até 5 pessoas', para: 'Para quem atende sozinho ou está começando a equipe.', antes: 'Já vem com', mais: ['O sistema da sua profissão', 'Assistente com IA', 'Agenda, espera e confirmação', 'Documentos com assinatura digital', 'Caixa, recibo e Pix com QR', 'Link do paciente no celular'] },
  { nome: 'Clínica', tamanho: 'Até 25 pessoas', para: 'Para a casa com recepção, vários profissionais e gerência.', antes: 'Tudo do Essencial, e', mais: ['Pix que se confirma sozinho', 'Rotinas que andam sozinhas', 'Paciente marca pelo link', 'IA que organiza as anotações', 'Repasse de cada profissional', 'Previsão de caixa e pasta do contador'] },
  { nome: 'Rede', tamanho: 'Pessoas sem limite', para: 'Para operação grande, com direção e outros sistemas.', antes: 'Tudo do Clínica, e', mais: ['IA que ouve a consulta e escreve o rascunho', 'Margem de cada procedimento', 'Contas com aprovação da direção', 'Ligação com outros sistemas', 'Claude e ChatGPT ligados à agenda'] },
];
const T = [1, 1, 1];
const C = [0, 1, 1];
const R = [0, 0, 1];
/**
 * Linha: o que é, o módulo do servidor quando há, e em quais planos entra. O painel guarda a mesma divisão em
 * `planos.fora`, e `SEM_NO_PLANO` diz o que marcar lá.
 */
export const COMPARA = [
  ['Tamanho', [['Pessoas com acesso', null, ['Até 5', 'Até 25', 'Sem limite']]]],
  ['Inteligência artificial', [
    ['Assistente: pede, e a Silvea faz', 'assistente', T], ['IA que lê o pedido difícil', 'ia_conversa', T], ['Ditar a evolução', 'ditado', T],
    ['Organizar as anotações da consulta', 'ia_escrita', C], ['Perguntar aos números', 'ia_numeros', C],
    ['Ouvir a consulta e escrever o rascunho', 'consulta_falada', R], ['Ligar Claude ou ChatGPT à agenda', 'ia_ligada', R],
  ]],
  ['Atendimento', [
    ['O sistema da sua profissão', 'prontuario', T], ['Documentos em PDF', 'documentos', T], ['Assinatura com certificado digital', null, T],
    ['Link do paciente no celular', null, T], ['Consulta por vídeo', 'telemedicina', T], ['Assinar tudo de uma vez', 'assinar_lote', C],
  ]],
  ['Agenda e retorno', [
    ['Agenda, encaixe e lista de espera', 'agenda', T], ['Confirmação com mensagem pronta', 'whatsapp', T], ['Retorno no prazo', 'retorno_no_prazo', T],
    ['Paciente marca pelo link', 'agendamento_online', C], ['Rotinas que andam sozinhas', 'rotinas', C], ['Campanhas com permissão', 'campanhas', C],
  ]],
  ['Dinheiro', [
    ['Caixa, contas e recibo', null, T], ['Pix com QR e valor certo', 'pix', T], ['Convênios, do feito ao pago', null, T],
    ['Pix que se confirma sozinho', 'pix_automatico', C], ['Repasse de cada profissional', 'repasses', C], ['Previsão de caixa', 'previsao_caixa', C],
    ['Pasta do contador', 'pasta_contador', C], ['Margem de cada procedimento', 'margem', R], ['Contas com aprovação da direção', 'aprovar_contas', R],
  ]],
  ['Casa em ordem', [
    ['Estoque com lote e validade', 'estoque', T], ['Escala e folgas', 'escala', C], ['Metas da equipe', 'metas', C], ['Ligação com outros sistemas', 'api', R],
  ]],
  ['Segurança', [
    ['Acesso por cargo e histórico', 'permissoes', T], ['Desfazer', null, T], ['Levar todos os dados embora', 'levar_dados', T],
  ]],
];
/** O que fica de fora de cada plano, com o nome que o painel usa. */
export const SEM_NO_PLANO = PLANOS.map((_, i) => COMPARA.flatMap(([, l]) => l).filter(([, m, em]) => m && em[i] === 0).map(([, m]) => m).sort());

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
