import { semAcento } from '../nucleo/texto';
import type { Contexto, Passo } from './entende';

/** As palavras do pedido, à parte do leitor: a mesa precisa delas sem trazer o leitor inteiro junto. */
export const VAZIAS = new Set(('para pra pro pros pras a o as os da do de das dos em no na nos nas com sem por pelo pela favor um uma e ou que se ao aos ela ele dela dele eles hoje amanha agora consulta consultas horario hora horas agenda agendar sessao atendimento vez vezes meu minha meus medico medica uns umas so ai entao depois tambem urgente urgencia logo cedo la aqui ja mais ate dia dias semana mes manha tarde noite '
  + 'dor febre tosse alergia enjoo pressao dormir infeccao gripe nausea coceira ansiedade casa trabalho escola empresa caixa clinica estoque valor pagamento parcela receita atestado exame exames pedido retorno encaixe recado mensagem tarefa ficha prontuario cadastro historico confirmacao lembrete whatsapp zap novo nova outro outra mesmo mesma ultima ultimo pode poderia faz fazer quero quer precisa vai vou precisar querer uso continuo avaliacao procedimento primeira rotina controle checkup jejum completo '
  + 'causa motivo conta particular convenio possivel quanto antes tempo perto fim final comeco meio entre reuniao ferias almoco congresso feriado folga curso viagem mim voce gente nome aquele aquela esse essa este esta isso tudo certo ok obrigado obrigada ainda sempre bem muito pouco mundo qualquer algum alguma nenhum chegar sair vir marca marcar').split(' '));
/** Nunca são nome de gente, mas dizem alguma coisa: se nenhuma regra usou, a tela conta que ficou de fora. */
const DIZEM = new Set('dor febre tosse alergia enjoo pressao infeccao gripe nausea coceira ansiedade urgente urgencia jejum exame exames particular convenio controle checkup casa trabalho escola empresa amanha cedo'.split(' '));
export const pesa = (w: string): boolean => Boolean(w) && (!VAZIAS.has(w) || DIZEM.has(w));
export const DO_TEMPO = /^(?:segunda|terca|quarta|quinta|sexta|sabado|domingo|feira|proxim[oa]|\d+h?)$/;
/** Palavra que é do pedido, e não do nome: pode sobrar sem mudar de quem se fala. */
export const ehDoPedido = (w: string, c: Pick<Contexto, 'tipos'>): boolean => VAZIAS.has(w) || DO_TEMPO.test(w) || (w.length > 3 && c.tipos.some((t) => semAcento(t.nome).split(/[^a-z]+/).includes(w)));
/** Só um verbo e um nome: a lista de nomes da busca já resolve com um Enter. */
export const simples = (p: Passo[]): boolean =>
  p.length === 1 && ['marcar', 'ficha', 'receita', 'recado', 'mensagem'].includes(p[0]!.faz) && !p[0]!.vira && Object.keys(p[0]!).filter((k) => !['faz', 'frase', 'quem', 'papel', 'sobrou'].includes(k)).length === 0 && p[0]!.faz !== 'mensagem';
