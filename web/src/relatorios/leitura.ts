import { reais } from '../nucleo/dinheiro';
import { MESES, diaCheio, diaCurto, duracao, segunda, somaDias } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
import { mesDe, nomeMes, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
import type { Celula, Coluna, Forma, Periodo, Rdo, Tabela } from './tipos';

const INTEIRO = new Intl.NumberFormat('pt-BR');
const UMA = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 });

/** Do jeito que a pessoa lê. Vazio é "não existe", nunca zero. */
export function mostra(f: Forma, v: Celula): string {
  if (v === null) return '';
  if (typeof v === 'string') return f === 'dia' ? diaCheio(v) : v;
  if (f === 'dinheiro') return reais(v);
  if (f === 'porcento') return `${UMA.format(v / 100)}%`;
  if (f === 'minutos') return duracao(v);
  return INTEIRO.format(v);
}
/** Na planilha o nome diz a unidade; na tela o valor já diz. */
export const cabeca = (c: Coluna): string => c.nome.replace(/, em minutos$/, '');
export const ehNumero = (c: Coluna): boolean => c.tipo !== 'texto' && c.tipo !== 'dia' && c.tipo !== 'hora';

export type Pronto = 'hoje' | 'ontem' | 'semana' | 'mes' | 'passado' | 'noventa' | 'ano';
export const PRONTOS: { v: Pronto; t: string }[] = [
  { v: 'hoje', t: 'hoje' }, { v: 'ontem', t: 'ontem' }, { v: 'semana', t: 'esta semana' }, { v: 'mes', t: 'este mês' },
  { v: 'passado', t: 'mês passado' }, { v: 'noventa', t: 'últimos 90 dias' }, { v: 'ano', t: 'este ano' },
];
export function periodo(p: Pronto, hoje: Dia): Periodo {
  const m = mesDe(hoje);
  switch (p) {
    case 'hoje': return { de: hoje, ate: hoje };
    case 'ontem': return { de: somaDias(hoje, -1), ate: somaDias(hoje, -1) };
    case 'semana': return { de: segunda(hoje), ate: hoje };
    case 'mes': return { de: primeiroDia(m), ate: hoje };
    case 'passado': return { de: primeiroDia(somaMes(m, -1)), ate: ultimoDia(somaMes(m, -1)) };
    case 'noventa': return { de: somaDias(hoje, -89), ate: hoje };
    case 'ano': return { de: `${hoje.slice(0, 4)}-01-01`, ate: hoje };
  }
}
const dias = (p: Periodo): number => Math.round((Date.parse(p.ate) - Date.parse(p.de)) / 86_400_000) + 1;
export const cabe = (p: Periodo): boolean => p.de <= p.ate && dias(p) <= 400;

const curto = (d: Dia, hoje: Dia): string => (d.slice(0, 4) === hoje.slice(0, 4) ? diaCurto(d) : diaCheio(d));
export function dizPeriodo(p: Periodo, hoje: Dia): string {
  // Em dia 1, "este mês" e "hoje" são o mesmo: o primeiro da lista ganha.
  const pronto = PRONTOS.find((x) => {
    const q = periodo(x.v, hoje);
    return q.de === p.de && q.ate === p.ate;
  });
  if (pronto) return pronto.t;
  if (p.de === p.ate) return `dia ${curto(p.de, hoje)}`;
  const m = mesDe(p.de);
  if (p.de === primeiroDia(m) && p.ate === ultimoDia(m)) return `${nomeMes(m)}${m.slice(0, 4) === hoje.slice(0, 4) ? '' : ` de ${m.slice(0, 4)}`}`;
  return `de ${curto(p.de, hoje)} a ${curto(p.ate, hoje)}`;
}
/** O pedaço de tempo igual, logo antes. Mês compara com o mesmo pedaço do mês anterior, o resto com os dias de antes. */
export function antesDe(p: Periodo): Periodo {
  const m = mesDe(p.de);
  if (p.de === primeiroDia(m) && mesDe(p.ate) === m) {
    const a = somaMes(m, -1);
    const fim = ultimoDia(a);
    const mesmo = `${a}-${p.ate.slice(8)}`;
    return { de: primeiroDia(a), ate: p.ate === ultimoDia(m) || mesmo > fim ? fim : mesmo };
  }
  return { de: somaDias(p.de, -dias(p)), ate: somaDias(p.de, -1) };
}
export function dizAntes(p: Periodo): string {
  const m = mesDe(p.de);
  if (p.de === p.ate) return `no dia ${diaCurto(p.de)}`;
  if (p.de === primeiroDia(m) && p.ate === ultimoDia(m)) return `em ${nomeMes(m)}`;
  if (p.de === primeiroDia(m) && mesDe(p.ate) === m) return `até ${Number(p.ate.slice(8))} de ${MESES[Number(m.slice(5)) - 1]}`;
  return `de ${diaCurto(p.de)} a ${diaCurto(p.ate)}`;
}
/** `12% a mais que`, `3% a menos que`, `igual a`. Sem antes não há comparação. Porcentagem e nota comparam por diferença. */
export function contra(f: Forma, agora: Celula, antes: Celula): string {
  if (typeof agora !== 'number' || typeof antes !== 'number') return '';
  if (agora === antes) return 'igual a';
  if (f === 'porcento') return `era ${mostra(f, antes)}`;
  if (antes <= 0) return '';
  const p = Math.round((Math.abs(agora - antes) / antes) * 100);
  return p === 0 ? 'quase igual a' : p >= 300 ? `${UMA.format(agora / antes)} vezes` : `${p}% a ${agora > antes ? 'mais' : 'menos'} que`;
}

