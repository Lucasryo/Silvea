/**
 * O que o site diz. Cada profissão tem texto próprio: página repetida não serve a quem lê nem à busca.
 * Só entra o que a Silvea faz hoje. Sem número de cliente nem depoimento. O preço aparece na página, mas nunca aqui:
 * vem do painel, por `GET /api/v1/oferta`, e quem o põe no lugar é `src/vitrine/oferta.ts`. Toda frase de pedido passa pelo
 * leitor de verdade em `src/vitrine/promessas.test.ts`: o site não mostra o que o Assistente não entende.
 */
/** Os dias para se arrepender e receber tudo de volta. É o artigo 49 do Código de Defesa do Consumidor, e está nos termos. */
export const GARANTIA = 7;
/** O dia em que o texto do site mudou pela última vez. Vai no mapa do site, para a busca saber o que reler. */
export const ATUALIZADO = '2026-12-31';

/* Um pedido de demonstração. Na frase, o que fica entre colchetes é o que o Assistente sublinha. */
export const feito = (diz, dia, hora, quem, linha, botoes = ['Comprovante', 'Avisar', 'Desfazer']) => ({ tipo: 'feito', diz, dia, hora, quem, linha, botoes });
export const cartao = (frase, botao, nota, texto = '') => ({ tipo: 'cartao', frase, botao, nota, texto });
export const lista = (titulo, linhas, botao, sub = '', alerta = false) => ({ tipo: 'lista', titulo, linhas, botao, sub, alerta });
export const pix = (quem, valor, linha) => ({ tipo: 'pix', quem, valor, linha });
export const cena = (rotulo, quem, frase, pensa, ...resp) => ({ rotulo, quem, frase, pensa, resp });
const PIN = 'Você confere e emite com o seu PIN.';

export const CENAS = [
  cena('Mudar um horário', 'recepcao', 'Muda a [Rosa Amaral] para [quinta às 15h]', 'Procurando quem é',
    feito('Rosa está no horário novo.', 4, '15:00', 'Rosa Amaral', 'Retorno, Dra. Marina Falcão', ['Comprovante', 'Avisar Rosa', 'Desfazer'])),
  cena('Conferir alergia', 'medica', 'Posso dar amoxicilina para a Nair Coelho?', 'Olhando a ficha',
    lista('Nair tem alergia registrada a penicilina.', [['Alergia', 'Penicilina'], ['Amoxicilina', 'é da mesma família']], 'Abrir a bula na Anvisa', 'Quem decide é você.', true)),
  cena('Preparar papéis', 'medica', 'Atestado [de 2 dias] para o [Bruno Lacerda] e pede [hemograma]', 'Separando os dois pedidos',
    cartao('Atestado para [Bruno Lacerda] de [2 dias]', 'Levar para o papel', PIN), cartao('Pedido de exame para [Bruno Lacerda] com [hemograma]', 'Levar para o papel', PIN)),
  cena('Cobrar no Pix', 'recepcao', 'Gera o Pix da consulta do [Bruno Lacerda]', 'Olhando a conta',
    pix('Bruno Lacerda', 'Pix da consulta', 'Consulta de hoje, às 11:00')),
  cena('Saber quem falta', 'recepcao', 'Quem falta confirmar amanhã?', 'Olhando a agenda',
    lista('3 horários sem confirmação amanhã.', [['Ângela Moura', '10:00, Dra. Marina'], ['Lívia Monteiro', '10:30, Enf. Paula'], ['Igor Matos', '11:00, Dr. Davi']], 'Abrir Agenda')),
  cena('Avisar do atraso', 'medica', 'Vou atrasar [20 minutos]', 'Vendo quem está esperando',
    cartao('Avisar que atrasou [20 min] para [Recepção]', 'Avisar', 'Vai para a equipe, não para quem espera.', 'Vou atrasar 20 minutos. Os próximos são Bruno Lacerda, 11:00, e Selma Duarte, 14:00.')),
];

/**
 * A cena de arrastar: a consulta da Rosa sai de `de`, a mão leva até `mostra`, e a palavra trocada na frase leva até
 * `para`, que é a mesma resposta do topo da página. Posição é `dia.hora`, a partir de zero.
 */
export const MUDA = {
  dono: 'Dra. Marina Falcão', dias: ['terça', 'quarta', 'quinta', 'sexta'], horas: ['9h', '10h', '11h', '14h', '15h'],
  de: '0.1', mostra: '2.3', para: '2.4', espera: 'Lívia',
  vizinhos: [['0.0', 'Ângela', 'primeira vez'], ['0.3', 'Igor', 'consulta'], ['1.1', 'Bruno', 'retorno'], ['1.4', 'Selma', 'exame'], ['2.0', 'Caio', 'retorno'], ['2.2', 'Nair', 'consulta'], ['3.1', 'Iara', 'primeira vez'], ['3.3', 'Otto', 'consulta']],
};

