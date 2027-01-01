/**
 * As páginas de quem procura um sistema pelo tamanho do lugar, e não pela profissão. Cada uma responde a uma busca só:
 * `clinicas` é a casa com equipe, `consultorios` é quem atende sozinho, `fisioterapeuta` é o autônomo. A clínica de
 * fisioterapia tem a página da profissão, em `site-conteudo.mjs`. Nenhuma repete frase, pergunta ou desenho da outra.
 * Valem as regras de lá: só o que a Silvea faz hoje, e todo pedido passa pelo motor em `promessas.test.ts`.
 */
import { agora } from './site-agora.mjs';
import { cartao, cena, feito, lista, pix } from './site-conteudo.mjs';

const tabela = (nome, alto, linhas) => ({ tipo: 'tabela', nome, alto, linhas });
const texto = (...l) => ({ tipo: 'texto', l });
const passos = (...l) => ({ tipo: 'passos', l });
/** Leva a outra página do site. `site.mjs` troca `{casa}` pelo começo do endereço. */
const leva = (caminho, nome) => `<a href="{casa}${caminho}/">${nome}</a>`;

/** O que o fisioterapeuta escreve numa linha, e como a pessoa recebe. O teste passa a linha pelo leitor de verdade. */
export const EXERCICIO = {
  linha: 'Elevar com bastão 3x10, 2x ao dia, seg qua e sex, dor?',
  vira: { nome: 'Elevar com bastão', quantas: '3 vezes de 10', vezes: '2 vezes ao dia', dias: 'seg, qua e sex' },
};

