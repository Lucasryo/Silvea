import { beforeAll, describe, expect, it } from 'vitest';
import { prontos } from '../receita/separa';
import { hora } from '../nucleo/tempo';
import * as quem from './contextos';
import { entende, foraDaqui, type ParaQuem, type Passo } from './entende';
import { simples } from './vazias';
import { arruma, distancia, plano, Riscada } from './frase';
import { quandoDito, type Dito } from './quando';

beforeAll(() => prontos());
/** O passo numa linha. `~` é palpite: a tela pede para conferir. `<` diz o pedido que virou tarefa da recepção. */
function resumo(p: Passo): string {
  const de = ([k, v]: [string, unknown]): string => {
    if (k === 'remedios') return (v as Passo['remedios'])!.map((x) => `rem=${x.nome}{${x.como}}`).join(' ');
    if (k === 'sobrou' || k === 'papel') return `${k}=${v as string}`;
    const x = v as Dito<unknown>;
    if (x.v === true) return k;
    if (k === 'era') return `era=${(x.v as { dia: string }).dia}`;
    const t = k === 'hora' || k === 'fim' ? hora(x.v as number).replace(/^0/, '') : k === 'turno' ? (x.v as { diz: string }).diz : k === 'para' ? (x.v as ParaQuem).nome : String(x.v);
    return `${k}=${t}${x.palpite ? '~' : ''}`;
  };
  return [p.faz + (p.vira ? `<${p.vira}` : ''), ...Object.entries(p).filter(([k]) => !['faz', 'vira', 'frase', 'perto'].includes(k)).map(de)].join(' ');
}
const le = (c: keyof typeof SIM, f: string): string => entende(f, quem[c]).passos.map(resumo).join('  ++  ');

