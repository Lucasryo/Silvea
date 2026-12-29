/** Contas da grade, sem tela: raias, vagas, choques e passos. Tudo em minutos do dia da clínica. */
import { diaCurto, horaDe, partes } from '../nucleo/tempo';
import type { Instante, Situacao } from '../nucleo/tipos';

export interface Faixa { de: number; ate: number }
export interface Bloco extends Faixa { id: string }

/** Põe lado a lado o que se sobrepõe. Devolve, por id, em qual raia fica e quantas dividem a largura. */
export function raias(blocos: Bloco[]): Map<string, { raia: number; de: number }> {
  const r = new Map<string, { raia: number; de: number }>();
  const ordem = [...blocos].sort((a, b) => a.de - b.de || b.ate - a.ate);
  let grupo: { b: Bloco; raia: number }[] = [];
  let fim = -1;
  const fecha = (): void => {
    const n = Math.max(0, ...grupo.map((g) => g.raia + 1));
    for (const g of grupo) r.set(g.b.id, { raia: g.raia, de: n });
    grupo = [];
  };
  for (const b of ordem) {
    if (b.de >= fim) {
      fecha();
      fim = -1;
    }
    const usadas = new Set(grupo.filter((g) => g.b.ate > b.de).map((g) => g.raia));
    let raia = 0;
    while (usadas.has(raia)) raia++;
    grupo.push({ b, raia });
    fim = Math.max(fim, b.ate);
  }
  fecha();
  return r;
}

export const cruza = (a: Faixa, b: Faixa): boolean => a.de < b.ate && b.de < a.ate;

/** O que as duas listas têm em comum: o turno de quem atende dentro do horário da clínica. */
export function comum(a: Faixa[], b: Faixa[]): Faixa[] {
  return a.flatMap((x) => b.filter((y) => cruza(x, y)).map((y) => ({ de: Math.max(x.de, y.de), ate: Math.min(x.ate, y.ate) }))).sort((x, y) => x.de - y.de);
}

/** O que sobra das faixas abertas depois de tirar as ocupadas. */
export function livres(abertas: Faixa[], ocupadas: Faixa[]): Faixa[] {
  const o = ocupadas.filter((x) => x.ate > x.de).sort((a, b) => a.de - b.de);
  const r: Faixa[] = [];
  for (const a of [...abertas].sort((x, y) => x.de - y.de)) {
    let de = a.de;
    for (const x of o) {
      if (x.ate <= de || x.de >= a.ate) continue;
      if (x.de > de) r.push({ de, ate: x.de });
      de = Math.max(de, x.ate);
    }
    if (de < a.ate) r.push({ de, ate: a.ate });
  }
  return r;
}

/** Ainda não chegou, e a clínica conta com a pessoa. */
export const espera = (c: { situacao: Situacao }): boolean => c.situacao === 'marcado' || c.situacao === 'confirmado';
export const PASSO = 15;
export const arredonda = (min: number, passo = PASSO): number => Math.round(min / passo) * passo;
/** Sobe para o próximo quarto de hora. */
export const sobe = (min: number, passo = PASSO): number => Math.ceil(min / passo) * passo;

/** "9", "930", "9:30", "9h30" e "14 30" em minutos do dia. Nulo quando não é hora. */
export function leHora(t: string): number | null {
  const m = /^(\d{1,2})(?:\s*(?:[:h.]|\s)\s*(\d{2})?|(\d{2}))?\s*(?:h|min)?$/i.exec(t.trim());
  if (!m) return null;
  const [h, min] = [Number(m[1]), Number(m[2] ?? m[3] ?? 0)];
  return h < 24 && min < 60 ? h * 60 + min : null;
}

/** Primeiro começo possível para tantos minutos, a partir de uma hora. */
export function primeiroLivre(vagas: Faixa[], dur: number, desde = 0): number | null {
  for (const v of vagas) {
    const de = sobe(Math.max(v.de, desde));
    if (de + dur <= v.ate) return de;
  }
  return null;
}

