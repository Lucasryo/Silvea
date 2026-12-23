import { sessao } from '../../nucleo/sessao.svelte';
import type { Id } from '../../nucleo/tipos';
import type { Escrito, Respostas } from './regra';
import type { Roteiro, Visita } from './tipos';

/**
 * A visita que está no aparelho. Fica depois de a aba fechar, porque cozinha sem sinal é o dia inteiro e o celular mata a
 * aba sozinho. Aqui não há dado de paciente: é a empresa e o que falta nela. Só abre para quem escreveu.
 */
export interface Guardada {
  v: Visita;
  /** O que o servidor confirmou por último: é contra isto que se junta o que outro aparelho mudou. */
  base: Escrito;
  /** O que ainda não subiu. Nulo quando está tudo lá. */
  meu: Escrito | null;
  /** Começou sem internet: o servidor ainda não sabe que ela existe. */
  nasce: { empresa: Id; roteiro: string } | null;
  /** O que foi respondido na visita de antes, para comparar item a item mesmo sem rede. */
  antes: Respostas | null;
  de: Id | undefined;
  em: number;
}
const CASA = 'silvea.visita.', ROTEIROS = 'silvea.roteiros', VELHA = 45 * 86_400_000;
const pega = <T>(k: string): T | null => {
  try {
    return JSON.parse(localStorage.getItem(k) ?? 'null') as T | null;
  } catch {
    return null;
  }
};
/** Falso quando o aparelho não deixou guardar: a tela avisa, porque aí fechar a página perde o que não subiu. */
function poe(k: string, v: unknown): boolean {
  try {
    localStorage.setItem(k, JSON.stringify(v));
    return true;
  } catch {
    return false;
  }
}
const chave = (id: Id): string => `${CASA}${sessao.clinica?.id ?? ''}.${id}`;
export const abre = (id: Id): Guardada | null => {
  const g = pega<Guardada>(chave(id));
  return g && g.de === sessao.eu?.usuario.id ? g : null;
};
export const guarda = (id: Id, g: Omit<Guardada, 'de' | 'em'>): boolean => poe(chave(id), { ...g, de: sessao.eu?.usuario.id, em: Date.now() } satisfies Guardada);
export const esquece = (id: Id): void => localStorage.removeItem(chave(id));
/** As que têm algo esperando a internet. De passagem, joga fora a cópia velha que já subiu. */
export function esperando(): Guardada[] {
  const l: Guardada[] = [];
  for (const k of Object.keys(localStorage)) {
    if (!k.startsWith(`${CASA}${sessao.clinica?.id ?? ''}.`)) continue;
    const g = pega<Guardada>(k);
    if (!g || (!g.meu && !g.nasce && Date.now() - g.em > VELHA)) localStorage.removeItem(k);
    else if ((g.meu || g.nasce) && g.de === sessao.eu?.usuario.id) l.push(g);
  }
  return l;
}
export const lembraRoteiros = (l: Roteiro[]): boolean => poe(ROTEIROS, l);
export const roteirosDaqui = (): Roteiro[] | null => pega<Roteiro[]>(ROTEIROS);