/** Frases como se fala no balcão e no consultório, com dedo trocado, gíria e pressa. Hoje é segunda, 21/12/2026, 10:20. */
const SIM = {
  medica: [
    ['amoxicilina 250 mg/5 ml, 5 ml de 8 em 8 horas por 7 dias para o Miguel', 'receita quem=Miguel rem=Amoxicilina 250 mg/5 ml{5 ml de 8 em 8 horas por 7 dias}'],
    ['receita dipirona 500 mg 1 comprimido de 6 em 6 horas se dor para a Nair', 'receita quem=Nair rem=Dipirona 500 mg{1 comprimido de 6 em 6 horas se dor}'],
    ['receita de losartana 50 mg 1 comprimido por dia uso contínuo pra dona Rosa', 'receita quem=Rosa rem=Losartana 50 mg{1 comprimido por dia uso contínuo}'],
    ['prescreve ibuprofeno 400 mg de 8/8h por 5 dias pro Bruno', 'receita quem=Bruno rem=Ibuprofeno 400 mg{de 8 em 8 horas por 5 dias}'],
    ['dipirona 1g de 6 em 6 horas e omeprazol 20 mg 1 cp em jejum por 14 dias para Lívia Monteiro', 'receita quem=Lívia Monteiro rem=Dipirona 1g{de 6 em 6 horas} rem=Omeprazol 20 mg{1 comprimido em jejum por 14 dias}'],
    ['amoxicilina 500 de 8 em 8 por 7 dias para o Bruno', 'receita quem=Bruno rem=Amoxicilina 500{de 8 em 8 horas por 7 dias}'],
    ['receitar para a Nair azitromicina 500 mg 1 comprimido ao dia por 3 dias', 'receita quem=Nair rem=Azitromicina 500 mg{1 comprimido ao dia por 3 dias}'],
    ['renova a losartana da Rosa', 'receita quem=Rosa rem=Losartana{}'],
    ['repete a última receita da Nair', 'receita repete quem=Nair'],
    ['repete a receita dela', 'receita repete dela'],
    ['receita pra ela: loratadina 10 mg 1 comprimido à noite por 10 dias', 'receita dela rem=Loratadina 10 mg{1 comprimido à noite por 10 dias}'],
    ['recieta de dipirona 500 mg de seis em seis horas por tres dias para o caio', 'receita quem=Caio rem=Dipirona 500 mg{de 6 em 6 horas por 3 dias}'],
    ['vitamina d 1000 ui uma cápsula por dia por 60 dias para Helena Prado', 'receita quem=Helena Prado rem=Vitamina d 1000 ui{uma cápsula por dia por 60 dias}'],
    ['receita amoxicilina com clavulanato 875 mg de 12 em 12 horas por 10 dias para Ângela Moura', 'receita quem=Ângela Moura rem=Amoxicilina com clavulanato 875 mg{de 12 em 12 horas por 10 dias}'],
    ['paracetamol 500 mg se tiver febre para o Igor', 'receita quem=Igor rem=Paracetamol 500 mg{se tiver febre}'],
    ['quero receitar sertralina 50 mg uma vez por dia pra selma duarte', 'receita quem=Selma Duarte rem=Sertralina 50 mg{uma vez por dia}'],
    ['atestado de 2 dias para a Nair', 'atestado dias=2 quem=Nair'],
    ['atestado de dois dias pra nair', 'atestado dias=2 quem=Nair'],
    ['atestdo de 3 dias para o Bruno Lacerda', 'atestado dias=3 quem=Bruno Lacerda'],
    ['faz um atestado de uma semana pro seu Artur', 'atestado dias=7 quem=Artur'],
    ['atestado pra ela de 5 dias', 'atestado dias=5 dela'],
    ['3 dias de atestado para a Selma por causa de gripe', 'atestado dias=3 motivo=gripe quem=Selma'],
    ['atestado até sexta para o Caio', 'atestado dias=5 quem=Caio'],
    ['atestado de comparecimento para a Nair', 'atestado papel=comparecimento quem=Nair'],
    ['declaração de comparecimento da Joana Tavares', 'atestado papel=comparecimento quem=Joana Tavares'],
    ['a Nair precisa de um atestado de 2 dias', 'atestado dias=2 quem=Nair'],
    ['Nair, atestado de 2 dias', 'atestado dias=2 quem=Nair~'],
    ['para a Nair: atestado de 2 dias e retorno em 15 dias', 'atestado dias=2 quem=Nair  ++  volta tipo=t-retorno dia=2027-01-05 quem=Nair'],
    ['afasta o Pedro Vidal por 10 dias', 'atestado dias=10 quem=Pedro Vidal'],
    ['atestado de 2 dias, retorno em 15 dias e pedido de hemograma', 'atestado dias=2  ++  volta tipo=t-retorno dia=2027-01-05  ++  exame exames=hemograma'],
    ['atestado de 2 dias para a Nair, encaminha para o cardiologista e avisa a Bia que ela vai sair mais cedo', 'atestado dias=2 quem=Nair  ++  encaminha area=cardiologista quem=Nair  ++  recado para=Bia Moura texto=Ela vai sair mais cedo dela quem=Nair'],
    ['pede hemograma para a Nair', 'exame quem=Nair exames=hemograma'],
    ['pedido de hemograma, glicemia e TSH para o Rui Sampaio', 'exame quem=Rui Sampaio exames=hemograma, glicemia e TSH'],
    ['pedir raio x de tórax pra dona Teresa', 'exame quem=Teresa exames=raio x de tórax'],
    ['hemograma completo e urina tipo 1 para a Lívia', 'exame quem=Lívia exames=hemograma completo e urina tipo 1'],
    ['solicita ultrassom de abdome da Helena', 'exame quem=Helena exames=ultrassom de abdome'],
    ['pede para a Nair hemograma e colesterol', 'exame quem=Nair exames=hemograma e colesterol'],
    ['exame de vitamina D para ela', 'exame dela exames=vitamina D'],
    ['pedido de exame para a Nair', 'exame quem=Nair'],
    ['encaminha a Nair para o cardiologista', 'encaminha area=cardiologista quem=Nair'],
    ['encaminhar o Bruno Lacerda para fisioterapia por causa da dor no joelho', 'encaminha area=fisioterapia motivo=dor no joelho quem=Bruno Lacerda'],
    ['encaminhamento para dermatologista para a Lívia', 'encaminha area=dermatologista quem=Lívia'],
    ['encaminhamento da Selma ao endocrinologista', 'encaminha area=endocrinologista quem=Selma'],
    ['manda ela pro ortopedista', 'encaminha area=ortopedista dela'],
    ['retorno em 30 dias para a Nair', 'volta tipo=t-retorno dia=2027-01-20 quem=Nair'],
    ['retorno em 15 dias', 'volta tipo=t-retorno dia=2027-01-05'],
    ['marca a Nair sexta às 10', 'tarefa<marcar para=Recepção texto=Marca a Nair sexta às 10 (sexta, 25/12) quem=Nair'],
    ['desmarca a Selma de amanhã', 'tarefa<desmarcar para=Recepção texto=Desmarca a Selma de amanhã (terça, 22/12) quem=Selma'],
    ['fecha minha sexta à tarde', 'tarefa<bloquear para=Recepção texto=Fecha minha sexta à tarde (sexta, 25/12)'],
    ['avisa a Nair que o exame chegou', 'tarefa<mensagem para=Recepção texto=Avisa a Nair que o exame chegou quem=Nair'],
    ['estou 20 minutos atrasada', 'atraso minutos=20'],
    ['vou atrasar meia hora', 'atraso minutos=30'],
    ['avisa que tô 15 min atrasada', 'atraso minutos=15'],
    ['atraso de 40 minutos', 'atraso minutos=40'],
    ['me atrasei 10 min', 'atraso minutos=10'],
    ['chego em 20 min', 'atraso minutos=20'],
    ['lembra de ligar para o laboratório amanhã às 9h', 'tarefa texto=Ligar para o laboratório amanhã às 9h'],
    ['me lembra de ver o exame da Nair sexta', 'tarefa texto=Ver o exame da Nair sexta'],
    ['pede pra Bia ligar pra Nair e confirmar amanhã', 'tarefa para=Bia Moura texto=Ligar pra Nair e confirmar amanhã'],
    ['recado pra Paula: preparar a sala de procedimentos às 14h', 'recado para=Enf. Paula Reis texto=Preparar a sala de procedimentos às 14h'],
    ['avisa a recepção que o Bruno pode entrar', 'recado para=Recepção texto=O Bruno pode entrar'],
    ['manda um recado para o Nico que a nota da Rosa veio errada', 'recado para=Nico Tavares texto=A nota da Rosa veio errada'],
    ['fala pra equipe que a reunião é às 18h', 'recado para=Toda a equipe texto=A reunião é às 18h'],
    ['não esquece de pedir luva', 'tarefa texto=Pedir luva'],
    ['tarefa para Bia: ligar para a Selma hoje até as 15h', 'tarefa para=Bia Moura texto=Ligar para a Selma hoje até as 15h'],
    ['usei 2 ampolas de lidocaína', 'baixa quantidade=2 item=lidocaína'],
    ['baixa 3 seringas do estoque', 'baixa quantidade=3 item=seringas'],
    ['dá baixa em cinco pares de luva', 'baixa quantidade=5 item=luva'],
    ['abre a ficha da Nair', 'ficha quem=Nair'],
    ['abre o prontuário do Bruno Lacerda', 'ficha quem=Bruno Lacerda'],
    ['imprime minha agenda de amanhã', 'imprimir prof=p-marina dia=2026-12-22'],
    ['imprimir a agenda de hoje', 'imprimir dia=2026-12-21'],
    ['receitar para a nair azitromicina 500 mg por 3 dias', 'receita quem=Nair rem=Azitromicina 500 mg{por 3 dias}'],
    ['dipirona gotas 30 gotas de 6 em 6 horas se dor para a Nair', 'receita quem=Nair rem=Dipirona gotas{30 gotas de 6 em 6 horas se dor}'],
    ['receita dipirona e ibuprofeno para o Bruno', 'receita quem=Bruno rem=Dipirona{} rem=Ibuprofeno{}'],
    ['receita pra Nair: soro fisiológico 5 ml em cada narina 3x ao dia por 5 dias', 'receita quem=Nair rem=Soro fisiológico{5 ml em cada narina 3 vezes por dia por 5 dias}'],
    ['receita omeprazol 20mg em jejum por 30 dias pra selma, atestado de 1 dia e retorno em 1 mês', 'receita quem=Selma rem=Omeprazol 20mg{em jejum por 30 dias}  ++  atestado dias=1 quem=Selma  ++  volta tipo=t-retorno dia=2027-01-20 quem=Selma'],
    ['silvea, faz um atestado de 3 dias pra Lívia por favor', 'atestado dias=3 quem=Lívia'],
    ['por favor marca retorno da Nair em 15 dias', 'volta tipo=t-retorno dia=2027-01-05 quem=Nair'],
    ['preciso de um atestado de dois dias para a Nair', 'atestado dias=2 quem=Nair'],
    ['vou precisar de um pedido de hemograma pra Nair', 'exame quem=Nair exames=hemograma'],
    ['pede hemograma, vitamina b12 e ferritina pra ela e retorno em 20 dias', 'exame dela exames=hemograma, vitamina b12 e ferritina  ++  volta tipo=t-retorno dia=2027-01-10 dela'],
    ['esse paciente precisa de encaminhamento para o neurologista', 'encaminha area=neurologista dela'],
    ['encaminha ela pra nutrição, para avaliar a dieta', 'encaminha area=nutrição motivo=a dieta dela'],
    ['atestado 2 dias nair', 'atestado dias=2 quem=Nair~'],
    ['atestado nair 2 dias', 'atestado dias=2 quem=Nair~'],
    ['atestado 5 dias pro Pedro e pro Caio', 'atestado dias=5 quem=Pedro  ++  atestado dias=5 quem=Caio'],
    ['lembrete: comprar café amanhã', 'tarefa texto=Comprar café amanhã'],
    ['anota aí: ligar para o convênio na sexta às 10', 'tarefa texto=Ligar para o convênio na sexta às 10'],
    ['lembra a Bia de imprimir as fichas', 'tarefa para=Bia Moura texto=Imprimir as fichas'],
    ['manda pra Bia que a Nair saiu', 'recado para=Bia Moura texto=A Nair saiu'],
    ['diz pro Davi que eu vou almoçar às 13h', 'recado para=Dr. Davi Arantes texto=Eu vou almoçar às 13h'],
    ['avisa todo mundo que a internet caiu', 'recado para=Toda a equipe texto=A internet caiu'],
    ['avisa a Paula que estou 10 min atrasada', 'recado para=Enf. Paula Reis texto=Estou 10 min atrasada'],
    ['to atrasada 25 minutos', 'atraso minutos=25'],
    ['estou atrasada', 'atraso'],
    ['usei uma ampola de lidocaína na Nair', 'baixa quantidade=1 sobrou=na Nair item=lidocaína'],
    ['imprimir agenda da semana', 'imprimir'],
    ['ver o histórico da Rosa', 'ficha quem=Rosa'],
    ['a paciente quer atestado de 2 dias', 'atestado dias=2 dela'],
    ['atestado de um dia para a Maria da Conceição', 'atestado dias=1 quem=Maria da Conceição'],
    ['atestado para José de Souza Neto, 4 dias', 'atestado dias=4 quem=José de Souza Neto'],
    ['receita amoxicilina 500 mg 1 cápsula 3x ao dia por 10 dias maria eduarda', 'receita quem=Maria Eduarda~ rem=Amoxicilina 500 mg{1 cápsula 3 vezes por dia por 10 dias}'],
    ['marcar retorno da nair daqui a duas semanas', 'volta tipo=t-retorno dia=2027-01-04 quem=Nair~'],
    ['faz uma receita de amoxicilina para o Miguel, 5 ml de 8 em 8 horas por 7 dias', 'receita quem=Miguel rem=Amoxicilina{5 ml de 8 em 8 horas por 7 dias}'],
    ['dexametasona creme passar 2 vezes por dia por 7 dias para a Nair', 'receita quem=Nair rem=Dexametasona creme{passar 2 vezes por dia por 7 dias}'],
    ['atestado médico de 1 dia pra Nair', 'atestado dias=1 quem=Nair'],
    ['atestado hoje para a Nair', 'atestado dias=1 quem=Nair'],
    ['atestado de 15 dias para Bruno Lacerda por dor lombar', 'atestado dias=15 motivo=dor lombar quem=Bruno Lacerda'],
    ['prescreva prednisona 20 mg 2 comprimidos pela manhã por 5 dias para a dona Teresa', 'receita quem=Teresa rem=Prednisona 20 mg{2 comprimidos pela manhã por 5 dias}'],
    ['pedido de ressonância de joelho direito para o Igor', 'exame quem=Igor exames=ressonância de joelho direito'],
    ['ecocardiograma e holter pra Selma', 'exame quem=Selma exames=ecocardiograma e holter'],
    ['exames de rotina para a Nair', 'exame quem=Nair'],
    ['pede uns exames pra ela', 'exame dela'],
    ['solicitar mamografia bilateral da Helena Prado', 'exame quem=Helena Prado exames=mamografia bilateral'],
    ['encaminhar para o fisioterapeuta a Nair', 'encaminha area=fisioterapeuta quem=Nair'],
    ['encaminhamento pro cardio pra Nair', 'encaminha area=cardio quem=Nair'],
    ['retorno da Nair em três meses', 'volta tipo=t-retorno dia=2027-03-21 quem=Nair'],
    ['a Nair volta em 30 dias', 'volta tipo=t-retorno dia=2027-01-20 quem=Nair'],
    ['preciso remarcar o Bruno', 'tarefa<remarcar para=Recepção texto=Remarcar o Bruno quem=Bruno'],
    ['bloqueia minha agenda amanhã de manhã, vou a um congresso', 'tarefa<bloquear para=Recepção texto=Bloqueia minha agenda amanhã de manhã, vou a um congresso (terça, 22/12)'],
    ['avisa que vou me atrasar uns 15 minutos', 'atraso minutos=15'],
    ['estou 1 hora atrasada', 'atraso minutos=60'],
    ['estou presa no trânsito, 30 min de atraso', 'atraso minutos=30 sobrou=presa no trânsito'],
    ['lembrar de renovar o seguro dia 10', 'tarefa texto=Renovar o seguro dia 10'],
    ['pedir para o Nico conferir a nota da Selma', 'tarefa para=Nico Tavares texto=Conferir a nota da Selma'],
    ['recado pro financeiro: a Rosa pediu nota', 'recado para=Financeiro texto=A Rosa pediu nota'],
    ['recado para a Nair', 'recado quem=Nair'],
  ],
  recepcao: [
    ['marca a Nair sexta às 10', 'marcar dia=2026-12-25 hora=10:00 quem=Nair'],
    ['desmarca a Nair amanhã, ela pediu', 'desmarcar motivo=ela pediu dia=2026-12-22 quem=Nair'],
    ['desmarca a Nair amanhã, pediu para cancelar', 'desmarcar motivo=pediu para cancelar dia=2026-12-22 quem=Nair'],
    ['desmarca a Nair porque pediu para cancelar', 'desmarcar motivo=pediu para cancelar quem=Nair'],
    ['desmarca a Nair amanhã por motivo de viagem', 'desmarcar motivo=viagem dia=2026-12-22 quem=Nair'],
    ['cancela a consulta da Nair de amanhã, motivo: viagem', 'desmarcar motivo=viagem dia=2026-12-22 quem=Nair'],
    ['desmarca a Nair a pedido dela', 'desmarcar motivo=a pedido dela quem=Nair'],
    ['desmarca a Nair amanhã o carro quebrou', 'desmarcar dia=2026-12-22 quem=Nair motivo=Carro quebrou'],
    ['desmarca a Nair por hoje', 'desmarcar dia=2026-12-21 quem=Nair'],
    ['recado para a recepção: três pessoas esperando', 'recado para=Recepção texto=Três pessoas esperando'],
    ['marca a Nair com o Davi Souza amanhã às 10', 'marcar qual=Davi Souza dia=2026-12-22 hora=10:00 quem=Nair'],
    ['marca a nair com o davi souza amanhã às 10', 'marcar qual=davi souza dia=2026-12-22 hora=10:00 quem=Nair~'],
    ['marca a Nair com o Davi Arantes amanhã às 10', 'marcar prof=p-davi dia=2026-12-22 hora=10:00 quem=Nair'],
    ['marca a Nair amanhã às 10 com a Dra. Carla', 'marcar dia=2026-12-22 hora=10:00 qual=Carla quem=Nair'],
    ['marca a Nair amanhã às 10 com o Carlos', 'marcar dia=2026-12-22 hora=10:00 qual=Carlos quem=Nair'],
    ['marca com a Nair amanhã às 10', 'marcar dia=2026-12-22 hora=10:00 quem=Nair'],
    ['remarca a Nair para sexta às 10 com a Dra. Carla', 'remarcar dia=2026-12-25 hora=10:00 qual=Carla quem=Nair'],
    ['fecha a agenda da Carla sexta à tarde', 'bloquear qual=Carla dia=2026-12-25 turno=à tarde'],
    ['avisa o Davi Souza que a consulta mudou', 'mensagem quem=Davi Souza texto=A consulta mudou'],
    ['recado para o Davi Arantes: a Nair chegou', 'recado para=Dr. Davi Arantes texto=A Nair chegou'],
    ['tarefa para o Davi Luz: ligar para a Nair', 'tarefa qual=Davi Luz texto=Ligar para a Nair'],
    ['marcar nair amanhã às 10h com a dra marina', 'marcar prof=p-marina dia=2026-12-22 hora=10:00 quem=Nair~'],
    ['marca consulta para o Bruno Lacerda amanhã 14h30 com o Dr. Davi', 'marcar prof=p-davi tipo=t-consulta dia=2026-12-22 hora=14:30 quem=Bruno Lacerda'],
    ['agenda a Rosa pra quinta de manhã', 'marcar dia=2026-12-24 turno=de manhã quem=Rosa'],
    ['agendar retorno da Lívia semana que vem com a Marina', 'marcar prof=p-marina tipo=t-retorno dia=2026-12-28 ate=2027-01-01 quem=Lívia'],
    ['macar a selma na segnda as 3 da tarde', 'marcar dia=2026-12-28~ hora=15:00 quem=Selma~'],
    ['bota o Caio amanhã às 9 e meia', 'marcar dia=2026-12-22 hora=9:30 quem=Caio'],
    ['põe a Joana na terça às 14h', 'marcar dia=2026-12-22 hora=14:00 quem=Joana'],
    ['encaixa a Nair hoje às 11 com a Marina', 'marcar encaixe prof=p-marina dia=2026-12-21 hora=11:00 quem=Nair'],
    ['encaixar o seu Rui hoje à tarde', 'marcar encaixe dia=2026-12-21 turno=à tarde quem=Rui'],
    ['consulta para a Helena dia 28 às 15h', 'marcar tipo=t-consulta dia=2026-12-28 hora=15:00 quem=Helena'],
    ['consulta com o Davi para Pedro Vidal dia 5/1 às 8h', 'marcar prof=p-davi tipo=t-consulta dia=2027-01-05 hora=8:00 quem=Pedro Vidal'],
    ['marca a Nair às 10 e a Rosa às 11 amanhã', 'marcar hora=10:00 quem=Nair dia=2026-12-22  ++  marcar dia=2026-12-22 hora=11:00 quem=Rosa'],
    ['marca a Nair amanhã às 10 e a Rosa às 11', 'marcar dia=2026-12-22 hora=10:00 quem=Nair  ++  marcar hora=11:00 quem=Rosa dia=2026-12-22'],
    ['retorno em 15 dias para a Nair', 'marcar tipo=t-retorno dia=2027-01-05 quem=Nair'],
    ['volta em 30 dias a Nair', 'marcar tipo=t-retorno dia=2027-01-20 quem=Nair'],
    ['exame da Teresa amanhã às 8h com a Paula', 'marcar prof=p-paula tipo=t-exame dia=2026-12-22 hora=8:00 quem=Teresa'],
    ['marca a Ângela depois de amanhã ao meio-dia', 'marcar dia=2026-12-23 hora=12:00 quem=Ângela'],
    ['agenda o Igor para o dia 30 depois das 15h', 'marcar dia=2026-12-30 turno=depois das 15:00 quem=Igor'],
    ['marca um procedimento pro Otávio Senna semana que vem com o Davi', 'marcar prof=p-davi tipo=t-proc dia=2026-12-28 ate=2027-01-01 quem=Otávio Senna'],
    ['remarca a Nair para sexta às 10', 'remarcar dia=2026-12-25 hora=10:00 quem=Nair'],
    ['passa a Selma pra amanhã às 16h', 'remarcar dia=2026-12-22 hora=16:00 quem=Selma'],
    ['muda a consulta da Joana para quarta às 11', 'remarcar dia=2026-12-23 hora=11:00 quem=Joana'],
    ['troca o Pedro de horário', 'remarcar quem=Pedro'],
    ['adia a Rosa pra semana que vem', 'remarcar dia=2026-12-28 ate=2027-01-01 quem=Rosa'],
    ['passa a Nair de hoje para sexta', 'remarcar era=2026-12-21 dia=2026-12-25 quem=Nair'],
    ['desmarca a Nair', 'desmarcar quem=Nair'],
    ['cancela a consulta do Bruno de amanhã', 'desmarcar dia=2026-12-22 quem=Bruno'],
    ['desmarca o seu Artur porque ele viajou', 'desmarcar motivo=ele viajou quem=Artur'],
    ['desmarca o Artur de amanhã, ele não pode vir', 'desmarcar motivo=ele não pode vir dia=2026-12-22 quem=Artur'],
    ['põe a Selma com o Davi amanhã 10h30, retorno', 'marcar prof=p-davi tipo=t-retorno dia=2026-12-22 hora=10:30 quem=Selma'],
    ['tira a Selma da agenda de hoje', 'desmarcar dia=2026-12-21 quem=Selma'],
    ['cancela a Nair e marca a Rosa no lugar às 10h', 'desmarcar quem=Nair  ++  marcar hora=10:00 quem=Rosa sobrou=lugar'],
    ['bloqueia a agenda da Dra. Marina sexta à tarde', 'bloquear prof=p-marina dia=2026-12-25 turno=à tarde'],
    ['fecha a agenda do Davi amanhã das 14 às 16', 'bloquear prof=p-davi dia=2026-12-22 hora=14:00 fim=16:00'],
    ['fecha a clínica dia 24 o dia todo', 'bloquear dia=2026-12-24 turno=o dia todo todos'],
    ['bloquear das 12h às 14h amanhã para reunião', 'bloquear dia=2026-12-22 hora=12:00 fim=14:00 motivo=Reunião'],
    ['não marca ninguém sexta de manhã', 'bloquear dia=2026-12-25 turno=de manhã'],
    ['recebe 200 no pix da Nair', 'receber forma=pix valor=20000 quem=Nair'],
    ['receber duzentos e cinquenta reais da Rosa no dinheiro', 'receber forma=dinheiro valor=25000 quem=Rosa'],
    ['recebi 150 da dona Selma no débito', 'receber forma=debito valor=15000 quem=Selma'],
    ['a Nair pagou 300 no crédito em 3x', 'receber forma=credito vezes=3 valor=30000 quem=Nair'],
    ['cobra a consulta do Bruno', 'receber quem=Bruno'],
    ['cobrar 350 da Joana', 'receber valor=35000 quem=Joana'],
    ['recebe R$ 1.200,50 do Pedro Vidal em 3 vezes no cartão de crédito', 'receber forma=credito vezes=3 valor=120050 quem=Pedro Vidal'],
    ['manda confirmação para a Selma', 'mensagem quem=Selma motivo=confirmacao'],
    ['confirma com a Nair a consulta de amanhã', 'mensagem quem=Nair motivo=confirmacao'],
    ['manda mensagem para a Joana avisando que a doutora vai atrasar', 'mensagem quem=Joana texto=A doutora vai atrasar'],
    ['avisa o Bruno que a consulta mudou de sala', 'mensagem quem=Bruno texto=A consulta mudou de sala'],
    ['lembra a Rosa da consulta de amanhã', 'mensagem quem=Rosa motivo=confirmacao'],
    ['avisa a Marina que a Nair chegou', 'recado para=Dra. Marina Falcão texto=A Nair chegou'],
    ['mensagem pra Nair: trazer os exames antigos', 'mensagem quem=Nair texto=Trazer os exames antigos'],
    ['marca pra dona Nair Coelho dia 25/01 as 9h', 'marcar dia=2027-01-25 hora=9:00 quem=Nair Coelho'],
    ['agenda ai a selma pra sexta que vem 15h', 'marcar dia=2026-12-25~ hora=15:00 quem=Selma~'],
    ['marcar Bruno Lacerda na sexta da semana que vem às 8h com o Davi', 'marcar prof=p-davi dia=2027-01-01 hora=8:00 quem=Bruno Lacerda'],
    ['coloca a Dalva quarta 10:30 retorno', 'marcar tipo=t-retorno dia=2026-12-23 hora=10:30 quem=Dalva'],
    ['marca o Marcal Souza amanhã às 11', 'marcar dia=2026-12-22 hora=11:00 quem=Marcal Souza'],
    ['marca marcal amanha 11h', 'marcar dia=2026-12-22 hora=11:00 quem=Marcal~'],
    ['horário para a Rosa quinta depois das 14', 'marcar dia=2026-12-24 turno=depois das 14:00 quem=Rosa'],
    ['marca a primeira consulta da Odete Ramos segunda às 8', 'marcar tipo=t-consulta dia=2026-12-28~ hora=8:00 quem=Odete Ramos'],
    ['agenda amanhã 10h Nair', 'marcar dia=2026-12-22 hora=10:00 quem=Nair'],
    ['nair amanhã às 10', 'marcar dia=2026-12-22 hora=10:00 quem=Nair~'],
    ['marca a Nair com a Marina e o Bruno com o Davi amanhã', 'marcar prof=p-marina dia=2026-12-22 quem=Nair sobrou=Bruno com o Davi'],
    ['remarca a Teresa pro dia 7 de janeiro às 14h com a Paula', 'remarcar prof=p-paula dia=2027-01-07 hora=14:00 quem=Teresa'],
    ['antecipa o Igor para hoje às 15h', 'remarcar dia=2026-12-21 hora=15:00 quem=Igor'],
    ['fecha quinta e sexta', 'bloquear dia=2026-12-24 ate=2026-12-25'],
    ['fecha a agenda de segunda a quarta da semana que vem', 'bloquear dia=2026-12-28 ate=2026-12-30'],
    ['fecha de 24 a 26/12 recesso', 'bloquear dia=2026-12-24 ate=2026-12-26 todos motivo=Recesso'],
    ['bloqueia amanhã das 8 às 10 para manutenção', 'bloquear dia=2026-12-22 hora=8:00 fim=10:00 motivo=Manutenção'],
    ['folga do Davi na sexta', 'bloquear prof=p-davi dia=2026-12-25'],
    ['recebe da Nair 200 em dinheiro e 100 no cartão', 'receber forma=dinheiro valor=20000 quem=Nair sobrou=100 no cartão'],
    ['Bruno pagou 180 no dinheiro', 'receber forma=dinheiro valor=18000 quem=Bruno~'],
    ['cobra a Nair no pix', 'pix quem=Nair'],
    ['gera o pix da consulta da Nair', 'pix quem=Nair'],
    ['emite um pix de 200 para a Nair', 'pix valor=20000 quem=Nair'],
    ['pix para a Nair', 'pix quem=Nair'],
    ['cobra 150 da Rosa no pix', 'pix valor=15000 quem=Rosa'],
    ['gera o qr code do pix para a Nair', 'pix quem=Nair'],
    ['faz uma cobrança no pix da Nair', 'pix quem=Nair'],
    ['gera o pix da consulta dela', 'pix dela'],
    ['gera o Pix de 180 reais da Nair', 'pix valor=18000 quem=Nair'],
    ['faz um pix de 90,50 do Bruno', 'pix valor=9050 quem=Bruno'],
    ['gera o pix da Nair', 'pix quem=Nair'],
    ['pix de 200 da Nair', 'receber forma=pix valor=20000 quem=Nair'],
    ['manda um zap pra Rosa confirmando amanhã', 'mensagem quem=Rosa motivo=confirmacao'],
    ['manda whatsapp para o Caio que o exame está pronto', 'mensagem quem=Caio texto=O exame está pronto'],
    ['marca a Nair', 'marcar quem=Nair'],
    ['imprime os horários de amanhã da Dra. Marina', 'imprimir prof=p-marina dia=2026-12-22'],
    ['baixa no pagamento da Nair', 'receber quem=Nair'],
    ['marca a Lívia pra depois de amanhã 9h com o doutor Davi', 'marcar prof=p-davi dia=2026-12-23 hora=9:00 quem=Lívia'],
    ['agendar consulta com a Dra. Marina para Nair Coelho às 10:00 do dia 28/12', 'marcar prof=p-marina tipo=t-consulta dia=2026-12-28 hora=10:00 quem=Nair Coelho'],
    ['marca o Rui no primeiro horário de amanhã', 'marcar dia=2026-12-22 quem=Rui sobrou=primeiro horário'],
    ['marca dois horários para a Nair amanhã', 'marcar dia=2026-12-22 quem=Nair sobrou=2 horários para'],
    ['quero marcar um retorno para o Caio Bastos na quarta à tarde', 'marcar tipo=t-retorno dia=2026-12-23 turno=à tarde quem=Caio Bastos'],
    ['nova consulta para Nair amanhã 10h', 'marcar tipo=t-consulta dia=2026-12-22 hora=10:00 quem=Nair'],
    ['encaixe para a Nair às 11h30 hoje', 'marcar encaixe dia=2026-12-21 hora=11:30 quem=Nair'],
    ['encaixar Nair hoje', 'marcar encaixe dia=2026-12-21 quem=Nair'],
    ['pode marcar a Nair amanhã às 10?', 'marcar dia=2026-12-22 hora=10:00 quem=Nair'],
    ['pode passar a Nair para as 15h?', 'remarcar hora=15:00 quem=Nair'],
    ['a Rosa quer remarcar para sexta', 'remarcar dia=2026-12-25 quem=Rosa'],
    ['desmarcar Nair Coelho amanhã 10h', 'desmarcar dia=2026-12-22 hora=10:00 quem=Nair Coelho'],
    ['fechar a agenda da Marina de 24/12 a 2/1 férias', 'bloquear prof=p-marina dia=2026-12-24 ate=2027-01-02 motivo=Férias'],
    ['bloqueia sexta a partir das 15h', 'bloquear dia=2026-12-25 turno=depois das 15:00'],
    ['recebe 150 da Nair, dinheiro', 'receber forma=dinheiro valor=15000 quem=Nair'],
    ['recebimento de 200 da Nair no débito', 'receber forma=debito valor=20000 quem=Nair'],
    ['Nair pagou no pix', 'receber forma=pix quem=Nair~'],
    ['lança pagamento de 80 reais da Rosa em dinheiro', 'receber forma=dinheiro valor=8000 quem=Rosa'],
    ['avisa a Selma que o Dr. Davi está atrasado 20 minutos', 'mensagem quem=Selma texto=O Dr. Davi está atrasado 20 minutos'],
    ['manda uma mensagem de aniversário para a Nair', 'mensagem quem=Nair sobrou=aniversário'],
    ['avisar o Davi que o paciente dele chegou', 'recado para=Dr. Davi Arantes texto=O paciente dele chegou'],
    ['abrir ficha da Nair', 'ficha quem=Nair'],
  ],
  financeiro: [
    ['paguei 350 de luz', 'despesa valor=35000 texto=Luz'],
    ['lança despesa de 90 reais com material', 'despesa valor=9000 texto=Material'],
    ['conta de luz 320 vence dia 10', 'despesa dia=2027-01-10 valor=32000 texto=Conta de luz'],
    ['despesa aluguel 4.500 dia 5', 'despesa dia=2027-01-05 valor=450000 texto=Aluguel'],
    ['pagar 1200 de salário da Bia dia 5', 'despesa dia=2027-01-05 valor=120000 texto=Salário da Bia'],
    ['gastei 80 em café', 'despesa valor=8000 texto=Em café'],
    ['comprei luvas por 145,90 no pix', 'despesa forma=pix valor=14590 texto=Luvas'],
    ['lançar boleto de 230 da internet vence sexta', 'despesa dia=2026-12-25 valor=23000 texto=Internet'],
    ['recebe 200 da Nair no pix', 'receber forma=pix valor=20000 quem=Nair'],
    ['marca a Nair sexta às 10', 'tarefa<marcar para=Recepção texto=Marca a Nair sexta às 10 (sexta, 25/12) quem=Nair'],
    ['lança a conta de internet de 129,90 pro dia 15', 'despesa dia=2027-01-15 valor=12990 texto=Conta de internet'],
    ['paguei o aluguel 3200 hoje no pix', 'despesa forma=pix dia=2026-12-21 valor=320000 texto=Aluguel'],
    ['despesa de duzentos e trinta e cinco reais com limpeza', 'despesa valor=23500 texto=Limpeza'],
    ['salário do Nico 2.800 dia 5', 'despesa dia=2027-01-05 valor=280000 texto=Salário do Nico'],
    ['paguei a luz ontem 280 reais', 'despesa dia=2026-12-20 valor=28000 texto=Luz'],
    ['gastei 45 reais com motoboy', 'despesa valor=4500 texto=Motoboy'],
    ['compra de material 560 no boleto em 2x', 'despesa forma=boleto vezes=2 valor=56000 texto=Compra de material'],
    ['pagamento do aluguel 3500 dia 10', 'despesa dia=2027-01-10 valor=350000 texto=Aluguel'],
    ['boleto da luz 280,45 vence dia 8/1', 'despesa dia=2027-01-08 valor=28045 texto=Luz'],
    ['paguei a Bia 200 reais de diária', 'despesa valor=20000 texto=Bia de diária'],
  ],
  psicologa: [
    ['marca a Clara quinta às 15h', 'marcar dia=2026-12-24 hora=15:00 quem=Clara'],
    ['encaminha a Clara para o psiquiatra', 'encaminha area=psiquiatra quem=Clara'],
    ['declaração de comparecimento para o Davi Luz', 'atestado papel=comparecimento quem=Davi Luz'],
    ['fecha minha sexta à tarde', 'bloquear prof=p-inara dia=2026-12-25 turno=à tarde'],
    ['sessão da Clara quarta às 10', 'marcar tipo=t-sessao dia=2026-12-23 hora=10:00 quem=Clara'],
    ['recebe 180 da Clara no pix', 'receber forma=pix valor=18000 quem=Clara'],
    ['lembra de pagar o aluguel dia 5', 'tarefa texto=Pagar o aluguel dia 5'],
    ['avisa a Bia que cheguei', 'mensagem quem=Bia texto=Cheguei'],
    ['marca sessão com a Clara toda quarta às 10', 'marcar tipo=t-sessao dia=2026-12-23 hora=10:00 quem=Clara'],
    ['atestado de 1 dia para a Clara', 'atestado dias=1 quem=Clara'],
    ['encaminhamento para neuropsicologia para o João Pedro', 'encaminha area=neuropsicologia quem=João Pedro'],
  ],
  nutri: [
    ['retorno do Tomás em 30 dias', 'marcar tipo=t-retorno dia=2027-01-20 quem=Tomás'],
    ['primeira consulta para Lúcia Bastos terça às 9h', 'marcar tipo=t-primeira dia=2026-12-22 hora=9:00 quem=Lúcia Bastos'],
    ['pede vitamina D e ferritina para o Tomás', 'exame quem=Tomás exames=vitamina D e ferritina'],
    ['marca o Tomás terça as 9 e a Lúcia às 10', 'marcar dia=2026-12-22 hora=9:00 quem=Tomás  ++  marcar hora=10:00 quem=Lúcia dia=2026-12-22'],
  ],
  veterinaria: [
    ['vacina do Thor amanhã às 10', 'marcar tipo=t-vacina dia=2026-12-22 hora=10:00 quem=Thor'],
    ['receita para o Thor: cefalexina 250 mg de 12 em 12 horas por 10 dias', 'receita quem=Thor rem=Cefalexina 250 mg{de 12 em 12 horas por 10 dias}'],
    ['banho e tosa da Mel sexta 14h', 'marcar tipo=t-banho dia=2026-12-25 hora=14:00 quem=Mel'],
    ['pede ultrassom para a Mel', 'exame quem=Mel exames=ultrassom'],
    ['avisa o Luan que o Thor pode ir embora', 'recado para=Luan Prates texto=O Thor pode ir embora'],
    ['amoxicilina 50 mg/ml 2 ml de 12 em 12 horas por 7 dias para a Mel', 'receita quem=Mel rem=Amoxicilina 50 mg/ml{2 ml de 12 em 12 horas por 7 dias}'],
    ['hemograma do Thor', 'exame quem=Thor exames=hemograma'],
    ['encaminha o Thor para o cardiologista', 'encaminha area=cardiologista quem=Thor'],
  ],
  estetica: [
    ['limpeza de pele da Carla amanhã às 16h', 'marcar tipo=t-limpeza dia=2026-12-22 hora=16:00 quem=Carla'],
    ['avaliação para a Renata Sá dia 23 às 11h', 'marcar tipo=t-aval dia=2026-12-23 hora=11:00 quem=Renata Sá'],
    ['usei 1 frasco de ácido hialurônico', 'baixa quantidade=1 item=ácido hialurônico'],
    ['marca a Carla pra toxina botulínica dia 4 às 15h', 'marcar tipo=t-botox dia=2027-01-04 hora=15:00 quem=Carla'],
  ],
  dentista: [
    ['canal do Raul Pimenta quarta às 9h', 'marcar tipo=t-canal dia=2026-12-23 hora=9:00 quem=Raul Pimenta'],
    ['amoxicilina 500 mg de 8 em 8 horas por 7 dias para o Raul', 'receita quem=Raul rem=Amoxicilina 500 mg{de 8 em 8 horas por 7 dias}'],
    ['panorâmica para o Raul', 'exame quem=Raul exames=panorâmica'],
    ['raio x periapical do Raul', 'exame quem=Raul exames=raio x periapical'],
    ['atestado de comparecimento pro Raul e retorno em 7 dias', 'atestado papel=comparecimento quem=Raul  ++  marcar dia=2026-12-28 quem=Raul'],
    ['tarefa: pedir resina na segunda', 'tarefa texto=Pedir resina na segunda'],
  ],
  dona: [
    ['marca a Nair às 10h amanhã, recebe 200 no pix e avisa o Davi', 'marcar dia=2026-12-22 hora=10:00 quem=Nair  ++  receber forma=pix valor=20000 quem=Nair  ++  recado para=Dr. Davi Arantes'],
    ['atestado de 1 dia pra ela e marca retorno em 10 dias', 'atestado dias=1 dela  ++  marcar tipo=t-retorno dia=2026-12-31 dela'],
    ['amanhã às 10 marca a Nair', 'marcar dia=2026-12-22 hora=10:00 quem=Nair'],
    ['para a Nair: receita de dipirona 500 mg 1 comprimido de 6 em 6 horas por 3 dias, atestado de 2 dias, retorno em 10 dias e recebe 300 no pix', 'receita rem=Dipirona 500 mg{1 comprimido de 6 em 6 horas por 3 dias} quem=Nair  ++  atestado dias=2 quem=Nair  ++  marcar tipo=t-retorno dia=2026-12-31 quem=Nair  ++  receber forma=pix valor=30000 quem=Nair'],
  ],
} satisfies Partial<Record<keyof typeof quem, [string, string][]>>;
/** O que não é pedido, ou não é desta pessoa: melhor nenhum passo do que um passo errado. */
const NAO: Partial<Record<keyof typeof quem, string[]>> = {
  medica: [
    'Nair Coelho',
    'nair',
    'receita',
    'quanto entrou hoje?',
    'quem falta confirmar amanhã?',
    'tem horário com a Marina sexta?',
    'dá para encaixar alguém hoje?',
    'a Nair pediu atestado ontem',
    'não marca a Nair sexta',
    'a Nair faltou ontem',
    'já fiz a receita da Nair',
    'glicemia 110 mg/dl',
    'pressão 12 por 8',
    'dor no joelho há 3 dias',
    'dipirona',
    'estoque baixo',
    'agenda de amanhã',
    'a Nair está atrasada 20 minutos',
    'o paciente tomou dipirona 500 mg de 6 em 6 horas por 3 dias',
    'como faço um atestado?',
    'onde fica o estoque',
    'bom dia',
    'obrigada',
    'para a Nair',
    '2 dias',
    'remédio pra dor para a Nair',
    'quero ver a Nair de novo em 15 dias',
    'dor de cabeça e febre',
    'paciente refere dor abdominal há 2 dias',
    'hipertensa em uso de losartana 50 mg de 12 em 12 horas',
    'em uso de losartana 50 mg 1 comprimido por dia',
    'suspender losartana',
    'mantém dipirona 500 mg de 6 em 6 horas',
  ],
  recepcao: [
    'atestado de 2 dias para a Nair',
    'receita de dipirona 500 mg de 6 em 6 horas para a Nair',
    'fechar o dia',
    'fecha o caixa',
    'cancela a receita da Nair',
    'nota fiscal da Nair',
    'imprimir a ficha da Nair',
    '11 98888-7777',
    'Marçal Souza',
    'telefone da Rosa',
    'recebeu alta ontem',
    'consulta',
    'marcar',
    'configurações',
    'muda o telefone da Nair para 11 98888-7777',
    'me vê um horário para o Rui amanhã de manhã',
    'empurra a Selma meia hora',
    'cancela tudo',
    'a Marina não atende sexta à tarde',
    'receber o Bruno',
    'recebe a Nair',
    'avisa os pacientes da tarde que a doutora vai atrasar',
    'confirmar a Nair',
    'agenda da Marina amanhã',
    'agenda cheia',
    'a doutora está 20 min atrasada',
    'a Nair cancelou',
    'bloqueia a sala 2 amanhã',
    'Nair 1968',
    'rosa amaral',
    'passa',
    'troca a senha',
    'fecha a porta',
    'semana que vem',
    'confirmados de amanhã',
  ],
  financeiro: [
    'comprei 10 luvas',
    'muda o preço da consulta para 300',
    'pagar conta de água amanhã',
    'dívida da Nair',
    'quanto gastei em dezembro',
    'lança 200 reais de gasolina',
    'entrada de 500 reais',
  ],
  psicologa: [
    'receita sertralina 50 mg para a Clara',
    'sertralina 50 mg 1 comprimido por dia para a Clara',
    'pede hemograma para a Clara',
    'respiração 5 minutos por dia para a Clara',
    'recado para a recepção: cheguei',
  ],
  nutri: [
    'receita de dipirona para o Tomás',
  ],
  estetica: [
    'receita de dipirona 500 mg para a Carla',
    'botox na Carla',
  ],
};

