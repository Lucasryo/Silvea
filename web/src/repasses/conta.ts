/** As contas do repasse, só para desenhar e para a prévia. Quem decide e grava é o servidor, com a mesma regra. */
import { mesDe } from '../dinheiro/mes';
import type { Ajuste, LinhaRepasse, Mes, Regra, Repasse } from '../dinheiro/tipos';
import { cento, parteDe, reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export interface Caso { profissional_id: Id; procedimento_id: Id; convenio_id: Id | null; dia: Dia }
type Vale = Omit<Regra, 'id' | 'ate'> & { id?: Id; ate?: Dia | null };
/** Procedimento pesa mais que quem paga. Sem nenhum dos dois, é o resto. */
export const peso = (r: Vale): number => (r.procedimento_id ? 2 : 0) + (r.convenio_id || r.particular ? 1 : 0);
export const serve = (r: Vale, c: Caso): boolean =>
  r.profissional_id === c.profissional_id && r.de <= c.dia && (!r.ate || c.dia <= r.ate) && (!r.procedimento_id || r.procedimento_id === c.procedimento_id) && (!r.convenio_id || r.convenio_id === c.convenio_id) && !(r.particular && c.convenio_id);
/** A regra mais específica do dia do atendimento. Empate, a que começou por último. */
export function acha<T extends Vale>(regras: T[], c: Caso): T | null {
  return regras.reduce<T | null>((m, r) => (!serve(r, c) || (m && (peso(m) > peso(r) || (peso(m) === peso(r) && m.de > r.de))) ? m : r), null);
}
export const rende = (r: Pick<Regra, 'tipo' | 'valor'>, liquido: Centavos): Centavos => (r.tipo === 'fixo' ? r.valor : parteDe(liquido, r.valor));
export const emPalavras = (r: Pick<Regra, 'tipo' | 'valor'>): string => (r.tipo === 'fixo' ? `${reais(r.valor)} por atendimento` : cento(r.valor));
/** Duas regras para a mesma coisa não valem no mesmo dia: a antiga acaba antes de a nova começar. */
export const igual = (a: Vale, b: Vale): boolean => a.profissional_id === b.profissional_id && a.procedimento_id === b.procedimento_id && a.convenio_id === b.convenio_id && a.particular === b.particular;

export interface Previa { muda: LinhaRepasse[]; antes: Centavos; depois: Centavos }
/** O que a regra nova faria com o mês: quantos atendimentos troca, e de quanto para quanto. */
export function previa(linhas: LinhaRepasse[], regras: Regra[], nova: Vale): Previa {
  const p: Previa = { muda: [], antes: 0, depois: 0 };
  for (const l of linhas) {
    const c = { profissional_id: nova.profissional_id, procedimento_id: l.procedimento.id, convenio_id: l.convenio?.id ?? null, dia: l.dia };
    // Da mesma família, a nova toma o lugar da antiga.
    if (acha<Vale>([...regras.filter((r) => !(igual(r, nova) && l.dia >= nova.de)), nova], c) !== nova) continue;
    p.muda.push(l);
    p.antes += l.repasse + l.retido;
    p.depois += rende(nova, l.valor - l.desconto - l.taxa);
  }
  return p;
}

export type Qual = 'produzido' | 'nao_entrou' | 'descontos' | 'base' | 'fica' | 'a_receber';
/** Quanto cada linha põe em cada número da tela. A soma das linhas dá o número. */
export function quanto(l: LinhaRepasse, q: Qual): Centavos {
  if (q === 'produzido') return l.valor;
  if (q === 'nao_entrou') return l.entrou ? 0 : l.valor;
  if (q === 'descontos') return l.entrou ? l.desconto + l.taxa : 0;
  if (q === 'base') return l.base;
  return q === 'fica' ? l.base - l.repasse : l.repasse;
}

/** De onde vieram os ajustes: de alguém, com motivo, ou de um pagamento que mudou depois do repasse. */
export function dizAjustes(l: Ajuste[]): string {
  const sos = l.filter((a) => a.sozinho).length;
  const mao = l.length - sos;
  if (!l.length) return 'ninguém mexeu';
  if (!sos) return `${plural(mao, 'feito', 'feitos')} à mão, com motivo`;
  const veio = `${plural(sos, 'veio', 'vieram')} de mês já fechado`;
  return mao ? `${veio}, ${mao} à mão` : veio;
}

export interface Rio { claro: string; cheio: string; preso: string; tira: string; fica: string; ajuste: string; tampa: { y: number; h: number } | null }
export const ALTO = 440;
const Y = { preso: 60, tira: 124, fica: 234, ajuste: 330 };
const n = (v: number): number => Math.round(v * 10) / 10;
/** Um braço que sai do rio na altura `y`, com a largura do valor, e vira para a direita. */
function braco(dir: number, y: number, e: number, x: number): string {
  if (e <= 0) return '';
  const g = 8;
  const l = Math.max(1.5, e);
  return `M${n(dir)} ${y}q0 ${g} ${g} ${g}H${x}v${n(l)}H${n(dir + g)}q${n(-g - l)} 0 ${n(-g - l)} ${n(-g - l)}z`;
}
/** Do produzido no alto ao que a pessoa recebe no pé. Um mesmo `teto` para todos: os rios se comparam. */
export function rio(r: Repasse, teto: Centavos, x = 126): Rio {
  const k = (v: Centavos): number => (Math.max(0, v) / Math.max(1, teto)) * (x - 20);
  const [p, b, a, m, f] = [k(r.produzido), k(r.produzido - r.nao_entrou), k(r.base), k(r.repasse), k(r.a_receber)];
  const c = Math.min(8, f / 2);
  const preso = k(r.nao_entrou);
  return {
    claro: p ? `M0 0H${n(p)}V${Y.preso}H${n(b)}V${Y.tira}H${n(a)}V${Y.fica}H0z` : '',
    cheio: m || f ? `M0 ${Y.fica}H${n(m)}V${Y.ajuste}H${n(f)}V${n(ALTO - c)}q0 ${n(c)} ${n(-c)} ${n(c)}H${n(c)}q${n(-c)} 0 ${n(-c)} ${n(-c)}z` : '',
    preso: braco(p, Y.preso, preso, x),
    tira: braco(b, Y.tira, k(r.descontos), x),
    fica: braco(a, Y.fica, k(r.fica), x),
    ajuste: r.ajuste ? `M${x} 314H${n(m + 9)}Q${n(m + 1)} 314 ${n(m + 1)} 322V${Y.ajuste + 6}` : '',
    tampa: preso ? { y: Y.preso + 4, h: n(preso + 8) } : null,
  };
}
export const teto = (v: Repasse[]): Centavos => Math.max(1, ...v.flatMap((r) => [r.produzido, r.repasse, r.a_receber]));

/** O que segura o fechamento. Vazio é que pode fechar. */
export function impede(mes: Mes, hoje: Dia, v: Repasse[]): string {
  if (mes > mesDe(hoje)) return 'Este mês ainda não começou.';
  const s = v.reduce((t, r) => t + r.sem_regra.length, 0);
  if (s) return s === 1 ? 'Um atendimento está sem regra.' : `${s} atendimentos estão sem regra.`;
  return v.length ? '' : 'Não há atendimento nem ajuste neste mês.';
}
