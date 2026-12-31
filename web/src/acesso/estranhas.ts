import type { SessaoAberta } from '../gestao/tipos';

/** A mesma pessoa, no mesmo aparelho e pelo mesmo motivo é uma pergunta só. A mais nova vem na frente, e todas vão junto na resposta. */
export function juntaEstranhas(v: SessaoAberta[]): SessaoAberta[][] {
  const m = new Map<string, SessaoAberta[]>();
  for (const s of v) {
    const k = [s.pessoa.id, s.aparelho.nome, ...s.sinais.map((x) => x.id).sort()].join('|');
    m.set(k, [...(m.get(k) ?? []), s]);
  }
  return [...m.values()].map((g) => g.sort((a, b) => (a.desde < b.desde ? 1 : -1))).sort((a, b) => (a[0]!.desde < b[0]!.desde ? 1 : -1));
}
/** O que fugiu do costume, cada frase uma vez. */
export const sinaisDe = (g: SessaoAberta[]): string => [...new Set(g.flatMap((s) => s.sinais.map((x) => x.texto.replace(/\.$/, ''))))].join('. ');
