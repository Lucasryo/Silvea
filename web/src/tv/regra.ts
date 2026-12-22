import type { Id, Instante } from '../nucleo/tipos';

export interface NaTela { id: Id; nome: string; sala: string | null; profissional: string; quando: Instante }
export interface Ligada { ligada: true; id: Id; nome: string; recado: string | null; clinica: string; fuso: string; agora: Instante; porta: string; chamadas: NaTela[] }
export type Tv = Ligada | { ligada: false; codigo: string };

/** Depois disto a chamada deixa o centro da tela: quem ia entrar já entrou. */
const NO_CENTRO = 6 * 60_000;
export function separa(t: Ligada, agora: number): { vez: NaTela | null; outras: NaTela[] } {
  const [p, ...resto] = t.chamadas;
  const vez = p && agora - Date.parse(p.quando) < NO_CENTRO ? p : null;
  // Chamada de novo, a pessoa aparece uma vez só.
  const vistas = new Set(vez ? [`${vez.nome}|${vez.sala}`] : []);
  const outras = (vez ? resto : t.chamadas).filter((c) => {
    const k = `${c.nome}|${c.sala}`;
    return !vistas.has(k) && vistas.add(k);
  });
  return { vez, outras: outras.slice(0, 4) };
}
/** As que esta televisão ainda não anunciou, da mais antiga para a mais nova. Ao abrir, só o que é de agora. */
export function novas(t: Ligada, ja: Set<Id>, agora: number): NaTela[] {
  return t.chamadas.filter((c) => !ja.has(c.id) && agora - Date.parse(c.quando) < 60_000).reverse();
}
