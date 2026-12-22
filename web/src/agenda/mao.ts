import type { Id } from '../nucleo/tipos';

/** Quem outra tela trouxe para marcar. A agenda pega ao abrir, e a pessoa toca no horário. Não vai no endereço: é nome de gente. */
let mao: { id: Id; nome: string } | null = null;
export const traz = (p: { id: Id; nome: string }): void => void (mao = p);
export function pega(): { id: Id; nome: string } | null {
  const p = mao;
  mao = null;
  return p;
}
