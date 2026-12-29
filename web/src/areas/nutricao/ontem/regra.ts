import { semAcento } from '../../../nucleo/texto';
import type { Alimento } from '../tipos';
import { comQuanto, GRAMAS, leQuanto, porcaoDe } from '../regra';

/** Um pedaço do que a pessoa contou: quanto, em que medida e o quê. */
export interface Dito { nome: string; quanto: number | null; medida: string | null }
export interface RefeicaoDita { nome: string; hora: string | null; itens: Dito[] }
const REFEICOES: [RegExp, string, string][] = [
  [/^(cafe da manha|desjejum|de manha|cafe(?=\s*:))/, 'Café da manhã', '07:30'], [/^(lanche da manha|colacao)/, 'Lanche da manhã', '10:00'], [/^(almoco|no almoco)/, 'Almoço', '12:30'],
  [/^(lanche da tarde|cafe da tarde|a tarde|de tarde|lanche)/, 'Lanche da tarde', '16:00'], [/^(jantar|janta|no jantar|na janta|a noite|de noite)/, 'Jantar', '19:30'], [/^(ceia|antes de dormir)/, 'Ceia', '21:30'],
];
const NUMEROS: Record<string, number> = { um: 1, uma: 1, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, oito: 8, dez: 10, meio: 0.5, meia: 0.5 };
const MEDIDA = /^(colher(?:es)?(?: de (?:sopa|cha|sobremesa|servir|cafe))?|fatias?|copos?(?: americanos?)?|xicaras?|conchas?|unidades?|escumadeiras?|pedacos?|pratos?|latas?|potes?|gramas?|g|ml|barras?|punhados?|folhas?|ramos?|pegadores?|pires|canecas?|garrafas?)(?=\s|$)/;
const singular = (m: string): string => m.replace(/^(colher|pegador)es/, '$1').replace(/^(\S+?)s(?= |$)/, (x, a: string) => (x === 'pires' ? x : a));

/** "2 colheres de sopa de arroz" vira 2, "colher de sopa" e "arroz". O nome fica como a pessoa escreveu. */
export function leDito(t: string): Dito | null {
  let s = t.trim().replace(/^(?:e|com|mais|comeu|tomou|bebeu|comi|tomei|bebi)\s+/i, '');
  let quanto: number | null = null, medida: string | null = null;
  const n = /^(\d+\s+\d+\/\d+|\d+\/\d+|\d+(?:[.,]\d+)?)\s*/.exec(s);
  const p = /^(\S+)\s+/.exec(s);
  if (n) [quanto, s] = [leQuanto(n[1]!), s.slice(n[0].length)];
  else if (p && NUMEROS[semAcento(p[1]!)]) [quanto, s] = [NUMEROS[semAcento(p[1]!)]!, s.slice(p[0].length)];
  const m = MEDIDA.exec(semAcento(s));
  if (m && quanto) {
    medida = singular(m[0]);
    if (/^(g|grama|ml)$/.test(medida)) medida = GRAMAS;
    s = s.slice(m[0].length);
    const meia = /^\s+e meia?o?(?=\s)/i.exec(s);
    if (meia) [quanto, s] = [quanto + 0.5, s.slice(meia[0].length)];
    s = s.replace(/^\s+(?:de|do|da)\s+/i, ' ');
  }
  s = s.trim();
  return s.length > 1 ? { nome: s, quanto, medida } : null;
}
/** O dia contado em frases: a refeição abre com o nome dela, e a comida vem separada por vírgula, "e" ou linha. */
export function leDia(texto: string): RefeicaoDita[] {
  const r: RefeicaoDita[] = [];
  let vez: RefeicaoDita | null = null;
  for (const bruto of texto.split(/[\n;]|\.(?!\d)|,(?!\d)|\s+e\s+(?!mei[ao]\b)/i)) {
    let s = bruto.trim();
    if (!s) continue;
    const q = REFEICOES.find(([x]) => x.test(semAcento(s)));
    if (q) {
      s = s.slice(q[0].exec(semAcento(s))![0].length);
      const h = /^\s*,?\s*(?:[àa]s\s+)?(\d{1,2})(?:h|:)(\d{2})?/i.exec(s);
      if (h && Number(h[1]) < 24) s = s.slice(h[0].length);
      vez = r.find((x) => x.nome === q[1]) ?? null;
      if (!vez) r.push((vez = { nome: q[1], hora: h && Number(h[1]) < 24 ? `${h[1]!.padStart(2, '0')}:${h[2] ?? '00'}` : q[2], itens: [] }));
      s = s.replace(/^\s*:\s*/, '');
    }
    const d = leDito(s);
    if (!d) continue;
    if (!vez) r.push((vez = { nome: 'Refeição', hora: null, itens: [] }));
    vez.itens.push(d);
  }
  // Contou o começo do dia sem dizer o nome da refeição, e depois veio o almoço: o que ficou antes é o café da manhã.
  if (r[0]?.nome === 'Refeição' && r[1] && ['Lanche da manhã', 'Almoço'].includes(r[1].nome)) r[0] = { ...r[0], nome: 'Café da manhã', hora: '07:30' };
  return r;
}
/** "pães franceses" vira "pão francês": a tabela escreve no singular. */
export const noSingular = (t: string): string => t.split(' ').map((p) => (p.length < 4 ? p : p.replace(/[õã]es$/i, 'ão').replace(/eses$/i, 'ês').replace(/ns$/i, 'm').replace(/([rz])es$/i, '$1').replace(/([aeiou])s$/i, '$1'))).join(' ');
/** O alimento serve quando o nome dele tem o começo de cada palavra que a pessoa disse. */
export function serve(a: Alimento, nome: string): boolean {
  const n = semAcento(a.nome).split(/[^a-z0-9]+/);
  return semAcento(nome).split(/[^a-z0-9]+/).filter((p) => p.length > 2 && !['com', 'sem', 'dos', 'das'].includes(p)).every((p) => n.some((x) => x.startsWith(p.slice(0, Math.max(3, p.length - 2)))));
}
/** O que se passa no pão, se rega ou se adoça. */
const PASSADO = /^(?:manteiga|margarina|azeite|óleo|açúcar|mel|melado|geléia),/i;
/** Põe a medida dita. `certo` é falso quando a medida não existe para o alimento: o peso fica para a pessoa conferir. */
export function comDito(a: Alimento, d: Dito): { porcao: ReturnType<typeof porcaoDe>; certo: boolean } {
  const p = porcaoDe(a);
  if (d.medida === GRAMAS) return { porcao: { ...p, gramas: d.quanto!, medida: null, quantidade: null }, certo: true };
  const m = d.medida ? a.medidas.find((x) => semAcento(x.nome).startsWith(d.medida!)) : a.medidas.find((x) => /^unidade/i.test(x.nome)) ?? a.medidas[0];
  // Sem medida na tabela o padrão é 100 g. De gordura e açúcar ninguém come isso: entram 10 g, que a pessoa confere.
  if (!m) return { porcao: PASSADO.test(a.nome) ? { ...p, gramas: 10 } : p, certo: false };
  return { porcao: comQuanto({ ...p, medida: m.nome }, a, d.quanto ?? 1), certo: d.quanto !== null };
}
