import { contraste, legivel } from '../nucleo/cor';

/** O papel e a tela pedem a mesma logo, leve: 48 KB é o que o servidor aceita. */
const CABE = 48 * 1024;
export interface Logo { dados: string; cor: string | null; menor: boolean }

const canais = (h: string): number[] => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const junta = (c: number[]): string => `#${c.map((x) => Math.round(x).toString(16).padStart(2, '0')).join('')}`.toUpperCase();
/** O fundo claro da mesma cor. Fica mais claro até o texto da cor passar de 4,5 sobre ele. */
export function suaveDe(cor: string): string {
  for (let f = 0.1; f > 0.02; f -= 0.01) {
    const s = junta(canais(cor).map((x) => 255 - (255 - x) * f));
    if (contraste(cor, s) >= 4.5) return s;
  }
  return junta(canais(cor).map((x) => 255 - (255 - x) * 0.04));
}
/** A cor mais próxima que dá para ler. Nula quando a escolhida já serve. */
export function conserta(cor: string): string | null {
  if (contraste(cor, '#FFFFFF') >= 4.5 && contraste(cor, suaveDe(cor)) >= 4.5) return null;
  return legivel(cor, '#FFFFFF', 5.2).toUpperCase();
}
/** A cor que mais aparece no desenho, sem contar branco, preto e cinza. */
export function corDe(px: Uint8ClampedArray): string | null {
  const m = new Map<number, { n: number; c: number[] }>();
  for (let i = 0; i < px.length; i += 4) {
    const [r, g, b] = [px[i]!, px[i + 1]!, px[i + 2]!];
    if (px[i + 3]! < 200 || Math.max(r, g, b) - Math.min(r, g, b) < 28) continue;
    const k = ((r >> 5) << 6) | ((g >> 5) << 3) | (b >> 5);
    const u = m.get(k) ?? { n: 0, c: [0, 0, 0] };
    u.n++;
    u.c = [u.c[0]! + r, u.c[1]! + g, u.c[2]! + b];
    m.set(k, u);
  }
  const u = [...m.values()].sort((a, b) => b.n - a.n)[0];
  return u && u.n > 40 ? junta(u.c.map((x) => x / u.n)) : null;
}
/** Lê o arquivo aqui mesmo, sem mandar a ninguém. O que for grande sai menor. */
export async function leLogo(a: File): Promise<Logo> {
  const svg = a.type === 'image/svg+xml' || a.name.toLowerCase().endsWith('.svg');
  if (!svg && !/^image\/(png|jpeg|webp)$/.test(a.type)) throw new Error('Mande a logo em SVG, PNG ou JPG.');
  if (a.size > 8 * 1024 * 1024) throw new Error('Este arquivo passa de 8 MB. Mande um menor.');
  const url = svg ? `data:image/svg+xml,${encodeURIComponent(await a.text())}` : await new Promise<string>((ok, nao) => {
    const f = new FileReader();
    f.onload = () => ok(f.result as string);
    f.onerror = () => nao(new Error('Não deu para abrir este arquivo.'));
    f.readAsDataURL(a);
  });
  const i = new Image();
  i.src = url;
  await i.decode().catch(() => { throw new Error('Este arquivo não abriu como imagem.'); });
  const desenha = (lado: number): HTMLCanvasElement => {
    const c = document.createElement('canvas');
    const f = lado / Math.max(i.width || 1, i.height || 1);
    c.width = Math.max(1, Math.round((i.width || lado) * f));
    c.height = Math.max(1, Math.round((i.height || lado) * f));
    c.getContext('2d')!.drawImage(i, 0, 0, c.width, c.height);
    return c;
  };
  const p = desenha(96);
  const cor = corDe(p.getContext('2d')!.getImageData(0, 0, p.width, p.height).data);
  if (svg && a.size <= CABE) return { dados: url, cor, menor: false };
  if (a.type === 'image/png' && a.size <= CABE) return { dados: url, cor, menor: false };
  for (const lado of [384, 256, 192, 128, 96, 64]) {
    const d = desenha(Math.min(lado, svg ? lado : Math.max(i.width, i.height))).toDataURL('image/png');
    if ((d.length - 22) * 0.75 <= CABE) return { dados: d, cor, menor: true };
  }
  throw new Error('Esta logo não coube em 48 KB. Mande em SVG.');
}
/** 12.345.678/0001-90 enquanto se digita. O CNPJ novo também tem letra. */
export const cnpjBonito = (t: string): string => {
  const c = t.toUpperCase().replace(/[^0-9A-Z]/g, '').slice(0, 14);
  return [c.slice(0, 2), c.slice(2, 5), c.slice(5, 8)].filter(Boolean).join('.') + (c.length > 8 ? `/${c.slice(8, 12)}` : '') + (c.length > 12 ? `-${c.slice(12)}` : '');
};