for (const [c, casos] of Object.entries(SIM)) describe(`entende: ${c}`, () => it.each(casos as [string, string][])('%s', (f, r) => expect(le(c as keyof typeof SIM, f)).toBe(r)));
for (const [c, casos] of Object.entries(NAO)) describe(`não vira ação: ${c}`, () => it.each(casos)('%s', (f) => expect(entende(f, quem[c as keyof typeof quem]).passos).toEqual([])));

/** As frases de quem digita com pressa, do balcão e do consultório. */
const PRESSA: [keyof typeof quem, string, string][] = [
  ['recepcao', 'desmarca a joana e avisa ela', 'desmarcar quem=Joana~  ++  mensagem quem=Joana~ texto=Seu horário foi desmarcado. Se quiser outro, responda aqui.~'],
  ['recepcao', 'anota ai ligar pro laboratorio amanha cedo', 'tarefa texto=Ligar pro laboratorio amanha cedo'],
  ['recepcao', 'anota comprar luva', 'tarefa texto=Comprar luva'],
  ['recepcao', 'avisa a marina q a nair chegou', 'recado para=Dra. Marina Falcão texto=A nair chegou'],
  ['recepcao', 'a teresa ligou e nao vem mais', 'desmarcar quem=Teresa~'],
  ['recepcao', 'a nair ligou aqui e disse que nao vem amanha', 'desmarcar dia=2026-12-22 quem=Nair~'],
  ['recepcao', 'o caio nao pode vir hoje porque ta doente', 'desmarcar motivo=ta doente dia=2026-12-21 quem=Caio~'],
  ['recepcao', 'desmarca a nair de sexta e guarda a vaga pra rosa', 'desmarcar dia=2026-12-25 quem=Nair~ sobrou=guarda a vaga pra rosa'],
  ['recepcao', 'marca o caio sexta 10h no mesmo horario da nair', 'marcar dia=2026-12-25 hora=10:00 quem=Caio~ sobrou=no mesmo horario da nair'],
  ['recepcao', 'marca a nair sexta 10h e leva os exames', 'marcar dia=2026-12-25 hora=10:00 quem=Nair~ sobrou=leva os exames'],
  ['recepcao', 'da baixa em 2 seringas para a nair', 'baixa quantidade=2 item=seringas sobrou=nair'],
  ['medica', 'atestado d 3 dias pro caio a partir de ontem', 'atestado sobrou=a partir de ontem dias=3 quem=Caio'],
  ['medica', 'atestado de 2 dias pra nair e pinta a parede', 'atestado dias=2 quem=Nair sobrou=pinta a parede'],
  ['medica', 'pede hemograma pra nair amanha em jejum', 'exame quem=Nair exames=hemograma sobrou=amanha em jejum'],
  ['medica', 'encaminha o bruno pro cardio urgente', 'encaminha area=cardio quem=Bruno~ sobrou=urgente'],
];
it.each(PRESSA)('com pressa, %s: %s', (c, f, r) => expect(le(c, f)).toBe(r));
it('dois nomes são duas pessoas, e o dinheiro não se repete', () => {
  const nomes = (f: string): (string | undefined)[] => entende(f, quem.recepcao).passos.map((p) => p.quem?.v);
  expect(nomes('marca nair e caio segunda 9h')).toEqual(['Nair', 'Caio']);
  expect(nomes('marca nair souza e silva segunda 9h')).toEqual(['Nair Souza e Silva']);
  const [p, outro] = entende('recebi 200 da nair e caio no pix', quem.recepcao).passos;
  expect([p?.quem?.v, p?.valor?.v, p?.sobrou, outro]).toEqual(['Nair', 20000, 'e Caio', undefined]);
});
it('mesmo horário é dito no passo, para a hora não mudar', () => {
  expect(entende('passa a selma pra semana que vem mesmo horario', quem.recepcao).passos[0]).toMatchObject({ faz: 'remarcar', quem: { v: 'Selma' }, dia: { v: '2026-12-28' }, mesma: { v: true } });
});
it('cancela tudo de um dia fecha o dia, e sem dizer o dia não é pedido', () => {
  expect(entende('cancela tudo de amanha q vou viajar', quem.dona).passos[0]).toMatchObject({ faz: 'bloquear', dia: { v: '2026-12-22' }, tudo: { v: true }, motivo: { v: 'Viajar' } });
  expect(entende('cancela tudo', quem.dona).passos).toEqual([]);
});
it.each(['se a nair nao vier me avisa', 'ninguem vem amanha', 'quem nao vem mais?', 'ja anotei ai'])('conversa não vira ação: %s', (f) => expect(entende(f, quem.recepcao).passos).toEqual([]));

