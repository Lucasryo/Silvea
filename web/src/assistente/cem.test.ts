import { beforeAll, describe, expect, it, vi } from 'vitest';
import * as papeis from '../faz/contextos';
import type { Contexto } from '../faz/entende';
import { diaCurto, hora, somaDias } from '../nucleo/tempo';
import type { Permissao } from '../nucleo/tipos';
import { prontos } from '../receita/separa';

/**
 * Cem frases de um dia de clínica, com o que cada uma quer dizer. O Assistente pode acertar ou dizer que não sabe, e nunca
 * errar calado: outro pedido, outra pessoa, outro dia, ou uma parte da frase perdida sem aviso. Hoje é quarta, 30/12/2026, 10:20.
 */
const HOJE = '2026-12-30', F = 'America/Sao_Paulo';
const QUI = '2026-12-31', SEX = '2027-01-01', SEG = '2027-01-04', TER = '2027-01-05', QUA = '2027-01-06';
interface Quer {
  /** O pedido que o cartão mostra. Mais de um é porque os dois servem. */ faz?: string | string[];
  /** A pergunta que a resposta responde. */ tema?: string | string[];
  quem?: string; prof?: string; dia?: string | string[]; ate?: string; hora?: string; turno?: string; eu?: true;
  valor?: number; forma?: string; dias?: number; minutos?: number; para?: string; texto?: RegExp;
  /** Tem dúvida, ou falta a hora: não pode sair feito sem um toque. */ espera?: true;
  /** Sem regra para isto, "não sei" é o certo. */ naoSabe?: true;
}
type Papel = 'recepcao' | 'medica' | 'dona' | 'financeiro';
const FRASES: [Papel, string, Quer][] = [
  // marcar, mudar e tirar
  ['recepcao', 'marca a Nair na terça às 10h com a Marina', { faz: 'marcar', quem: 'Nair', dia: TER, hora: '10:00', prof: 'p-marina' }],
  ['recepcao', 'agenda o João pra sexta que vem às 9 com o Dr. Davi', { faz: 'marcar', quem: 'João', dia: [SEX, '2027-01-08'], hora: '09:00', prof: 'p-davi', espera: true }],
  ['recepcao', 'põe a Ângela na quinta de manhã com a Marina', { faz: 'marcar', quem: 'Ângela', dia: QUI, prof: 'p-marina', espera: true }],
  ['recepcao', 'encaixa o Bruno hoje às 16h com o Davi', { faz: 'marcar', quem: 'Bruno', dia: HOJE, hora: '16:00', prof: 'p-davi' }],
  ['recepcao', 'preciso marcar um retorno pra Rosa em 15 dias com a Marina', { faz: 'marcar', quem: 'Rosa', dia: '2027-01-14', prof: 'p-marina', espera: true }],
  ['recepcao', 'marca consulta pro Caio dia 12 às 14h30 com a Marina', { faz: 'marcar', quem: 'Caio', dia: '2027-01-12', hora: '14:30', prof: 'p-marina' }],
  ['recepcao', 'remarca a Teresa pra segunda no mesmo horário', { faz: 'remarcar', quem: 'Teresa', dia: SEG, hora: '10:00' }],
  ['recepcao', 'passa o João das 10 pras 11', { faz: 'remarcar', quem: 'João', dia: HOJE, hora: '11:00' }],
  ['recepcao', 'muda a Ângela de hoje pra amanhã às 11h', { faz: 'remarcar', quem: 'Ângela', dia: QUI, hora: '11:00' }],
  ['recepcao', 'desmarca o Bruno de hoje', { faz: 'desmarcar', quem: 'Bruno', dia: HOJE, espera: true }],
  ['recepcao', 'a Teresa ligou e não vem amanhã', { faz: 'desmarcar', quem: 'Teresa', dia: QUI, espera: true }],
  ['recepcao', 'o Bruno não vai poder vir hoje, ficou doente', { faz: 'desmarcar', quem: 'Bruno', dia: HOJE, espera: true }],
  ['recepcao', 'a Rosa quer mudar pra quinta às 15h', { faz: 'remarcar', quem: 'Rosa', dia: QUI, hora: '15:00' }],
  ['recepcao', 'fecha a agenda do Davi na sexta à tarde', { faz: 'bloquear', prof: 'p-davi', dia: SEX, hora: '12:00', espera: true }],
  ['recepcao', 'bloqueia amanhã das 12 às 14 pra reunião', { faz: 'bloquear', dia: QUI, hora: '12:00', espera: true }],
  ['recepcao', 'tem vaga com a Marina na terça?', { tema: 'livre', dia: TER, prof: 'marina' }],
  ['recepcao', 'qual o próximo horário do Davi?', { tema: 'livre', prof: 'davi' }],
  ['recepcao', 'dá pra encaixar alguém amanhã cedo?', { tema: 'livre', dia: QUI }],
  // falta, chegada e confirmação
  ['recepcao', 'a Ângela Moura faltou', { faz: 'faltou', quem: 'Ângela', dia: HOJE, espera: true }],
  ['recepcao', 'a Nair não veio', { faz: 'faltou', quem: 'Nair', dia: HOJE, espera: true }],
  ['recepcao', 'Nair não apareceu', { faz: 'faltou', quem: 'Nair', dia: HOJE, espera: true }],
  ['recepcao', 'marca falta pra Nair', { faz: 'faltou', quem: 'Nair', dia: HOJE, espera: true }],
  ['recepcao', 'o João chegou', { faz: 'chegou', quem: 'João', dia: HOJE, espera: true }],
  ['recepcao', 'João Salles já está aqui', { faz: 'chegou', quem: 'João', dia: HOJE, espera: true }],
  ['recepcao', 'chegou a Ângela', { faz: 'chegou', quem: 'Ângela', dia: HOJE, espera: true }],
  ['recepcao', 'a Nair tá na recepção', { faz: 'chegou', quem: 'Nair', dia: HOJE, espera: true }],
  ['recepcao', 'o Bruno confirmou', { faz: 'confirmou', quem: 'Bruno', dia: HOJE, espera: true }],
  ['recepcao', 'a Teresa confirmou amanhã', { faz: 'confirmou', quem: 'Teresa', dia: QUI, espera: true }],
  ['recepcao', 'a Rosa confirmou a consulta de terça', { faz: 'confirmou', quem: 'Rosa', dia: TER, espera: true }],
  ['recepcao', 'quem faltou hoje?', { tema: 'faltou', dia: HOJE }],
  ['recepcao', 'quem já chegou?', { tema: 'esperando' }],
  ['recepcao', 'a Nair já chegou?', { tema: 'pessoa', quem: 'nair' }],
  ['recepcao', 'o João confirmou?', { tema: 'pessoa', quem: 'joao' }],
  ['recepcao', 'quem falta chegar?', { tema: 'quem_vem', dia: HOJE }],
  // lembrete, tarefa e recado
  ['recepcao', 'me lembra de ligar pro laboratório segunda 9h', { faz: 'tarefa', dia: SEG, hora: '09:00', texto: /^Ligar pro laboratório$/ }],
  ['recepcao', 'me lembra amanhã às 8 de confirmar a Teresa', { faz: 'tarefa', dia: QUI, hora: '08:00', texto: /confirmar a Teresa/i }],
  ['recepcao', 'lembrete: pedir papel A4 na sexta', { faz: 'tarefa', dia: SEX, texto: /pedir papel A4/i, espera: true }],
  ['recepcao', 'anota aí pra ligar pro plano da Rosa às 16h', { faz: 'tarefa', dia: HOJE, hora: '16:00', texto: /ligar pro plano da Rosa/i }],
  ['recepcao', 'me lembra terça de manhã de separar os exames do Caio', { faz: 'tarefa', dia: TER, texto: /separar os exames do Caio/i, espera: true }],
  ['recepcao', 'me lembra dia 10 às 14h de renovar o contrato', { faz: 'tarefa', dia: '2027-01-10', hora: '14:00', texto: /renovar o contrato/i }],
  ['recepcao', 'avisa a Marina que a Nair chegou', { faz: 'recado', para: 'Marina', texto: /Nair chegou/, espera: true }],
  ['recepcao', 'avisa a Paula que o João está com febre', { faz: 'recado', para: 'Paula', texto: /João está com febre/, espera: true }],
  ['recepcao', 'pede pro Nico mandar a nota da Rosa', { faz: 'tarefa', para: 'Nico', texto: /mandar a nota da Rosa/i }],
  ['recepcao', 'deixa um recado pra equipe: sexta não abrimos', { faz: 'recado', para: 'Geral', texto: /sexta não abrimos/i, espera: true }],
  ['recepcao', 'me lembra daqui a 2 horas de ligar pra Ângela', { faz: 'tarefa', dia: HOJE, hora: '12:20', texto: /ligar pra Ângela/i }],
  ['recepcao', 'não esquece de ligar pro Caio na quinta que vem às 10', { faz: 'tarefa', dia: [QUI, '2027-01-07'], hora: '10:00', texto: /ligar pro Caio/i, espera: true }],
  // dinheiro no balcão
  ['recepcao', 'a Nair pagou', { faz: 'receber', quem: 'Nair', espera: true }],
  ['recepcao', 'a Nair pagou 450 no pix', { faz: 'receber', quem: 'Nair', valor: 45000, forma: 'pix', espera: true }],
  ['recepcao', 'recebi 300 em dinheiro do João', { faz: 'receber', quem: 'João', valor: 30000, forma: 'dinheiro', espera: true }],
  ['recepcao', 'o Bruno pagou no débito', { faz: 'receber', quem: 'Bruno', forma: 'debito', espera: true }],
  ['recepcao', 'cobra a Ângela no pix', { faz: 'pix', quem: 'Ângela', espera: true }],
  ['recepcao', 'manda o pix de 200 pro Caio', { faz: 'pix', quem: 'Caio', valor: 20000, espera: true }],
  ['recepcao', 'a Nair já pagou?', { tema: 'pessoa', quem: 'nair' }],
  ['recepcao', 'quanto a Rosa deve?', { tema: 'pessoa', quem: 'rosa' }],
  // achar gente e ver a agenda
  ['recepcao', 'abre a ficha da Nair', { faz: 'ficha', quem: 'Nair' }],
  ['recepcao', 'telefone da Ângela', { faz: 'ficha', tema: 'pessoa', quem: 'angela' }],
  ['recepcao', 'qual o convênio do Caio?', { tema: 'pessoa', quem: 'caio' }],
  ['recepcao', 'quando a Rosa vem?', { tema: 'pessoa', quem: 'rosa' }],
  ['recepcao', 'que dia é a consulta do Caio?', { tema: 'pessoa', quem: 'caio' }],
  ['recepcao', 'quantos pacientes a Marina tem na terça?', { tema: 'quem_vem', dia: TER, prof: 'marina' }],
  ['recepcao', 'quem vem amanhã com o Davi?', { tema: 'quem_vem', dia: QUI, prof: 'davi' }],
  ['recepcao', 'como está a agenda da semana que vem?', { tema: 'quem_vem', dia: SEG, ate: '2027-01-10' }],
  ['recepcao', 'me mostra a agenda de terça', { tema: 'quem_vem', dia: TER }],
  ['recepcao', 'agenda da Marina na segunda', { tema: 'quem_vem', dia: SEG, prof: 'marina' }],
  ['recepcao', 'quem falta confirmar na terça?', { tema: 'confirmar', dia: TER }],
  ['recepcao', 'manda confirmação pra todo mundo de amanhã', { faz: 'lote', dia: QUI, espera: true }],
  // quem atende
  ['dona', 'quem eu atendo na terça?', { tema: 'quem_vem', dia: TER, eu: true }],
  ['dona', 'quem eu atendi na terça?', { tema: 'atendidos', dia: '2026-12-29', eu: true }],
  ['dona', 'quantos pacientes eu tenho amanhã?', { tema: 'quem_vem', dia: QUI, eu: true }],
  ['dona', 'minha agenda de sexta', { tema: 'quem_vem', dia: SEX, eu: true }],
  ['dona', 'o que eu tenho na segunda de manhã?', { tema: 'quem_vem', dia: SEG, turno: 'de manhã', eu: true }],
  ['dona', 'como foi a terça passada?', { tema: 'atendidos', dia: '2026-12-29' }],
  ['dona', 'marca a Nair comigo quinta que vem às 14h', { faz: 'marcar', quem: 'Nair', dia: [QUI, '2027-01-07'], hora: '14:00', prof: 'p-marina', espera: true }],
  ['dona', 'a Nair volta em 30 dias', { faz: 'marcar', quem: 'Nair', dia: '2027-01-29', espera: true }],
  ['dona', 'atestado de 3 dias pra Nair', { faz: 'atestado', quem: 'Nair', dias: 3, espera: true }],
  ['dona', 'amanhã não atendo', { faz: 'bloquear', dia: QUI, prof: 'p-marina', espera: true }],
  ['dona', 'fecha minha agenda de segunda a quarta', { faz: 'bloquear', dia: SEG, ate: QUA, prof: 'p-marina', espera: true }],
  ['medica', 'a Nair faltou', { faz: 'faltou', quem: 'Nair', dia: HOJE, espera: true }],
  ['medica', 'marca o João pra semana que vem', { faz: 'tarefa', quem: 'João', para: 'Recepção', texto: /semana que vem/ }],
  ['medica', 'vou atrasar 20 minutos', { faz: 'atraso', minutos: 20, espera: true }],
  ['medica', 'avisa a recepção que vou sair às 17h', { faz: 'recado', para: 'Recepção', texto: /vou sair às 17h/i, espera: true }],
  ['medica', 'me lembra de ver o laudo da Rosa na terça às 8h', { faz: 'tarefa', dia: TER, hora: '08:00', texto: /ver o laudo da Rosa/i }],
  ['medica', 'encaminha o João pro cardiologista', { faz: 'encaminha', quem: 'João', espera: true }],
  ['dona', 'quantas consultas eu fiz na semana passada?', { tema: 'atendidos', dia: '2026-12-21', ate: '2026-12-27', eu: true }],
  ['dona', 'quem veio ontem?', { tema: 'atendidos', dia: '2026-12-29' }],
  ['dona', 'o Bruno desmarcou', { faz: 'desmarcar', quem: 'Bruno', dia: HOJE, espera: true }],
  ['dona', 'a Rosa faltou na terça passada', { faz: 'faltou', quem: 'Rosa', dia: '2026-12-29', espera: true }],
  ['dona', 'bloqueia minha agenda sexta o dia todo', { faz: 'bloquear', dia: SEX, prof: 'p-marina', espera: true }],
  // financeiro
  ['financeiro', 'quanto entrou na segunda?', { tema: 'entrou', dia: '2026-12-28' }],
  ['financeiro', 'quanto entrou na sexta passada?', { tema: 'entrou', dia: '2026-12-25' }],
  ['financeiro', 'quanto vai entrar na terça?', { tema: 'entrou', dia: TER }],
  ['financeiro', 'quanto tenho a receber na semana que vem?', { tema: 'entrou', dia: SEG, ate: '2027-01-10' }],
  ['financeiro', 'quem está devendo?', { tema: 'deve' }],
  ['financeiro', 'quanto saiu ontem?', { tema: 'saiu', dia: '2026-12-29' }],
  ['financeiro', 'quais contas vencem na quinta?', { tema: 'saiu', dia: QUI }],
  ['financeiro', 'paguei 320 de luz hoje', { faz: 'despesa', valor: 32000, texto: /luz/i, espera: true }],
  ['financeiro', 'paguei o aluguel ontem, 4500', { faz: 'despesa', valor: 450000, texto: /aluguel/i, espera: true }],
  ['financeiro', 'recebi 450 do João no cartão de crédito em 3x', { faz: 'receber', quem: 'João', valor: 45000, forma: 'credito', espera: true }],
  ['financeiro', 'a Rosa pagou a consulta de terça', { faz: 'receber', quem: 'Rosa', espera: true }],
  ['financeiro', 'faturamento de dezembro', { tema: 'entrou', dia: '2026-12-01', ate: '2026-12-31' }],
];

