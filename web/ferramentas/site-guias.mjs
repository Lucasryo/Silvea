/**
 * Os guias do site: o que a clínica pergunta à busca e à IA, respondido na primeira frase e com a norma ao lado.
 * Só entra o que foi lido no texto da própria norma. Mudou a regra, mude aqui e em `CONFERIDO`: a data sai na página,
 * no mapa do site e nos dados que a busca lê. Prazo que o sistema também usa é conferido em `web/src/vitrine/busca.test.ts`.
 */
export const CONFERIDO = '2026-12-27';
/** O último dia da receita com retenção sem o número do SNCR, igual a `nucleo::prazos::RECEITA_SEM_NUMERO`. */
export const RECEITA_SEM_NUMERO = '2027-03-03';

const lista = (...l) => `<ul>${l.map((x) => `<li>${x}</li>`).join('')}</ul>`;
const passos = (...l) => `<ol>${l.map((x) => `<li>${x}</li>`).join('')}</ol>`;
const p = (...l) => l.map((x) => `<p>${x}</p>`).join('');
const tabela = (nome, alto, linhas) => `<div class="rola" tabindex="0" role="region" aria-label="${nome}"><table><thead><tr>${alto.map((x) => `<th scope="col">${x}</th>`).join('')}</tr></thead><tbody>${linhas.map(([a, ...r]) => `<tr><th scope="row">${a}</th>${r.map((x) => `<td>${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;

const F = {
  prontuario: ['Lei 13.787/2018, prontuário de paciente', 'https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13787.htm'],
  descarte: ['CFM, descarte de prontuários depois de 20 anos', 'https://portal.cfm.org.br/noticias/cfm-esclarece-regras-para-descarte-de-prontuarios-medicos-apos-20-anos'],
  cfp1: ['Resolução CFP 1/2009, registro do psicólogo', 'https://site.cfp.org.br/wp-content/uploads/2009/04/resolucao2009_01.pdf'],
  cfm1638: ['Resolução CFM 1.638/2002, o que é prontuário', 'https://sistemas.cfm.org.br/normas/arquivos/resolucoes/BR/2002/1638_2002.pdf'],
  cfm1821: ['Resolução CFM 1.821/2007, prontuário em sistema', 'https://sistemas.cfm.org.br/normas/arquivos/resolucoes/BR/2007/1821_2007.pdf'],
  assinatura: ['Lei 14.063/2020, assinaturas eletrônicas', 'https://www.planalto.gov.br/ccivil_03/_ato2019-2022/2020/lei/l14063.htm'],
  rdc1046: ['RDC Anvisa 1.046/2026, prazo do número do SNCR', 'https://www.in.gov.br/web/dou/-/resolucao-da-diretoria-colegiada-anvisa-n-1.046-de-29-de-outubro-de-2026-741186261'],
  sncr: ['Anvisa, situação do SNCR', 'https://www.gov.br/anvisa/pt-br/assuntos/medicamentos/controlados/sncr/situacao-do-sncr-ocorrencias-e-orientacoes'],
  validar: ['Validador de assinaturas do ITI', 'https://validar.iti.gov.br/'],
  receita: ['Receita Federal, manual do Receita Saúde 2.1', 'https://www.gov.br/receitafederal/pt-br/centrais-de-conteudo/publicacoes/manuais/orientacao-tributaria/receita-saude-2.1.pdf'],
  receitaPrazo: ['Receita Federal, prazo do recibo retroativo', 'https://www.gov.br/receitafederal/pt-br/assuntos/noticias/2026/fevereiro/prazo-para-emissao-do-recibo-eletronico-receita-saude-2013-ano-calendario-2025'],
  cfm2314: ['Resolução CFM 2.314/2022, telemedicina', 'https://sistemas.cfm.org.br/normas/arquivos/resolucoes/BR/2022/2314_2022.pdf'],
  cfo278: ['Resolução CFO-SEC 278/2025, teleodontologia', 'https://sistemas.cfo.org.br/visualizar/atos/RESOLU%C3%87%C3%83O/SEC/2025/278'],
  cfp9: ['Resolução CFP 9/2024, psicologia a distância', 'https://www.normasbrasil.com.br/norma/resolucao-9-2024_462577.html'],
  cfn760: ['CFN, Resolução 760/2023, telenutrição', 'https://cfn.org.br/cfn-publica-resolucao-que-regulamenta-a-telenutricao/'],
  coffito619: ['Resolução COFFITO 619/2025, telessaúde', 'https://www.normasbrasil.com.br/norma/resolucao-619-2025_480866.html'],
  cffa: ['CFFa, Telefonoaudiologia descomplicada', 'https://fonoaudiologia.org.br/wp-content/uploads/2025/02/Livreto_CFFA_Telefonoaudiologia-Descomplicada_VF.pdf'],
  cfmv: ['Resolução CFMV 1.465/2022, telemedicina veterinária', 'https://jornal.unesp.br/wp-content/uploads/2022/08/Resolucao_TelemedicinaVeterinaria-1.pdf'],
  ia: ['Resolução CFM 2.454/2026, inteligência artificial na medicina', 'https://sistemas.cfm.org.br/normas/arquivos/resolucoes/BR/2026/2454_2026.pdf'],
  lgpd: ['Lei 13.709/2018, LGPD', 'https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm'],
  anpd2: ['Resolução CD/ANPD 2/2022, agentes de pequeno porte', 'https://www.normasbrasil.com.br/norma/resolucao-2-2022_426801.html'],
  anpd15: ['Resolução CD/ANPD 15/2024, incidente de segurança', 'https://www.legisweb.com.br/legislacao/?id=458235'],
  cochrane: ['Cochrane, lembretes por celular e comparecimento', 'https://pubmed.ncbi.nlm.nih.gov/24310741/'],
};

export const GUIAS = [
  {
    caminho: 'prontuario-eletronico', nome: 'Prontuário eletrônico', retrato: 'Médico de jaleco digita no computador', areas: null,
    titulo: 'O que é prontuário eletrônico e o que ele precisa ter?',
    busca: 'Prontuário eletrônico: o que é e o que precisa ter | Silvea',
    descricao: 'O que é prontuário eletrônico, o que precisa constar nele, quando dá para dispensar o papel e o que conferir antes de escolher um sistema para a clínica.',
    curta: 'Prontuário eletrônico é o registro da saúde do paciente e do atendimento que ele recebeu, feito e guardado em um sistema. Vale a mesma regra do papel: precisa identificar o paciente e quem atendeu, ter data e hora, ficar em sigilo e ser guardado por pelo menos 20 anos depois do último registro.',
    partes: [
      ['O que precisa constar no prontuário?', p('Para o médico, a lista está no artigo 5º da Resolução CFM 1.638/2002 e vale para papel e para sistema:') + lista('Identificação do paciente: nome completo, nascimento, sexo, nome da mãe, naturalidade e endereço.', 'História, exame físico, exames pedidos com os resultados, hipóteses, diagnóstico e tratamento.', 'Evolução com data e hora, os procedimentos feitos e quem fez cada um.', 'Assinatura de quem atendeu, que no sistema é eletrônica.') + p('Cada conselho tem a sua regra. O psicólogo, por exemplo, segue a Resolução CFP 1/2009.')],
      ['Dá para abandonar o papel?', p('Dá, com condições. A Lei 13.787/2018 aceita o prontuário feito e mantido só em meio eletrônico, e manda proteger os arquivos de acesso, uso, alteração e destruição sem autorização.', 'Para o médico, a Resolução CFM 1.821/2007 só dispensa o papel quando o sistema atende ao nível de garantia de segurança 2, que inclui assinatura com certificado digital ICP-Brasil. Pergunte isso a qualquer fornecedor.')],
      ['Posso jogar fora o papel depois de digitalizar?', p('Não direto. A lei pede que a digitalização reproduza tudo o que estava no original, com certificado digital ICP-Brasil ou outro padrão aceito, e que uma comissão de revisão de prontuários confira e autorize antes de destruir.')],
      ['Prontuário eletrônico gratuito é seguro?', p('O preço não responde a isso. Antes de colocar dado de paciente em qualquer sistema, pago ou não, confira:') + lista('Quem consegue ler o prontuário, dentro e fora da clínica.', 'Se dá para levar tudo embora, e em que formato.', 'O que acontece com os dados quando o plano acaba ou passa do limite.', 'Se os dados são usados para outra coisa além do atendimento.')],
    ],
    aqui: 'Na Silvea, a evolução é um texto livre, escrito ou ditado. Cada mudança fica no histórico, o acesso segue o cargo e a clínica leva tudo embora quando quiser.',
    fontes: [F.cfm1638, F.prontuario, F.cfm1821, F.cfp1],
  },
  {
    caminho: 'guardar-prontuario', nome: 'Quanto tempo guardar o prontuário', retrato: 'Parede de gavetas de arquivo com etiqueta', areas: ['medica', 'odonto', 'nutricao', 'psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional'],
    titulo: 'Por quanto tempo a clínica precisa guardar o prontuário?',
    busca: 'Quanto tempo guardar o prontuário do paciente | Silvea',
    descricao: 'O prontuário fica guardado por no mínimo 20 anos depois do último registro, em papel ou em sistema. Veja a regra do psicólogo e como descartar depois.',
    curta: 'O prontuário do paciente fica guardado por no mínimo 20 anos, contados do último registro. Vale para papel, para o digitalizado e para o que já nasceu no sistema. Está no artigo 6º da Lei 13.787/2018. O registro do psicólogo tem regra do conselho: no mínimo 5 anos, que podem aumentar.',
    partes: [
      ['A partir de quando se conta?', p('Do último registro, e não da primeira consulta. Quem voltou ontem recomeça a contagem ontem. Por isso o prazo é por paciente, e nunca por ano de arquivo.')],
      ['E na psicologia?', p('A Resolução CFP 1/2009, artigo 4º, pede no mínimo 5 anos para o registro documental, com aumento quando a lei, um juiz ou o próprio caso pedir. O registro fica em lugar com sigilo, sob a responsabilidade do psicólogo ou da instituição.', 'Quando a psicóloga escreve no prontuário do paciente junto com outros profissionais, o mais prudente é seguir o prazo maior.')],
      ['O que fazer depois dos 20 anos?', p('A lei dá dois caminhos: eliminar ou devolver ao paciente. Para eliminar:') + passos('Confira se não há outra regra, processo ou contrato pedindo mais tempo.', 'Destrua de um jeito que ninguém consiga ler, em papel ou em arquivo.', 'Registre a eliminação em um termo e guarde esse termo para sempre.') + p('O CFM explicou em junho de 2026 que avisar o paciente antes não é obrigatório, mas é recomendado.')],
      ['A clínica fechou ou trocou de sistema. E agora?', p('O prazo continua. Ao trocar de sistema, leve o prontuário inteiro, com data e autor de cada registro, e confira antes de encerrar o antigo.')],
    ],
    aqui: 'Na Silvea, a clínica leva todos os dados em arquivo aberto, em qualquer plano, inclusive depois de sair.',
    fontes: [F.prontuario, F.cfp1, F.descarte],
  },
  {
    caminho: 'receita-digital', nome: 'Receita digital', retrato: 'Farmacêutica lê o celular ao lado das prateleiras de remédio', areas: ['medica', 'odonto', 'veterinaria'],
    titulo: 'Quando a farmácia aceita receita digital?',
    busca: 'Receita digital: quando a farmácia aceita | Silvea',
    descricao: 'A receita digital vale na farmácia quando é assinada com assinatura avançada ou qualificada. Controlado pede ICP-Brasil, e em 4 de março de 2027 a regra muda.',
    curta: 'A farmácia aceita a receita digital assinada pelo profissional com assinatura eletrônica avançada ou qualificada. Para remédio controlado, só a qualificada, feita com certificado ICP-Brasil. A partir de 4 de março de 2027, a receita digital de controle especial e a que fica retida também precisam do número do SNCR, o sistema da Anvisa.',
    partes: [
      ['Que assinatura cada papel pede?', tabela('Assinatura de cada papel', ['Papel', 'Assinatura', 'Onde está'], [['Receita simples', 'Avançada ou qualificada', 'Lei 14.063/2020, artigo 15'], ['Receita de controle especial', 'Qualificada, com ICP-Brasil', 'Artigos 13 e 15'], ['Atestado médico', 'Qualificada, com ICP-Brasil', 'Artigos 13 e 15'], ['Outros documentos de saúde', 'Avançada ou qualificada', 'Artigo 14']])],
      ['O que muda em 4 de março de 2027?', p('Até 3 de março de 2027, a receita de controle especial e a sujeita a retenção podem ser emitidas em meio eletrônico sem o número do SNCR. A de antes continua valendo até acabar a validade dela. De 4 de março em diante, a eletrônica só vale com o número. A data está na RDC 1.046/2026, que mudou o artigo 18 da RDC 1.000/2025.')],
      ['Foto da receita no celular vale?', p('Não. O que vale é o arquivo assinado, porque é nele que a farmácia confere a assinatura. Foto, captura de tela e papel digitalizado perdem isso.')],
      ['Como saber se a assinatura é verdadeira?', p('O governo mantém um validador público, do ITI. Basta enviar o arquivo e ele diz quem assinou e se algo mudou depois.')],
    ],
    aqui: 'Na Silvea, a receita sai em PDF, com o seu PIN. Com o seu certificado A1, ela já sai assinada. Sem certificado, sai com a linha para assinar à caneta. A tela diz se a farmácia aceita aquela folha pelo celular ou só em papel.',
    fontes: [F.assinatura, F.rdc1046, F.sncr, F.validar],
  },
  {
    caminho: 'receita-saude', nome: 'Receita Saúde', retrato: 'Mãos separam recibos ao lado da calculadora', areas: ['medica', 'odonto', 'psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional'],
    titulo: 'Quem precisa emitir o Receita Saúde?',
    busca: 'Receita Saúde: quem precisa emitir e até quando | Silvea',
    descricao: 'O Receita Saúde é obrigatório desde 2025 para seis profissões que atendem como pessoa física. Veja quem emite, até quando dá para corrigir e qual é a multa.',
    curta: 'O Receita Saúde é obrigatório desde 1º de janeiro de 2025 para dentistas, fisioterapeutas, fonoaudiólogos, médicos, psicólogos e terapeutas ocupacionais que recebem do paciente como pessoa física. O recibo é emitido no aplicativo da Receita Federal, na data do pagamento. A base é a Instrução Normativa RFB 2.240/2024.',
    partes: [
      ['Quando emitir?', lista('Na data do pagamento, e não na data da consulta.', 'Se o pagamento foi parcelado, um recibo para cada parcela paga.', 'Com erro, dá para cancelar em até dez dias depois de emitir.')],
      ['Esqueci de emitir. Ainda dá tempo?', p('Dá, até o último dia de fevereiro do ano seguinte ao do pagamento, desde que a Receita não tenha começado uma fiscalização. O que foi pago em 2026 pode ser emitido até 28 de fevereiro de 2027. Quem emite atrasado também acerta o carnê-leão do mês.')],
      ['Qual é a multa?', p('R$ 100 por mês ou parte de mês, para quem não emite ou emite com erro. Está no artigo 4º da instrução normativa.')],
      ['Quem recebe pela clínica precisa emitir?', p('O Receita Saúde é do profissional que presta o serviço como pessoa física. Clínica que recebe com CNPJ emite nota fiscal. Se você faz as duas coisas, confirme com o contador o que vai em cada lugar.')],
      ['Nutricionista e veterinário emitem?', p('Não estão na lista. Ela tem só as seis profissões acima. Para os outros, vale o recibo comum ou a nota, conforme o caso.')],
    ],
    aqui: 'Na Silvea, o relatório Para lançar no Receita Saúde junta os pagamentos do mês com o CPF de cada pagador. Quem lança no aplicativo da Receita é você.',
    fontes: [F.receita, F.receitaPrazo],
  },
  {
    caminho: 'atendimento-por-video', nome: 'Atendimento por vídeo', retrato: 'Médica atende uma paciente por vídeo no computador', areas: ['medica', 'odonto', 'veterinaria', 'nutricao', 'psicologia', 'fisioterapia', 'fono', 'terapia_ocupacional'],
    titulo: 'O que cada conselho pede para atender por vídeo?',
    busca: 'Atendimento por vídeo: a regra de cada conselho | Silvea',
    descricao: 'Teleconsulta na medicina, odontologia, veterinária, nutrição, psicologia, fisioterapia e fonoaudiologia: consentimento, registro e quando precisa ser presencial.',
    curta: 'Oito profissões podem atender por vídeo, cada uma pela regra do seu conselho. Quase todas pedem que a pessoa seja informada e concorde antes, e o atendimento vai para o prontuário como qualquer outro. Na medicina, quem tem doença crônica precisa de consulta presencial a cada 180 dias, no máximo.',
    partes: [
      ['A regra de cada profissão', tabela('A regra de cada conselho', ['Profissão', 'O que não pode faltar', 'Norma'], [
        ['Medicina', 'Consentimento guardado com o prontuário. A primeira consulta pode ser por vídeo, com seguimento presencial. Em doença crônica, presencial em até 180 dias.', 'CFM 2.314/2022'],
        ['Odontologia', 'Termo lido e aceito antes, que pode ser por meio eletrônico. Complementa o atendimento presencial.', 'CFO-SEC 278/2025'],
        ['Veterinária', 'Só com consulta presencial anterior registrada. Proibida em urgência e emergência.', 'CFMV 1.465/2022'],
        ['Nutrição', 'Cadastro na plataforma e-Nutricionista e termo de consentimento antes do primeiro atendimento.', 'CFN 760/2023'],
        ['Psicologia', 'Contrato, escrito ou falado, que diga quais recursos guardam o sigilo. O atendimento vai para o prontuário.', 'CFP 9/2024'],
        ['Fisioterapia e terapia ocupacional', 'Consentimento do paciente e prontuário atualizado a cada atendimento.', 'COFFITO 619/2025'],
        ['Fonoaudiologia', 'Declaração ao conselho regional, contrato e termo de consentimento assinado.', 'CFFa 580/2020'],
      ])],
      ['O que ter pronto antes da chamada', passos('A pessoa sabe os limites do vídeo e disse sim, com o registro guardado.', 'Você sabe onde ela está agora, para o caso de precisar de ajuda.', 'Os dois combinaram o que fazer se a conexão cair.', 'Há um lugar para continuar pessoalmente, se for preciso.')],
      ['Preciso gravar a consulta?', p('Nenhuma das normas acima pede a gravação do vídeo. O que elas pedem é o registro no prontuário. A do dentista diz com todas as letras que guardar áudio, imagem e vídeo não é obrigatório.')],
    ],
    aqui: 'Na Silvea, o atendimento por vídeo ainda não está no ar. O que você escreve da consulta vai para o prontuário, com data e autor.',
    fontes: [F.cfm2314, F.cfo278, F.cfmv, F.cfn760, F.cfp9, F.coffito619, F.cffa],
  },
  {
    caminho: 'ia-na-consulta', nome: 'IA na consulta', retrato: 'Médica explica ao paciente o que aparece no tablet', areas: ['medica'],
    titulo: 'O médico pode usar inteligência artificial na consulta?',
    busca: 'Médico pode usar IA na consulta? O que diz o CFM | Silvea',
    descricao: 'Pode, como apoio. A Resolução CFM 2.454/2026 pede que o médico decida, conte ao paciente e registre no prontuário o uso de IA. Veja o que muda na rotina.',
    curta: 'Pode, como apoio. A Resolução CFM 2.454/2026, em vigor desde 26 de agosto de 2026, diz que a decisão continua sendo do médico, que o uso de IA deve ser contado ao paciente e que o apoio dela à decisão precisa ficar registrado no prontuário. A IA não pode dar diagnóstico ao paciente sozinha.',
    partes: [
      ['O que o médico precisa fazer?', lista('Usar a IA só como apoio e responder por toda decisão clínica.', 'Conferir o que ela escreveu ou sugeriu, com o próprio julgamento.', 'Contar ao paciente, em palavras simples, e respeitar quem não quiser.', 'Registrar no prontuário quando ela apoiou a decisão.', 'Usar só sistema com segurança à altura de um dado de saúde.')],
      ['O que não pode?', p('Deixar que a IA comunique diagnóstico, prognóstico ou tratamento sem uma pessoa no meio. Também não pode usar sistema que não garanta o mínimo de segurança para dado sensível.')],
      ['IA que marca consulta segue a mesma regra?', p('A resolução separa as soluções por risco. Agendamento de consultas está entre os exemplos de baixo risco, porque não decide diagnóstico nem tratamento. Já o que apoia uma decisão clínica é de risco médio ou alto, e pede mais controle. O nível precisa ser informado a quem usa.')],
      ['O que perguntar ao fornecedor?', passos('O que sai da clínica quando a IA é usada, e para onde vai?', 'Os dados dos meus pacientes treinam o modelo?', 'Ela faz algo sozinha? Dá para desligar?', 'Fica registrado o que ela sugeriu e quem aceitou?')],
      ['Vale para as outras profissões?', p('Essa resolução é do Conselho Federal de Medicina e obriga médicos. Nas outras, vale a regra do próprio conselho. O princípio serve a todas: a pessoa decide, confere e assina.')],
    ],
    aqui: 'Na Silvea, nenhuma IA escreve no prontuário hoje. O Assistente marca, responde e prepara os papéis a pedido. Ele não diz dose nem diagnóstico, e quem confere e assina é você.',
    fontes: [F.ia],
  },
  {
    caminho: 'faltas', nome: 'Como diminuir faltas', retrato: 'Cadeira de atendimento vazia, com o relógio na parede', areas: null,
    titulo: 'Como diminuir as faltas na clínica?',
    busca: 'Como diminuir faltas de pacientes na clínica | Silvea',
    descricao: 'Lembrete por mensagem aumenta o comparecimento: de 67,8% para 78,6% nos estudos reunidos pela Cochrane. Veja os números e seis passos para usar amanhã.',
    curta: 'Mande um lembrete antes de cada horário e facilite a resposta. Nos estudos reunidos pela Cochrane, 67,8% das pessoas compareceram sem lembrete, 78,6% com mensagem no celular e 80,3% com ligação. A mensagem funcionou quase tão bem quanto a ligação e custou menos.',
    partes: [
      ['O que os estudos mostram', `<dl class="barras" style="--base:67.8%"><div style="--v:67.8%"><dt>Sem lembrete</dt><dd>67,8%</dd></div><div style="--v:78.6%"><dt>Com mensagem</dt><dd>78,6%</dd></div><div style="--v:80.3%"><dt>Com ligação</dt><dd>80,3%</dd></div></dl>` + p('São oito estudos com 6.615 pessoas, publicados até 2012 e reunidos em 2013. Em dois deles, a mensagem custou 55% e 65% menos que a ligação por comparecimento. Os próprios autores avisam que a qualidade da evidência é de baixa a moderada, então use os números como direção, e não como promessa.')],
      ['Seis passos para começar amanhã', passos('Lembre todo mundo, e não só quem costuma faltar.', 'Diga dia, hora, com quem e onde, em uma frase.', 'Deixe responder com um toque: vou, não vou, quero outro dia.', 'Tenha uma lista de quem quer vir antes, para a vaga que abrir.', 'Ligue só para quem não respondeu. É onde a ligação rende.', 'Anote o motivo da falta. Se um horário falta sempre, o problema é o horário.')],
      ['Quanto custa uma falta?', p('Some o que a clínica gasta para ficar aberta em um mês e divida pelas horas de atendimento. Esse é o custo da hora vazia, antes de contar o que deixou de entrar. Com ele dá para decidir quanto vale a pena gastar para ela não acontecer.')],
    ],
    aqui: 'Na Silvea, o lembrete já sai escrito, a pessoa responde pelo link e a vaga que abriu aparece com quem está esperando por ela.',
    fontes: [F.cochrane],
  },
  {
    caminho: 'lgpd', nome: 'LGPD na clínica', retrato: 'Armário trancado, com a chave na fechadura', areas: null,
    titulo: 'O que a LGPD pede de uma clínica pequena?',
    busca: 'LGPD na clínica: o que fazer na prática | Silvea',
    descricao: 'Dado de saúde é dado sensível. Veja o que a LGPD pede de clínica e consultório: canal para o paciente, prazo para avisar vazamento e quem precisa de encarregado.',
    curta: 'Dado de saúde é dado pessoal sensível, e a clínica responde por ele mesmo quando usa um sistema de terceiros. Na prática: colete só o que usa, limite quem vê, tenha um canal para o paciente pedir informações e, se houver vazamento com risco, avise a ANPD e as pessoas atingidas em até três dias úteis, ou seis para o agente de pequeno porte.',
    partes: [
      ['Preciso de autorização do paciente para atender?', p('Para o cuidado em si, a lei tem base própria: o artigo 11 permite tratar o dado de saúde para a tutela da saúde, em procedimento feito por profissionais da área. O consentimento entra quando o uso é outro, como foto em rede social, pesquisa ou mensagem de divulgação.')],
      ['Clínica pequena precisa de encarregado?', p('A regra geral é indicar um encarregado de dados. A Resolução CD/ANPD 2/2022 dispensa o agente de pequeno porte, como microempresa e profissional que atua sozinho, mas pede um canal de contato para o paciente. A dispensa não vale para quem faz tratamento de alto risco. Como saúde é dado sensível, confira com um advogado em qual caso você está.')],
      ['Vazou. O que fazer, e em quanto tempo?', passos('Pare o vazamento e anote o que houve, quando e quais dados.', 'Se houver risco relevante, avise a ANPD em até três dias úteis depois de saber.', 'Avise também as pessoas atingidas, no mesmo prazo.', 'Guarde o registro do que foi feito.') + p('Para o agente de pequeno porte, os prazos contam em dobro: seis dias úteis. Está na Resolução CD/ANPD 15/2024.')],
      ['O que conferir na sua clínica hoje', lista('Cada pessoa entra com a própria senha. Senha única da recepção não diz quem fez.', 'A recepção não abre o prontuário, e o financeiro também não.', 'Quem saiu da equipe perdeu o acesso no mesmo dia.', 'Exame não circula por conversa pessoal de celular.', 'Existe cópia dos dados, e alguém já testou voltar por ela.')],
      ['O sistema resolve a LGPD por mim?', p('Não. Nenhum sistema resolve. A clínica continua sendo quem responde pelo dado. O sistema ajuda com acesso por cargo, registro de quem fez o quê e separação entre clínicas.')],
    ],
    aqui: 'Na Silvea, o acesso segue o cargo, tudo fica no histórico e a nossa equipe não abre prontuário.',
    fontes: [F.lgpd, F.anpd2, F.anpd15],
  },
  {
    caminho: 'escolher-sistema', nome: 'Como escolher um sistema', retrato: 'Duas pessoas da clínica avaliam a tela do computador', areas: null,
    titulo: 'Como escolher um sistema para a clínica?',
    busca: 'Como escolher um sistema para clínica: 10 perguntas | Silvea',
    descricao: 'Dez perguntas para fazer a qualquer fornecedor de sistema para clínica antes de assinar, e um jeito de testar em uma semana sem parar o atendimento.',
    curta: 'Escolha pelo que a sua profissão faz todo dia, e não pela lista de recursos. Teste com a agenda de verdade por pelo menos uma semana, com quem atende e com quem recebe. Antes de assinar, confirme por escrito como você leva os dados embora, quem consegue ler o prontuário e o que muda de preço quando a equipe cresce.',
    partes: [
      ['Dez perguntas para fazer antes de assinar', passos('Ele foi feito para a minha profissão ou eu vou desligar o que não uso?', 'Quantos toques para marcar, atender e receber?', 'Os meus dados entram? Quem confere o que ficou de fora?', 'Se eu sair, levo tudo? Em que formato, e em quanto tempo?', 'Quem consegue ler o prontuário, inclusive do lado de vocês?', 'A receita sai assinada com certificado ICP-Brasil?', 'O que o paciente precisa baixar?', 'O que a inteligência artificial faz sozinha, e o que espera por mim?', 'O que acontece se a internet cair, ou se vocês saírem do ar?', 'O que muda no preço quando entra mais uma pessoa?')],
      ['Como testar em uma semana', passos('Cadastre os pacientes de amanhã, e só eles.', 'Atenda um dia inteiro com o sistema aberto ao lado do que você já usa.', 'Peça para a recepção marcar, desmarcar e receber sem ajuda.', 'Emita uma receita ou um documento e confira o papel.', 'No fim da semana, pergunte à equipe o que ficou mais difícil. É a resposta que mais vale.')],
      ['Sinais de alerta', lista('A pessoa que vende não deixa testar antes.', 'Para levar os dados embora, é preciso pagar ou pedir.', 'Uma senha só para a recepção inteira.', 'Ninguém sabe dizer onde os dados ficam.')],
      ['Quem atende sozinho precisa de sistema?', p('Precisa menos do que uma clínica com recepção, e por isso o risco é pagar por telas que nunca vai abrir. Procure um que comece pequeno e cresça junto, sem trocar de sistema quando chegar a primeira pessoa da equipe.')],
    ],
    aqui: 'A Silvea foi pensada para responder bem a essas dez. Faça as mesmas perguntas a nós, e teste 14 dias com a sua clínica.',
    fontes: [],
  },
];
