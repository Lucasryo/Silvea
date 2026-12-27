import type { AreaId } from '../tipos';
import type { Dia, Id, Instante } from '../../nucleo/tipos';
import { diaCurto } from '../../nucleo/tempo';

export type Pergunta = 'dor' | 'humor' | 'livre' | null;
export interface Item { id: Id; tipo: 'fazer' | 'registrar'; nome: string; como: string | null; quantas: string | null; dias: number[]; vezes_por_dia: number; pergunta: Pergunta; desde?: Dia }
export interface Resumo { feitos_7d: number; esperados_7d: number; ultimo_em: Instante | null; dor_media_7d: number | null; humor_media_7d: number | null }
/** "3 de 7 em sete dias". Programa que ainda não teve dia nenhum não é zero de zero. */
export const andamento = (p: Pick<Programa, 'de' | 'resumo'>, hoje: Dia): string =>
  p.resumo.esperados_7d ? `${p.resumo.feitos_7d} de ${p.resumo.esperados_7d} em sete dias` : p.de > hoje ? `Começa em ${diaCurto(p.de)}` : p.de === hoje ? 'Começa hoje' : 'Nada para fazer nestes sete dias';
export interface Programa { id: Id; paciente_id: Id; nome: string; situacao: 'andando' | 'encerrado'; de: Dia; ate: Dia | null; itens: Item[]; recado: string | null; encerrado_em: Instante | null; criado_em: Instante; por: { id: Id; nome: string }; versao: number; resumo: Resumo }
export interface Registro { id: Id; item_id: Id; item: string; pergunta: Pergunta; dia: Dia; quando: Instante; vez: number; nota: number | null; texto: string | null }
export interface Modelo { id: Id; area: AreaId | null; nome: string; itens: Item[]; recado: string | null; por: string; versao: number }

const SEM = ['domingo', 'segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado'];
const CURTO = ['dom', 'seg', 'ter', 'qua', 'qui', 'sex', 'sáb'];
const limpo = (t: string): string => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();
const seguidos = (d: number[]): boolean => d.length > 2 && d.every((x, i) => !i || x === d[i - 1]! + 1);
/** "todo dia", "segunda a sexta", "seg, qua e sex". */
export function dizDias(dias: number[]): string {
  const d = [...new Set(dias)].sort((a, b) => a - b);
  if (!d.length || d.length === 7) return 'todo dia';
  if (d.length === 2 && d[0] === 0 && d[1] === 6) return 'no fim de semana';
  if (seguidos(d)) return `${SEM[d[0]!]} a ${SEM[d.at(-1)!]}`;
  const n = d.map((x) => CURTO[x]!);
  return n.length === 1 ? SEM[d[0]!]! : `${n.slice(0, -1).join(', ')} e ${n.at(-1)}`;
}
export const dizVezes = (n: number): string => (n < 2 ? '' : `${n} vezes ao dia`);
export const dizItem = (i: Omit<Item, 'id'>): string => [i.quantas, dizVezes(i.vezes_por_dia), dizDias(i.dias)].filter(Boolean).join(', ');

/**
 * Uma linha vira um item: "Elevar a perna 3x12, 2x ao dia, seg qua e sex, dor?".
 * Só tira da frase o que reconhece. O que não reconhece continua no nome, à vista de quem escreveu.
 */
