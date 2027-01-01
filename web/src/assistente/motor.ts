/**
 * Tudo que entende e faz: pesa mais que a tela inteira. Desce depois que ela já apareceu, e quem só passa pela gota não paga.
 */
import { sessao } from '../nucleo/sessao.svelte';

export { ehOrdem, naoSei } from '../faz/alheio';
export { deOpcao } from '../faz/caso.svelte';
export { ajuste, foraDaqui, podePedir } from '../faz/entende';
export { lePedido } from '../faz/leitor';
export { costuma, lembra, molde } from '../faz/moldes';
export { contexto, quemAberto } from '../faz/mundo';
export { diaClaro } from '../faz/quando';
export { deAlguem, exemplos, sabe } from '../pergunta/sabe';
export { cortesia, mesmaPergunta, paraTodos, segue } from './seguimento';

/** A resposta e a IA só descem quando a frase pede uma delas. */
export const responde: typeof import('../pergunta/responde').responde = async (...a) => (await import('../pergunta/responde')).responde(...a);
export const podeIa = async (): Promise<boolean> => sessao.tem('ia_conversa') && (await import('./ia')).podeIa();
export const leIa: typeof import('./ia').leIa = async (...a) => (await import('./ia')).leIa(...a);