describe('o que se escreve sai como foi dito', () => {
  const de = (t: string, c = quem.dona): unknown => { const [p] = entende(t, c).passos; return p?.texto?.v ?? p?.remedios?.map((x) => [x.nome, x.como, p.quem?.v]); };
  it.each([['lança despesa de três pinças 45 reais', 'Três pinças'], ['despesa Três Irmãos Materiais 200 reais', 'Três Irmãos Materiais'], ['despesa de vinte e cinco luvas 45 reais', 'Vinte e cinco luvas'], ['despesa de 3 pinças 45 reais', '3 pinças'], ['paga cento e vinte reais de luz', 'Luz']])('%s', (t, v) => expect(de(t)).toBe(v));
  it.each([
    ['receita de apoquel pro Thor', [['Apoquel', '', 'Thor']]], ['receita dipirona gotas pro Thor 3 vezes ao dia', [['Dipirona gotas', '3 vezes ao dia', 'Thor']]],
    ['receita de cefalexina 500 mg 12 em 12 horas pro Thor', [['Cefalexina 500 mg', '12 em 12 horas', 'Thor']]], ['receita apoquel pro Thor 1x ao dia', [['Apoquel', '1 vez por dia', 'Thor']]],
  ])('%s', (t, v) => expect(de(t, quem.veterinaria)).toEqual(v));
});
describe('peças', () => {
  it('arruma número por extenso e dedo trocado, sem mexer em nome', () => {
    expect(arruma('duzentos e cinquenta reais')).toBe('250 reais');
    expect(arruma('mil e duzentos')).toBe('1200');
    expect(arruma('de seis em seis horas por sete dias')).toBe('de 6 em 6 horas por 7 dias');
    expect(arruma('vinte e cinco, trinta')).toBe('25, 30');
    expect(arruma('macar amnhã')).toBe('marcar amanhã');
    expect(arruma('para dona Marcal')).toBe('para dona Marcal');
    expect(arruma('a Rosa pediu')).toBe('a Rosa pediu');
  });
  it('o texto liso nunca muda de tamanho', () => {
    for (const t of ['Ação é às 10', 'ŒÆ ß İ', 'e\u0301 decomposto', '\u{1F600} oi']) expect(plano(t.normalize('NFC')).length).toBe(t.normalize('NFC').length);
  });
  it('distância conta troca de vizinhas como uma', () => {
    expect(distancia('atestado', 'atetsado')).toBe(1);
    expect(distancia('marcar', 'remarcar')).toBe(2);
  });
  it.each([
    ['dia 31', '2026-12-31'], ['dia 10', '2027-01-10'], ['31/01', '2027-01-31'], ['30 de fevereiro', undefined], ['primeiro de janeiro', '2027-01-01'], ['sexta', '2026-12-25'], ['sexta da semana que vem', '2027-01-01'], ['daqui a 2 semanas', '2027-01-04'], ['mês que vem', '2027-01-01'], ['dia 5 do mês que vem', '2027-01-05'],
  ])('dia: %s', (f, d) => expect(quandoDito(new Riscada(f), '2026-12-21', 620).dia?.v).toBe(d));
  it.each([
    ['às 10', 600], ['às 3', 900], ['às 3 da tarde', 900], ['10h30', 630], ['às 9 e meia', 570], ['meio-dia', 720], ['às 7', 420], ['às 8 da noite', 1200], ['daqui a 30 min', 650], ['às 25', undefined],
  ])('hora: %s', (f, m) => expect(quandoDito(new Riscada(f), '2026-12-21', 620).hora?.v).toBe(m));
  it('intervalo que passa do meio-dia', () => {
    const t = quandoDito(new Riscada('das 11 às 1'), '2026-12-21', 620);
    expect([t.hora?.v, t.fim?.v]).toEqual([660, 780]);
  });
  it('só verbo e nome fica com a lista de nomes da busca', () => {
    expect(simples(entende('marcar Nair', quem.recepcao).passos)).toBe(true);
    expect(simples(entende('marcar Nair amanhã às 10', quem.recepcao).passos)).toBe(false);
    expect(simples(entende('atestado para a Nair', quem.medica).passos)).toBe(false);
  });
  it('serviço não vira nome de gente', () => {
    const c = { ...quem.recepcao, tipos: [{ id: 't1', nome: 'Avaliação' }, { id: 't2', nome: 'Cuidado da pele' }] };
    const [a] = entende('marca limpeza de pele sexta que vem 10h', c).passos;
    expect(a?.quem).toBeUndefined();
    expect(a?.tipo).toEqual({ v: 't2', trecho: 'limpeza de pele', palpite: true });
    const [b] = entende('marca banho do Thor amanhã às 10', c).passos;
    expect([b?.quem?.v, b?.tipo, b?.sobrou]).toEqual(['Thor', undefined, 'banho']);
    const [d] = entende('marca a Nair amanhã às 10', c).passos;
    expect([d?.quem?.v, d?.sobrou]).toEqual(['Nair', undefined]);
  });
  it('dois com o mesmo nome na equipe: a tela pergunta qual, e o sobrenome resolve', () => {
    const c = { ...quem.recepcao, profissionais: [...quem.recepcao.profissionais, { id: 'p-davi2', nome: 'Dr. Davi Souza' }] };
    const le = (t: string): (string | undefined)[] => { const [p] = entende(t, c).passos; return [p?.prof?.v, p?.qual?.v]; };
    expect(le('marca a Nair com o Davi amanhã às 10')).toEqual([undefined, 'Davi']);
    expect(le('marca a Nair com o Davi Souza amanhã às 10')).toEqual(['p-davi2', undefined]);
    expect(le('marca a Nair com o Dr. Davi Arantes amanhã às 10')).toEqual(['p-davi', undefined]);
  });
  it('pedido que não é desta pessoa é reconhecido, para a tela dizer', () => {
    const c = { ...quem.recepcao, receita: false, exame: false };
    expect(foraDaqui('receita de sertralina para a Nair', c)).toBe('receita');
    expect(foraDaqui('marca a Nair amanhã às 10', c)).toBeNull();
    expect(foraDaqui('bom dia para você', c)).toBeNull();
  });
  it('frase enorme ou vazia não trava', () => {
    expect(entende('', quem.dona).passos).toEqual([]);
    const t = performance.now();
    entende('marca a Nair e '.repeat(200), quem.dona);
    entende('a '.repeat(3000), quem.dona);
    entende('dipirona 500 mg e '.repeat(100), quem.dona);
    expect(performance.now() - t).toBeLessThan(1500);
  });
});

describe('de onde e para onde', () => {
  it.each([
    ['passa a Selma de hoje para segunda às 11:15', '2026-12-21', null, '2026-12-28', 675],
    ['remarca a Selma de hoje às 14 para segunda às 11:15', '2026-12-21', 840, '2026-12-28', 675],
    ['muda a Selma de quarta às 9h para quinta às 10', '2026-12-23', 540, '2026-12-24', 600],
    ['troca o horário da Selma de hoje para amanhã', '2026-12-21', null, '2026-12-22', undefined],
  ])('%s', (f, era, h, dia, hora) => {
    const p = entende(f, quem.dona).passos[0];
    expect({ faz: p?.faz, quem: p?.quem?.v, era: p?.era?.v, dia: p?.dia?.v, hora: p?.hora?.v, sobrou: p?.sobrou }).toEqual({ faz: 'remarcar', quem: 'Selma', era: { dia: era, hora: h }, dia, hora, sobrou: undefined });
  });
});
