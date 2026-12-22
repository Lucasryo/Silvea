/** A cor da clínica pode ser qualquer uma. Texto e link precisam de contraste 4,5:1 com o fundo. */
function rgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1]!, 16);
  return [n >> 16, (n >> 8) & 255, n & 255];
}
function luz(c: [number, number, number]): number {
  const l = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * l[0]! + 0.7152 * l[1]! + 0.0722 * l[2]!;
}
export function contraste(a: string, b: string): number {
  const x = rgb(a);
  const y = rgb(b);
  if (!x || !y) return 1;
  const p = luz(x);
  const q = luz(y);
  return (Math.max(p, q) + 0.05) / (Math.min(p, q) + 0.05);
}
const hex = (c: number[]): string => `#${c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;

/** Escurece só o necessário para dar para ler sobre o fundo suave da própria clínica. */
export function legivel(cor: string, fundo = '#FFFFFF', minimo = 4.5): string {
  let c = rgb(cor);
  if (!c) return '#0F6478';
  for (let i = 0; i < 24 && contraste(hex(c), fundo) < minimo; i++) c = [c[0] * 0.92, c[1] * 0.92, c[2] * 0.92];
  return hex(c);
}

/** Põe a cor da clínica na página toda. Quem abre é a equipe ou o paciente. */
export function vesteCor(c: { nome: string; cor: string; suave: string }): void {
  const r = document.documentElement.style;
  r.setProperty('--cor', c.cor);
  r.setProperty('--suave', c.suave);
  r.setProperty('--link', legivel(c.cor, c.suave));
  document.title = c.nome;
}
