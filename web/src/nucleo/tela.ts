/** Clara, escura ou como o aparelho. Fica guardado neste aparelho, e quem pinta é `public/tela.js`, antes do primeiro desenho. */
export type Tela = 'clara' | 'escura' | 'aparelho';
const CHAVE = 'silvea:tela';

export function lembrada(): Tela {
  try {
    const v = localStorage.getItem(CHAVE);
    return v === 'escura' || v === 'aparelho' ? v : 'clara';
  } catch {
    return 'clara';
  }
}
export function muda(t: Tela): void {
  try {
    if (t === 'clara') localStorage.removeItem(CHAVE);
    else localStorage.setItem(CHAVE, t);
  } catch {
    /* navegador que não guarda: continua clara */
  }
  dispatchEvent(new Event('silvea:tela'));
}
