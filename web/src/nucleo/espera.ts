/** Esperas sorteadas: 1200 telas que caíram juntas não podem voltar no mesmo segundo. */

/** Sorteia entre metade e o dobro do passo, que cresce a cada tentativa até o teto. */
export function espera(tentativa: number, base = 800, teto = 30_000, sorte = Math.random): number {
  const passo = Math.min(teto, base * 2 ** Math.max(0, tentativa));
  return Math.round(passo * (0.5 + sorte() * 1.5));
}

/** O servidor pediu tantos segundos. Nunca menos que isso, e espalhado até o triplo. */
export function depoisDe(segundos: number, sorte = Math.random): number {
  const s = Math.max(1, segundos) * 1000;
  return Math.round(s + sorte() * 2 * s);
}

export const pausa = (ms: number): Promise<void> => new Promise((ok) => setTimeout(ok, ms));
