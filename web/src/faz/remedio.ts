import { semAcento } from '../nucleo/texto';
import type { Medicamento } from '../nucleo/tipos';

/** "1.000 mg", "1 g", "250 mg/5 ml": tudo vira miligrama, por comprimido ou por ml. */
interface Tamanho { mg: number; ml: boolean; outra: string }
const NUM = (t: string): number => Number(t.replace(/\.(?=\d{3}\b)/g, '').replace(',', '.'));
function tamanho(t: string): Tamanho | null {
  const m = /(\d[\d.,]*)\s*(mg|mcg|g|ui|%)?(?![a-z])(?:\s*\/\s*(\d*[\d.,]*)\s*(ml|g|dose|gota)\b)?/.exec(semAcento(t));
  // Miligrama por quilo ou por dia é conta de quem receita, e não o tamanho do comprimido.
  if (!m || /^\s*\/\s*(?:kg|dia|d)\b/.test(semAcento(t).slice(m.index + m[0].length))) return null;
  const un = m[2] ?? 'mg';
  const n = NUM(m[1]!.replace(/[.,]$/, '')) * (un === 'g' ? 1000 : un === 'mcg' ? 0.001 : 1);
  return { mg: n / (m[4] === 'ml' && m[3] ? NUM(m[3]) || 1 : 1), ml: m[4] === 'ml', outra: un === 'ui' || un === '%' ? un : '' };
}
const base = (t: string): string => semAcento(t).split(/\s+\d|,/)[0]!.trim();
/** "Losartana 50 mg + hidroclorotiazida 12,5 mg", "amoxicilina com clavulanato 875/125 mg": quem é junto, e de quanto. */
function junto(t: string): { nomes: string[]; mg: number[] } | null {
  const b = semAcento(t).replace(/,(?!\d).*$/, '');
  const nomes = b.replace(/\d[\d.,]*\s*(?:mg|mcg|g|ui|ml|%)?(?![a-z])/g, ' ').split(/\s*(?:\+|\/|\bcom\b|\be\b|\bassociad[oa]s? (?:a|ao|com)\b)\s*/).map((x) => x.trim().replace(/ de (?:potassio|sodio)$/, '')).filter((x) => x.length > 3).sort();
  if (nomes.length < 2) return null;
  const n = [...b.matchAll(/(\d[\d.,]*)\s*(mg|mcg|g)?(?![a-z])/g)];
  return { nomes, mg: n.filter((_, i) => !/^\s*ml/.test(b.slice(n[i]!.index + n[i]![0].length))).map((m, i, l) => NUM(m[1]!.replace(/[.,]$/, '')) * ({ g: 1000, mcg: 0.001 }[m[2] ?? l.slice(i).find((x) => x[2])?.[2] ?? 'mg'] ?? 1)) };
}
/** As apresentações que não são o comprimido nem a cápsula comum: como o catálogo diz, e as palavras com que a pessoa diz a mesma coisa. */
const INJETA = /injet|injec|\bampolas?\b|\b(?:im|iv|ev|sc)\b|intramusc|intraven|endoven|subcut/;
const ESPECIAL: [RegExp, RegExp][] = [
  [/liberacao prolongada/, /prolongad|\b(?:xr|xl|sr|cr|lp|mr|retard)\b/], [/dissolve na boca/, /orodisp|dissolv|\bodt\b/], [/sublingual/, /sublingual|\bsl\b|baixo da lingua/],
  [/mastigavel/, /mastig/], [/efervescente/, /efervesc/], [/supositorio/, /supositor|\bretal\b/], [/vaginal|ovulo/, /vagina|\bovulos?\b/], [/adesivo/, /adesivo|\bpatch\b|transderm/],
  [/pomada/, /pomada/], [/creme/, /\bcreme\b/], [/\bgel\b/, /\bgel\b/], [/locao/, /locao/], [/xampu/, /xampu|shampoo/], [/colirio/, /colirio|\bolhos?\b|ocular/], [/spray nasal/, /nasal|narina|nariz/],
  [/para inalar/, /inal|\bjatos?\b|\bpuffs?\b|nebuli|bombinha/], [/injetavel|ampola/, INJETA], [/sache/, /\bsaches?\b|envelope/], [/gotas?/, /\bgotas?\b|\bgts?\b/],
  [/\bml\b/, /\bml\b|xarope|suspens|solucao|colher/], [/aplicacao/, /solucao|topic/],
];
/** Até aqui, dita no texto, só serve a apresentação que é ela. Das outras em diante, "olho" e "nariz" também falam da queixa. */
const SO_ELA = 13;
/** O que se conta: dito um, só serve o que se conta assim. */
const CONTA: [RegExp, RegExp][] = [
  [/\b(?:comprimidos?|cpr?s?|comp)\b/, /^comprimido/], [/\b(?:capsulas?|caps?)\b/, /^capsula/], [/\bgotas?\b/, /^gota|^ml/], [/\d ?ml\b/, /^ml|^gota|^ampola/], [/\bjatos?\b|\bpuffs?\b/, /^jato|^dose/], [/\bsaches?\b/, /^sache/],
];
const qualE = (m: Medicamento): number => {
  const t = semAcento(`${/,(?!\d)([^,]*)$/.exec(m.nome)?.[1] ?? ''} | ${m.unidade}`);
  return ESPECIAL.findIndex(([e]) => e.test(t));
};
/** A apresentação cabe na via, na forma e na conta que estão escritas. "IM" não é comprimido, e "VO" não é ampola. */
function cabe(m: Medicamento, t: string): boolean {
  const n = qualE(m), e = semAcento(`${m.nome} ${m.unidade}`), injeta = /injetavel|ampola/.test(e);
  if (INJETA.test(t) && !injeta) return false;
  if (/\bvo\b|via oral/.test(t) && (injeta || /supositorio|vaginal|ovulo|adesivo|aplicacao|colirio|nasal|inalar|sublingual/.test(e))) return false;
  if (ESPECIAL.some(([q, dito], i) => i < SO_ELA && dito.test(t) && i !== n && !q.test(e))) return false;
  return CONTA.every(([dito, u]) => !dito.test(t) || u.test(semAcento(m.unidade)) || (u.source.includes('gota') && /colirio/.test(e)));
}

