import type { Campo } from '../faz/caso.svelte';
import type { Faz } from '../faz/entende';

/** Uma parte da frase do cartão: palavra de ligação e o campo que se troca num toque. */
export interface Peca { antes: string; c: Campo }
export interface Frase { abre: string; pecas: Peca[]; /** O que é texto corrido fica embaixo, inteiro. */ textos: Campo[] }

/** A ordem de quem fala. O que não está aqui segue a ordem dos campos. */
const ORDEM: Partial<Record<Faz, [string, ...[string, string][]]>> = {
  marcar: ['Marcar', ['', 'tipo'], ['para', 'quem'], ['com', 'prof'], ['', 'quando']],
  remarcar: ['Mudar', ['', 'quem'], ['de', 'horario'], ['para', 'quando'], ['com', 'prof']],
  desmarcar: ['Tirar da agenda', ['', 'quem'], ['de', 'horario'], ['por', 'motivo']],
  receber: ['Receber', ['', 'valor'], ['de', 'quem'], ['em', 'forma']],
  pix: ['Cobrar', ['', 'valor'], ['de', 'quem'], ['da visita:', 'horario']],
  bloquear: ['Fechar a agenda', ['de', 'prof'], ['', 'periodo'], ['por', 'motivo']],
  baixa: ['Tirar do estoque', ['', 'quantidade'], ['de', 'item']],
  ficha: ['Abrir a ficha', ['de', 'quem']],
  chegou: ['Marcar a chegada', ['de', 'quem'], ['', 'horario']],
  faltou: ['Marcar a falta', ['de', 'quem'], ['', 'horario'], ['por', 'motivo']],
  espera: ['Pôr na lista de espera', ['', 'quem'], ['com', 'prof'], ['para', 'tipo'], ['quando puder:', 'pode']],
  cadastra: ['Cadastrar', ['', 'quem']],
  confirmou: ['Marcar como confirmado o horário', ['de', 'quem'], ['', 'horario']],
};
const LIGA: Record<string, string> = { quem: 'para', dias: 'de', area: 'para', motivo: 'por', valor: 'no valor de', forma: 'em', dia: 'até', vezes: 'em', para: 'para', prazo: 'até', mensal: 'com', prof: 'com', minutos: 'de', exames: 'com' };
const longo = (c: Campo): boolean => c.jeito === 'texto' && c.k === 'texto';

export function monta(faz: Faz, titulo: string, campos: Campo[], encaixe = false): Frase {
  const o = ORDEM[faz];
  const textos = campos.filter(longo);
  const curtos = campos.filter((c) => !longo(c));
  // "Pedir para a recepção" já diz para quem, e o campo diz de novo: a frase fala uma vez só.
  if (faz === 'tarefa') return { abre: titulo.replace(/ para a .+$/, ''), pecas: curtos.map((c) => ({ antes: c.k === 'quem' ? 'sobre' : (LIGA[c.k] ?? ''), c })), textos };
  if (!o) return { abre: titulo, pecas: curtos.map((c) => ({ antes: faz === 'imprimir' ? 'de' : (LIGA[c.k] ?? ''), c })), textos };
  const [abre, ...ordem] = o;
  const pecas = ordem.flatMap(([antes, k]) => curtos.filter((c) => c.k === k).map((c) => ({ antes, c })));
  return { abre: encaixe ? 'Marcar encaixe,' : abre, pecas: [...pecas, ...curtos.filter((c) => !pecas.some((p) => p.c === c)).map((c) => ({ antes: LIGA[c.k] ?? '', c }))], textos };
}
const FALTA: Record<string, string> = { quem: 'quem?', prof: 'quem atende?', quando: 'quando?', horario: 'qual horário?', valor: 'quanto?', item: 'qual item?', dias: 'quantos dias?', motivo: 'quê?', tipo: 'o que é?', para: 'quem?', dia: 'que dia?', minutos: 'quantos minutos?', exames: 'quais?', area: 'onde?', prazo: 'quando?' };
export const falta = (c: Campo): string => FALTA[c.k] ?? `${c.nome.toLowerCase()}?`;
/** No meio da frase o dia não leva maiúscula. */
export const mostra = (c: Campo): string => (c.v === null ? falta(c) : c.k === 'quando' || c.k === 'horario' ? c.t.charAt(0).toLowerCase() + c.t.slice(1) : c.t);
/** O que a pessoa não disse e a Silvea completou, com o motivo. De quem se fala já está escrito na caixa. É isso que se confere. */
export const porques = (campos: Campo[]): string[] => campos.filter((c) => c.v !== null && !c.confere && !['da sua frase', 'você disse agora', 'você não disse', 'desta conversa'].includes(c.de)).map((c) => `${c.t}: ${c.de}`);
