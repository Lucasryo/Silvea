import type { Plano } from '../gestao/tipos';
import { lista } from '../nucleo/texto';
import promete from '../vitrine/no-site.json';

/** No que o plano ficou diferente do que o site mostra em Planos. `falta` é o que o plano não leva sem o site avisar. */
export interface Difere { falta: string[]; sobra: string[]; pessoas: boolean }
export interface NoSite { ate: number | null; fora: string[] }
type Um = Pick<Plano, 'id' | 'fora' | 'usuarios_ate'>;

/** Só os três do site se comparam: plano criado aqui, para um combinado à parte, não está em página nenhuma. */
export const noSite = (id: string): NoSite | undefined => (promete as Record<string, NoSite>)[id];

export function difere(p: Um): Difere | null {
  const s = noSite(p.id);
  if (!s) return null;
  const d = { falta: p.fora.filter((m) => !s.fora.includes(m)), sobra: s.fora.filter((m) => !p.fora.includes(m)), pessoas: p.usuarios_ate !== s.ate };
  return d.falta.length || d.sobra.length || d.pessoas ? d : null;
}
/** O número de pessoas que a página de planos mostra. */
export const pessoasNoSite = (s: NoSite): string => (s.ate === null ? 'No site não há limite de pessoas' : s.ate === 1 ? 'No site cabe uma pessoa' : `No site cabem até ${s.ate} pessoas`);
/** A diferença numa frase. Primeiro o que falta, que é o que vira reclamação de quem comprou. */
export function dizDifere(p: Um, nome: (id: string) => string): string {
  const d = difere(p);
  if (!d) return '';
  const nomes = (l: string[]): string => lista(l.length > 4 ? [...l.slice(0, 3).map(nome), `mais ${l.length - 3}`] : l.map(nome));
  return [
    d.falta.length && `Não leva ${nomes(d.falta)}, e o site não avisa.`,
    d.sobra.length && `Leva ${nomes(d.sobra)}, e o site diz que não.`,
    d.pessoas && `${pessoasNoSite(noSite(p.id)!)}.`,
  ].filter(Boolean).join(' ');
}
