import { SEM_DADO } from './leitura';
import type { Celula, Tabela } from './tipos';

export interface Pedaco { v: 'sobra' | 'repasse' | 'material' | 'taxa' | 'aberto'; t: string; valor: number }
export interface Fita { nome: string; quantos: number; preco: number; sobra: number | null; margem: number | null; pedacos: Pedaco[]; diz: string; tamanho: number }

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
    const diz = (nome: string, v: number | null | undefined): string => `${nome} ${v === null || v === undefined ? SEM_DADO : reais(v)}`;
    return { nome: String(l[0]), quantos: num(l[1]) ?? 0, preco: preco ?? 0, sobra: sobra ?? null, margem: num(l[7]), pedacos: pedacos.filter((p) => p.valor > 0), diz: [diz('Preço', preco), diz('repasse', repasse), diz('material', material), diz('taxa', taxa)].join(', '), tamanho: Math.max(preco ?? 0, gasto) };
  });
}
