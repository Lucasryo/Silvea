import type { Alimento, Item, Nutrientes, Porcao, Refeicao } from './tipos';

export const MACROS = [['proteina', 'Proteína'], ['carbo', 'Carboidrato'], ['gordura', 'Gordura']] as const;
export const NOMES: Record<string, [string, string]> = {
  kcal: ['caloria', 'kcal'], proteina: ['proteína', 'g'], carbo: ['carboidrato', 'g'], gordura: ['gordura', 'g'], fibra: ['fibra', 'g'], sodio: ['sódio', 'mg'], colesterol: ['colesterol', 'mg'], calcio: ['cálcio', 'mg'],
  magnesio: ['magnésio', 'mg'], fosforo: ['fósforo', 'mg'], ferro: ['ferro', 'mg'], potassio: ['potássio', 'mg'], zinco: ['zinco', 'mg'], vitamina_c: ['vitamina C', 'mg'],
};
export interface Conta { v: Nutrientes; sem: Record<string, string[]> }
/** Soma o que a fonte mediu, e guarda de quem faltou o número: ausência não vira zero escondido. */
export function soma(itens: Pick<Porcao, 'alimento_id' | 'gramas' | 'nome'>[], acha: (id: string) => Alimento | undefined): Conta {
  const v: Nutrientes = {}, sem: Record<string, string[]> = {};
  for (const i of itens) {
    const a = acha(i.alimento_id);
    if (!a) continue;
    for (const k of Object.keys(NOMES)) {
      const n = a.por_100g[k];
      if (n === undefined || n === null) (sem[k] ??= []).push(i.nome || a.nome);
      else v[k] = (v[k] ?? 0) + (n * i.gramas) / 100;
    }
  }
  return { v, sem };
}
export const todos = (r: Refeicao[]): Item[] => r.flatMap((x) => x.itens);