/** Os buracos que ainda dá tempo de usar hoje, do mais cedo ao mais tarde. */
export function buracos(vagas: Faixa[], desde: number, minimo = 30): Faixa[] {
  return vagas
    .map((v) => ({ de: Math.max(v.de, sobe(desde)), ate: v.ate }))
    .filter((v) => v.ate - v.de >= minimo);
}

/** Começo e fim da régua: o expediente do dia, esticado para caber o que foi marcado fora dele. */
export function regua(faixas: Faixa[], padrao: Faixa = { de: 480, ate: 1080 }): Faixa {
  if (!faixas.length) return padrao;
  const de = Math.min(...faixas.map((f) => f.de));
  const ate = Math.max(...faixas.map((f) => f.ate));
  return { de: Math.floor(de / 60) * 60, ate: Math.ceil(ate / 60) * 60 };
}

/** O pedaço que aparece na régua. O feriado vai de meia-noite a meia-noite, e sem o corte ele cobria o alto da tela. */
export function naRegua(f: Faixa, r: Faixa): Faixa | null {
  const v = { de: Math.max(f.de, r.de), ate: Math.min(f.ate, r.ate) };
  return v.ate > v.de ? v : null;
}

/** Quanto tempo ficou fechado, em palavra: o feriado é "O dia todo", e não "das 00:00 às 00:00". */
export function falaFechado(b: { inicio: Instante; fim: Instante }, fuso: string): string {
  const [a, z] = [partes(b.inicio, fuso), partes(Date.parse(b.fim) - 60_000, fuso)];
  const inteiro = a.min === 0 && z.min === 1439;
  if (a.dia === z.dia) return inteiro ? 'O dia todo' : `Das ${horaDe(b.inicio, fuso)} às ${horaDe(b.fim, fuso)}`;
  return inteiro ? `De ${diaCurto(a.dia)} a ${diaCurto(z.dia)}` : `De ${diaCurto(a.dia)}, ${horaDe(b.inicio, fuso)}, a ${diaCurto(z.dia)}, ${horaDe(b.fim, fuso)}`;
}

/** Onde o nome do que está fechado aparece inteiro: o primeiro pedaço sem ninguém por cima, com altura para ele. Fechado
    menor que isso, e sem ninguém em cima, mostra o que der. */
export function ondeCabe(f: Faixa, porCima: Faixa[], minimo: number): Faixa | null {
  return livres([f], porCima).find((v) => v.ate - v.de >= Math.min(minimo, f.ate - f.de)) ?? null;
}

/**
 * Quem está na sala nesse horário. A coluna é de quem atende, e o buraco dela não diz nada da sala: sem isto a agenda
 * oferecia a hora e o servidor recusava depois.
 */
export function naSala<T extends { id: string; sala_id: string | null; inicio: Instante; fim: Instante; situacao: Situacao }>(l: Iterable<T>, sala: string | null, inicio: Instante, fim: Instante, menos: string): T | null {
  if (!sala) return null;
  const [de, ate] = [Date.parse(inicio), Date.parse(fim)];
  for (const c of l) if (c.id !== menos && c.sala_id === sala && c.situacao !== 'cancelado' && c.situacao !== 'faltou' && Date.parse(c.inicio) < ate && Date.parse(c.fim) > de) return c;
  return null;
}

/** Os intervalos fechados da coluna, com o do meio do dia chamado de almoço. */
export function fechados(abertas: Faixa[], r: Faixa): (Faixa & { nome: string })[] {
  if (!abertas.length) return [{ ...r, nome: 'Não atende' }];
  return livres([r], abertas).map((f) => ({
    ...f,
    nome: f.de > r.de && f.ate < r.ate && f.de >= 660 && f.ate <= 900 ? 'Almoço' : 'Fechado',
  }));
}

