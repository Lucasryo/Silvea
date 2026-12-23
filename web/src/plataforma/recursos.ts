import { diaCurto } from '../nucleo/tempo';
import { lista, plural } from '../nucleo/texto';
import type { Dia, Id, Instante, Padrao } from '../nucleo/tipos';
import { NO_AR } from '../modulos/regra';

export type Alcance = 'todas' | 'parte' | 'nenhuma';
export interface Regra { alcance: Alcance; porcentagem: number; motivo: string | null; versao: number }
interface Base extends Regra { id: string; nome: string; texto: string; grupo: string; padrao: Padrao; depende: string | null }
/** `mapa` tem uma letra por clínica: `u` usa, `p` pode e não usa, `f` está fora, `x` é de outra profissão. */
export interface Recurso extends Base { mapa: string; pediram: number; experimentam: number }
/** Como um recurso está numa clínica, e por quê. */
export interface NaClinica {
  usa: boolean;
  fora: 'plano' | 'parado' | 'ainda_nao' | null;
  no_plano: boolean;
  /** O que a gerência de lá escolheu, se escolheu. */
  propria: string | null;
  excecao: 'ligado' | 'fora' | 'plano';
  ate: Dia | null;
  versao: number;
  /** Em que ponto da fila ela entra, de 0 a 99. */
  lugar: number;
  pediu: { quem: string; em: Instante } | null;
}
export interface Fila extends NaClinica { id: Id; nome: string; plano: string; situacao: string }
interface Conta { pedidos: number; falhas: number }
export interface Detalhe extends Base { clinicas: Fila[]; saude: { desde: Instante; antes: Conta; depois: Conta } | null }
export type DaClinica = Base & NaClinica;
export interface Dada { estado: NaClinica['excecao']; ate?: Dia | null }

/** O que dá para administrar: o que já funciona e não é a base do sistema. */
export const seAdministra = (r: { id: string; padrao: Padrao }): boolean => r.padrao !== 'fixo' && r.padrao !== 'em_breve' && NO_AR.has(r.id);

export function porque(n: NaClinica): string {
  if (n.fora === 'parado') return 'Parado em todas';
  if (n.fora === 'ainda_nao') return 'Ainda não chegou nela';
  if (n.fora === 'plano') return n.excecao === 'fora' ? (n.no_plano ? 'Você tirou' : 'O plano não leva, e você tirou') : 'O plano não leva';
  if (n.ate) return `Experimenta até ${diaCurto(n.ate)}${n.usa ? '' : ', e desligou lá'}`;
  if (!n.usa) return n.propria === 'desligado' ? 'Pode usar, e a gerência desligou' : 'Pode usar, e não ligou';
  return n.excecao === 'ligado' ? 'Usa, dado por você' : 'Usa';
}
/** O que a chave faz ao virar. Se o plano já resolve sozinho, a exceção sai em vez de virar outra. */
export function vira(n: NaClinica, regra: Pick<Regra, 'alcance' | 'porcentagem'>): Dada {
  if (!n.fora) return n.excecao === 'ligado' && !n.no_plano ? { estado: 'plano' } : { estado: 'fora' };
  const sozinha = n.no_plano && (regra.alcance === 'todas' || (regra.alcance === 'parte' && n.lugar < regra.porcentagem));
  return { estado: sozinha ? 'plano' : 'ligado' };
}
/** Como fica cada clínica se a regra mudar. É a mesma conta do servidor, para ver antes de confirmar. */
export function ficaria(n: NaClinica, regra: Pick<Regra, 'alcance' | 'porcentagem'>): boolean {
  if (regra.alcance === 'nenhuma') return false;
  if (n.excecao !== 'plano') return n.excecao === 'ligado';
  return n.no_plano && (regra.alcance === 'todas' || n.lugar < regra.porcentagem);
}
export function dizAlcance(r: Regra): string {
  return r.alcance === 'todas' ? 'Em todas' : r.alcance === 'parte' ? `Aos poucos, ${r.porcentagem}%` : 'Parado';
}
export function contaMapa(mapa: string): { usam: number; podem: number; fora: number } {
  const n = (l: string): number => mapa.split(l).length - 1;
  return { usam: n('u'), podem: n('p'), fora: n('f') };
}
export function dizMapa(mapa: string): string {
  const { usam, podem, fora } = contaMapa(mapa);
  return lista([usam ? plural(usam, 'usa', 'usam') : 'nenhuma usa', ...(podem ? [`${podem} ${podem === 1 ? 'pode e não usa' : 'podem e não usam'}`] : []), ...(fora ? [`${fora} de fora`] : [])]);
}
/** Falhas em cada mil pedidos. Pouco movimento não diz nada, e aí é nulo. */
export const porMil = (c: Conta): number | null => (c.pedidos < 50 ? null : (c.falhas * 1000) / c.pedidos);
export function contaAlcance(x: Record<string, unknown>): string {
  const p = x.para as { alcance: Alcance; porcentagem: number };
  const nome = x.nome as string;
  return p.alcance === 'nenhuma' ? `parou ${nome} em todas as clínicas: ${x.motivo}` : p.alcance === 'parte' ? `liberou ${nome} para ${p.porcentagem}% das clínicas` : `liberou ${nome} em todas as clínicas`;
}