/** "2", "1,5", "1/2", "1 1/2": como se escreve medida de cozinha. Nulo quando não dá para ler. */
export function leQuanto(t: string): number | null {
  const s = t.trim().replace(',', '.');
  const f = /^(?:(\d+)\s+)?(\d+)\/(\d+)$/.exec(s);
  const n = f ? Number(f[1] ?? 0) + Number(f[2]) / Number(f[3]) : /^\d*\.?\d+$/.test(s) ? Number(s) : NaN;
  return Number.isFinite(n) && n > 0 && n <= 20000 ? n : null;
}
/** "7", "0730", "7:30": a hora da refeição. `null` tira a hora, e `undefined` é o que não dá para ler. */
export function leHora(t: string): string | null | undefined {
  const s = t.trim().replace(/h$/i, '');
  if (!s) return null;
  const m = /^(\d{1,2})(?:\s*[:h.]\s*(\d{2}))?$/i.exec(s) ?? /^(\d{1,2})(\d{2})$/.exec(s);
  const h = Number(m?.[1]), min = Number(m?.[2] ?? 0);
  return m && h < 24 && min < 60 ? `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}` : undefined;
}
/** Alimento que é a própria alergia não se repete: "Amendoim está no plano", e não "Amendoim tem amendoim". */
export const temNele = (alimento: string, por: string): string => (alimento.toLowerCase().split(/[ ,]/)[0] === por.toLowerCase().split(/[ ,]/)[0] ? `${alimento} está no plano` : `${alimento} tem ${por.toLowerCase()}`);
const FRACAO: [number, string][] = [[0.25, '1/4'], [1 / 3, '1/3'], [0.5, '1/2'], [2 / 3, '2/3'], [0.75, '3/4']];
export function escreveQuanto(n: number): string {
  const i = Math.floor(n), r = n - i;
  const f = FRACAO.find(([v]) => Math.abs(v - r) < 0.02);
  if (f && i < 10) return i ? `${i} ${f[1]}` : f[1];
  return n.toLocaleString('pt-BR', { maximumFractionDigits: 1 });
}
const plural = (p: string): string => (/ão$/.test(p) ? p.replace(/ão$/, 'ões') : /m$/.test(p) ? p.replace(/m$/, 'ns') : /[rz]$/.test(p) ? `${p}es` : /s$/.test(p) ? p : `${p}s`);
/** Só o que vem antes do "de" vai para o plural: "2 colheres de sopa", "3 unidades médias". */
export function medidaNo(n: number, medida: string): string {
  if (n < 2) return medida;
  const [frente, ...resto] = medida.split(/(?= d[aeo]s? | com | \()/);
  return frente!.split(' ').map(plural).join(' ') + resto.join('');
}
export const emGramas = (g: number): string => `${g.toLocaleString('pt-BR', { maximumFractionDigits: g < 10 ? 1 : 0 })} g`;
export const quantoDe = (p: Pick<Porcao, 'quantidade' | 'medida' | 'gramas'>): string => (p.medida && p.quantidade ? `${escreveQuanto(p.quantidade)} ${medidaNo(p.quantidade, p.medida)}` : emGramas(p.gramas));

export const GRAMAS = 'g';
/** Um alimento que entra já vem na primeira medida caseira dele. Sem medida nenhuma, cem gramas. */
export function porcaoDe(a: Alimento): Porcao {
  const m = a.medidas[0];
  return { alimento_id: a.id, nome: a.nome, gramas: m?.gramas ?? 100, medida: m?.nome ?? null, quantidade: m ? 1 : null };
}
export function comQuanto<T extends Porcao>(p: T, a: Alimento | undefined, n: number): T {
  const m = a?.medidas.find((x) => x.nome === p.medida) ?? (p.medida && p.quantidade ? { nome: p.medida, gramas: p.gramas / p.quantidade } : undefined);
  return m ? { ...p, quantidade: n, gramas: Math.round(m.gramas * n * 10) / 10 } : { ...p, gramas: n, medida: null, quantidade: null };
}
/** Trocar de medida guarda o peso: 2 fatias de 25 viram 50 g, e 50 g viram 1 unidade de 50. */
export function comMedida<T extends Porcao>(p: T, a: Alimento | undefined, medida: string): T {
  const m = a?.medidas.find((x) => x.nome === medida);
  if (!m) return { ...p, medida: null, quantidade: null, gramas: Math.round(p.gramas) };
  const n = Math.max(0.25, Math.round((p.gramas / m.gramas) * 4) / 4);
  return { ...p, medida: m.nome, quantidade: n, gramas: Math.round(m.gramas * n * 10) / 10 };
}
/** O que muda na troca, só o que se nota: meio grama não é notícia. */
export function dizDiferenca(d: Nutrientes): string {
  const p = MACROS.flatMap(([k, n]) => { const v = d[k]; return v === undefined || Math.abs(v) < 1 ? [] : [`${v > 0 ? '+' : '-'}${Math.abs(Math.round(v))} g de ${n.toLowerCase()}`]; });
  return p.length ? p.join(', ') : 'quase igual';
}
export const COMUNS: [string, string][] = [['Café da manhã', '07:30'], ['Lanche da manhã', '10:00'], ['Almoço', '12:30'], ['Lanche da tarde', '16:00'], ['Jantar', '19:30'], ['Ceia', '21:30']];
export const porHora = <T extends { hora: string | null }>(l: T[]): T[] => l.map((x, i) => ({ x, i })).sort((a, b) => (a.x.hora ?? '99').localeCompare(b.x.hora ?? '99') || a.i - b.i).map(({ x }) => x);
/** A lista de compras em texto, para colar numa mensagem. */
export const comprasEmTexto = (g: { nome: string; itens: Porcao[] }[], dias: number): string => [`Compras para ${dias === 1 ? '1 dia' : `${dias} dias`}`, ...g.map((x) => `\n${x.nome}\n${x.itens.map((i) => `- ${i.nome}: ${i.medida && i.quantidade ? `${quantoDe(i)}, ${emGramas(i.gramas)}` : pesoDe(i.gramas)}`).join('\n')}`)].join('\n');
export const pesoDe = (g: number): string => (g >= 1000 ? `${(g / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} kg` : emGramas(g));