export const SISTEMAS = [
  {
    id: 'clinicas', caminho: 'sistema-para-clinicas', nome: 'Sistema para clínicas', foto: 'clinicas', publico: 'Clínicas com recepção e equipe',
    busca: ['Sistema para clínicas com equipe e recepção | Silvea',
      'Sistema para clínicas com recepção, vários profissionais e gerência: agendas lado a lado, acesso por cargo, convênio e repasse. Sem fidelidade.'],
    titulo: 'Sistema para clínicas com equipe',
    abre: 'Uma pessoa marca, outra atende, outra recebe. A Silvea põe as três diante da mesma informação, e cada uma vê só a parte que é dela.',
    cenas: [
      cena('Achar uma vaga', 'recepcao', 'Próximo horário livre do Dr. Davi', 'Olhando a agenda',
        lista('Dr. Davi tem três vagas perto.', [['Hoje', '16:30'], ['Amanhã', '09:00'], ['Quarta', '14:00']], 'Abrir Agenda')),
      cena('Ver quem deve', 'financeiro', 'Quem deve?', 'Olhando as contas',
        lista('2 contas vencidas.', [['Igor Matos', 'venceu na sexta'], ['Selma Duarte', 'venceu ontem']], 'Abrir Caixa')),
      cena('Fechar uma tarde', 'dona', 'Bloqueia a agenda do [Dr. Davi] [sexta à tarde]', 'Vendo quem está marcado',
        cartao('Bloquear a agenda de [Dr. Davi] na [sexta à tarde]', 'Bloquear', 'Quem já está marcado aparece antes de você confirmar.')),
    ],
    partes: [
      ['O que é um sistema para clínicas?', texto(
        'É o programa em que a clínica marca, atende, recebe e guarda o prontuário. O que separa um sistema para clínicas de um feito para consultório é a equipe: várias agendas abertas ao mesmo tempo, um acesso para cada cargo e o dinheiro dividido entre a casa e quem atendeu.',
        `Se você trabalha sem recepção, comece por ${leva('sistema-para-consultorios', 'sistema para consultórios')}. É o mesmo produto, com menos menu.`)],
      ['Cada cargo abre a sua parte', tabela('O que cada cargo vê na clínica', ['Cargo', 'Trabalha com', 'Não abre'], [
        ['Recepção', 'Agendas, chegada, cadastro e recebimento no balcão', 'O prontuário e o resultado da clínica'],
        ['Quem atende', 'A própria lista do dia, o prontuário e os papéis que assina', 'As contas da clínica'],
        ['Financeiro', 'Contas a pagar e a receber', 'O prontuário'],
        ['Gerência', 'Equipe, preços, convênios, relatórios e regras da casa', 'O prontuário, que é de quem atende'],
      ]), 'É assim que a clínica nasce. A gerência ajusta pessoa por pessoa, e toda mudança fica no histórico.'],
      ['Um paciente, quatro mãos', passos(
        ['A recepção marca', 'As agendas ficam lado a lado. Ao escolher a pessoa, aparece se ela já tem horário e quando veio pela última vez.'],
        ['Ela chega', 'Avisa pelo celular ou no balcão, e quem atende vê na própria lista, sem recado gritado no corredor.'],
        ['A consulta termina', 'O serviço vai para o balcão com o preço combinado, particular ou do convênio.'],
        ['A conta entra', 'A parte de quem atendeu aparece no repasse, linha por linha, para conferir antes de pagar.'],
      )],
      ['Médico, nutricionista e fisioterapeuta na mesma porta', texto(
        'Numa clínica com mais de uma profissão, cada pessoa abre a consulta da profissão dela. A nutricionista encontra o plano alimentar, o fisioterapeuta encontra as sessões, e nenhum passa pelas telas do outro.',
        'O balcão continua com uma agenda só, porque quem recebe na porta precisa enxergar todo mundo.',
        agora('vende'))],
      ['Como trocar de sistema sem fechar a porta', texto(
        'Comece pelo arquivo que o sistema antigo deixa você baixar. Pacientes, contatos, agenda, fotos e PDF entram por ele, e a importação inteira se desfaz se algo vier torto.',
        `Depois, escolha um profissional para usar por uma semana antes dos outros. A recepção aprende com uma agenda, não com seis. O guia ${leva('guias/escolher-sistema', 'como escolher um sistema')} traz dez perguntas para fazer a qualquer fornecedor, inclusive a nós.`)],
    ],
    perguntas: [
      ['Quantas pessoas da equipe podem usar?', `${agora('planos-cabem')}. A conta é de quem tem acesso, e a recepção também conta. Se faltar lugar, você ${agora('falta-lugar')} em Meu plano. Cada uma entra com a própria senha, para o histórico dizer quem fez o quê.`],
      ['A recepção consegue ler o prontuário?', 'Não, no acesso que a recepção recebe ao entrar. Ela vê a agenda, o cadastro e o que precisa cobrar. A evolução fica com quem atende.'],
      ['O sistema calcula o repasse dos profissionais?', `Calcula, ${agora('leva-repasses')}. A conta sai do que foi atendido e recebido, e alguém da clínica confere antes de fechar.`],
      ['Serve para clínica com mais de uma profissão?', `Serve. Você escolhe as profissões da casa, cada pessoa trabalha com as ferramentas da sua e a recepção vê a agenda de todas. ${agora('vende')}`],
    ],
    fim: ['Chame a recepção para ver junto.', 'É ela quem vai dizer em um dia se funciona.'],
  },
  {
    id: 'consultorios', caminho: 'sistema-para-consultorios', nome: 'Sistema para consultórios', foto: 'consultorios', publico: 'Profissionais de saúde que atendem sozinhos',
    busca: ['Sistema para consultórios de quem atende sozinho | Silvea',
      'Sistema para consultório sem recepção: agenda, prontuário, recibo e Pix no mesmo lugar, com um menu curto e um Assistente. Sem fidelidade.'],
    titulo: 'Sistema para consultórios sem recepção',
    abre: 'Você atende, marca, cobra e ainda responde mensagem. Aqui, o que é de equipe sai do menu, e o resto cabe no intervalo entre um paciente e outro.',
    cenas: [
      cena('Remarcar', 'sozinha', 'Muda a [Lívia Monteiro] para [sexta às 9h]', 'Procurando quem é',
        feito('Lívia está no horário novo.', 5, '09:00', 'Lívia Monteiro', 'Consulta, Dra. Marina Falcão')),
      cena('Cobrar', 'sozinha', 'Gera o Pix da consulta da [Lívia Monteiro]', 'Olhando a conta',
        pix('Lívia Monteiro', 'Pix da consulta', 'Consulta de hoje, às 09:00')),
      cena('Não esquecer', 'sozinha', 'Me lembra de [ligar para a contadora] [amanhã]', 'Anotando',
        cartao('Lembrete para [amanhã]: [ligar para a contadora]', 'Lembrar', 'Aparece no alto do seu dia.')),
    ],
    partes: [
      ['O que um sistema para consultório precisa ter?', texto(
        'Agenda, prontuário, papel assinado e recebimento. Quem atende sozinho usa essas quatro coisas todo dia e quase nada além delas. O resto só vale se não ficar no caminho.',
        'Por isso a Silvea pergunta, ao abrir, se você trabalha com equipe ou só. Quem responde Só eu já encontra o sistema menor.')],
      ['O que sai do menu quando é só você', tabela('O que muda entre a clínica com equipe e o consultório', ['Parte do sistema', 'Clínica com equipe', 'Seu consultório'], [
        ['Agenda, pacientes e consulta', 'Fica', 'Fica'],
        ['Documentos, caixa e recibo', 'Fica', 'Fica'],
        ['Recados entre a equipe', 'Fica', 'Sai'],
        ['Salas', 'Fica', 'Sai'],
        ['Repasse e cadastro de equipe', 'Fica', 'Sai'],
      ])],
      ['Dez minutos entre dois pacientes', passos(
        ['Feche a evolução', 'Você escreve ou dita em texto livre. O que falta para encerrar aparece no rodapé.'],
        ['Entregue o papel', 'O documento abre com o nome preenchido e sai em PDF, no celular da pessoa ou na impressora.'],
        ['Receba', 'O QR do Pix já vem com o valor daquele atendimento.'],
        ['Olhe quem vem', 'A próxima pessoa aparece com a última visita e o que ficou combinado.'],
      )],
      ['Caderno, planilha ou sistema?', tabela('O que acontece no caderno, na planilha e na Silvea', ['Quando', 'No caderno ou na planilha', 'Na Silvea'], [
        ['Alguém desmarca às 8h', 'Você procura nas conversas quem queria aquele dia', 'A vaga aparece com quem está esperando'],
        ['O paciente volta depois de um ano', 'Você procura a folha', 'A história dele abre inteira, por data'],
        ['Fim do mês', 'Você soma os comprovantes', 'O que entrou e o que falta já está separado'],
        ['O celular quebra', 'O que estava só nele se perde', 'Você entra por outro aparelho'],
      ]), 'Com poucos pacientes por semana, o caderno pode bastar. Ele começa a pesar quando você passa a procurar mais do que escrever.'],
      ['E no dia em que chegar mais alguém?', texto(
        'Contratou uma secretária ou dividiu a agenda com um colega? Peça a mudança para a Silvea: salas, recados e repasse entram no menu, e os pacientes continuam onde estavam.',
        `O que muda para quem trabalha em equipe está em ${leva('sistema-para-clinicas', 'sistema para clínicas')}. Os recursos de cada tamanho estão em ${leva('planos', 'planos')}.`)],
    ],
    perguntas: [
      ['Preciso de CNPJ para usar no meu consultório?', 'Não. Quem atende como pessoa física guarda o CPF no lugar do CNPJ, e esse número não sai nos papéis.'],
      ['Dá para usar só o celular?', 'Dá. A Silvea abre no navegador do celular, e você pode ditar a evolução em vez de digitar. Para escrever textos longos, o computador continua mais confortável.'],
      ['Divido a sala com um colega. Ele vê os meus pacientes?', 'Não, se cada um tiver o próprio consultório na Silvea. São endereços separados, e o que é de um não aparece para o outro.'],
      ['Quem confirma os horários, se não tenho recepção?', 'Você, com a mensagem já escrita. A pessoa responde por um link, e a agenda mostra quem falta.'],
    ],
    fim: ['Abra o seu consultório no intervalo do almoço.', 'Pode usar o seu nome no lugar do nome da clínica.'],
  },
  {
    id: 'fisioterapeuta', area: 'fisioterapia', caminho: 'sistema-para-fisioterapeuta', nome: 'Sistema para fisioterapeuta', foto: 'fisioterapeuta', publico: 'Fisioterapeutas autônomos',
    busca: ['Sistema para fisioterapeuta autônomo | Silvea',
      'Para o fisioterapeuta que atende por conta própria, em sala ou em domicílio: dor, ângulo e força por sessão, exercício por link e pacote. Por mês.'],
    titulo: 'Sistema para fisioterapeuta autônomo',
    abre: 'Na sala alugada ou na casa do paciente, a ficha abre no seu celular. Você mede, anota e mostra à pessoa o quanto ela já andou.',
    cenas: [
      cena('Marcar a próxima', 'fisio', 'Marca [sessão] para a [Selma Duarte] na [sexta às 10h]', 'Procurando uma vaga',
        feito('Selma está marcada.', 5, '10:00', 'Selma Duarte', 'Sessão, Caetano Brito')),
      cena('Cobrar a sessão', 'fisio', 'Gera o Pix da sessão do [Pedro Vidal]', 'Olhando a conta',
        pix('Pedro Vidal', 'Pix da sessão', 'Sessão de hoje, às 14:45')),
      cena('Ver o amanhã', 'fisio', 'Quem falta confirmar amanhã?', 'Olhando a agenda',
        lista('1 sessão sem confirmação amanhã.', [['Joana Tavares', '11:00, sessão']], 'Abrir Agenda')),
    ],
    partes: [
      ['Como mostrar ao paciente que ele melhorou?', texto(
        'Com a mesma medida, repetida do mesmo jeito. Quem dorme melhor esquece que há um mês não levantava o braço. A ficha de dor e movimento guarda a nota da dor, o ângulo e a força de cada lado, e põe a visita de hoje junto da primeira.'),
      ],
      ['Um ombro em quatro medidas', tabela('Exemplo de ombro direito medido em quatro sessões', ['Quando', 'Dor', 'Flexão', 'Força'], [
        ['1ª sessão', '7', '95°', '3'], ['3ª sessão', '5', '115°', '4'], ['6ª sessão', '3', '140°', '4'], ['9ª sessão', '1', '162°', '5'],
      ]), 'Exemplo com dados inventados. Dor de 0 a 10 e força de 0 a 5.'],
      ['Escreva o exercício numa linha', texto(
        `Você digita <b>${EXERCICIO.linha}</b> e a pessoa recebe um link com <b>${EXERCICIO.vira.nome}</b>, ${EXERCICIO.vira.quantas}, ${EXERCICIO.vira.vezes}, ${EXERCICIO.vira.dias}.`,
        'Ela marca o que fez e diz quanto doeu. Na sessão seguinte, você começa por aí, em vez de perguntar se ela fez os exercícios.')],
      ['O pacote de dez, sem cartãozinho', texto(
        'Cada pacote mostra duas dívidas: a sessão que a pessoa pagou e ainda não fez, e a que ela fez e ainda não pagou. A sessão encerrada desce do pacote na hora, e a parcela que vence fica à vista.',
        'Se ela parar na sexta, a conta do que devolver sai pelo preço da sessão dentro do pacote. Se o seu contrato diz outra coisa, vale o contrato.')],
      ['Atendimento em domicílio', passos(
        ['Antes de sair', 'O endereço está na ficha, e a mensagem de confirmação já está escrita.'],
        ['Na casa da pessoa', 'Você abre a sessão no celular e dita o que fez. Precisa de internet: sem sinal, a ficha não abre.'],
        ['Na despedida', 'Mostre o QR do Pix na tela e marque a próxima ali mesmo.'],
        ['Quando pedirem relatório', 'O relatório de evolução sai em PDF, com a sua assinatura.'],
      )],
      ['Tem recepção ou outros fisioterapeutas?', texto(
        `Então a sua página é outra: ${leva('sistema-para-fisioterapia', 'sistema para clínica de fisioterapia')}. O que muda é a equipe. As medidas, os exercícios e os pacotes são os mesmos.`)],
    ],
    perguntas: [
      ['O fisioterapeuta que atende em domicílio consegue usar?', 'Consegue, pelo navegador do celular ou do tablet, com internet. A ficha, a agenda e a cobrança são as mesmas do computador.'],
      ['Trabalho numa clínica e também por conta própria. Mistura?', 'Não. O seu consultório tem o próprio endereço e a própria lista de pacientes. O que é da clínica fica na clínica.'],
      ['O paciente precisa baixar um aplicativo para ver os exercícios?', 'Não. Ele abre o link, confirma a data de nascimento e marca o que fez.'],
      ['Posso guardar um conjunto de exercícios para usar de novo?', 'Pode. Salve como modelo e ajuste para cada pessoa antes de mandar.'],
    ],
    fim: ['Meça o próximo paciente na Silvea.', 'Na sessão seguinte, meça de novo e ponha as duas lado a lado.'],
  },
];