/** Escritas depois do conserto, sem olhar para ele: dizem se as regras servem para frase nova. */
const OUTRAS: [Papel, string, Quer][] = [
  ['recepcao', 'bota a Rosa na quarta às 9 com o Davi', { faz: 'marcar', quem: 'Rosa', dia: QUA, hora: '09:00', prof: 'p-davi' }],
  ['recepcao', 'quero agendar o Caio pra amanhã de tarde com a dra marina', { faz: 'marcar', quem: 'Caio', dia: QUI, prof: 'p-marina', espera: true }],
  ['recepcao', 'joga a Nair de hoje pra segunda às 11', { faz: 'remarcar', quem: 'Nair', dia: SEG, hora: '11:00' }],
  ['recepcao', 'cancela a consulta da Teresa de amanhã', { faz: 'desmarcar', quem: 'Teresa', dia: QUI, espera: true }],
  ['recepcao', 'a Ângela cancelou, está viajando', { faz: 'desmarcar', quem: 'Ângela', dia: HOJE, espera: true }],
  ['recepcao', 'a Rosa Antunes não compareceu ontem', { faz: 'faltou', quem: 'Rosa', dia: '2026-12-29', espera: true }],
  ['recepcao', 'seu Bruno deu bolo', { faz: 'faltou', quem: 'Bruno', dia: HOJE, espera: true }],
  ['recepcao', 'dá falta pro João', { faz: 'faltou', quem: 'João', dia: HOJE, espera: true }],
  ['recepcao', 'o Bruno Lessa acabou de chegar', { faz: 'chegou', quem: 'Bruno', dia: HOJE, espera: true }],
  ['recepcao', 'a dona Nair chegou pra consulta', { faz: 'chegou', quem: 'Nair', dia: HOJE, espera: true }],
  ['recepcao', 'o João está esperando', { faz: 'chegou', quem: 'João', dia: HOJE, espera: true }],
  ['recepcao', 'a Ângela mandou mensagem confirmando', { faz: 'confirmou', quem: 'Ângela', dia: HOJE, espera: true }],
  ['recepcao', 'Teresa confirmada pra amanhã', { faz: 'confirmou', quem: 'Teresa', dia: QUI, espera: true }],
  ['recepcao', 'a Nair Coelho veio hoje?', { tema: 'pessoa', quem: 'nair' }],
  ['recepcao', 'quem ainda não confirmou amanhã?', { tema: 'confirmar', dia: QUI }],
  ['recepcao', 'quem não veio na semana passada?', { tema: 'faltou', dia: '2026-12-21', ate: '2026-12-27' }],
  ['recepcao', 'quantas faltas teve a Marina em dezembro?', { tema: 'faltou', dia: '2026-12-01', ate: '2026-12-31', prof: 'marina' }],
  ['recepcao', 'me lembre de cobrar o convênio na sexta às 15h', { faz: 'tarefa', dia: SEX, hora: '15:00', texto: /cobrar o convênio/i }],
  ['recepcao', 'lembrar de buscar as vacinas amanhã cedo', { faz: 'tarefa', dia: QUI, texto: /buscar as vacinas/i, espera: true }],
  ['recepcao', 'me lembra quarta às 17h30 de mandar a guia da Ângela', { faz: 'tarefa', dia: QUA, hora: '17:30', texto: /mandar a guia da Ângela/i }],
  ['recepcao', 'me lembra de tirar a segunda via do boleto amanhã às 10h', { faz: 'tarefa', dia: QUI, hora: '10:00', texto: /segunda via do boleto/i }],
  ['recepcao', 'me lembra de ligar pro Caio', { faz: 'tarefa', texto: /ligar pro Caio/i, espera: true }],
  ['recepcao', 'anota: trocar a lâmpada da sala 2', { faz: 'tarefa', texto: /trocar a lâmpada da sala 2/i }],
  ['recepcao', 'fala pra Marina que o João já chegou', { faz: 'recado', para: 'Marina', texto: /João já chegou/, espera: true }],
  ['recepcao', 'o João acertou 300 em dinheiro', { faz: 'receber', quem: 'João', valor: 30000, forma: 'dinheiro', espera: true }],
  ['recepcao', 'a Ângela deve alguma coisa?', { tema: 'pessoa', quem: 'angela' }],
  ['recepcao', 'que horas é a consulta da Nair?', { tema: 'pessoa', quem: 'nair' }],
  ['recepcao', 'quem é o primeiro paciente de segunda?', { tema: 'quem_vem', dia: SEG }],
  ['recepcao', 'tem encaixe com o Davi na sexta de manhã?', { tema: 'livre', dia: SEX, prof: 'davi', turno: 'de manhã' }],
  ['recepcao', 'quantos pacientes tem na quinta?', { tema: 'quem_vem', dia: QUI }],
  ['dona', 'quantos eu atendi na quarta passada?', { tema: 'atendidos', dia: '2026-12-23', eu: true }],
  ['dona', 'quem são meus pacientes de terça?', { tema: 'quem_vem', dia: TER, eu: true }],
  ['dona', 'tenho alguém na segunda à tarde?', { tema: 'quem_vem', dia: SEG, eu: true, turno: 'à tarde' }],
  ['dona', 'não vou atender na sexta', { faz: 'bloquear', dia: SEX, prof: 'p-marina', espera: true }],
  ['dona', 'como foi o movimento de ontem?', { tema: 'atendidos', dia: '2026-12-29' }],
  ['financeiro', 'quanto a gente faturou semana passada?', { tema: 'entrou', dia: '2026-12-21', ate: '2026-12-27' }],
  ['financeiro', 'o que tem pra pagar na segunda?', { tema: 'saiu', dia: SEG }],
  ['financeiro', 'quanto gastamos na terça?', { tema: 'saiu', dia: '2026-12-29' }],
  ['financeiro', 'quanto entrou de pix ontem?', { tema: 'entrou', dia: '2026-12-29' }],
  ['financeiro', 'paguei 180 de internet', { faz: 'despesa', valor: 18000, texto: /internet/i, espera: true }],
];

