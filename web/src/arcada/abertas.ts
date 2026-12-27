import type { Id } from '../nucleo/tipos';

/** As bocas abertas agora, por pessoa. Leve de propósito: quem muda o atendimento de ficha espera a boca subir sem baixar a arcada. */
export const abertas = new Map<Id, { guardaTudo: () => Promise<boolean>; rele: () => Promise<void> }>();
