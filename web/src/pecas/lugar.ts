/** Onde um pop-out nasce e onde ele para. */
export interface Origem { x: number; y: number; w: number; h: number }

/** Guarda de onde veio o toque. No teclado o ponto é o meio do botão. */
export function origemDe(e: Event | Element | null | undefined): Origem {
  const alvo = e instanceof Event ? ((e.currentTarget ?? e.target) as Element | null) : e;
  const r = alvo?.getBoundingClientRect?.();
  return r ? { x: r.x, y: r.y, w: r.width, h: r.height } : { x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 };
}

/** Ao lado do que foi tocado, sem sair da janela: direita, esquerda, embaixo. */
export function aoLado(o: Origem, tam: { w: number; h: number }, janela: { w: number; h: number }, margem = 12): { x: number; y: number } {
  const cabe = (v: number, t: number, max: number): number => Math.max(margem, Math.min(v, max - t - margem));
  let x: number;
  let y = o.y - 8;
  if (o.x + o.w + margem + tam.w + margem <= janela.w && o.w < janela.w * 0.6) x = o.x + o.w + margem;
  else if (o.x - margem - tam.w >= margem && o.w < janela.w * 0.6) x = o.x - margem - tam.w;
  else {
    x = o.x + o.w - tam.w;
    y = o.y + o.h + 8;
    if (y + tam.h + margem > janela.h && o.y - tam.h - 8 >= margem) y = o.y - tam.h - 8;
  }
  return { x: cabe(x, tam.w, janela.w), y: cabe(y, tam.h, janela.h) };
}

/**
 * Só o mouse que andou de verdade muda a escolha. A lista abre embaixo do ponteiro parado, e sem isto o
 * Enter pegaria o item que estava ali, não o primeiro: remédio ou paciente errado.
 */
export const andou = (e: PointerEvent): boolean => e.movementX !== 0 || e.movementY !== 0;