/** O que cada um pede, com o que acontece. */
export const PEDIDOS = [
  { quem: 'Recepção', chave: 'recepcao', frases: [
    ['Marca o retorno do Igor na sexta às 10h', 'Marca na hora e entrega o comprovante.'],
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
/** `casa` é o que se repete em toda página (consulta, papel e celular), dito com a cara de cada profissão. O texto passa pelo motor em `promessas.test.ts`. */
export const PROFISSOES = [
  {
    id: 'medica', area: 'medica', caminho: 'sistema-para-clinica-medica', nome: 'Clínica médica', fala: 'medicina',
    busca: ['Sistema para clínica médica | Silvea, sistema para clínicas',
      'Silvea, sistema para clínicas: prontuário eletrônico, receita assinada com o seu certificado, corpo em 3D e Assistente que marca e cobra.'],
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
    casa: {
      clinica: 'Clínica Lumiar', prof: 'Dra. Marina Falcão', curto: 'Dra. Marina', ato: 'Consulta', oi: 'Oi, Nair. É amanhã,', com: 'Consulta com a Dra. Marina Falcão. Reserve 30 minutos.', para: 'Traga os exames que você já tem.',
      vez: ['Nair,', 'é a sua vez.', 'Consultório 2', 'A Dra. Marina espera você.'],
      papel: ['Receita', 'Losartana 50 mg', '1 comprimido por dia, de manhã.'],
      espera: ['Selma Duarte', 'Artur Lins', 'Joana Tavares'],
      texto: 'Dor de cabeça há três dias, melhora com repouso. Pressão 130 por 80. [Peço hemograma]. [Volta em 30 dias].',
      assina: ['Receita', 'Losartana 50 mg, 1 comprimido por dia', 'Receita, atestado e exame'],
    },
    cenas: [CENAS[1], CENAS[2], CENAS[0]],
    perguntas: [
      ['O que um sistema para clínica médica precisa ter?', 'Agenda, prontuário com data e autor em cada registro, receita e atestado com assinatura digital, e o dinheiro ligado à consulta. O que mais pesa no dia é escrever a mesma coisa duas vezes. Por isso, o que você escreve na consulta já abre a receita e o pedido ao lado do texto, com um toque.'],
      ['A receita assinada na Silvea vale na farmácia?', 'A receita sai em PDF, com o seu PIN. Com o seu certificado A1, ela já sai assinada no padrão ICP-Brasil, que é o que a farmácia confere. Sem certificado, sai com a linha para assinar à caneta. Quando a folha precisa ser de papel, a tela avisa antes. A notificação de receita continua no talonário oficial.'],
      ['Serve para consultório com um médico só?', 'Sim. Quem atende sozinho recebe o sistema sem o que só faz sentido com equipe.'],
      ['Dá para assinar com certificado digital?', 'Sim, com certificado A1. Sem certificado, o documento sai com a linha para assinar à mão.'],
    ],
  },
  {
    id: 'odontologia', area: 'odonto', caminho: 'sistema-para-clinica-odontologica', nome: 'Odontologia', fala: 'odontologia',
    busca: ['Software odontológico com arcada 3D | Silvea',
      'Silvea, sistema para clínicas: software para dentista com arcada em 3D, preço de cada caminho, orçamento, material rastreado e Assistente.'],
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
    casa: {
      clinica: 'Aroeira Odontologia', prof: 'Dra. Tainá Rocha', curto: 'Dra. Tainá', ato: 'Consulta', oi: 'Oi, Raul. É amanhã,', com: 'Avaliação com a Dra. Tainá Rocha. Reserve 40 minutos.', para: 'Traga as radiografias que você já tem.',
      vez: ['Raul,', 'é a sua vez.', 'Cadeira 1', 'A Dra. Tainá espera você.'],
      papel: ['Pedido de exame', 'Radiografia periapical', 'Dente 26. Traga na próxima visita.'],
      espera: ['Teresa Nunes', 'Artur Lins', 'Joana Tavares'],
      texto: 'Sensível ao frio no dente 26 há duas semanas. Mordida confortável. [Peço radiografia periapical]. [Volta em 15 dias].',
      assina: ['Pedido de exame', 'Radiografia periapical, dente 26', 'Receita, atestado e exame'],
    },
    cenas: [
      cena('Marcar', 'dentista', 'Marca [limpeza] para o [Raul Pimenta] na [quinta às 14h]', 'Procurando uma vaga', feito('Raul está marcado.', 4, '14:00', 'Raul Pimenta', 'Limpeza, Dra. Tainá Rocha')),
      cena('Preparar papéis', 'dentista', 'Atestado de comparecimento para o [Raul Pimenta]', 'Olhando a visita de hoje', cartao('Comparecimento para [Raul Pimenta]', 'Levar para o papel', PIN)),
      cena('Ver quem deve', 'dentista', 'Quem deve?', 'Olhando as contas', lista('2 contas venceram sem pagar.', [['Teresa Nunes', 'venceu ontem'], ['Úrsula Viana', 'venceu há 6 dias']], 'Abrir Caixa')),
    ],
    perguntas: [
      ['O que um software odontológico precisa ter?', 'Odontograma, plano de tratamento com orçamento, agenda, prontuário e o recebimento ligado ao que foi feito. O que decide o tratamento é a pessoa entender o plano. Por isso, na Silvea a boca aparece em 3D, dente a dente, com o preço de cada caminho.'],
      ['Dá para rastrear o material esterilizado?', 'Sim. Cada pacote tem ciclo e validade, e fica ligado ao paciente em que foi usado.'],
      ['A Silvea faz orçamento odontológico?', 'Sim. O orçamento sai do plano de tratamento, e o recebimento fica ligado a ele.'],
      ['Precisa de computador potente?', 'Não. A Silvea abre no navegador do computador, do tablet e do celular.'],
    ],
  },
  {
    id: 'veterinaria', area: 'veterinaria', caminho: 'sistema-para-clinica-veterinaria', nome: 'Veterinária', fala: 'veterinária',
    busca: ['Sistema para clínica veterinária | Silvea',
      'Silvea, sistema para clínicas: ficha do animal, dose por quilo, vacinas com aviso ao tutor e internação por box. Serve a quem atende sozinho.'],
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
    casa: {
      clinica: 'Quintal Veterinária', prof: 'Dra. Yara Monte', curto: 'Dra. Yara', ato: 'Consulta', oi: 'Oi. Paçoca vem amanhã,', com: 'Vacina com a Dra. Yara Monte. Reserve 20 minutos.', para: 'Traga a carteira de vacinas e venha com a guia.',
      vez: ['', 'É a vez de Paçoca.', 'Consultório 1', 'A Dra. Yara espera vocês.'],
      papel: ['Atestado de vacinação', 'Paçoca, cão, 4 anos', 'Antirrábica, dose do ano, com o lote e a validade.'],
      espera: ['Mel', 'Bidu', 'Frida'],
      texto: 'Comeu bem e voltou a brincar. Peso 8,4 quilos, estável desde a última visita. [Peço hemograma]. [Volta em 21 dias].',
      assina: ['Atestado de vacinação', 'Paçoca, cão, 4 anos', 'Receita, atestado e encaminhamento'],
    },
    cenas: [
      cena('Marcar', 'veterinaria', 'Marca [vacina] para o [Paçoca] na [sexta às 10h]', 'Procurando uma vaga', feito('Paçoca está marcado.', 5, '10:00', 'Paçoca', 'Vacina, Dra. Yara Monte', ['Comprovante', 'Avisar o tutor', 'Desfazer'])),
      cena('Preparar a receita', 'veterinaria', 'Repete a última receita do [Paçoca]', 'Olhando a ficha', cartao('Receita para [Paçoca], igual à [última]', 'Levar para a receita', 'Assinar é com você.')),
      cena('Saber quem vem', 'veterinaria', 'Quem vem amanhã?', 'Olhando a agenda', lista('3 animais amanhã.', [['Paçoca', '09:00, vacina'], ['Mingau', '10:30, retorno'], ['Bidu', '15:00, consulta']], 'Abrir Agenda')),
    ],
    perguntas: [
      ['O que um sistema para clínica veterinária precisa ter?', 'Ficha do animal separada da do tutor, peso e espécie à vista, vacinas com a próxima data, receita com dose por quilo e internação com o próximo cuidado de cada um. Programa feito para gente não tem nada disso, e a equipe acaba anotando no papel.'],
      ['A Silvea avisa quando a vacina vai vencer?', 'Vacina, vermífugo e antipulgas ficam numa linha só, com a próxima data e a mensagem ao tutor pronta para mandar.'],
      ['A ficha é do animal ou do tutor?', 'Do animal. Os contatos e o pagamento são do tutor, que pode ter vários animais.'],
      ['Serve para clínica com internação?', 'Sim. Internação e cirurgia fazem parte das ferramentas de veterinária.'],
    ],
  },
  {
    id: 'nutricao', area: 'nutricao', caminho: 'sistema-para-nutricionistas', nome: 'Nutrição', fala: 'nutrição',
    busca: ['Software para nutricionista | Silvea',
      'Silvea, sistema para clínicas: software para nutricionista com a TACO (596 alimentos), plano alimentar, lista de compras e corpo 3D com medidas.'],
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
    casa: {
      clinica: 'Horta Nutrição', prof: 'Lia Prado', curto: 'Lia', ato: 'Consulta', oi: 'Oi, Clara. É amanhã,', com: 'Retorno com Lia Prado. Reserve 40 minutos.', para: 'Anote o que você comeu ontem.',
      vez: ['Clara,', 'é a sua vez.', '', 'Lia Prado espera você.'],
      fazer: ['Clara, o de hoje.', 'Combinados da semana, por Lia Prado.', [['Beber água', '8 copos ao longo do dia', 4, 3], ['Fruta no lanche', 'Uma, na bolsa', 1, 1], ['Jantar sem pressa', 'Sentada, sem tela', 1, 0]]],
      espera: ['Selma Duarte', 'Artur Lins', 'Joana Tavares'],
      texto: 'Seguiu o plano em quase todos os dias. No fim de semana jantou fora duas vezes. [Peço ferritina e vitamina D]. [Volta em 30 dias].',
      assina: ['Relatório nutricional', 'Clara Dias, acompanhamento desde agosto', 'Orientação, relatório e pedido de exame'],
    },
    cenas: [
      cena('Marcar', 'nutri', 'Marca [retorno] para a [Clara Dias] na [terça às 9h]', 'Procurando uma vaga', feito('Clara está marcada.', 2, '09:00', 'Clara Dias', 'Retorno, Lia Prado')),
      cena('Pedir exame', 'nutri', 'Pede [ferritina e vitamina D] para a [Clara Dias]', 'Olhando a ficha', cartao('Pedido de exame para [Clara Dias] com [ferritina e vitamina D]', 'Levar para o papel', PIN)),
      cena('Achar uma vaga', 'nutri', 'Próximo horário livre', 'Olhando a agenda', lista('O próximo é amanhã, às 08:00.', [['Amanhã, às 08:00', 'primeira consulta'], ['Amanhã, às 14:00', 'retorno'], ['Amanhã, às 16:30', 'retorno']], 'Abrir Agenda')),
    ],
    perguntas: [
      ['O que um software para nutricionista precisa ter?', 'Cálculo do plano alimentar com uma tabela que diga a fonte, medidas comparadas entre as visitas, plano que a pessoa abre no celular e agenda. A Silvea usa a tabela TACO, com 596 alimentos, e mostra a fonte em cada um.'],
      ['A pessoa vê o plano alimentar no celular?', 'Sim, por um link. Ela abre as refeições, as trocas e a lista de compras, sem baixar nada.'],
      ['Atendo grupos e empresas. Serve?', 'Sim. Há lugar para turmas de academia e para a visita técnica em empresa de alimento.'],
      ['Preciso de recepção para usar?', 'Não. Para quem atende só, a Silvea nasce sem recepção, recados nem salas.'],
    ],
  },
  {
    id: 'psicologia', area: 'psicologia', caminho: 'sistema-para-psicologos', nome: 'Psicologia', fala: 'psicologia',
    busca: ['Sistema para psicólogos | Silvea, sistema para clínicas',
      'Silvea, sistema para clínicas: prontuário de psicologia com anotação que só você abre, mapa das relações, escalas, agenda e cobrança.'],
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
      ['Horário de toda semana', 'A série inteira se marca de uma vez, e dá para voltar atrás.'],
    ],
    casa: {
      clinica: 'Ipê Psicologia', prof: 'Inara Veiga', curto: 'Inara', ato: 'Sessão', oi: 'Oi, André. É amanhã,', com: 'Sessão com Inara Veiga. Reserve 50 minutos.', para: 'A porta abre dez minutos antes.',
      vez: ['André,', 'é a sua vez.', '', 'Inara Veiga espera você.'],
      fazer: ['André, o de hoje.', 'Entre uma sessão e outra, por Inara Veiga.', [['Caminhar', '20 minutos, sem fone', 1, 1], ['Respirar devagar', 'Antes de dormir', 2, 1], ['Anotar o dia', 'Uma frase basta', 1, 0]]],
      espera: ['Selma Duarte', 'Artur Lins', 'Joana Tavares'],
      texto: 'Semana difícil no trabalho, dormiu pouco. Voltou a caminhar com a irmã. [Encaminho ao psiquiatra]. [Volta em 7 dias].',
      assina: ['Declaração', 'André Lima, sessão de hoje, às 16:00', 'Declaração, relatório e laudo'],
    },
    cenas: [
      cena('Marcar', 'psicologa', 'Marca [sessão] para o [André Lima] na [terça às 16h]', 'Procurando uma vaga', feito('André está marcado.', 2, '16:00', 'André Lima', 'Sessão, Inara Veiga')),
      cena('Declarar presença', 'psicologa', 'Declaração de comparecimento para o [André Lima]', 'Olhando a sessão de hoje', cartao('Comparecimento para [André Lima]', 'Levar para o papel', PIN)),
      cena('Fechar um horário', 'psicologa', 'Bloqueia minha agenda [sexta à tarde]', 'Vendo quem está marcado', cartao('Fechar a sua agenda na [sexta], [à tarde]', 'Fechar', 'Ninguém marcado nesse horário. Dá para desfazer.')),
    ],
    perguntas: [
      ['O que um sistema para psicólogo precisa ter?', 'Registro de cada sessão, anotação sigilosa separada, horário que se repete toda semana, cobrança por sessão e documento no formato da profissão. O mais importante é quem abre o quê: o que é só seu não pode aparecer para a recepção nem sair no papel.'],
      ['Dá para atender por vídeo?', 'Pela Silvea, ainda não. A sessão que você faz por outro programa fica na agenda, e a anotação vai para o prontuário como as outras.'],
      ['Outras pessoas da clínica leem minhas anotações?', 'A anotação sigilosa só abre para quem a escreveu. Ela não vai para o papel nem para a busca.'],
      ['O sistema mostra receita de remédio?', 'Não. Psicólogo não prescreve remédio, e a Silvea de psicologia não tem receita.'],
    ],
  },
  {
    id: 'fisioterapia', area: 'fisioterapia', caminho: 'sistema-para-fisioterapia', nome: 'Fisioterapia', fala: 'fisioterapia',
    busca: ['Sistema para fisioterapia | Silvea, sistema para clínicas',
      'Silvea, sistema para clínicas: sessões contadas, pacotes, dor e movimento medidos, exercícios por link, agenda e Assistente que marca.'],
    titulo: 'Sistema para clínica de fisioterapia',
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
    casa: {
      clinica: 'Vértice Reabilitação', prof: 'Caetano Brito', curto: 'Caetano', ato: 'Sessão', oi: 'Oi, Otávio. É amanhã,', com: 'Sessão com Caetano Brito. Reserve 50 minutos.', para: 'Venha com roupa confortável.',
      vez: ['Otávio,', 'é a sua vez.', 'Ginásio', 'Caetano Brito espera você.'],
      fazer: ['Otávio, o de hoje.', 'Ombro em casa, por Caetano Brito.', [['Elevar com bastão', '3 séries de 10', 2, 2], ['Girar com elástico', '3 séries de 12', 2, 1], ['Alongar na porta', '30 segundos', 3, 1]]],
      espera: ['Selma Duarte', 'Pedro Vidal', 'Joana Tavares'],
      texto: 'Alcança a prateleira do meio sem ajuda. Ainda tem [dor no ombro direito] ao dormir de lado. [Volta em 7 dias].',
      assina: ['Relatório de evolução', 'Otávio Reis, dez sessões', 'Relatório, plano de tratamento e atestado'],
    },
    cenas: [
      cena('Marcar', 'fisio', 'Marca [sessão] para o [Otávio Reis] na [quarta às 8h]', 'Procurando uma vaga', feito('Otávio está marcado.', 3, '08:00', 'Otávio Reis', 'Sessão, Caetano Brito')),
      cena('Mudar um horário', 'fisio', 'Muda o [Otávio Reis] para [quinta às 9h]', 'Procurando quem é', feito('Otávio está no horário novo.', 4, '09:00', 'Otávio Reis', 'Sessão, Caetano Brito')),
      cena('Ver quem faltou', 'fisio', 'Quem faltou esta semana?', 'Olhando a agenda', lista('2 faltas nesta semana.', [['Selma Duarte', 'segunda, 09:00'], ['Pedro Vidal', 'quarta, 14:45']], 'Abrir Agenda')),
    ],
    perguntas: [
      ['O que um sistema para fisioterapia precisa ter?', 'Sessões e pacotes contados, evolução rápida entre um paciente e outro, dor e movimento comparados com a primeira visita e exercícios que a pessoa leva para casa. Com isso, dá para mostrar a melhora em vez de só dizer que melhorou.'],
      ['Os exercícios vão para o paciente?', 'Vão por link. A pessoa vê o que fazer e marca o que fez, e você encontra isso na próxima sessão.'],
      ['Dá para vender pacote de sessões?', 'Sim. A conta mostra o que foi pago, o que foi feito e o que falta.'],
      ['Funciona no tablet, ao lado da maca?', 'Sim. A Silvea abre no navegador e se ajusta ao tamanho da tela.'],
    ],
  },
  {
    id: 'fonoaudiologia', area: 'fono', caminho: 'sistema-para-fonoaudiologia', nome: 'Fonoaudiologia', fala: 'fonoaudiologia',
    busca: ['Software para fonoaudiologia | Silvea',
      'Silvea, sistema para clínicas: ficha de fala e deglutição, corte da boca à garganta para explicar à família, treino por link e agenda.'],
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
    casa: {
      clinica: 'Vértice Reabilitação', prof: 'Nara Lisboa', curto: 'Nara', ato: 'Sessão', oi: 'Oi, Alice. É amanhã,', com: 'Sessão com Nara Lisboa. Reserve 40 minutos.', para: 'Traga o caderno de treino.',
      vez: ['Alice,', 'é a sua vez.', 'Sala da fala', 'Nara Lisboa espera você.'],
      fazer: ['Alice, o de hoje.', 'Treino em casa, por Nara Lisboa.', [['Soprar a bolinha', '5 vezes', 2, 2], ['Ler em voz alta', '10 minutos', 1, 1], ['Estalar a língua', '10 vezes', 3, 1]]],
      espera: ['Davi Moreira', 'Lúcia Prates', 'Artur Lins'],
      texto: 'Leu em voz alta por dez minutos e trocou menos letras. A mãe treina com ela todo dia. [Encaminho ao otorrino]. [Volta em 7 dias].',
      assina: ['Relatório de evolução', 'Alice Rocha, de agosto a dezembro', 'Relatório, plano de tratamento e atestado'],
    },
    cenas: [
      cena('Marcar', 'sessao', 'Marca [sessão] para a [Alice Rocha] na [quarta às 10h30]', 'Procurando uma vaga', feito('Alice está marcada.', 3, '10:30', 'Alice Rocha', 'Sessão, com você')),
      cena('Encaminhar', 'sessao', 'Encaminha a [Alice Rocha] para o [otorrino]', 'Olhando a ficha', cartao('Encaminhar [Alice Rocha] para [otorrino]', 'Levar para o papel', PIN)),
      cena('Saber quem vem', 'sessao', 'Quem vem amanhã?', 'Olhando a agenda', lista('3 sessões amanhã.', [['Alice Rocha', '09:00'], ['Davi Moreira', '10:00'], ['Lúcia Prates', '14:00']], 'Abrir Agenda')),
    ],
    perguntas: [
      ['O que um sistema para fonoaudiólogo precisa ter?', 'Ficha de fala, linguagem e deglutição, sessões contadas, treino que a família acompanha em casa e agenda. Ajuda muito poder mostrar o que acontece por dentro: na Silvea, a boca e a garganta aparecem em corte para explicar.'],
      ['Serve para quem trabalha com deglutição?', 'Sim. Cada sessão guarda as consistências já liberadas e onde sobrou, e a linha mostra o avanço.'],
      ['Atendo crianças. Os pais acompanham?', 'O que é para fazer em casa abre pelo celular, por um link que a clínica manda.'],
      ['Serve para quem atende só?', 'Sim. A Silvea nasce no tamanho de quem atende sozinho e cresce se a equipe crescer.'],
    ],
  },
  {
    id: 'terapia-ocupacional', area: 'terapia_ocupacional', caminho: 'sistema-para-terapeuta-ocupacional', nome: 'Terapia ocupacional', fala: 'terapia ocupacional',
    busca: ['Sistema para terapeuta ocupacional | Silvea',
      'Silvea, sistema para clínicas: casa por cômodos em 3D, atividades do dia a dia, combinado para a família por link, agenda e Assistente.'],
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
      ['Horário de toda semana', 'A série inteira se marca de uma vez, e dá para voltar atrás.'],
      ['Sessões contadas', 'A de hoje, as que faltam e quem está acabando.'],
    ],
    casa: {
      clinica: 'Vértice Reabilitação', prof: 'Dora Quintela', curto: 'Dora', ato: 'Sessão', oi: 'Oi, Olavo. É amanhã,', com: 'Sessão com Dora Quintela. Reserve 50 minutos.', para: 'Venha com a camisa de botão.',
      vez: ['Olavo,', 'é a sua vez.', 'Oficina', 'Dora Quintela espera você.'],
      fazer: ['Olavo, o de hoje.', 'Combinado de casa, por Dora Quintela.', [['Abotoar a camisa', 'Sentado, sem pressa', 1, 1], ['Servir a água', 'Com as duas mãos', 3, 2], ['Guardar a louça', 'Só a leve', 1, 0]]],
      espera: ['Selma Duarte', 'Artur Lins', 'Joana Tavares'],
      texto: 'Abotoou a camisa sozinho, em seis minutos. Ainda pede ajuda no banho. [Encaminho para a fisioterapia]. [Volta em 7 dias].',
      assina: ['Relatório de evolução', 'Olavo Pires, atividades do dia', 'Relatório, plano de tratamento e encaminhamento'],
    },
    cenas: [
      cena('Marcar', 'sessao', 'Marca [sessão] para o [Olavo Pires] na [segunda às 15h]', 'Procurando uma vaga', feito('Olavo está marcado.', 1, '15:00', 'Olavo Pires', 'Sessão, com você')),
      cena('Declarar presença', 'sessao', 'Declaração de comparecimento para o [Olavo Pires]', 'Olhando a sessão de hoje', cartao('Comparecimento para [Olavo Pires]', 'Levar para o papel', PIN)),
      cena('Achar uma vaga', 'sessao', 'Tem vaga na quinta?', 'Olhando a agenda', lista('3 horários livres na quinta.', [['08:00', 'sessão'], ['11:00', 'sessão'], ['16:00', 'sessão']], 'Abrir Agenda')),
    ],
    perguntas: [
      ['O que um sistema para terapeuta ocupacional precisa ter?', 'Registro das atividades do dia a dia, avaliação da casa, sessões contadas e um combinado que a família consiga seguir. Sistema de médico não tem lugar para nada disso, e a parte mais importante do trabalho acaba num campo de observação.'],
      ['Dá para avaliar a casa da pessoa?', 'Sim. A casa aparece por cômodos, com o risco de cada um e o ajuste sugerido. Quem decide o que mudar é você.'],
      ['Atendo em domicílio. Funciona no celular?', 'Sim. A Silvea abre no navegador do celular e pode ser instalada nele.'],
      ['O sistema tem coisas de médico no meio?', 'Não. Cada profissão tem o seu menu e as suas palavras.'],
    ],
  },
  {
    id: 'estetica', area: 'estetica', caminho: 'sistema-para-clinica-de-estetica', nome: 'Estética', fala: 'estética',
    busca: ['Sistema para clínica de estética | Silvea',
      'Silvea, sistema para clínicas: mapa de aplicação com produto, lote e dose, antes e depois, pacotes, termo assinado no celular e agenda.'],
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
    casa: {
      clinica: 'Alva Estética', prof: 'Dra. Noemi Prata', curto: 'Dra. Noemi', ato: 'Consulta', oi: 'Oi, Bruna. É amanhã,', com: 'Limpeza de pele com a Dra. Noemi Prata. Reserve 60 minutos.', para: 'Venha sem maquiagem.',
      vez: ['Bruna,', 'é a sua vez.', 'Sala de estética', 'A Dra. Noemi espera você.'],
      papel: ['Cuidados depois', 'Limpeza de pele', 'Nas primeiras 24 horas, água fria e nada de sol.'],
      espera: ['Selma Duarte', 'Lívia Monteiro', 'Joana Tavares'],
      texto: 'Pele menos marcada que na primeira visita. Mancha nova perto da orelha. [Encaminho ao dermatologista]. [Volta em 15 dias].',
      assina: ['Encaminhamento', 'Bruna Sales, para o dermatologista', 'Termo, cuidados e encaminhamento'],
    },
    cenas: [
      cena('Marcar', 'estetica', 'Marca [limpeza de pele] para a [Bruna Sales] na [sexta às 11h]', 'Procurando uma vaga', feito('Bruna está marcada.', 5, '11:00', 'Bruna Sales', 'Limpeza de pele, Dra. Noemi Prata')),
      cena('Cobrar no Pix', 'estetica', 'Gera o Pix da [Bruna Sales]', 'Olhando a conta', pix('Bruna Sales', 'Pix da sessão', 'Limpeza de pele, hoje')),
      cena('Ver o que entrou', 'estetica', 'Quanto entrou esta semana?', 'Somando o caixa', lista('Esta semana entrou por três caminhos.', [['Pix', 'confirmado pelo banco'], ['Cartão', 'conferido no Caixa'], ['Dinheiro', 'conferido no Caixa']], 'Abrir Caixa')),
    ],
    perguntas: [
      ['O que um sistema para clínica de estética precisa ter?', 'Mapa de aplicação com produto e lote, fotos de antes e depois no mesmo ângulo, pacotes com o que falta fazer e pagar, termo assinado e agenda. É o registro que protege a clínica quando alguém pergunta o que foi aplicado, quanto e quando.'],
      ['Quem consegue ver as fotos de antes e depois?', 'Elas ficam na ficha da pessoa, e só abre quem tem acesso a ela. Divulgar é outra conversa, e pede a autorização de quem aparece.'],
      ['Dá para registrar o lote do que apliquei?', 'Sim. Produto, lote e quantidade ficam no registro da aplicação.'],
      ['O sistema promete resultado ao cliente?', 'Não. Ele registra e compara. Quem avalia e decide é o profissional.'],
    ],
  },
  {
    id: 'podologia', area: 'podologia', caminho: 'sistema-para-podologia', nome: 'Podologia', fala: 'podologia',
    busca: ['Sistema para podologia | Silvea, sistema para clínicas',
      'Silvea, sistema para clínicas: mapa do pé, fotos em série, material esterilizado rastreado, aviso de retorno e agenda.'],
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
    casa: {
      clinica: 'Passo Leve Podologia', prof: 'Rita Sarmento', curto: 'Rita', ato: 'Sessão', oi: 'Oi, Neusa. É amanhã,', com: 'Podologia com Rita Sarmento. Reserve 40 minutos.', para: 'Venha com um sapato aberto, se puder.',
      vez: ['Neusa,', 'é a sua vez.', 'Sala dos pés', 'Rita Sarmento espera você.'],
      fazer: ['Neusa, o de hoje.', 'Os pés em casa, por Rita Sarmento.', [['Olhar os pés', 'Também entre os dedos', 1, 1], ['Secar bem', 'Depois do banho', 1, 1], ['Passar o creme', 'No calcanhar', 2, 1]]],
      espera: ['Selma Duarte', 'Artur Lins', 'Joana Tavares'],
      texto: 'Fissura do calcanhar fechando. Sente menos o toque no pé esquerdo. [Encaminho ao vascular]. [Volta em 15 dias].',
      assina: ['Encaminhamento', 'Neusa Prado, pé de risco', 'Encaminhamento, termo e cuidados para casa'],
    },
    cenas: [
      cena('Marcar', 'sessao', 'Marca a [Neusa Prado] [sábado às 9h]', 'Procurando uma vaga', feito('Neusa está marcada.', 6, '09:00', 'Neusa Prado', 'Sessão, com você')),
      cena('Lembrar', 'sessao', 'Me lembra de [repor as lâminas] [amanhã]', 'Anotando', feito('Anotado para amanhã.', 2, '08:00', 'Repor as lâminas', 'Lembrete, só para você', ['Desfazer'])),
      cena('Ver quem deve', 'sessao', 'Quem deve?', 'Olhando as contas', lista('1 conta venceu sem pagar.', [['Neusa Prado', 'venceu ontem']], 'Abrir Caixa')),
    ],
    perguntas: [
      ['O que um sistema para podólogo precisa ter?', 'Mapa do pé para marcar calo, fissura e unha no lugar certo, fotos em série, controle do material esterilizado e a data do retorno. Com as visitas lado a lado, a pessoa vê que está sarando e volta.'],
      ['Dá para rastrear o material esterilizado?', 'Sim. Cada pacote tem ciclo e validade, e fica ligado ao atendimento em que foi usado.'],
      ['Serve para atendimento em casa?', 'Sim. A Silvea abre no celular, onde você estiver com internet.'],
      ['Preciso de conselho profissional para abrir?', 'Não. Na podologia o registro em conselho não é pedido.'],
    ],
  },
];

export const PERGUNTAS = [
  ['O que é a Silvea?', 'A Silvea é um sistema para clínicas e consultórios no Brasil, com um assistente que entende o pedido e faz. Junta agenda, consulta, documentos, dinheiro e equipe, e tem uma versão própria para cada uma de dez profissões da saúde.'],
  ['O que o Assistente da Silvea faz?', 'Você escreve ou fala o que precisa, e ele marca, muda de horário, responde perguntas sobre a clínica e prepara receita, atestado, exame, cobrança e mensagem. O que se assina, se paga ou se manda espera a sua confirmação.'],
  ['O Assistente pode errar ou decidir por mim?', 'O pedido volta escrito como frase, para você conferir, e cada parte se troca com um toque. Ele não diz dose nem diagnóstico, não assina e não recebe. O que ele faz sozinho é só o que se desfaz.'],
  ['Serve para quem atende sozinho?', 'Sim. Quem atende sozinho recebe um sistema sem recepção, recados nem salas. Se a equipe crescer, você muda de plano ou põe pessoas a mais em Meu plano.'],
  ['Dá para trazer os dados que já tenho?', 'Sim. Planilhas, contatos, agenda, fotos e PDF que o sistema antigo exporta podem ser trazidos. A Silvea confere linha por linha, mostra o que ficou de fora e deixa desfazer a importação inteira.'],
  ['Quem me ajuda se eu travar?', 'Gente da Silvea. De qualquer tela, você abre a ajuda e escreve. O código do erro vai junto, e a resposta chega ali mesmo. Antes de assinar, dá para conversar pelo WhatsApp.'],
  ['E se a internet cair?', 'Sem conexão, a ficha não abre. Mas se a internet cair enquanto você escreve a consulta, o texto fica guardado na aba aberta e sobe quando ela volta.'],
  ['Preciso instalar alguma coisa?', 'Não. A Silvea abre no navegador do computador, do tablet e do celular, e pode ser instalada no aparelho por ele, se você quiser. O paciente também não baixa nada: recebe um link.'],
  ['Posso experimentar antes de pagar?', `O Assistente, sim: escreva um pedido aqui no site e veja o que ele entende, sem cadastro. O sistema inteiro você usa a partir da assinatura, com ${GARANTIA} dias para pedir tudo de volta.`],
  ['Quanto custa?', 'A assinatura é por mês, e o valor depende do plano. Ele aparece em cada plano e de novo antes de você pagar. A profissão não muda o preço.'],
  ['E se eu não gostar?', `Peça em até ${GARANTIA} dias depois da compra e devolvemos tudo o que você pagou, no mesmo cartão. Não precisa explicar o motivo.`],
  ['Tem fidelidade?', 'Não. Você cancela em Meu plano quando quiser, sem multa e sem falar com ninguém. O acesso vai até o fim do mês já pago.'],
  ['Como eu pago?', 'Com cartão de crédito, uma vez por mês. O número é digitado na página do Stripe, a empresa que cuida do pagamento, e a Silvea não vê nem guarda. Pagou, você entra.'],
  ['E se eu quiser sair?', 'Os seus dados saem com você, em arquivo aberto, em qualquer plano, mesmo com a assinatura encerrada.'],
  ['A Silvea cuida da LGPD por mim?', 'Nenhum sistema cuida sozinho. A clínica continua responsável pelos dados dos seus pacientes. A Silvea ajuda com acesso por cargo, histórico de quem fez o quê e separação entre clínicas.'],
];

/** O mesmo momento, no papel ou na planilha e na Silvea. Só o que acontece com quem usa caderno: nada sobre outro sistema. */
export const GANHA = [
  ['Alguém desmarcou cedo', 'Você liga para um por um, até achar quem venha.', 'O horário aberto aparece na hora, com quem espera e pode vir.'],
  ['Ficou uma conta para trás', 'Só aparece se alguém folhear o caderno.', 'A lista mostra quem deve, e o Pix sai com o valor pronto.'],
  ['A pessoa sumiu do retorno', 'Ninguém percebe.', 'Quem não marcou a volta entra na lista, com a mensagem escrita.'],
  ['Atestado, receita, recibo', 'Nome, data e texto, tudo de novo.', 'O papel abre preenchido. Você confere e assina.'],
  ['Confirmar a agenda de amanhã', 'Uma mensagem de cada vez, escrita à mão.', 'As mensagens já vêm escritas, e a resposta chega por link.'],
  ['Escrever depois do expediente', 'As fichas do dia vão para casa com você.', 'Dite a evolução com a pessoa ainda na sala.'],
];

/**
 * Como a clínica chega, conforme de onde ela vem. Cada passo foi conferido na tela de mudança (`web/src/importar`).
 * Sistema nenhum é citado pelo nome: o caminho de cada um está dentro da Silvea.
 */
export const MUDANCA = [
  { de: 'Outro sistema', guia: ['trocar-de-sistema-de-clinica', 'Como trocar sem perder o histórico'], passos: [
    ['Baixe a cópia dos dados', 'A Silvea mostra o caminho nos sistemas mais usados. Se o seu só entrega a pedido, a carta ao fornecedor já sai pronta.'],
    ['Solte tudo de uma vez', 'ZIP, Excel, CSV, PDF e fotos, do jeito que vieram. Ela lê, diz o que é cada lista e só pergunta o que não sabe.'],
    ['Confira e traga', 'Pacientes, alergias, evoluções, agenda e contas. Nada entra antes do seu sim.'],
  ] },
  { de: 'Planilha', guia: ['escolher-sistema', 'O que perguntar antes de escolher'], passos: [
    ['Solte a planilha', 'Excel ou CSV, com as suas colunas e na sua ordem. Não precisa arrumar antes.'],
    ['Veja o que ela entendeu', 'Nome, telefone, nascimento: cada coluna já vem com o lugar dela. Errou alguma, você troca.'],
    ['Confira e traga', 'Você vê quem entra, quem já estava e a linha que ficou de fora, com o motivo.'],
  ] },
  { de: 'Caderno', guia: ['prontuario-em-papel-ou-eletronico', 'Como passar do papel para a tela'], passos: [
    ['Comece por quem vem amanhã', 'O nome já basta para marcar. O resto da ficha se completa depois.'],
    ['Deixe a pessoa responder', 'Antes da consulta, ela responde pelo celular, num link. Quem atende confere.'],
    ['Guarde a folha antiga', 'Tire uma foto e solte na ficha da pessoa. O que é de quem não volta fica na gaveta.'],
  ] },
  { de: 'Google Agenda', guia: ['trocar-de-sistema-de-clinica', 'A ordem dos dias da virada'], passos: [
    ['Exporte a agenda', 'No computador, em Configurações, Importar e exportar. Vem um arquivo ZIP.'],
    ['Solte o ZIP e diga de quem é', 'Cada compromisso vira horário dessa pessoa, no dia e na hora em que estava.'],
    ['Confira e traga', 'Nome com telefone vira ficha, se ainda não tinha. O que não dá para saber de quem é fica numa lista.'],
  ] },
];
/** O papel da prova, como a tela mostra depois de trazer. Os números são do exemplo. */
export const PROVA = [['Pacientes', '412 de 412'], ['Evoluções', '1.380 de 1.380'], ['Horários', '64 de 64'], ['Contas', '205 de 208', '3 ficaram de fora, com o motivo']];

/** Só da página do Assistente. */
export const PERGUNTAS_IA = [
  PERGUNTAS[1], PERGUNTAS[2],
  ['O meu pedido vai para uma IA de fora?', 'Não. O pedido escrito é lido no próprio aparelho. Se você falar em vez de escrever, quem transforma a voz em texto é o navegador, que pode usar o serviço de voz dele.'],
  ['A consulta é gravada?', 'Não. A Silvea não ouve a conversa. Você escreve a evolução ou dita, e o microfone só abre quando você toca. O som do ditado não fica na Silvea.'],
  ['Preciso decorar comandos?', 'Não. Escreva como falaria com alguém da equipe. Se faltar o dia ou houver duas Marias, o Assistente pergunta.'],
];

/** Os planos. `tamanho` conta todas as pessoas com acesso, e a recepção também. `mais` é o que o cartão mostra; a tabela inteira está em `COMPARA`. */
export const PLANOS = [
  { id: 'essencial', nome: 'Essencial', tamanho: '1 pessoa com acesso', para: 'Para quem atende e cuida de tudo sozinho.', resolve: 'Agenda, consulta, papel e dinheiro saem do caderno e ficam num lugar só.', antes: 'Já vem com', mais: ['O sistema da sua profissão', 'Assistente que marca e cobra', 'Agenda, espera e confirmação', 'Assinatura com o seu certificado A1', 'Caixa, recibo e Pix com QR', 'Link do paciente no celular'] },
  { id: 'clinica', nome: 'Clínica', tamanho: 'Até 3 pessoas com acesso', para: 'Para a equipe pequena. A recepção conta como uma das três.', resolve: 'Ninguém mais confere Pix na mão nem fecha repasse em planilha.', antes: 'Tudo do Essencial, e', mais: ['Pix que se confirma sozinho', 'Rotinas com a mensagem pronta', 'Paciente marca pelo link', 'Assinar tudo de uma vez', 'Repasse de cada profissional', 'Previsão de caixa e pasta do contador'] },
  { id: 'rede', nome: 'Rede', tamanho: 'Até 10 pessoas com acesso', para: 'Para a casa com mais gente: quem atende, recepção, financeiro e gerência.', resolve: 'Você vê quanto cada procedimento deixa e liga a Silvea ao que já usa.', antes: 'Tudo do Clínica, e', mais: ['Margem de cada procedimento', 'Ligação com outros sistemas'] },
];
const T = [1, 1, 1];
const C = [0, 1, 1];
const R = [0, 0, 1];
/**
 * Linha: o que é, o módulo do servidor quando há, e em quais planos entra. O painel guarda a mesma divisão em
 * `planos.fora`, e `SEM_NO_PLANO` diz o que marcar lá.
 */
export const COMPARA = [
  ['Tamanho', [['Pessoas com acesso, contando a recepção', null, ['1', 'Até 3', 'Até 10']]]],
  ['Assistente', [['Pede, e a Silvea faz', 'assistente', T], ['Ditar a evolução', 'ditado', T]]],
  ['Atendimento', [
    ['O sistema da sua profissão', 'prontuario', T], ['Documentos em PDF', 'documentos', T], ['Assinatura com o seu certificado A1', null, T],
    ['Link do paciente no celular', null, T], ['Assinar tudo de uma vez', 'assinar_lote', C],
  ]],
  ['Agenda e retorno', [
    ['Agenda, encaixe e lista de espera', 'agenda', T], ['Confirmação com mensagem pronta', 'whatsapp', T], ['Retorno no prazo', 'retorno_no_prazo', T],
    ['Paciente marca pelo link', 'agendamento_online', C], ['Rotinas com a mensagem pronta', 'rotinas', C], ['Campanha pronta para quem autorizou', 'campanhas', C],
  ]],
  ['Dinheiro', [
    ['Caixa, contas e recibo', null, T], ['Pix com QR e valor certo', 'pix', T], ['Convênios, do feito ao pago', null, T],
    ['Pix que se confirma sozinho', 'pix_automatico', C], ['Repasse de cada profissional', 'repasses', C], ['Previsão de caixa', 'previsao_caixa', C],
    ['Pasta do contador', 'pasta_contador', C], ['Margem de cada procedimento', 'margem', R], ['Desconto aprovado por outra pessoa', null, T],
  ]],
  ['Casa em ordem', [
    ['Estoque com lote e validade', 'estoque', T], ['Vigilância em dia, pronta para o fiscal', 'vigilancia', T], ['Ligação com outros sistemas', 'api', R],
  ]],
  ['Segurança', [
    ['Acesso por cargo e histórico', 'permissoes', T], ['Desfazer', null, T], ['Levar todos os dados embora', 'levar_dados', T],
  ]],
];
/** Já tem plano definido, mas o site não mostra enquanto não funcionar para a clínica. Ligou, a linha sobe para `COMPARA`. */
export const AINDA_NAO = [
  ['Consulta por vídeo', 'telemedicina', T],
  ['IA que lê o pedido difícil', 'ia_conversa', T], ['Organizar as anotações da consulta', 'ia_escrita', C], ['Perguntar aos números', 'ia_numeros', C],
  ['Ouvir a consulta e escrever o rascunho', 'consulta_falada', R], ['Ligar Claude ou ChatGPT à agenda', 'ia_ligada', R],
];
/** O que fica de fora de cada plano, com o nome que o painel usa. */
export const SEM_NO_PLANO = PLANOS.map((_, i) => [...COMPARA.flatMap(([, l]) => l), ...AINDA_NAO].filter(([, m, em]) => m && em[i] === 0).map(([, m]) => m).sort());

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
