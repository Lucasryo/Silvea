import { ehErro } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';

/** A equipe encheu o plano. Quem cuida do sistema resolve em Meu plano, que já abre com lugar para mais uma pessoa. */
export const AUMENTAR = '/meu-plano?mais=1';
/** Aos outros a mensagem do servidor basta: o botão levaria a uma tela que não abre. */
export const podeAumentar = (e: unknown): boolean => ehErro(e, 'limite_do_plano') && sessao.pode('ConfigurarModulos');
