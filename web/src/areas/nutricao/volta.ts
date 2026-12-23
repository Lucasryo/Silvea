import { passos } from '../../desfazer/passos.svelte';
/** Muda quando alguém volta um passo pelo botão Desfazer. */
export const desfazVez = (): number => passos.vez;
