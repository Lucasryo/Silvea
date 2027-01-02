/** A segunda trava: o remédio que entrou no nome ou no jeito de tomar de outro. */
import { semAcento } from '../nucleo/texto';
import { COMO, em, limpo, NA_COMIDA, nomeEm } from './separa';

type DoItem = { nome: string; instrucao: string };
/** O remédio citado como horário ou cuidado, e não como outra coisa a tomar: "1 hora antes do omeprazol", "não usar com AAS". */
const CITADO = /\b(?:antes|depois|longe|apos|distante|perto)(?: d)?(?: ?[aeo]s?)?\s*$/;
const PROIBE = /\b(?:nao|nunca|evit\w*|sem)\b/;
/** Fala de outro remédio sem dizer que é desta receita: "suspender a dipirona", "junto com o omeprazol". Não prende aqui: o servidor pergunta, e a pessoa confirma ao assinar. */
const SO_CITA = /\b(?:suspen|interromp|cancel|retir|substitu|troc|associad|parar|mant(?:er|en|em|id)|lugar|junto)/;
/**
 * Não depende de como a frase foi separada: olha o jeito de tomar que vai para o papel e procura, palavra por palavra, o
 * nome de outro remédio. Com ele ali, a receita não assina.
 */
export function outroDentro(i: DoItem): { nome: string; de: number; fim: number } | null {
  const b = semAcento(i.instrucao);
  if (b.length !== i.instrucao.length) return i.instrucao === i.instrucao.normalize('NFC') ? null : outroDentro({ ...i, instrucao: i.instrucao.normalize('NFC') });
  const dele = new Set(semAcento(i.nome).split(/[^a-z0-9]+/).filter((x) => x.length > 3));
  for (const m of b.matchAll(/(?<![a-z0-9-])[a-z]/g)) {
    const n = nomeEm(b, m.index, false);
    if (!n || n.qtd || n.mgAntes) continue;
    const nome = b.slice(n.ini, n.fim), antes = b.slice(0, n.ini);
    const ligado = /(?:^|[,;+.]|\b(?:e|ou|mais|com|a|ao|tambem))\s*$/.test(antes);
    if (!(n.sabe ? !NA_COMIDA.test(nome) : n.tam && ligado)) continue;
    if (nome.split(/[^a-z0-9]+/).some((x) => dele.has(x))) continue;
    const quer = n.tam || Boolean(em(COMO, b, n.fim));
    if (CITADO.test(antes) || (!quer && PROIBE.test(antes.split(/[,;.]/).at(-1)!))) continue;
    if (n.sabe && SO_CITA.test(antes.split(/[,;.]/).at(-1)!)) continue;
    return { nome: i.instrucao.slice(n.ini, n.fim).trim(), de: n.ini, fim: n.fim };
  }
  return null;
}
/** Corta no lugar: o que fica com este remédio e o que vira outro item. */
export function separaDele(i: DoItem): { fica: string; sai: { nome: string; como: string } } | null {
  const o = outroDentro(i);
  if (!o) return null;
  const t = i.instrucao.normalize('NFC');
  return { fica: limpo(t.slice(0, o.de).replace(/[\s,;+]*(?:\b(?:e|ou|mais|com|junto|associad[oa]s?|a|ao|o|tamb[eé]m)[\s,;+]*)*$/i, '')), sai: { nome: o.nome, como: limpo(t.slice(o.fim)) } };
}

/** Quem escreve "fórmula" já disse que é uma mistura só. */
const FORMULA = /\b(?:formula|manipulad[oa]|magistral|composto de)\b/;
/**
 * Dois remédios no nome de um item escrito à mão: cada um perde a dose e a conferência do outro. Separados por vírgula ou
 * linha, a Silvea vê aqui; juntos por "+" ou "e", quem diz quais são é o servidor, em `dito`.
 */
export function doisNoNome(nome: string, dito?: { um: string; outro: string }): { um: string; outro: string } | null {
  const t = nome.normalize('NFC'), b = semAcento(t);
  if (dito) {
    const i = b.indexOf(semAcento(dito.outro), 1);
    return i < 0 ? null : { um: limpo(t.slice(0, i).replace(/[\s,;+/]*(?:\b(?:e|ou|mais|com)[\s,;+/]*)*$/i, '')), outro: limpo(t.slice(i)) };
  }
  if (b.length !== t.length || FORMULA.test(b) || !nomeEm(b, /^\s*/.exec(b)![0].length, false)?.sabe) return null;
  for (const m of b.matchAll(/[,;\n]\s*(?:(?:e|mais)\s+)?(?=[a-z])/g)) {
    const i = m.index + m[0].length, n = nomeEm(b, i, false);
    if (n?.sabe && !b.slice(0, m.index).includes(b.slice(n.ini, n.fim).split(' ')[0]!)) return { um: limpo(t.slice(0, m.index)), outro: limpo(t.slice(i)) };
  }
  return null;
}
