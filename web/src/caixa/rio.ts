/** O mês do caixa como um rio: o que já passou é água, o que falta é previsão. Tudo em centavos inteiros. */
import type { Centavos, Dia } from '../nucleo/tipos';
import { diasDo, mesDe } from '../dinheiro/mes';
import type { Forma, Lancamento, Mes } from '../dinheiro/tipos';

export interface DiaDoRio {
  dia: Dia;
  entrou: Centavos;
  saiu: Centavos;
  a_entrar: Centavos;
  a_sair: Centavos;
  /** O que sobrou do começo do mês até aqui. Depois de hoje, se tudo o que está previsto acontecer. */
  acumulado: Centavos;
  previsto: boolean;
}
export function rio(itens: Lancamento[], mes: Mes, hoje: Dia): DiaDoRio[] {
  const v = new Map<Dia, DiaDoRio>(diasDo(mes).map((dia) => [dia, { dia, entrou: 0, saiu: 0, a_entrar: 0, a_sair: 0, acumulado: 0, previsto: dia > hoje }]));
  const anda = new Map<Dia, Centavos>();
  const soma = (d: Dia, x: Centavos): void => void anda.set(d, (anda.get(d) ?? 0) + x);
  const amanha = [...v.keys()].find((d) => d > hoje);
  for (const l of itens) {
    const d = v.get(l.dia);
    if (!d || l.situacao === 'cancelado') continue;
    const sinal = l.tipo === 'entrada' ? 1 : -1;
    if (l.situacao === 'confirmado') {
      d[l.tipo === 'entrada' ? 'entrou' : 'saiu'] += l.valor;
      soma(l.dia, sinal * l.valor - l.taxa);
    } else {
      d[l.tipo === 'entrada' ? 'a_entrar' : 'a_sair'] += l.valor;
      // Atrasado ainda não aconteceu: só pode contar de amanhã em diante.
      const quando = l.dia > hoje ? l.dia : amanha;
      if (quando) soma(quando, sinal * l.valor);
    }
  }
  let total = 0;
  for (const d of v.values()) d.acumulado = total += anda.get(d.dia) ?? 0;
  return [...v.values()];
}

export interface Ponto { x: number; y: number }
/** Curva macia que nunca passa do valor de cima nem do de baixo. */
export function curva(p: Ponto[]): string {
  if (!p.length) return '';
  const n = (v: number): string => String(Math.round(v * 10) / 10);
  return p.reduce((s, b, i) => {
    if (!i) return `M${n(b.x)} ${n(b.y)}`;
    const a = p[i - 1]!;
    const m = (a.x + b.x) / 2;
    return `${s}C${n(m)} ${n(a.y)} ${n(m)} ${n(b.y)} ${n(b.x)} ${n(b.y)}`;
  }, '');
}

export const FORMAS: { v: Forma; t: string }[] = [
  { v: 'pix', t: 'Pix' }, { v: 'credito', t: 'Crédito' }, { v: 'debito', t: 'Débito' }, { v: 'dinheiro', t: 'Dinheiro' },
  { v: 'boleto', t: 'Boleto' }, { v: 'convenio', t: 'Convênio' }, { v: 'transferencia', t: 'Transferência' },
];
export const formaDe = (f: string | null): string => FORMAS.find((x) => x.v === f)?.t ?? (f ? nomeCategoria(f) : 'Sem forma');
export const temTaxa = (f: string | null): boolean => f === 'credito' || f === 'debito' || f === 'boleto';
export const CATEGORIAS = {
  entrada: [{ v: 'atendimentos', t: 'Atendimentos' }, { v: 'convenios', t: 'Convênios' }, { v: 'orcamentos', t: 'Orçamentos' }, { v: 'outros', t: 'Outros' }],
  saida: [{ v: 'equipe', t: 'Equipe' }, { v: 'aluguel', t: 'Aluguel e contas' }, { v: 'material', t: 'Material' }, { v: 'impostos', t: 'Impostos' }, { v: 'outros', t: 'Outros' }],
};
const NOMES: Record<string, string> = { ...Object.fromEntries([...CATEGORIAS.entrada, ...CATEGORIAS.saida].map((c) => [c.v, c.t])), cartao: 'Cartão', devolucoes: 'Devoluções', pacotes: 'Pacotes', repasses: 'Repasses', repasse: 'Repasses',
  // As que só o extrato usa.
  contas_da_casa: 'Luz, água e internet', servicos: 'Serviços', emprestimos: 'Empréstimos', retiradas: 'Sócios', fatura: 'Fatura do cartão' };
export const nomeCategoria = (c: string): string => NOMES[c] ?? (c ? c[0]!.toUpperCase() + c.slice(1).replaceAll('_', ' ') : 'Outros');

export type Lado = 'entrou' | 'saiu' | 'a_entrar' | 'a_sair';
export const LADOS: Record<Lado, { t: string; tipo: Lancamento['tipo']; situacao: Lancamento['situacao'] }> = {
  entrou: { t: 'Entrou', tipo: 'entrada', situacao: 'confirmado' },
  a_entrar: { t: 'Falta entrar', tipo: 'entrada', situacao: 'previsto' },
  saiu: { t: 'Saiu', tipo: 'saida', situacao: 'confirmado' },
  a_sair: { t: 'Falta sair', tipo: 'saida', situacao: 'previsto' },
};
export interface Fatia { nome: string; valor: Centavos; itens: Lancamento[] }
/** De onde veio um total: por forma no que já entrou, por categoria no resto. */
export function fatias(itens: Lancamento[], lado: Lado): Fatia[] {
  const { tipo, situacao } = LADOS[lado];
  const v = new Map<string, Fatia>();
  for (const l of itens) {
    if (l.tipo !== tipo || l.situacao !== situacao) continue;
    const nome = lado === 'entrou' ? formaDe(l.forma) : nomeCategoria(l.categoria);
    const f = v.get(nome) ?? { nome, valor: 0, itens: [] };
    f.valor += l.valor;
    f.itens.push(l);
    v.set(nome, f);
  }
  return [...v.values()].sort((a, b) => b.valor - a.valor || a.nome.localeCompare(b.nome, 'pt-BR'));
}
/** O que espera alguém confirmar, do mais atrasado ao mais longe. */
export const esperando = (itens: Lancamento[]): Lancamento[] => itens.filter((l) => l.situacao === 'previsto').sort((a, b) => (a.dia < b.dia ? -1 : a.dia > b.dia ? 1 : b.valor - a.valor));

/** As datas das parcelas, como o servidor faz: mesmo dia nos meses seguintes, e o último quando o mês é curto. */
export function datas(primeira: Dia, n: number): Dia[] {
  const [a, m, d] = primeira.split('-').map(Number) as [number, number, number];
  return Array.from({ length: n }, (_, i) => {
    const t = a * 12 + m - 1 + i;
    const mes = `${Math.floor(t / 12)}-${String((t % 12) + 1).padStart(2, '0')}`;
    const fim = diasDo(mes).length;
    return `${mes}-${String(Math.min(d, fim)).padStart(2, '0')}`;
  });
}
export const doMes = (d: Dia, m: Mes): boolean => mesDe(d) === m;
