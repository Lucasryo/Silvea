import { le } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Lista, PacienteCurto } from '../nucleo/tipos';
import { distancia } from './frase';

/**
 * De quem é o nome que a frase disse. A pessoa só é ela quando todas as palavras do nome dito são do nome dela. Palavra
 * que é do pedido ("retorno", "amanhã") pode sobrar; sobrenome, nunca: "Carla Souza" não vira a única Carla da casa.
 * O resto é parecido, e parecido quem escolhe é a pessoa.
 */
export interface Achados { /** O nome que valeu: o dito, sem as palavras do pedido. */ por: string; certos: PacienteCurto[]; quase: PacienteCurto[] }
type Nomes = Pick<PacienteCurto, 'nome' | 'nome_social'>;

const LIGA = new Set(['de', 'da', 'do', 'das', 'dos', 'e']);
const palavras = (t: string): string[] => semAcento(t).split(/[^a-z0-9]+/).filter((w) => w.length > 1 && !LIGA.has(w));
const dela = (p: Nomes): string[] => palavras(`${p.nome} ${p.nome_social ?? ''}`);

/** Todas as palavras ditas são do nome. No animal, "Thor da Renata" traz a tutora, que a busca do servidor já conferiu. */
export function eh(dito: string, p: Nomes, doTutor = false): boolean {
  const d = palavras(dito), n = dela(p);
  return d.length > 0 && (doTutor ? n.includes(d[0]!) : d.every((w) => n.includes(w)));
}
const perto = (a: string, b: string): boolean => a === b || (a.length > 2 && (b.startsWith(a) || a.startsWith(b)) && b.length > 2) || distancia(a, b) <= (Math.min(a.length, b.length) > 5 ? 2 : Math.min(a.length, b.length) > 3 ? 1 : 0);
/** Os que se parecem com o nome dito, o mais parecido primeiro. O primeiro nome é o que manda. */
export function parecidos<T extends Nomes>(dito: string, lista: T[]): T[] {
  const [um = '', ...resto] = palavras(dito);
  return lista
    .map((p) => {
      const n = dela(p);
      return { p, pts: (n.includes(um) ? 4 : n.some((w) => perto(um, w)) ? 3 : 0) + resto.filter((w) => n.some((x) => perto(w, x))).length };
    })
    .filter((x) => x.pts >= 3)
    .sort((a, b) => b.pts - a.pts)
    .map((x) => x.p);
}
/** O nome sem as palavras que são do pedido. Nulo quando não sobra nome, ou quando não havia nenhuma. */
export function semPedido(dito: string, doPedido: (w: string) => boolean): string | null {
  const v = dito.split(/\s+/).filter(Boolean);
  const nome = v.filter((w) => !doPedido(semAcento(w).replace(/[^a-z0-9]/g, '')));
  return nome.length && nome.length < v.length && palavras(nome.join(' ')).length ? nome.join(' ') : null;
}

const busca = (t: string): Promise<PacienteCurto[]> => le<Lista<PacienteCurto>>(`/pacientes?busca=${encodeURIComponent(t)}`).then((r) => r.itens, () => []);
export async function acha(dito: string, { doPedido, tutor = false }: { doPedido?: (w: string) => boolean; tutor?: boolean } = {}): Promise<Achados> {
  const direto = await busca(dito);
  const certos = direto.filter((p) => eh(dito, p, tutor));
  if (certos.length) return { por: dito, certos, quase: [] };
  const limpo = doPedido && semPedido(dito, doPedido);
  // "Thor da Renata": sem o "da" é o mesmo nome.
  const nome = limpo && palavras(limpo).join() !== palavras(dito).join() ? limpo : dito;
  if (limpo) {
    const v = (await busca(limpo)).filter((p) => eh(limpo, p, tutor));
    if (v.length) return { por: nome, certos: v, quase: [] };
  }
  // Ninguém com esse nome: os parecidos vêm da busca por cada palavra, e pelo começo da primeira, para o dedo trocado.
  const w = palavras(nome);
  const partes = [...new Set([...w.slice(0, 3).filter((x) => x.length > 2), (w[0] ?? '').slice(0, 3)])].filter((x) => x.length > 1);
  const varios = direto.length ? [] : (await Promise.all(partes.map(busca))).flat();
  return { por: nome, certos: [], quase: [...direto, ...parecidos(nome, varios)].filter((p, i, l) => l.findIndex((x) => x.id === p.id) === i).slice(0, 6) };
}
