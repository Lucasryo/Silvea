import type { Id, Instante } from '../../nucleo/tipos';

/** O contrato é docs/API-AREAS.md, em Mapa do pé. */
export type Lado = 'direito' | 'esquerdo';
export type Vista = 'planta' | 'dorso';
export type TipoAchado = 'calo' | 'calosidade' | 'fissura' | 'unha_encravada' | 'micose' | 'verruga' | 'ferida' | 'outro';
export interface Achado {
  id: Id; paciente_id: Id; atendimento_id: Id | null; lado: Lado; vista: Vista; x: number; y: number; tipo: TipoAchado; tamanho_mm: number | null; nota: string | null;
  situacao: 'aberto' | 'resolvido'; quando: Instante; resolvido_em: Instante | null; por: string | null; pode_mudar: boolean; versao: number;
}
export const TIPOS: { v: TipoAchado; t: string }[] = [
  { v: 'calo', t: 'Calo' }, { v: 'calosidade', t: 'Calosidade' }, { v: 'fissura', t: 'Fissura' }, { v: 'unha_encravada', t: 'Unha encravada' },
  { v: 'micose', t: 'Micose' }, { v: 'verruga', t: 'Verruga' }, { v: 'ferida', t: 'Ferida' }, { v: 'outro', t: 'Outro' },
];
export const nomeDe = (t: TipoAchado): string => TIPOS.find((x) => x.v === t)!.t;
/** O desenho mede 200 por 460 e um pé adulto tem perto de 25 cm: é o que dá o tamanho da marca. */
export const LARGO = 200, ALTO = 460;
export const raioDe = (mm: number | null): number => Math.max(5, Math.min(60, ((mm ?? 0) / 250) * ALTO * 0.5));

/** De que lado do desenho fica o dedão. A sola é vista por baixo, por quem cuida: no pé direito, o dedão fica à direita. De cima é o contrário. */
export const virado = (lado: Lado, vista: Vista): boolean => (lado === 'esquerdo') !== (vista === 'planta');
/** Quem está à esquerda na tela: na sola, o pé direito, como a pessoa sentada de frente mostra. */
export const ladosDe = (v: Vista): Lado[] => (v === 'planta' ? ['direito', 'esquerdo'] : ['esquerdo', 'direito']);
/** Em que parte do pé caiu o toque. */
export function lugar(p: Pick<Achado, 'lado' | 'vista' | 'x' | 'y'>): string {
  const u = virado(p.lado, p.vista) ? 1 - p.x : p.x;
  if (p.y < 0.13 + 0.12 * u) return u < 0.4 ? 'no dedão' : u < 0.54 ? 'no segundo dedo' : u < 0.66 ? 'no terceiro dedo' : u < 0.78 ? 'no quarto dedo' : 'no dedinho';
  if (p.vista === 'dorso') return p.y > 0.8 ? 'no tornozelo' : 'em cima do pé';
  if (p.y < 0.42) return u < 0.4 ? 'embaixo do dedão' : u < 0.68 ? 'na bola do pé' : 'embaixo do dedinho';
  if (p.y > 0.76) return 'no calcanhar';
  // O meio da sola vai do arco, do lado do dedão, até a borda, que é só a faixa de fora.
  return u < 0.42 ? 'no arco' : u < 0.68 ? 'no meio da sola' : 'na borda de fora';
}
export const onde = (p: Pick<Achado, 'lado' | 'vista' | 'x' | 'y'>): string => `${lugar(p)}, pé ${p.lado}`;

/** Os abertos na frente, do mais antigo ao mais novo: o número da marca não muda quando outro entra. */
export function numera(l: Achado[]): { a: Achado; n: number }[] {
  const por = [...l].sort((a, b) => a.quando.localeCompare(b.quando) || a.id.localeCompare(b.id));
  const n = new Map(por.map((a, i) => [a.id, i + 1]));
  return [...por.filter((a) => a.situacao === 'aberto'), ...por.filter((a) => a.situacao !== 'aberto').reverse()].map((a) => ({ a, n: n.get(a.id)! }));
}
/** Onde cada um começa e acaba na linha do tempo, de 0 a 1. O que está aberto vai até agora. */
export function faixa(a: Achado, de: number, agora: number): { x: number; w: number } {
  const total = Math.max(1, agora - de), c = Date.parse(a.quando), f = a.resolvido_em ? Date.parse(a.resolvido_em) : agora;
  return { x: Math.max(0, (c - de) / total), w: Math.max(0, (f - c) / total) };
}
/** O mesmo problema, no mesmo lugar do mesmo pé, que já tinha sarado antes: voltou. */
export function voltou(a: Achado, l: Achado[]): Achado | undefined {
  return l.filter((b) => b.id !== a.id && b.tipo === a.tipo && b.lado === a.lado && b.vista === a.vista && b.resolvido_em && b.resolvido_em <= a.quando && Math.hypot((b.x - a.x) * LARGO, (b.y - a.y) * ALTO) < 34).sort((x, y) => y.resolvido_em!.localeCompare(x.resolvido_em!))[0];
}