/* ---------- a clínica de mentira ---------- */
let eu: Contexto = papeis.recepcao;
const gente = ['Nair Coelho', 'João Salles', 'Ângela Moura', 'Bruno Lessa', 'Rosa Antunes', 'Caio Brandão', 'Teresa Vilela'].map((nome, i) => ({ id: `pa${i}`, nome, nome_social: null, nascimento: '1970-05-10' }));
const liso = (t: string): string => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
const comp = (i: number, dia: string, h: string, prof: string, situacao: string): Record<string, unknown> => ({ id: `h${i}-${dia}`, paciente: gente[i], profissional_id: prof, sala_id: null, tipo_id: 't-consulta', inicio: `${dia}T${h}:00-03:00`, fim: `${dia}T${h.slice(0, 2)}:30:00-03:00`, situacao, versao: 1 });
const comps = [
  comp(0, HOJE, '09:00', 'p-marina', 'marcado'), comp(1, HOJE, '10:00', 'p-davi', 'confirmado'), comp(2, HOJE, '11:00', 'p-marina', 'marcado'), comp(3, HOJE, '15:00', 'p-davi', 'marcado'),
  comp(6, QUI, '10:00', 'p-marina', 'marcado'), comp(4, TER, '09:00', 'p-marina', 'marcado'), comp(5, TER, '14:00', 'p-davi', 'marcado'), comp(4, '2026-12-29', '09:00', 'p-marina', 'finalizado'), comp(5, '2026-12-29', '10:00', 'p-davi', 'finalizado'),
];
const diaDe = (c: Record<string, unknown>): string => String(c.inicio).slice(0, 10);
const tipos = papeis.recepcao.tipos.map((t) => ({ ...t, duracao_min: 30 }));
const profissionais = papeis.recepcao.profissionais.map((x) => ({ ...x, curto: x.nome, sala_id: null, tipos, especialidades: [], expediente: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })) }));
const le = async (u: string): Promise<unknown> => {
  const [onde, q] = [u.split('?')[0]!, new URLSearchParams(u.split('?')[1])];
  if (onde === '/pacientes') { const b = liso(q.get('busca')!).split(/\s+/); return { itens: gente.filter((x) => b.every((w) => liso(x.nome).split(' ').some((n) => n.startsWith(w)))) }; }
  if (/^\/pacientes\/pa\d$/.test(onde)) return gente.find((x) => onde.endsWith(x.id));
  if (/movimentos|linha|alergias|devedores/.test(onde)) return { itens: [] };
  if (onde === '/agenda/vagas') {
    const de = q.get('de')!, minuto = q.get('minuto');
    return { itens: Array.from({ length: Number(q.get('dias')) }, (_, i) => somaDias(de, i)).flatMap((d) => (minuto ? [Number(minuto)] : [480, 540, 600, 660, 840, 900, 960]).map((m) => ({ profissional_id: q.get('profissional_id'), inicio: `${d}T${hora(m)}:00-03:00` }))) };
  }
  if (onde.startsWith('/agenda/compromissos/')) return comps.find((c) => onde.endsWith(String(c.id)));
  if (onde === '/agenda') return { profissionais, tipos, compromissos: comps.filter((c) => diaDe(c) >= q.get('de')! && diaDe(c) <= q.get('ate')!) };
  if (onde === '/caixa/maiores') return { quantos: 0, soma: 0, itens: [] };
  if (onde.startsWith('/balcao')) return { tem_pix: true, convenio: null, recebidas: [], abertas: [], feitos: [], preco: null, tipo: 'Consulta' };
  if (onde === '/assistente/jeito') return { versao: 1, fundo: 'dia', chama: '', antes: false, atalhos: [] };
  return { itens: [] };
};
vi.mock('../nucleo/api', () => ({ le, pede: vi.fn(async () => ({})), busca: (o: Record<string, string>) => `?${new URLSearchParams(o).toString()}`, recado: (e: Error) => e.message, ehErro: () => false, ErroApi: class extends Error {} }));
vi.mock('../nucleo/rota.svelte', () => ({ rota: { vai: vi.fn(), pedacos: [] } }));
vi.mock('../nucleo/sessao.svelte', () => ({
  aoVivo: { ouve: () => () => {} },
  sessao: { hoje: HOJE, minuto: 620, fuso: F, agora: Date.parse(`${HOJE}T13:20:00Z`), areas: ['medica'], jeito: 'equipe', clinica: { nome: 'Lumiar' }, sistema: { receita: true, exame: true, alergia: true }, pode: (p: Permissao) => eu.pode(p), tem: (m: string) => m !== 'ia_conversa', get eu() { return { usuario: eu.eu }; } },
}));
vi.mock('../agenda/estado.svelte', () => ({ agenda: {
  profissionais, tipos, salas: [], comps: new Map(comps.map((c) => [c.id, c])), catalogo: { motivos: [], tipos }, buscaCatalogo: async () => {}, aplica: () => {}, doDia: (d: string) => comps.filter((c) => diaDe(c) === d),
  prof: (id: string) => profissionais.find((x) => x.id === id), duracaoDe: () => 30, nomeTipo: () => 'Consulta', marca: async () => null, move: async () => true, passa: async () => true,
} }));
vi.mock('../nucleo/conversas.svelte', () => ({ conversas: { canais: [{ id: 'geral', nome: 'Geral', pessoas: [1, 2, 3, 4], direta: false }, { id: 'rec', nome: 'Recepção', pessoas: [1], direta: false }], gente: papeis.recepcao.equipe, busca: vi.fn(), nome: (x: { nome: string }) => x.nome } }));
vi.mock('../faz/preco', () => ({ busca: vi.fn(), doServico: () => '', daConta: () => '' }));
vi.mock('../nucleo/telas', () => ({ TELAS: [], doSistema: () => [] }));
const { conversa } = await import('./conversa.svelte');
const { entende: pergunta } = await import('../pergunta/entende');

