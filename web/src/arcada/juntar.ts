import type { PassoArcada } from '../nucleo/tipos';
import { resumo, TRAT, type Dente, type Dentes } from './dados';

/** Duas telas mudaram a mesma boca. Diz dente por dente o que tem de cada lado e soma as duas, marca por marca. */
export interface Boquinha { dentes: Dentes; plano: PassoArcada[] }
export interface Difere { n: number; aqui: string; la: string; /** Os dois mexeram na mesma marca, e não dá para somar: fica a daqui. */ choca: boolean }

type Marcas = Map<string, unknown>;
function abre(b: Boquinha): Marcas {
  const m: Marcas = new Map();
  for (const [n, d] of Object.entries(b.dentes)) for (const [k, v] of Object.entries(d)) {
    if (k === 'f') for (const [f, e] of Object.entries(v as Record<string, unknown>)) m.set(`${n}.f.${f}`, e);
    else if (v) m.set(`${n}.${k}`, v);
  }
  for (const p of b.plano) m.set(`${p.n}.plano`, p);
  return m;
}
const diz = (v: unknown): string => JSON.stringify(v ?? null);
/** O caminho é o mesmo quando a escolha é a mesma: o número de dentro muda de tela para tela. */
const igual = (k: string, a: unknown, b: unknown): boolean => {
  if (!k.endsWith('.plano') || !a || !b) return diz(a) === diz(b);
  const { id: _, ...x } = a as PassoArcada, { id: __, ...y } = b as PassoArcada;
  return diz(Object.entries(x).sort()) === diz(Object.entries(y).sort());
};
function fecha(m: Marcas, ordem: PassoArcada[]): Boquinha {
  const dentes: Dentes = {}, plano: PassoArcada[] = [];
  for (const [k, v] of m) {
    const [n, campo, face] = k.split('.') as [string, string, string?];
    if (campo === 'plano') plano.push(v as PassoArcada);
    else if (face) dentes[n] = { ...dentes[n], f: { ...dentes[n]?.f, [face]: v } } as Dente;
    else dentes[n] = { ...dentes[n], [campo]: v } as Dente;
  }
  const lugar = new Map(ordem.map((p, i) => [p.n, i]));
  return { dentes, plano: plano.sort((a, b) => (lugar.get(a.n) ?? 99) - (lugar.get(b.n) ?? 99)) };
}

/** `base` é a última boca que as duas tinham em comum. Sem ela, nada se apaga: entra o que estiver em qualquer uma. */
export function junta(base: Boquinha | null, aqui: Boquinha, la: Boquinha): Boquinha {
  const b = base && abre(base), a = abre(aqui), r = abre(la);
  for (const k of new Set([...a.keys(), ...(b?.keys() ?? [])])) {
    if (b && igual(k, a.get(k), b.get(k))) continue;
    if (a.has(k)) r.set(k, a.get(k));
    else r.delete(k);
  }
  return fecha(r, [...la.plano, ...aqui.plano]);
}

export function diferencas(base: Boquinha | null, aqui: Boquinha, la: Boquinha): Difere[] {
  const b = base && abre(base), a = abre(aqui), l = abre(la);
  const por = new Map<number, boolean>();
  for (const k of new Set([...a.keys(), ...l.keys()])) {
    const x = a.get(k), y = l.get(k);
    if (igual(k, x, y)) continue;
    const n = Number(k.split('.')[0]);
    const choca = b ? !igual(k, x, b.get(k)) && !igual(k, y, b.get(k)) : x !== undefined && y !== undefined;
    por.set(n, Boolean(por.get(n)) || choca);
  }
  const lado = (t: Boquinha, n: number): string => {
    const d = t.dentes[n], p = t.plano.find((x) => x.n === n);
    return [resumo(n, d) || 'nada marcado', d?.nota && `nota "${d.nota}"`, p && `plano: ${TRAT[p.k].nome.toLowerCase()}`].filter(Boolean).join(', ');
  };
  return [...por].sort((x, y) => x[0] - y[0]).map(([n, choca]) => ({ n, aqui: lado(aqui, n), la: lado(la, n), choca }));
}
