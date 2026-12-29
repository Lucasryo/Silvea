/**
 * Lê o exame escrito ou ditado, por regras: número do dente, o que tem e em qual face. Só vale o que foi dito daquele
 * dente: sem a face, pergunta; número que não é dente não empresta nada ao vizinho; e o que não deu para ler aparece.
 */
import { semAcento } from '../nucleo/texto';
import type { FaceDente } from '../nucleo/tipos';
import type { Dentes, Marca } from './dados';

const UNI: Record<string, number> = { um: 1, dois: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, nove: 9 };
const DEZ: Record<string, number> = { onze: 11, doze: 12, treze: 13, quatorze: 14, catorze: 14, quinze: 15, dezesseis: 16, dezessete: 17, dezoito: 18, dezenove: 19, vinte: 20, trinta: 30, quarenta: 40, cinquenta: 50, sessenta: 60, setenta: 70, oitenta: 80, noventa: 90 };
const FACE: [RegExp, FaceDente[]][] = [[/^mod$/, ['M', 'O', 'D']], [/^mo$/, ['M', 'O']], [/^od$/, ['O', 'D']], [/oclus|incis|mastig/, ['O']], [/vestib/, ['V']], [/lingu|palat/, ['L']], [/mesia|mesio/, ['M']], [/dista|disto/, ['D']]];
const TEM: [RegExp, Achado['e']][] = [
  [/^(higid|sadi|normal|normais$)/, 'ok'],
  [/^(ausente|falta|extraid|perdid)/, 'falta'],
  [/^(nervo|polpa)/, 'polpa'],
  [/^(quebr|fratur|trinc)/, 'trinca'],
  [/^implante/, 'impl'],
  [/^cari/, 'carie'],
  [/^restaur/, 'rest'],
  [/^cana(l|is)$/, 'canal'],
  [/^coroa/, 'coroa'],
];
/** Palavra que liga e não diz nada do dente. */
const LIGA = new Set('o a os as e com no na nos nas do da dos das de em ao dente dentes elemento elementos tem esta estao face faces feito feita feitos feitas um uma ja ha tambem ele ela lado parte presente mas e: esse este so eh'.split(' '));
const NEGA = new Set(['sem', 'nao', 'nem', 'nunca', 'nega']);
/** Dito assim, é o que se vai fazer, e não o que o dente tem. */
const FUTURO = /^(precis|faz(er)?$|refaz|necessit|indic|planej|trocar|colocar|extrair|restaurar|suspeit|talvez|possivel|duvid)/;
/** Número com uma destas depois é medida ou tempo, não dente. */
const MEDIDA = /^(mm|cm|milimetro|centimetro|dia|semana|mes(es)?$|ano|hora|vez|visita|sess|reais|real|por|graus?$|%)/;

export interface Achado { id: string; n: number; e: Exclude<Marca, 'ponte'> | 'carie' | 'rest' | 'ok' | 'sem_carie'; f: FaceDente[]; /** Cárie e restauração sem face dita: a pessoa escolhe antes de anotar. */ falta: boolean }
export interface NaoLido { texto: string; porque: string }
export interface Leitura { achados: Achado[]; naoLidos: NaoLido[] }

interface Peca { t: string; de: number; ate: number; n?: number; corte?: boolean }
const existe = (n: number): boolean => n > 10 && n < 49 && n % 10 >= 1 && n % 10 <= 8;
const deLeite = (n: number): boolean => n > 50 && n < 86 && n % 10 >= 1 && n % 10 <= 5;