export function leItem(linha: string): Omit<Item, 'id'> {
  let t = ` ${linha.trim().replace(/\s+/g, ' ')} `;
  const tira = (r: RegExp): RegExpExecArray | null => {
    const m = r.exec(t);
    if (m) t = `${t.slice(0, m.index)} , ${t.slice(m.index + m[0].length)}`;
    return m;
  };
  const doisPontos = t.indexOf(': ');
  const como = doisPontos > 0 ? t.slice(doisPontos + 2).trim() || null : null;
  if (doisPontos > 0) t = `${t.slice(0, doisPontos)} `;
  /** O primeiro pedaço é sempre o nome, mesmo que comece com letra de dia. */
  let vezes = 1;
  const v = tira(/[ ,](\d)\s*(?:x|vezes?)\s*(?:ao|por)\s*dia(?=[ ,.])/i) ?? tira(/[ ,]de\s*(\d{1,2})\s*em\s*\d{1,2}\s*horas?(?=[ ,.])/i);
  if (v) vezes = /em/i.test(v[0]) && /hora/i.test(v[0]) ? Math.round(24 / Number(v[1])) : Number(v[1]);
  vezes = Math.min(6, Math.max(1, vezes || 1));
  const q = tira(/[ ,](\d{1,2})\s*(?:x|s[ée]ries? de|vezes de)\s*(\d{1,3})\s*(s|seg|segundos?|min|minutos?)?(?=[ ,.])/i);
  const m = q ? null : tira(/[ ,](?:por\s*)?(\d{1,3})\s*(segundos?|minutos?|min|passos)(?=[ ,.])/i);
  const unidade = (u?: string): string => (!u ? '' : /^s/i.test(u) ? ' segundos' : ' minutos');
  const quantas = q ? `${q[1]} ${q[1] === '1' ? 'vez' : 'vezes'} de ${q[2]}${unidade(q[3])}` : m ? `${m[1]} ${/^passos/i.test(m[2]!) ? 'passos' : unidade(m[2]).trim()}` : null;
  let pergunta: Pergunta = null;
  const p = tira(/[ ,](dor|humor)\s*\?/i);
  if (p) pergunta = p[1]!.toLowerCase() as 'dor' | 'humor';
  let dias: number[] = [];
  const nomes = 'dom(?:ingo)?|seg(?:unda)?|ter(?:ça|ca)?|qua(?:rta)?|qui(?:nta)?|sex(?:ta)?|s[áa]b(?:ado)?';
  const numero = (n: string): number => CURTO.findIndex((c) => limpo(n).startsWith(limpo(c)));
  if (!tira(/[ ,](?:todos?\s+(?:os\s+)?dias?|diariamente)(?=[ ,.])/i)) {
    const fim = tira(/[ ,](?:no\s+)?(?:fim|final) de semana(?=[ ,.])/i);
    const faixa = fim ? null : tira(new RegExp(`[ ,](?:de\\s+)?(${nomes})\\s+a\\s+(${nomes})(?=[ ,.])`, 'i'));
    if (fim) dias = [0, 6];
    else if (faixa) {
      for (let a = numero(faixa[1]!), i = 0; i < 7; i++, a = (a + 1) % 7) {
        dias.push(a);
        if (a === numero(faixa[2]!)) break;
      }
    } else {
      const lista = tira(new RegExp(`[ ,](?:(?:na|no|às|as|aos)\\s+)?(?:${nomes})(?:(?:\\s*,\\s*|\\s+e\\s+|\\s+)(?:${nomes})(?=[ ,.]))*(?=\\s*(?:[,.]|$))`, 'i'));
      if (lista) dias = lista[0].split(/[ ,]+/).map((x) => (new RegExp(`^(?:${nomes})$`, 'i').test(x) ? numero(x) : -1)).filter((x) => x >= 0);
    }
    dias = [...new Set(dias)].sort((a, b) => a - b);
    if (dias.length === 7) dias = [];
  }
  const nome = t.replace(/\s*,(?:\s*,)*\s*/g, ', ').replace(/^[\s,]+|[\s,.]+$/g, '');
  const tipo = /^(anot|escrev|registr|di[áa]rio)/i.test(nome) ? 'registrar' : 'fazer';
  return { tipo, nome: nome.charAt(0).toUpperCase() + nome.slice(1), como, quantas, dias, vezes_por_dia: vezes, pergunta };
}

const diaDaSemana = (d: Dia): number => new Date(`${d}T12:00:00Z`).getUTCDay();
export interface Casa { dia: Dia; feitas: number; cabem: number; nota: number | null }
/** Uma linha por item e uma casa por dia. Dia em que o item não cabia fica vazio, e não como falta. */
export function semana(p: Programa, regs: Registro[], dias: Dia[]): { i: Item; casas: Casa[] }[] {
  return p.itens.map((i) => ({
    i,
    casas: dias.map((dia) => {
      const r = regs.filter((x) => x.item_id === i.id && x.dia === dia);
      const notas = r.map((x) => x.nota).filter((n) => n !== null);
      const cabe = dia >= (i.desde ?? p.de) && dia >= p.de && (!p.ate || dia <= p.ate) && (!i.dias.length || i.dias.includes(diaDaSemana(dia)));
      return { dia, feitas: r.length, cabem: cabe ? i.vezes_por_dia : 0, nota: notas.length ? Math.round(notas.reduce((a, b) => a + b, 0) / notas.length) : null };
    }),
  }));
}
