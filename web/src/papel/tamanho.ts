/** A impressora do balcão é sempre a mesma: a última escolha fica neste aparelho. */
export type Tamanho = 'folha' | 'bobina';
const CHAVE = 'silvea:papel';

export function lembrado(): Tamanho {
  try {
    return localStorage.getItem(CHAVE) === 'bobina' ? 'bobina' : 'folha';
  } catch {
    return 'folha';
  }
}
export function lembra(t: Tamanho): void {
  try {
    localStorage.setItem(CHAVE, t);
  } catch {
    /* navegador que não guarda: vale só agora */
  }
}
