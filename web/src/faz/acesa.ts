import type { Campo } from './caso.svelte';
import { plano } from './frase';

export interface Pedaco { t: string; /** O campo que saiu daqui. `-` é o que ninguém usou. */ k: string }
/** A frase em pedaços: o que virou campo fica em tinta, o que ninguém usou fica riscado, o resto é conversa. */
export function acende(t: string, campos: Pick<Campo, 'k' | 'trecho'>[], sobrou?: string): Pedaco[] {
  const s = plano(t);
  const marca = new Array<string>(t.length).fill('');
  const poe = (trecho: string | undefined, k: string): void => {
    if (!trecho) return;
    const i = s.indexOf(plano(trecho));
    if (i >= 0) for (let j = i; j < i + trecho.length; j++) marca[j] ||= k;
    else for (const y of trecho.split(' ')) {
      const n = y.length > 1 ? s.indexOf(plano(y)) : -1;
      if (n >= 0) for (let j = n; j < n + y.length; j++) marca[j] ||= k;
    }
  };
  for (const x of campos) poe(x.trecho, x.k);
  poe(sobrou, '-');
  const v: Pedaco[] = [];
  for (let i = 0; i < t.length; i++) {
    const ultimo = v.at(-1);
    if (ultimo && ultimo.k === marca[i]) ultimo.t += t[i];
    else v.push({ t: t[i]!, k: marca[i] ?? '' });
  }
  return v;
}
/** O que a frase disse e o cartão não mostra em lugar nenhum. Palavra que está num campo foi usada, venha de onde vier. */
export function naoUsei(sobrou: string | undefined, campos: Pick<Campo, 't' | 'trecho' | 'v'>[]): string {
  if (!sobrou) return '';
  const pal = (t: string): string[] => plano(t).split(/[^a-z0-9]+/).filter((x) => x.length > 2 || /\d/.test(x));
  const usei = new Set(campos.filter((x) => x.v !== null).flatMap((x) => pal(`${x.t} ${x.trecho ?? ''}`)));
  return sobrou.split(', ').filter((x) => { const w = pal(x); return !w.length || w.some((y) => !usei.has(y)); }).join(', ');
}