/** Em pedaços, com o lugar de cada um no texto da pessoa. Número falado e escrito viram o mesmo número. */
function pecas(texto: string): Peca[] {
  const p: Peca[] = [...texto.matchAll(/[\p{L}\p{M}]+|\d+|[^\s\p{L}\p{M}\d]/gu)].map((m) => ({ t: semAcento(m[0]), de: m.index, ate: m.index + m[0].length }));
  const r: Peca[] = [];
  for (let i = 0; i < p.length; i++) {
    const a = p[i]!, b = p[i + 1], c = p[i + 2];
    const so = (x: Peca | undefined): number | undefined => (!x ? undefined : (UNI[x.t] ?? (/^[1-9]$/.test(x.t) ? Number(x.t) : undefined)));
    const dez = DEZ[a.t];
    const conta = (n: number, fim: Peca, anda: number): void => void (r.push({ t: String(n), de: a.de, ate: fim.ate, n }), (i += anda));
    if (dez && dez >= 20 && b?.t === 'e' && c && UNI[c.t]) conta(dez + UNI[c.t]!, c, 2);
    else if (dez) conta(dez, a, 0);
    else if (so(a) && so(b) && !MEDIDA.test(c?.t ?? '')) conta(so(a)! * 10 + so(b)!, b!, 1);
    else if (/^\d+$/.test(a.t)) conta(Number(a.t), a, 0);
    else r.push({ ...a, corte: /^[,;.\n!?]$/.test(a.t) });
  }
  return r.map((x, i) => (x.n !== undefined && MEDIDA.test(r[i + 1]?.t ?? '') ? { ...x, n: undefined } : x)) as Peca[];
}

export function entende(texto: string): Leitura {
  const achados: Achado[] = [], naoLidos: NaoLido[] = [];
  const escrito = (p: Peca[]): string => (p.length ? texto.slice(p[0]!.de, p[p.length - 1]!.ate).trim() : '');
  const recusa = (p: Peca[], porque: string): void => { const t = escrito(p); if (t) naoLidos.push({ texto: t, porque }); };

  /** O que foi dito de um dente só. Volta se leu alguma coisa. */
  function doDente(n: number, p: Peca[], inteiro: Peca[]): boolean {
    const vistos: { i: number; e: Achado['e'] }[] = [];
    const usadas = new Set<number>();
    p.forEach((x, i) => {
      const antes = p.slice(Math.max(0, i - 2), i);
      const nao = antes.some((q) => NEGA.has(q.t));
      if (NEGA.has(p[i - 1]?.t ?? '') && /^(nada|alterac|problema)/.test(x.t)) return void (vistos.push({ i, e: 'ok' }), usadas.add(i).add(i - 1));
      const e = TEM.find((q) => q[0].test(x.t))?.[1];
      if (!e) return;
      if (nao && e !== 'carie') return;
      vistos.push({ i, e: nao ? 'sem_carie' : e });
      usadas.add(i);
      if (nao) p.forEach((q, j) => j >= i - 2 && j < i && NEGA.has(q.t) && usadas.add(j));
    });
    if (!vistos.length) return false;
    const es = new Set(vistos.map((v) => v.e));
    if (p.some((x) => FUTURO.test(x.t))) return recusa(inteiro, 'Parece o que vai ser feito. Escolha o caminho no dente.'), true;
    if ((es.has('ok') && es.size > 1) || (es.has('falta') && [...es].some((e) => e !== 'falta' && e !== 'impl')) || (es.has('sem_carie') && es.has('carie'))) return recusa(inteiro, 'Diz duas coisas que não combinam.'), true;
    const novos: Achado[] = vistos.map((v, k) => {
      const f = new Set<FaceDente>();
      if (v.e === 'carie' || v.e === 'rest') p.slice(k ? v.i : 0, vistos[k + 1]?.i ?? p.length).forEach((x, j) => { for (const q of FACE.find((y) => y[0].test(x.t))?.[1] ?? []) (f.add(q), usadas.add((k ? v.i : 0) + j)); });
      return { id: `${n}${v.e}`, n, e: v.e, f: [...f], falta: (v.e === 'carie' || v.e === 'rest') && !f.size };
    });
    for (const x of novos) {
      const ja = achados.find((q) => q.id === x.id);
      if (ja) (ja.f = [...new Set([...ja.f, ...x.f])]), (ja.falta = x.falta && ja.falta);
      else achados.push(x);
    }
    const resto = p.filter((x, i) => !usadas.has(i) && !x.corte && !LIGA.has(x.t) && x.t.length > 1);
    if (resto.length) naoLidos.push({ texto: `${n}: ${resto.map((x) => texto.slice(x.de, x.ate)).join(' ')}`, porque: 'Não li esta parte.' });
    return true;
  }

  // Cada trecho entre vírgulas fala de um dente. Sem número, continua o de antes; com o número no fim, "cárie no 46",
  // vale o trecho inteiro.
  const trechos: Peca[][] = [[]];
  for (const x of pecas(texto)) if (x.corte) trechos.push([]); else trechos[trechos.length - 1]!.push(x);
  const vez: { aberto: { n: number; p: Peca[]; inteiro: Peca[] } | null; /** O último número não valeu: o que vier depois não tem dono. */ solto: boolean } = { aberto: null, solto: false };
  const fecha = (): void => {
    const a = vez.aberto;
    if (a && !doDente(a.n, a.p, a.inteiro)) recusa(a.inteiro, `Não li o que o ${a.n} tem.`);
    vez.aberto = null;
  };
  const comeca = (n: number, p: Peca[], inteiro: Peca[]): void => {
    fecha();
    vez.solto = !existe(n);
    if (!vez.solto) vez.aberto = { n, p, inteiro };
    else recusa(inteiro, deLeite(n) ? `O ${n} é dente de leite, e a arcada é a dos permanentes.` : `${n} não é número de dente.`);
  };
  for (const t of trechos.filter((q) => q.length)) {
    const onde = t.flatMap((x, i) => (x.n === undefined ? [] : [i]));
    if (!onde.length) {
      if (vez.aberto) (vez.aberto.p.push(...t), vez.aberto.inteiro.push(...t));
      else recusa(t, vez.solto ? 'Não sei de que dente é.' : 'Falta o número do dente.');
      continue;
    }
    const antes = t.slice(0, onde[0]), diz = antes.some((x) => !LIGA.has(x.t));
    if (diz && onde.length > 1) {
      fecha();
      recusa(t, 'Diga um dente de cada vez, com o número na frente.');
      vez.solto = true;
    } else if (diz) comeca(t[onde[0]!]!.n!, [...antes, ...t.slice(onde[0]! + 1)], [...t]);
    else onde.forEach((i, k) => comeca(t[i]!.n!, t.slice(i + 1, onde[k + 1]), t.slice(i, onde[k + 1])));
  }
  fecha();
  return { achados, naoLidos };
}

