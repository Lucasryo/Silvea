/**
 * A conta que não confia na leitura: recebe o texto e o que se tirou dele, e devolve o que sobrou. Toda palavra e todo número
 * de um trecho que fala de tomar remédio está no papel, numa pergunta ou numa classe que a pessoa vê. O que não está é devolvido
 * aqui, e quem chama pergunta. O servidor faz a mesma conta em `cobre.rs`, antes de assinar.
 */
import L from './cobre.json';
import { deOutro, palavras, type Lugar, type Palavra } from './corta';

/** O que se sabe: o que vai ao papel, com o pedaço do texto de onde veio, e os pedaços que aparecem na tela sem ir. */
export interface Feito { itens: { nome: string; como: string; trecho: string }[]; /** Classes, perguntas e o que já foi respondido. */ vistos: string[] }
const lista = (...k: (keyof typeof L)[]): ((w: string) => boolean) => {
  const v = k.flatMap((x) => L[x] as string[]), s = new Set(v), r = v.filter((x) => x.endsWith('*')).map((x) => x.slice(0, -1));
  return (w) => s.has(w) || r.some((x) => w.startsWith(x));
};
/** Palavra que só liga: fora do papel, não muda o que se toma. */
const LIGA = lista('cola', 'liga', 'manda', 'troca', 'por', 'usa', 'corrige', 'liga_dose'), QUANTO = lista('doses', 'massas'), QUANDO = lista('prazos', 'momentos', 'vias'), ALHEIO = lista('sinais', 'queixas', 'outro', 'cuidado', 'exame', 'parente', 'cronico', 'em_exame');
const limpa = (t: string): string => t.replace(/\s+/g, ' ').trim();

/** Todos os lugares do texto em que o pedaço está escrito, sem ligar para espaço e quebra de linha. */
function onde(T: Palavra[], trecho: string): [number, number][] {
  const v = palavras(trecho), r: [number, number][] = [];
  if (v.length) for (let i = 0; i + v.length <= T.length; i++) if (v.every((x, k) => x.t === T[i + k]!.t)) r.push([i, i + v.length]);
  return r;
}
/** O que sobrou sem lugar, pedaço por pedaço. */
export function sobrou(texto: string, f: Feito): (Lugar & { trecho: string })[] {
  const t = texto, T = palavras(t), visto = T.map((x) => x.rot), perto = T.map(() => false);
  for (const s of f.vistos) for (const [a, b] of onde(T, s)) visto.fill(true, a, b);
  for (const x of f.itens) {
    const papel = new Map<string, number>();
    for (const w of palavras(`${x.nome} ${x.como}`)) papel.set(w.t, (papel.get(w.t) ?? 0) + 1);
    for (const [a, b] of onde(T, x.trecho)) {
      perto.fill(true, a, b);
      for (let i = a; i < b; i++) if (papel.has(T[i]!.t) || (!T[i]!.num && LIGA(T[i]!.t))) visto[i] = true;
    }
  }
  const r: (Lugar & { trecho: string })[] = [];
  for (let i = 0; i < T.length; i++) {
    if (visto[i]) continue;
    let e = i;
    while (e + 1 < T.length && !visto[e + 1] && !T[e + 1]!.fr && !/[,;]/.test(T[e + 1]!.s) && perto[e + 1] === perto[i]) e++;
    const v = T.slice(i, e + 1), num = v.some((x) => x.num), tem = (q: (w: string) => boolean): boolean => v.some((x) => q(x.t));
    // Dentro do pedaço de um remédio, tudo conta. Fora dele, só o que diz quanto e quando se toma.
    if (perto[i] ? num || v.some((x) => !LIGA(x.t) && x.t.length > 2) : num && tem(QUANTO) && (tem(QUANDO) || v.some((x, k) => x.num && /^(?:mg|mcg|ui)$/.test(v[k + 1]?.t ?? ''))) && !tem(ALHEIO)) r.push({ de: v[0]!.de, ate: v.at(-1)!.ate, trecho: limpa(t.slice(v[0]!.de, v.at(-1)!.ate)) });
    i = e;
  }
  // A frase inteira colada ao remédio, sem palavra de outro assunto, também espera um lugar.
  for (let i = 1; i < T.length; i++) {
    if (!T[i]!.fr || T[i]!.bl || visto[i] || !perto[i - 1] || perto[i]) continue;
    let e = i + 1;
    while (e < T.length && !T[e]!.fr) e++;
    const v = T.slice(i, e);
    if (v.every((_, k) => !visto[i + k]) && !deOutro(v) && v.some((x) => x.t.length > 3 && !x.num && !LIGA(x.t)) && !r.some((x) => x.de < v.at(-1)!.ate && x.ate > v[0]!.de)) r.push({ de: v[0]!.de, ate: v.at(-1)!.ate, trecho: limpa(t.slice(v[0]!.de, v.at(-1)!.ate)) });
  }
  return r;
}
