import { sessao } from '../nucleo/sessao.svelte';

/** Quem responde aos pedidos de uma IA é quem poderia fazer o que ela pede. O servidor mostra a cada um só os seus. */
export const decideIa = (): boolean => sessao.tem('ia_ligada') && (['EditarAgenda', 'EditarPaciente', 'GerenciarCampanhas'] as const).some((p) => sessao.pode(p));
