/**
 * A frase sai da caixa e vira a fala: é a mesma frase andando, não uma que some e outra que aparece.
 * Só `transform` e `opacity`, e a resposta nunca espera por isto.
 */
let de: { x: number; y: number; em: number } | null = null;
const CURVA = 'cubic-bezier(0.22, 1, 0.36, 1)';
const quieto = (): boolean => matchMedia('(prefers-reduced-motion: reduce)').matches;

/** Na hora do Enter, com o texto ainda na caixa. */
export function sai(campo: HTMLElement | undefined, caixa?: HTMLElement): void {
  if (!campo || quieto()) return void (de = null);
  const r = campo.getBoundingClientRect();
  de = { x: r.left, y: r.top, em: performance.now() };
  caixa?.animate([{ transform: 'none' }, { transform: 'scale(0.988, 0.965)' }, { transform: 'none' }], { duration: 260, easing: CURVA });
}
/** O caminho da letra na caixa até a letra na fala. Nulo quando a frase veio de outro lugar, ou há tempo demais. */
export function caminho(p: { x: number; y: number }, agora: number): string | null {
  const v = de;
  de = null;
  return v && agora - v.em < 400 ? `translate(${Math.round(v.x - p.x)}px, ${Math.round(v.y - p.y)}px)` : null;
}
/** Na fala nova. */
export function chega(no: HTMLElement): void {
  if (quieto()) return;
  const r = no.getBoundingClientRect();
  const vem = caminho({ x: r.left + 18, y: r.top + 3 }, performance.now()) ?? 'translate(0, 12px)';
  no.animate([{ transform: vem, opacity: 0.2 }, { opacity: 1, offset: 0.35 }, { transform: 'none', opacity: 1 }], { duration: 380, easing: CURVA, fill: 'backwards' });
}