/** O que não deu para ler fica no campo depois de anotar: Enter rápido não joga fora o que a pessoa escreveu. */
export const sobra = (l: Leitura): string => l.naoLidos.map((x) => x.texto).join(', ');

/** Põe na boca o que a pessoa conferiu. Cárie sem face não entra: a boca só guarda o que tem lugar. */
export function junta(dentes: Dentes, l: Achado[]): Dentes {
  const d = { ...dentes };
  for (const { n, e, f } of l) {
    const { nota, falta: _, ...antes } = d[n] ?? {};
    const guarda = nota ? { nota } : {};
    if (e === 'ok') d[n] = guarda;
    else if (e === 'sem_carie') d[n] = { ...d[n], f: Object.fromEntries(Object.entries(d[n]?.f ?? {}).filter(([, v]) => v !== 'carie')) };
    else if (e === 'falta') d[n] = { ...guarda, falta: 1 };
    else if (e === 'impl') d[n] = { ...guarda, falta: 1, impl: 1 };
    else if (e === 'carie' || e === 'rest') { if (f.length) d[n] = { ...antes, ...guarda, f: { ...antes.f, ...Object.fromEntries(f.map((x) => [x, e])) } }; }
    else d[n] = { ...antes, ...guarda, [e]: 1 };
  }
  return d;
}