/** Por que um horário fica fora do expediente, em uma frase. Vazio quando cabe. `dia` vem como "na terça". */
export function foraDoExpediente(abertas: Faixa[], f: Faixa, dia: string): string {
  const l = [...abertas].sort((a, b) => a.de - b.de);
  const primeira = l[0];
  const ultima = l[l.length - 1];
  if (!primeira || !ultima) return `Não atende ${dia}.`;
  if (livres([f], l).length === 0) return '';
  const h = (m: number): string => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
  if (f.de < primeira.de) return `Começa às ${h(f.de)}, e o expediente ${dia} abre às ${h(primeira.de)}.`;
  if (f.ate > ultima.ate) return `Vai até as ${h(f.ate)}, e o expediente ${dia} fecha às ${h(ultima.ate)}.`;
  const vao = livres([{ de: primeira.de, ate: ultima.ate }], l).find((v) => cruza(v, f))!;
  return `Cai no intervalo ${dia}, das ${h(vao.de)} às ${h(vao.ate)}.`;
}

/** Os passos que a tela oferece. Quem confere de verdade é o servidor. */
export const PASSOS: Record<Situacao, Situacao[]> = {
  marcado: ['confirmado', 'chegou', 'atendimento', 'faltou', 'cancelado'],
  confirmado: ['chegou', 'atendimento', 'marcado', 'faltou', 'cancelado'],
  chegou: ['atendimento', 'confirmado', 'marcado', 'faltou', 'cancelado'],
  atendimento: ['finalizado', 'chegou'],
  finalizado: [],
  faltou: ['chegou', 'marcado', 'cancelado'],
  cancelado: ['marcado'],
};
/** O que só acontece no dia: chegar, entrar, terminar e faltar. */
const DO_DIA: Situacao[] = ['chegou', 'atendimento', 'finalizado', 'faltou'];
/** Cancelar e reabrir são só de quem edita a agenda. Num dia que ainda não veio, `futuro`, só se confirma, se cancela e se volta um passo dado por engano. */
export const passos = (s: Situacao, edita: boolean, futuro = false): Situacao[] =>
  PASSOS[s].filter((p) => (edita || (p !== 'cancelado' && s !== 'cancelado')) && !(futuro && DO_DIA.includes(p) && !(s === 'atendimento' && p === 'chegou')));
export const NOME: Record<Situacao, string> = {
  marcado: 'A confirmar',
  confirmado: 'Confirmou',
  chegou: 'Já chegou',
  atendimento: 'Em atendimento',
  finalizado: 'Atendimento feito',
  faltou: 'Faltou',
  cancelado: 'Cancelado',
};
/** Ainda vai acontecer noutro dia, ou é de hoje e a hora não chegou. */
export const antesDaHora = (c: { inicio: Instante }, agora: number, hoje: string, fuso: string): 'dia' | 'hora' | '' => (partes(c.inicio, fuso).dia > hoje ? 'dia' : Date.parse(c.inicio) > agora ? 'hora' : '');
/** O passo que quase sempre vem agora, no botão grande. No dia, quem ainda não confirmou e está no balcão chegou: confirmar por telefone é o botão pequeno. */
export function proximo(s: Situacao, futuro: boolean): [Situacao, string] | undefined {
  if (s === 'marcado') return futuro ? ['confirmado', 'Confirmou que vem'] : ['chegou', 'Chegou'];
  if (s === 'confirmado') return ['chegou', 'Chegou'];
  if (s === 'chegou') return ['atendimento', 'Entrou para atender'];
  if (s === 'faltou') return ['chegou', 'Chegou depois da hora'];
  return s === 'cancelado' ? ['marcado', 'Reabrir'] : undefined;
}
/** Quantos dos cinco trechos do caminho já foram andados. */
export const CAMINHO: Record<Situacao, number> = {
  marcado: 1, confirmado: 2, chegou: 3, atendimento: 4, finalizado: 5, faltou: 0, cancelado: 0,
};
export const parado = (s: Situacao): boolean => s === 'finalizado' || s === 'faltou' || s === 'cancelado';
/** Só o que ainda não começou pode mudar de lugar. */
export const movel = (s: Situacao): boolean => s === 'marcado' || s === 'confirmado' || s === 'chegou';