/** As primeiras colunas de texto dizem de quem é a linha. */
export function chave(t: Tabela, l: Celula[]): string {
  let n = t.colunas.findIndex(ehNumero);
  if (n < 1) n = 1;
  return l.slice(0, n).join('\u0001');
}
/** A coluna que vira água: dinheiro antes de contagem, e só quando somar faz sentido. */
export function principal(t: Tabela): number {
  if (!t.total || t.colunas[0]?.tipo !== 'texto') return -1;
  const tem = (f: Forma): number => t.colunas.findIndex((c, i) => c.tipo === f && t.total![i] !== null && (t.total![i] as number) > 0);
  const d = tem('dinheiro');
  return d >= 0 ? d : tem('numero');
}
export function ordena(t: Tabela, i: number, desce: boolean): Celula[][] {
  if (i < 0) return t.linhas;
  const s = desce ? -1 : 1;
  return t.linhas.toSorted((a, b) => {
    const [x, y] = [a[i] ?? null, b[i] ?? null];
    if (x === y) return 0;
    // Vazio vai para o fim nos dois sentidos.
    if (x === null) return 1;
    if (y === null) return -1;
    return s * (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'pt-BR'));
  });
}

/** De que relatório cada linha do dia saiu. */
export const DE_ONDE: Record<string, string> = {
  marcados: 'atendimentos', atendidos: 'atendimentos', faltas: 'atendimentos', cancelados: 'cancelamentos', encaixes: 'atendimentos', primeira_vez: 'atendimentos',
  ocupacao: 'atendimentos', recebido: 'recebido', taxas: 'recebido', saiu: 'saidas', a_receber: 'a_receber', estornos: 'estornos', estornado: 'estornos',
  descontos: 'orcamentos', produzido: 'producao', glosado: 'producao', novos: 'novos', opinioes: 'opiniao', nps: 'opiniao',
};
export const valor = (r: Rdo, c: string): number | null => r.numeros.find((n) => n.chave === c)?.dia ?? null;
export type Gota = 'atendido' | 'faltou' | 'espera' | 'cancelado';
/** Um horário, uma gota. */
export function gotas(r: Rdo): Record<Gota, number> {
  const n = (c: string): number => valor(r, c) ?? 0;
  return { atendido: n('atendidos'), faltou: n('faltas'), espera: Math.max(0, n('marcados') - n('atendidos') - n('faltas')), cancelado: n('cancelados') };
}
export function mancheteDoDia(r: Rdo): string {
  const m = valor(r, 'marcados');
  const g = gotas(r);
  const entrou = valor(r, 'recebido');
  if (m === null) return entrou === null ? 'O dia' : entrou ? `Entrou ${reais(entrou)}` : 'Nada entrou ainda';
  if (!m) return r.dia === r.hoje ? 'Ninguém marcado hoje' : 'Dia sem atendimento';
  if (r.dia === r.hoje && g.espera) return g.atendido ? `${g.atendido} de ${m} já atendidos` : `${m} ${m === 1 ? 'pessoa marcada' : 'pessoas marcadas'}, ninguém atendido ainda`;
  return g.atendido === m ? (m === 1 ? 'A única pessoa marcada veio' : `As ${m} pessoas marcadas vieram`) : `${g.atendido} de ${m} atendidos`;
}
export function apoioDoDia(r: Rdo): string {
  const e = valor(r, 'recebido');
  const s = valor(r, 'saiu');
  const partes: string[] = [];
  if (e !== null && valor(r, 'marcados') !== null) partes.push(s ? `Entrou ${reais(e)} e saiu ${reais(s)}.` : e ? `Entrou ${reais(e)}.` : 'Nenhum dinheiro confirmado.');
  else if (s) partes.push(`Saiu ${reais(s)}.`);
  const o = valor(r, 'ocupacao');
  if (o !== null) partes.push(`${mostra('porcento', Math.round(o / 100) * 100)} da agenda ocupada.`);
  return partes.join(' ');
}
const ALVO: Record<string, string> = { caixa: 'um lançamento do caixa', lancamento: 'um lançamento do caixa', compromisso: 'um horário', producao: 'um atendimento lançado' };
export const fezO = (acao: string, alvo: string): string => `${acao.replaceAll('_', ' ')} ${ALVO[alvo] ?? 'um registro'}`;

/** Os três grupos da nota: até 6, 7 e 8, 9 e 10. */
export const grupos = (notas: number[]): [number, number, number] => {
  const s = (a: number, b: number): number => notas.slice(a, b).reduce((t, n) => t + n, 0);
  return [s(0, 7), s(7, 9), s(9, 11)];
};
export function mancheteDaOpiniao(notas: number[]): string {
  const [ruim, , bom] = grupos(notas);
  const n = notas.reduce((t, x) => t + x, 0);
  if (!n) return 'Ninguém respondeu ainda';
  // Com pouca gente, "de cada 100" finge uma certeza que não existe.
  if (n < 20) return `${bom} de ${n} ${n === 1 ? 'recomendaria' : 'recomendariam'}`;
  const p = (x: number): number => Math.round((x / n) * 100);
  return `De cada 100, ${p(bom)} recomendariam e ${p(ruim)} saíram insatisfeitos`;
}
