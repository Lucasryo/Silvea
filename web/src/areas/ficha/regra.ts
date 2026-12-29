import { deMetros, escreve, leNumero } from '../numero';
import { diaCheio } from '../../nucleo/tempo';
import type { AreaId, Avaliacao, Campo, Contado, Conta, Ficha, Valor, Valores } from '../tipos';

/** Cada lugar onde se digita. Campo de dois lados tem dois. */
export interface Celula { k: string; campo: Campo; lado?: 'd' | 'e' }
export const camposDe = (f: Ficha): Campo[] => f.partes.flatMap((p) => p.campos);
export const celulas = (f: Ficha): Celula[] => camposDe(f).flatMap((campo): Celula[] => (campo.tipo === 'lado' ? [{ k: `${campo.id}.d`, campo, lado: 'd' }, { k: `${campo.id}.e`, campo, lado: 'e' }] : [{ k: campo.id, campo }]));

export type Textos = Record<string, string>;
const numerico = (c: Campo): boolean => c.tipo === 'escala' || ((c.tipo === 'numero' || c.tipo === 'lado') && !c.opcoes.length);

/** O número da célula, já na unidade em que se guarda. */
export const numeroDe = (c: Campo, t: string): number | null => deMetros(c.id, t) ?? leNumero(t);
/** O que está errado numa célula, na voz de quem lê. Vazio é permitido em todas. */
export function erroDe(c: Campo, t: string | undefined): string {
  if (!t?.trim() || !numerico(c)) return '';
  const n = numeroDe(c, t);
  if (n === null) return '';
  if (Number.isNaN(n)) return 'Só número';
  const un = c.unidade && !c.unidade.startsWith('de ') ? ` ${c.unidade}` : '';
  if (c.id === 'altura' && c.min !== null && n < c.min) return 'Em centímetros, como 172';
  if (c.min !== null && n < c.min) return `O menor é ${escreve(c.min)}${un}`;
  if (c.max !== null && n > c.max) return `O maior é ${escreve(c.max)}${un}`;
  return '';
}
/** Só o que está certo vira valor: o servidor faz a conta com o que já dá. */
export function valoresDe(f: Ficha, t: Textos): Valores {
  const v: Valores = {};
  for (const { k, campo, lado } of celulas(f)) {
    const s = t[k]?.trim();
    if (!s || erroDe(campo, s)) continue;
    // A opção volta como veio: quem manda 5 espera 5, e não "5".
    const x: string | number = numerico(campo) ? numeroDe(campo, s)! : (campo.opcoes.find((o) => String(o.v) === s)?.v ?? s);
    if (lado) v[campo.id] = { ...(v[campo.id] as object | undefined), [lado]: x };
    else v[campo.id] = x;
  }
  return v;
}
export function textosDe(f: Ficha, v: Valores): Textos {
  const t: Textos = {};
  for (const c of celulas(f)) {
    const x = daCelula(v, c);
    if (x !== null) t[c.k] = typeof x === 'number' ? escreve(x, 4).replace(/\./g, '') : x;
  }
  return t;
}
export function daCelula(v: Valores | undefined, c: Celula): number | string | null {
  const x: Valor | undefined = v?.[c.campo.id];
  if (x === undefined || x === null) return null;
  if (typeof x === 'object') return c.lado ? (x[c.lado] ?? null) : null;
  return x;
}
export const opcao = (c: Campo, v: string | number | null): string => (v === null ? '' : (c.opcoes.find((o) => String(o.v) === String(v))?.t ?? String(v)));
/** O valor de uma célula para ler, sem a unidade. */
export const le = (c: Celula, v: number | string | null): string => (v === null ? '' : c.campo.opcoes.length ? opcao(c.campo, v) : typeof v === 'number' ? escreve(v, c.campo.casas ?? 2) : c.campo.tipo === 'dia' ? diaCheio(v) : v);
export const conta = (c: Conta, v: number | string | null | undefined): string => (v === null || v === undefined ? '' : typeof v === 'number' ? v.toLocaleString('pt-BR', { minimumFractionDigits: c.casas ?? 1, maximumFractionDigits: c.casas ?? 1 }) : v);

