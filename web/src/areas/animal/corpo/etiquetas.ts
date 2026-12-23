/** Etiquetas em duas fileiras, em cima e embaixo: o animal é comprido e a coluna é estreita. */
export interface Etiqueta { id: string; nome: string; tipo: string; px: number; py: number; frente: boolean; x: number; y: number; w: number }
type Item = Omit<Etiqueta, 'x' | 'y' | 'w'>;
const FOLGA = 6;
const ALTO = 40;

/** O que está para trás perde a vez para o que está à vista. Devolve só o que coube. */
export function arruma(l: Item[], w: number, h: number): Etiqueta[] {
  const cabem = Math.max(1, Math.floor(w / 122));
  const vai = [...l].sort((a, b) => Number(b.frente) - Number(a.frente)).slice(0, cabem * 2).sort((a, b) => a.py - b.py);
  const cima = Math.min(cabem, Math.ceil(vai.length / 2));
  return [vai.slice(0, cima), vai.slice(cima)].flatMap((f, linha) => {
    const n = f.length;
    if (!n) return [];
    const larg = Math.min(150, (w - FOLGA * (n + 1)) / n);
    const r = f.sort((a, b) => a.px - b.px).map((i) => ({ ...i, w: larg, y: linha ? h - ALTO - FOLGA : FOLGA, x: Math.max(FOLGA, Math.min(w - larg - FOLGA, i.px - larg / 2)) }));
    for (let i = 1; i < n; i++) r[i]!.x = Math.max(r[i]!.x, r[i - 1]!.x + larg + FOLGA);
    for (let i = n - 1; i >= 0; i--) r[i]!.x = Math.min(r[i]!.x, i === n - 1 ? w - larg - FOLGA : r[i + 1]!.x - larg - FOLGA);
    return r;
  });
}