/** O que perguntar ao catálogo: o nome sem o tamanho, e só o primeiro quando são dois juntos. */
export const buscaDe = (nome: string): string => (junto(nome) ? base(nome).split(/\s|[+/]/)[0]! : nome.split(/\s+\d/)[0]!);

/**
 * Quais remédios do catálogo cabem no que foi dito. Um só: é ele. Vários: quem escolhe é a pessoa, porque o tamanho
 * do comprimido muda a dose. Nunca troca o remédio por outro de nome parecido, e a apresentação que não é a comum só entra
 * se a pessoa a escreveu. Nenhum: o papel leva o nome como foi escrito.
 */
export function noCatalogo(nome: string, como: string, itens: Medicamento[]): Medicamento[] {
  const dois = junto(nome);
  // Dois remédios num comprimido só: ou é a mesma dupla, ou não é nenhum. Nunca um deles sozinho.
  if (dois) return escrita(itens.filter((m) => {
    const x = junto(m.nome);
    return x?.nomes.join() === dois.nomes.join() && dois.mg.every((v, i) => Math.abs(v - (x.mg[i] ?? -1)) < 0.0001);
  }), semAcento(`${nome} ${como}`), true);
  const b = base(nome);
  const mesmos = itens.filter((m) => base(m.nome) === b);
  let v = mesmos.length ? mesmos : itens.filter((m) => base(m.nome).startsWith(`${b} `) && !base(m.nome).startsWith(`${b} com `));
  const t = tamanho(nome.slice(b.length));
  if (t) v = v.filter((m) => {
    const x = tamanho(m.nome);
    return x && Math.abs(x.mg - t.mg) < 0.0001 && x.outra === t.outra && (x.ml === t.ml || !/[/]/.test(nome));
  });
  return escrita(v, semAcento(`${nome.slice(b.length)} ${como}`), Boolean(t));
}
/** Das que servem pelo nome, as que cabem na forma e na via escritas em `c`. */
function escrita(l: Medicamento[], c: string, t: boolean): Medicamento[] {
  let v = l.filter((m) => cabe(m, c));
  // "Dipirona 1 g" é o comprimido comum; o efervescente, quem quer diz.
  const comuns = v.filter((m) => qualE(m) < 0);
  if (t && v.length > 1 && comuns.length === 1) v = comuns;
  // Sobrou uma só, e não é a comum: quem não escreveu que é injetável ou de liberação prolongada não recebe isso no papel.
  const q = v.length === 1 ? ESPECIAL[qualE(v[0]!)] : undefined;
  return q && !q[1].test(c) ? [] : v;
}