/** No meio da frase a opção começa em minúscula, e só ela: o III do fototipo e a sigla ficam como estão. */
const miuda = (t: string): string => t.replace(/^\S(?= ?\p{Ll})/u, (l) => l.toLowerCase());
/** A linha que entra na evolução, para quem quer ler tudo num lugar só. */
export function resumo(f: Ficha, v: Valores, r: Contado): string {
  const p: string[] = [];
  for (const c of camposDe(f)) {
    const x = v[c.id];
    if (x === undefined) continue;
    const un = c.unidade ? (c.unidade === '°' || c.unidade === '%' ? c.unidade : ` ${c.unidade}`) : '';
    if (typeof x === 'object') {
      const um = (v: number | string): string => (c.opcoes.length ? miuda(opcao(c, v)) : `${typeof v === 'number' ? escreve(v) : v}${un}`);
      const l = [x.d != null && `direito ${um(x.d)}`, x.e != null && `esquerdo ${um(x.e)}`].filter(Boolean);
      if (l.length) p.push(`${c.nome.toLowerCase()}${c.opcoes.length ? ':' : ''} ${l.join(' e ')}`);
    } else p.push(`${c.nome.toLowerCase()} ${c.tipo === 'escolha' ? miuda(opcao(c, x)) : typeof x === 'number' ? `${escreve(x, c.casas ?? 2)}${un}` : c.tipo === 'dia' ? diaCheio(x) : x.replace(/[\s.;,]+$/, '')}`);
  }
  for (const c of f.contas) {
    const x = r.contas[c.id];
    if (x !== undefined && x !== null) p.push(`${c.nome} ${conta(c, x)}${c.unidade ? (c.unidade === '%' ? '%' : ` ${c.unidade}`) : ''} (${c.formula})`);
  }
  return p.length ? `${f.nome}: ${p.join('; ')}.` : '';
}
/** As vezes de antes que servem de comparação: a última que mediu aquela célula, não a última ficha. */
export function anterior(l: Avaliacao[], c: Celula): { v: number | string; quando: string } | null {
  for (const a of l) {
    const v = daCelula(a.valores, c);
    if (v !== null) return { v, quando: a.quando };
  }
  return null;
}
/** Pontos de uma célula no tempo, do mais antigo ao mais novo. */
export const pontosDe = (l: Avaliacao[], c: Celula): { em: string; v: number }[] => l.flatMap((a) => { const v = daCelula(a.valores, c); return typeof v === 'number' ? [{ em: a.quando, v }] : []; }).reverse();

/** Quem atende escolhe entre as fichas da própria profissão. A de outra só aparece quando foi ela que se pediu para abrir. */
export function daProfissao(l: Ficha[], areas: AreaId[], pedida: string): Ficha[] {
  const minhas = l.filter((f) => f.id === pedida || (f.areas ?? [f.area]).some((a) => areas.includes(a)));
  return minhas.length ? minhas : l;
}
/** O servidor manda todas. Escala de humor não é ferramenta de quem atende bicho: fica o que é da área da pessoa e da casa. */
export function fichasDe(todas: Ficha[], minha: AreaId | null, ordem: AreaId[]): Ficha[] {
  const vez = (f: Ficha): number => {
    const de = f.areas ?? [f.area];
    if (minha && de.includes(minha)) return de[0] === minha ? 0 : 1;
    const k = ordem.findIndex((a) => de.includes(a));
    return k < 0 ? -1 : k + 2;
  };
  const dela = todas.filter((f) => vez(f) >= 0).sort((a, b) => vez(a) - vez(b));
  return dela.length ? dela : todas;
}
