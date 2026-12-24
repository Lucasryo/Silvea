/** O que o site faz enquanto a página rola. Só conta: `u` vai de 0 a 1 dentro da cena, `f` é quanto a gota já se abriu na peça. */
import type { Ponto } from '../corpo/dados';

export const CLINICAS = ['medica', 'odontologia', 'veterinaria', 'nutricao', 'psicologia', 'fisioterapia', 'fonoaudiologia', 'terapia-ocupacional', 'estetica', 'podologia'] as const;
export type Clinica = (typeof CLINICAS)[number];
/** O melhor momento de cada cena, para quem só espia, prefere sem movimento ou não tem placa de vídeo. A imagem parada sai daqui também. */
export const PARADA: Record<Clinica, number> = { medica: 0.72, odontologia: 1, veterinaria: 0.5, nutricao: 0.6, psicologia: 0.3, fisioterapia: 0.72, fonoaudiologia: 0.6, 'terapia-ocupacional': 1, estetica: 0.86, podologia: 0.51 };

export const prende = (x: number, a = 0, b = 1): number => Math.min(b, Math.max(a, x));
export const suave = (x: number, a = 0, b = 1): number => {
  const t = prende((x - a) / (b - a || 1));
  return t * t * (3 - 2 * t);
};

/** Entra da gota, vive e volta para a gota. Nas duas pontas é sempre a mesma gota no mesmo lugar: por isso nada corta. */
export function tempo(t: number): { f: number; u: number; fora: number } {
  const entra = suave(t, 0.02, 0.24);
  const sai = suave(t, 0.84, 0.985);
  return { f: entra * (1 - sai), u: prende((t - 0.08) / 0.78), fora: suave(t, 0, 0.2) * (1 - suave(t, 0.84, 1)) };
}
/** O texto fica enquanto a peça está inteira. */
export const falando = (t: number): boolean => t > 0.13 && t < 0.83;

/** Duas batidas e um descanso, como o de verdade. */
export function batida(T: number): number {
  const x = (T * 1.05) % 1;
  return Math.exp(-(((x - 0.12) / 0.055) ** 2)) + 0.55 * Math.exp(-(((x - 0.33) / 0.07) ** 2));
}

/** A janela por onde se vê a peça: começa no contorno da gota e cresce até sumir das bordas. `gota` é o tamanho dela na medida do quadro. */
export function janela(f: number, gota: number): { raio: number; redonda: number; ve: number } {
  const k = suave(f, 0.14, 1);
  return { raio: gota * (1.75 / gota) ** k, redonda: suave(f, 0.3, 0.9), ve: suave(f, 0.02, 0.2) };
}

/** Parado, a imagem assenta num quadro inteiro e fica nítida; andando, passa de um para o outro sem degrau. */
export function assenta(x: number, pressa: number): number {
  const r = Math.round(x);
  return r + (x - r) * prende(pressa);
}

/** No fim, uma lembrança de cada profissão gira em volta da mesma gota. */
export interface Volta { c: Clinica; p: Ponto; e: number }
export function roda(p: Ponto, e: number, vao: number, T: number, u: number): Volta[] {
  const larga = suave(u, 0, 0.35);
  // No celular a volta é em pé: sobra altura, falta largura.
  const pe = vao < 1.3;
  return CLINICAS.map((c, i): Volta => {
    const a = (i / CLINICAS.length) * Math.PI * 2 + u * 2.6 + T * 0.08;
    const z = Math.sin(a) * -1.2 * larga;
    return { c, p: [p[0] + Math.cos(a) * Math.min(2.05 * e, vao * 0.84) * larga, p[1] + Math.sin(a) * (pe ? 1.05 : 0.40) * e * larga + Math.sin(i * 2.1 + T * 0.7) * 0.04, z], e: (pe ? 0.34 : 0.36) * e };
  }).sort((a, b) => a.p[2] - b.p[2]);
}
