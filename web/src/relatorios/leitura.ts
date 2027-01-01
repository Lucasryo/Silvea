import { naFala, pal } from '../areas/palavras.svelte';
import { reais } from '../nucleo/dinheiro';
import { MESES, diaCheio, diaCurto, duracao, segunda, somaDias } from '../nucleo/tempo';
import { semAcento } from '../nucleo/texto';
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

const ehDia = (t: string | null): t is Dia => /^\d{4}-\d\d-\d\d$/.test(t ?? '');
/** O período que veio no endereço, se vale. */
export function periodoDoEndereco(q: URLSearchParams): Periodo | null {
  const [de, ate] = [q.get('de'), q.get('ate')];
  return ehDia(de) && ehDia(ate) && cabe({ de, ate }) ? { de, ate } : null;
}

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
/** Dentro de uma frase: "nada no mês passado", "ninguém respondeu nos últimos 90 dias". */
export function noPeriodo(p: Periodo, hoje: Dia): string {
  const t = dizPeriodo(p, hoje);
  if (/^est[ae] /.test(t)) return `n${t}`;
  if (/^(mês|dia) /.test(t)) return `no ${t}`;
  if (t.startsWith('últimos')) return `nos ${t}`;
  return t === 'hoje' || t === 'ontem' || t.startsWith('de ') ? t : `em ${t}`;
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
/** `12% a mais que`, `3% a menos que`, `4 vezes o que foi`, `igual a`. Sem antes não há comparação. Porcentagem e nota comparam por diferença. */
export function contra(f: Forma, agora: Celula, antes: Celula): string {
  if (typeof agora !== 'number' || typeof antes !== 'number') return '';
  if (agora === antes) return 'igual a';
  if (f === 'porcento') return `era ${mostra(f, antes)}`;
  if (antes <= 0) return '';
  const p = Math.round((Math.abs(agora - antes) / antes) * 100);
  return p === 0 ? 'quase igual a' : p >= 300 ? `${UMA.format(agora / antes)} vezes o que foi` : `${p}% a ${agora > antes ? 'mais' : 'menos'} que`;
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
/** A conta que faltou uma parte. O servidor manda a frase no lugar do número. */
export const SEM_DADO = 'sem dado';
/** As colunas em que ninguém tem número. Uma parede de "sem dado" não informa: a coluna sai e o rodapé diz o nome dela. */
export const vazias = (t: Tabela): number[] => (t.linhas.length ? t.colunas.flatMap((_, i) => (t.linhas.every((l) => l[i] === SEM_DADO) ? [i] : [])) : []);
export function ordena(t: Tabela, i: number, desce: boolean): Celula[][] {
  if (i < 0) return t.linhas;
  const s = desce ? -1 : 1;
  // "22/12/2026 09:30" em ordem de letra não é ordem de tempo.
  const v = (c: Celula | undefined): Celula => (c === SEM_DADO ? null : t.colunas[i]!.tipo === 'hora' && typeof c === 'string' ? c.replace(/^(\d\d)\/(\d\d)\/(\d{4})/, '$3-$2-$1') : (c ?? null));
  return t.linhas.toSorted((a, b) => {
    const [x, y] = [v(a[i]), v(b[i])];
    if (x === y) return 0;
    // Vazio vai para o fim nos dois sentidos.
    if (x === null) return 1;
    if (y === null) return -1;
    return s * (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'pt-BR'));
  });
}

const RECOMENDA = 'de recomendação';
/** O número que apresenta um relatório no catálogo. O que não está aqui usa a primeira coluna de dinheiro ou de contagem. */
const VITRINE: Record<string, { coluna?: string; nome?: string; linhas?: [string, string] }> = {
  a_receber: { nome: 'em aberto' }, receita_saude: { nome: 'a lançar' }, orcamentos: { nome: 'em orçamentos' }, equipe: { nome: 'registros' },
  faltas: { linhas: ['falta', 'faltas'] }, novos: { linhas: ['paciente', 'pacientes'] }, sumidos: { linhas: ['paciente', 'pacientes'] },
  estoque: { linhas: ['item', 'itens'] }, estornos: { linhas: ['cancelado', 'cancelados'] }, devolucoes: { linhas: ['devolução', 'devoluções'] }, opiniao: { coluna: 'Quanto recomendaria a clínica', nome: RECOMENDA }, espera: { coluna: 'Atraso' },
};
const somaDe = (v: Celula[][], i: number): number => v.reduce((s, l) => s + (typeof l[i] === 'number' ? l[i] : 0), 0);
export interface Vitrine { tipo: Forma; valor: number; nome: string; i: number }
/** A margem apresenta quem deixa mais: por hora de sala, senão por atendimento, senão o que sobra antes do repasse. */
function melhor(t: Tabela): Vitrine | null {
  for (const [i, diz] of [[9, 'por hora com '], [6, 'em cada '], [2, 'antes do repasse, com ']] as const) {
    const de = (l: Celula[]): number => (i === 2 ? Number(l[2]) - (typeof l[3] === 'number' ? l[3] : 0) - Number(l[4]) : Number(l[i]));
    const l = t.linhas.filter((x) => typeof x[i] === 'number').sort((a, b) => de(b) - de(a))[0];
    if (l) return { tipo: 'dinheiro', valor: Math.round(de(l) / 100) * 100, nome: `${diz}${l[0]}`, i };
  }
  return null;
}
export function vitrine(id: string, t: Tabela): Vitrine {
  const topo = id === 'margem' && melhor(t);
  if (topo) return topo;
  if (id === 'margem') return { tipo: 'numero', valor: 0, nome: 'procedimentos', i: -1 };
  const v = VITRINE[id];
  if (!v?.linhas) {
    const posta = v?.coluna ? t.colunas.findIndex((c) => c.nome === v.coluna && t.total) : -1;
    const soma = (n: number): number => Number(t.total ? t.total[n] : somaDe(t.linhas, n));
    const moedas = t.colunas.flatMap((c, n) => (c.tipo === 'dinheiro' && (t.total ? t.total[n] !== null : !t.cortada) ? [n] : []));
    // Só com saídas na tela, "entrou R$ 0" não apresenta nada: vale a primeira coluna que tem valor.
    const dinheiro = moedas.find((n) => soma(n) > 0) ?? moedas[0] ?? -1;
    const i = posta >= 0 ? posta : dinheiro >= 0 ? dinheiro : t.total ? t.colunas.findIndex((c, n) => c.tipo === 'numero' && t.total![n] !== null) : -1;
    const x = i < 0 ? null : t.total ? t.total[i] : somaDe(t.linhas, i);
    if (typeof x === 'number') return { tipo: t.colunas[i]!.tipo, valor: x, nome: v?.nome ?? cabeca(t.colunas[i]!).toLowerCase(), i };
  }
  const n = t.linhas.length;
  return { tipo: 'numero', valor: n, nome: `${naFala((v?.linhas ?? ['linha', 'linhas'])[n === 1 ? 0 : 1]!)}${t.cortada ? ' ou mais' : ''}`, i: -1 };
}
/** A vitrine contra a de antes. Nota não se compara por porcentagem, e nomes diferentes não se comparam. */
export function compara(v: Vitrine, antes: Vitrine | null | undefined): string {
  if (!antes || antes.nome.replace(/s$/, '') !== v.nome.replace(/s$/, '')) return '';
  return v.nome === RECOMENDA ? (v.valor === antes.valor ? 'igual a' : `era ${mostra(v.tipo, antes.valor)}`) : contra(v.tipo, v.valor, antes.valor);
}
/** O perfil do relatório em poucas barras: por dia quando a linha tem dia, da maior para a menor quando não tem. De 0 a 1. */
export function perfil(t: Tabela, i: number, p: Periodo): number[] {
  const peso = (l: Celula[]): number => (i < 0 ? 1 : typeof l[i] === 'number' ? Math.max(0, l[i]) : 0);
  const c = t.colunas[0]?.tipo;
  let v: number[];
  if (c === 'dia' || c === 'hora') {
    const n = Math.min(14, dias(p));
    v = Array<number>(n).fill(0);
    for (const l of t.linhas) {
      const d = diaDaCelula(l[0] ?? null);
      if (!d) continue;
      const k = Math.floor(((Date.parse(d) - Date.parse(p.de)) / 86_400_000 / dias(p)) * n);
      if (k >= 0 && k < n) v[k]! += peso(l);
    }
  } else {
    const k = i >= 0 ? i : t.colunas.findIndex((x) => x.tipo === 'numero');
    if (k < 0) return [];
    v = t.linhas.map((l) => (typeof l[k] === 'number' ? Math.max(0, l[k]) : 0)).sort((a, b) => b - a).slice(0, 10);
  }
  const m = Math.max(...v, 0);
  return m && v.length > 1 ? v.map((x) => x / m) : [];
}
const diaDaCelula = (v: Celula): Dia | null => {
  const t = String(v ?? '');
  const br = /^(\d\d)\/(\d\d)\/(\d{4})/.exec(t);
  return br ? `${br[3]}-${br[2]}-${br[1]}` : /^\d{4}-\d\d-\d\d/.exec(t)?.[0] ?? null;
};

/** Colunas de texto com poucos nomes repetidos servem de filtro. */
export function filtraveis(t: Tabela): { i: number; nome: string; v: { v: string; n: number }[] }[] {
  if (t.linhas.length < 6) return [];
  return t.colunas.flatMap((c, i) => {
    if (c.tipo !== 'texto') return [];
    const n = new Map<string, number>();
    for (const l of t.linhas) if (l[i]) n.set(String(l[i]), (n.get(String(l[i])) ?? 0) + 1);
    return n.size > 1 && n.size <= 14 && n.size <= t.linhas.length * 0.6 ? [{ i, nome: cabeca(c), v: [...n].map(([v, n]) => ({ v, n })).sort((a, b) => b.n - a.n) }] : [];
  }).slice(0, 3);
}
/** A mesma tabela com menos linhas. A soma só refaz a coluna em que somar as linhas dava o total: taxa e pessoa repetida ficam vazias. */
export function recorta(t: Tabela, texto: string, so: Record<number, string[]>): Tabela {
  const p = semAcento(texto).split(/\s+/).filter(Boolean);
  const cols = Object.entries(so).filter(([, v]) => v.length);
  if (!p.length && !cols.length) return t;
  const linhas = t.linhas.filter((l) => cols.every(([i, v]) => v.includes(String(l[+i] ?? ''))) && (!p.length || p.every((x) => l.some((c, i) => c !== null && semAcento(mostra(t.colunas[i]!.tipo, c)).includes(x)))));
  const total = t.total && t.total.map((x, i) => (typeof x === 'number' && somaDe(t.linhas, i) === x ? somaDe(linhas, i) : i === 0 ? x : null));
  return { ...t, linhas, total };
}

/** De que relatório cada linha do dia saiu. */
export const DE_ONDE: Record<string, string> = {
  marcados: 'atendimentos', atendidos: 'atendimentos', faltas: 'atendimentos', cancelados: 'cancelamentos', encaixes: 'atendimentos', primeira_vez: 'atendimentos',
  ocupacao: 'atendimentos', recebido: 'recebido', taxas: 'recebido', saiu: 'saidas', a_receber: 'a_receber', devolucoes: 'devolucoes', devolvido: 'devolucoes',
  descontos: 'orcamentos', produzido: 'producao', glosado: 'producao', novos: 'novos', opinioes: 'opiniao', nps: 'opiniao',
};
export const valor = (r: Rdo, c: string): number | null => r.numeros.find((n) => n.chave === c)?.dia ?? null;
export type Gota = 'atendido' | 'faltou' | 'espera' | 'cancelado';
/** Um horário, uma gota. */
export function gotas(r: Rdo): Record<Gota, number> {
  const n = (c: string): number => valor(r, c) ?? 0;
  return { atendido: n('atendidos'), faltou: n('faltas'), espera: Math.max(0, n('marcados') - n('atendidos') - n('faltas')), cancelado: n('cancelados') };
}
/** O que falta para o dia fechar. Quem está em consulta ou na espera já chegou: só dos outros se diz que podem vir. */
export function semDesfecho(r: Rdo): { t: string; sub: string } | null {
  const n = gotas(r).espera;
  if (!n) return null;
  const t = `${n} ${n === 1 ? 'horário sem desfecho' : 'horários sem desfecho'}`;
  if (r.dia !== r.hoje) return { t, sub: 'Diga se veio ou faltou.' };
  const { atendimento = 0, chegou = 0 } = r.aqui ?? {};
  const vem = Math.max(0, n - atendimento - chegou);
  const sub = [atendimento && `${atendimento} em atendimento`, chegou && `${chegou} já na clínica`, vem && (atendimento || chegou ? `${vem} ${vem === 1 ? 'ainda pode chegar' : 'ainda podem chegar'}` : vem === 1 ? 'Ainda pode chegar' : 'Ainda podem chegar')].filter(Boolean).join(', ');
  return { t, sub: `${sub}.` };
}
export function mancheteDoDia(r: Rdo): string {
  const m = valor(r, 'marcados');
  const g = gotas(r);
  const entrou = valor(r, 'recebido');
  if (m === null) return entrou === null ? 'O dia' : entrou ? `Entrou ${reais(entrou)}` : 'Nada entrou ainda';
  if (!m) return r.dia === r.hoje ? 'Ninguém marcado hoje' : 'Dia sem atendimento';
  if (r.dia === r.hoje && g.espera) return g.atendido ? `${g.atendido} de ${m} já atendidos` : `${m} ${m === 1 ? 'pessoa marcada' : 'pessoas marcadas'}, ninguém atendido ainda`;
  return g.atendido === m ? (m === 1 ? pal.bicho ? 'O único animal marcado veio' : 'A única pessoa marcada veio' : pal.bicho ? `Os ${m} animais marcados vieram` : `As ${m} pessoas marcadas vieram`) : `${g.atendido} de ${m} atendidos`;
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