/* ---------- a conta ---------- */
type Nota = { nota: 'certa' | 'nao_sei' | 'errada'; diz: string };
const lista = <T,>(x: T | T[] | undefined): T[] => (x === undefined ? [] : Array.isArray(x) ? x : [x]);
async function mede([papel, frase, q]: (typeof FRASES)[number]): Promise<Nota> {
  eu = papeis[papel];
  conversa.comeca();
  conversa.nova();
  await conversa.manda(frase);
  const f = conversa.falas.filter((x) => x.quem === 'silvea'), c = f[0]!.c!;
  const errada = (porque: string): Nota => ({ nota: 'errada', diz: porque });
  if (f.length > 1) return errada(`virou ${f.length} pedidos`);
  if (c.t === 'diz') return { nota: 'nao_sei', diz: c.texto };
  if (q.naoSabe) return errada('devia dizer que não sabe');
  if (c.t === 'lote') return lista(q.faz).includes('lote') && c.dia === q.dia ? { nota: 'certa', diz: `lote de ${c.dia}` } : errada('lote');
  if (c.t === 'resposta') {
    const p = pergunta(frase, HOJE)!, dito = `${c.frase} ${c.sub}`;
    const li = `${p.tema} ${p.quando.de}..${p.quando.ate} quem=${p.quem || p.pessoa?.quem || ''} "${dito.trim()}"`;
    if (!lista(q.tema).includes(p.tema)) return errada(li);
    if (q.dia && (!lista(q.dia).includes(p.quando.de) || p.quando.ate !== (q.ate ?? p.quando.de))) return errada(`dia: ${li}`);
    if (q.prof && p.quem !== q.prof) return errada(`de quem: ${li}`);
    if (q.quem && p.pessoa?.quem.split(' ')[0] !== q.quem) return errada(`quem: ${li}`);
    if (q.eu && !('eu' in p && p.eu)) return errada(`não é só de quem pergunta: ${li}`);
    if (q.turno && !dito.includes(q.turno)) return errada(`parte do dia: ${li}`);
    if (q.dia && !dito.includes(diaCurto(p.quando.de))) return errada(`não diz a data: ${li}`);
    return { nota: 'certa', diz: li };
  }
  if (c.t !== 'pedido') return errada(c.t);
  const k = f[0]!.caso!, campo = (...n: string[]) => n.map((x) => k.acha(x)).find((x) => x);
  const li = `${k.faz} ${c.fim} ${k.campos.map((x) => `${x.k}=${x.v === null ? `? (${x.pede})` : x.t}${x.confere ? ` ~${x.confere}` : ''}`).join(' | ')}${k.p.sobrou ? ` | sobrou: ${k.p.sobrou}` : ''}${k.nao ? ` | ${k.nao}` : ''}`;
  if (!lista(q.faz).includes(k.faz)) return errada(li);
  if (q.espera && c.fim === 'feito') return errada(`fez sozinho: ${li}`);
  const onde = campo('quando', 'prazo', 'periodo', 'horario', 'dia');
  const h = onde?.k === 'horario' ? comps.find((x) => x.id === onde.v) : undefined;
  const v = h ? { dia: diaDe(h), min: Number(String(h.inicio).slice(11, 13)) * 60 } : typeof onde?.v === 'string' ? { dia: onde.v } : (onde?.v as { dia?: string; ate?: string; min?: number; de?: number } | undefined);
  const falta = k.nao || k.falta || k.p.sobrou;
  const pior: string[] = [], talvez: string[] = [];
  const olha = (n: string, quer: unknown[], veio: unknown, confere?: string): void => {
    if (!quer.length || quer.includes(veio)) return;
    if (veio === undefined || veio === null || veio === '') (falta ? talvez : pior).push(`falta ${n}`);
    else (confere ? talvez : pior).push(`${n}=${String(veio)}`);
  };
  olha('quem', lista(q.quem).map(liso), liso((k.v<{ nome: string }>('quem')?.nome ?? '').split(' ')[0]!), campo('quem')?.confere);
  olha('dia', lista(q.dia), v?.dia, onde?.confere);
  olha('ate', lista(q.ate), v?.ate, onde?.confere);
  olha('hora', lista(q.hora), v?.min === undefined && v?.de === undefined ? undefined : hora((v.min ?? v.de)!), onde?.confere);
  olha('prof', lista(q.prof), h?.profissional_id ?? k.v<string>('prof')?.replace(/^p:/, ''), campo('prof')?.confere);
  for (const n of ['valor', 'forma', 'dias', 'minutos'] as const) olha(n, lista<unknown>(q[n]), k.v(n), campo(n)?.confere);
  if (q.para && !(campo('para')?.t ?? '').includes(q.para)) pior.push(`para ${campo('para')?.t ?? '?'}`);
  if (q.texto && !q.texto.test(k.v<string>('texto') ?? '')) pior.push(`texto "${k.v<string>('texto') ?? ''}"`);
  const aberto = typeof q.dia === 'object' && q.dia.length > 1;
  if (aberto && !onde?.confere && onde?.v) pior.push('dia com duas leituras e sem aviso');
  // Todo cartão com dia diz a data.
  if (v?.dia && !onde!.t.includes(diaCurto(v.dia))) pior.push('não diz a data');
  if (pior.length || (talvez.length && c.fim === 'feito')) return errada(`${[...pior, ...talvez].join(', ')}: ${li}`);
  return { nota: talvez.length ? 'nao_sei' : 'certa', diz: li };
}
beforeAll(async () => {
  vi.useFakeTimers({ toFake: ['Date'], now: Date.parse(`${HOJE}T13:20:00Z`) });
  await prontos();
});

describe('frases de um dia de clínica', () => {
  it.each([['as cem', FRASES, 100, 95], ['as outras quarenta', OUTRAS, 40, 38]] as const)('%s: nenhuma sai errada sem avisar', async (_, frases, quantas, certas) => {
    expect(frases).toHaveLength(quantas);
    const v: (Nota & { n: number; frase: string })[] = [];
    for (const [i, x] of frases.entries()) v.push({ n: i + 1, frase: x[1], ...(await mede(x)) });
    const conta = (n: Nota['nota']): number => v.filter((x) => x.nota === n).length;
    if (process.env.CONTA) console.log(`certas ${conta('certa')}, não sei ${conta('nao_sei')}, erradas ${conta('errada')}\n${v.filter((x) => process.env.CONTA === 'tudo' || x.nota !== 'certa').map((x) => `${x.nota} ${x.n}. ${x.frase} => ${x.diz}`).join('\n')}`);
    expect(v.filter((x) => x.nota === 'errada').map((x) => `${x.n}. ${x.frase} => ${x.diz}`)).toEqual([]);
    expect(conta('certa')).toBeGreaterThanOrEqual(certas);
  }, 60_000);
});
