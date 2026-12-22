import { semAcento } from '../nucleo/texto';

/** O que dá para pedir numa frase só: `marcar nair`, `receita bruno`. */
export type Verbo = 'marcar' | 'atender' | 'receita' | 'ficha' | 'recado';
const VERBOS: Record<string, Verbo> = {
  marcar: 'marcar', marca: 'marcar', agendar: 'marcar', agenda: 'marcar', horario: 'marcar',
  atender: 'atender', atende: 'atender', atendimento: 'atender', consulta: 'atender',
  receita: 'receita', receitar: 'receita', prescrever: 'receita',
  ficha: 'ficha', abrir: 'ficha', prontuario: 'ficha', paciente: 'ficha',
  recado: 'recado', avisar: 'recado',
};
const LIGA = new Set(['a', 'o', 'de', 'do', 'da', 'para', 'pra', 'com', 'sobre', 'um', 'uma', 'novo', 'nova']);

/** Separa o pedido do nome. Sem verbo, tudo é nome. */
export function pedido(texto: string): { verbo: Verbo | null; nome: string } {
  const p = texto.trim().split(/\s+/);
  const verbo = VERBOS[semAcento(p[0] ?? '')];
  if (!verbo) return { verbo: null, nome: texto.trim() };
  let i = 1;
  while (i < p.length && LIGA.has(semAcento(p[i]!))) i++;
  return { verbo, nome: p.slice(i).join(' ') };
}

/** Todas as palavras digitadas começam alguma palavra do alvo, sem ligar para acento. */
export function casa(alvo: string, digitado: string): boolean {
  const palavras = semAcento(alvo).split(/[\s,]+/);
  return semAcento(digitado).split(/\s+/).filter(Boolean).every((b) => palavras.some((p) => p.startsWith(b)));
}

/** Barato e no ar sempre: decide se vale buscar o resto do módulo. */
export const pareceP = (t: string): boolean => /^(quant[oa]s?|quem|qual|quando|que horas|o que|tem|ha|proxim[oa]s?|cabe)\b/.test(semAcento(t.trim())) || t.trim().endsWith('?');
