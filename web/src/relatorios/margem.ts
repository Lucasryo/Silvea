import { SEM_DADO } from './leitura';
import type { Celula, Relatorio, Tabela } from './tipos';

export interface Pedaco { v: 'sobra' | 'repasse' | 'material' | 'taxa' | 'aberto'; t: string; valor: number }
export interface Fita { nome: string; quantos: number; preco: number; sobra: number | null; /** O que ainda vai ser dividido, quando a sobra não é conhecida. */ resto: number; margem: number | null; pedacos: Pedaco[]; diz: string; tamanho: number }

const num = (v: Celula | undefined): number | null => (typeof v === 'number' ? v : null);
/**
 * Um atendimento de cada procedimento, repartido. A ordem das colunas é a do servidor. Sem o repasse, o resto do preço
 * fica em aberto: a fita mostra o que se sabe e não chama de sobra o que ainda pode ser repasse.
 */
export function fitas(t: Tabela, reais: (v: number) => string): Fita[] {
  return t.linhas.map((l) => {
    const [preco, material, taxa, repasse, sobra] = [2, 3, 4, 5, 6].map((i) => num(l[i]));
    const gasto = (material ?? 0) + (taxa ?? 0) + (repasse ?? 0);
    const pedacos: Pedaco[] = [
      { v: 'sobra', t: 'Sobra', valor: Math.max(0, sobra ?? 0) },
      { v: 'repasse', t: 'Repasse', valor: repasse ?? 0 },
      { v: 'material', t: 'Material', valor: material ?? 0 },
      { v: 'taxa', t: 'Taxa', valor: taxa ?? 0 },
      { v: 'aberto', t: 'Repasse e sobra', valor: sobra === null ? Math.max(0, preco! - gasto) : 0 },
    ];
    const diz = (nome: string, v: number | null | undefined): string[] => (typeof v === 'number' ? [`${nome} ${reais(v)}`] : nome === 'material' ? ['material não lançado'] : []);
    return { nome: String(l[0]), quantos: num(l[1]) ?? 0, preco: preco ?? 0, sobra: sobra ?? null, resto: (preco ?? 0) - gasto, margem: num(l[7]), pedacos: pedacos.filter((p) => p.valor > 0), diz: [...diz('Preço', preco), ...diz('repasse', repasse), ...diz('material', material), ...diz('taxa', taxa)].join(', '), tamanho: Math.max(preco ?? 0, gasto) };
  });
}

/** Uma hora de sala rende diferente em cada coisa. A frase compara quem mais deixa com quem menos deixa. */
export function porHora(t: Tabela, reais: (v: number) => string): string {
  const v = t.linhas.flatMap((l) => { const h = num(l[9]); return h === null ? [] : [{ nome: String(l[0]), h }]; }).sort((a, b) => b.h - a.h);
  const [a, z] = [v[0], v.at(-1)];
  if (!a || !z || v.length < 2 || a.h <= 0 || a.h === z.h) return '';
  const inteiro = (n: number): string => reais(Math.round(n / 100) * 100);
  return `Uma hora de sala com ${a.nome} deixa ${inteiro(a.h)}. Com ${z.nome}, ${z.h < 0 ? `tira ${inteiro(-z.h)}` : inteiro(z.h)}.`;
}

/** Quando não existe repasse, a sobra já é conhecida: o preço menos material e taxa. */
export function semRepasse(r: Relatorio): Relatorio {
  const linhas = r.linhas.map((l) => {
    const preco = num(l[2]);
    if (l[5] !== SEM_DADO || preco === null) return l;
    const sobra = preco - (num(l[3]) ?? 0) - (num(l[4]) ?? 0);
    const sala = num(l[8]);
    return [...l.slice(0, 5), 0, sobra, preco ? Math.round((10_000 * sobra) / preco) : l[7]!, l[8]!, sala ? Math.round((sobra * 60) / sala) : l[9]!];
  });
  return { ...r, linhas, definicoes: r.definicoes.map((d) => (d.startsWith('Repasse:') ? 'Repasse: zero. Uma pessoa só atende e não há regra de repasse, então tudo fica na clínica.' : d)) };
}
