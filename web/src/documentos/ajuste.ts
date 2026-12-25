/**
 * O pedido em frase para mudar um modelo: tirar, trocar, pôr no lugar, acrescentar e encurtar. Só regras, aqui no
 * aparelho. Cada mudança é uma parte solta, que a pessoa aceita ou recusa, e o que a regra não sabe fazer ela diz.
 * Campo entre colchetes entra ou sai inteiro: nenhuma parte começa nem termina no meio de um.
 */
import { plano } from '../faz/frase';
import { lista } from '../nucleo/texto';
import { chave, pedacos, sozinho } from './texto';

export interface Parte { ini: number; fim: number; entra: string; porque: string; aviso?: string }
export interface Ajuste {
  partes: Parte[];
  /** O que não deu para fazer, e por quê. */
  nao: string[];
  /** O que fica como está, e vale a pessoa saber. */
  notas: string[];
}
export interface Folha {
  texto: string;
  /** Os campos que o sistema preenche nesta clínica. */
  conhecidos: string[];
  /** O texto que segue norma, e o nome dela. O que está nele não sai. */
  norma?: { texto: string; nomes: string[] } | undefined;
}
interface Trecho { ini: number; fim: number }

const literal = (t: string): string => t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** O texto liso, do mesmo tamanho, com cada campo coberto: busca de palavra e de vírgula nunca entra num campo. */
const coberto = (t: string): string => plano(t).replace(/\[[^\]\n]+\]/g, (x) => '#'.repeat(x.length));
const camposDe = (t: string): string[] => pedacos(t).flatMap((p) => ('campo' in p ? [p.campo] : []));
const palavras = (t: string): string[] => coberto(t).match(/[a-z0-9]+/g) ?? [];
const alta = (t: string): string => t.charAt(0).toUpperCase() + t.slice(1);
const aspas = (t: string): string => `"${t}"`;

/** Onde está cada campo, com o nome. */
function lugares(t: string): (Trecho & { campo: string })[] {
  let i = 0;
  return pedacos(t).flatMap((p) => {
    const ini = i;
    i += 'campo' in p ? p.campo.length + 2 : p.t.length;
    return 'campo' in p ? [{ ini, fim: i, campo: p.campo }] : [];
  });
}
/** Onde uma palavra aparece fora dos campos. Uma palavra só também se acha no plural. */
function acha(t: string, x: string): (Trecho & { plural: boolean })[] {
  const liso = plano(x).trim().replace(/\s+/g, ' ');
  if (!/[a-z0-9]/.test(liso)) return [];
  const r = new RegExp(`(?<![a-z0-9#])${literal(liso).replace(/ /g, '\\s+')}(${/^[a-z]*[aeiou]$/.test(liso) ? 's?' : ''})(?![a-z0-9#])`, 'g');
  return [...coberto(t).matchAll(r)].map((m) => ({ ini: m.index, fim: m.index + m[0].length, plural: m[1] === 's' }));
}
function linhas(t: string): Trecho[] {
  return [...t.matchAll(/[^\n]+/g)].map((m) => ({ ini: m.index, fim: m.index + m[0].length }));
}
function blocos(t: string): Trecho[] {
  return [...t.matchAll(/[^\n]+(?:\n[^\n]+)*/g)].map((m) => ({ ini: m.index, fim: m.index + m[0].length }));
}
/** As frases de uma linha. `Dra.` e `1.` não terminam frase. */
function frases(t: string, l: Trecho): Trecho[] {
  const c = coberto(t).slice(l.ini, l.fim);
  const r: Trecho[] = [];
  let ini = 0;
  for (const m of c.matchAll(/[.!?](?=\s|$)/g)) {
    if (/(?:^|\s)(?:dra?|sra?|profa?|art|n|\d+)$/.test(c.slice(ini, m.index)) && (!/\d$/.test(c.slice(ini, m.index)) || /^\s*\d+$/.test(c.slice(ini, m.index)))) continue;
    r.push({ ini: l.ini + ini, fim: l.ini + m.index + 1 });
    ini = m.index + 1 + (/^\s*/.exec(c.slice(m.index + 1))?.[0].length ?? 0);
  }
  if (ini < c.length) r.push({ ini: l.ini + ini, fim: l.fim });
  return r;
}
const todas = (t: string): Trecho[] => linhas(t).flatMap((l) => frases(t, l));
const dentro = (l: Trecho[], x: Trecho): Trecho | undefined => l.find((y) => y.ini <= x.ini && x.fim <= y.fim);

/** O trecho encosta em frase que a norma pede, ou leva embora um campo dela? */
function daNorma(f: Folha, x: Trecho): boolean {
  const n = f.norma;
  if (!n?.texto) return false;
  const pedidas = todas(n.texto).map((y) => n.texto.slice(y.ini, y.fim));
  const toca = todas(f.texto).filter((y) => y.ini < x.fim && x.ini < y.fim).map((y) => f.texto.slice(y.ini, y.fim));
  const igual = (a: string, b: string): boolean => {
    const [p, q] = [palavras(a), new Set(palavras(b))];
    return p.length > 1 && p.filter((w) => q.has(w)).length / p.length >= 0.6;
  };
  if (toca.some((a) => pedidas.some((b) => b === a || igual(b, a)))) return true;
  const dela = new Set(camposDe(n.texto).map(chave));
  const fica = new Set(camposDe(f.texto.slice(0, x.ini) + f.texto.slice(x.fim)).map(chave));
  return camposDe(f.texto.slice(x.ini, x.fim)).some((c) => dela.has(chave(c)) && !fica.has(chave(c)));
}
const segue = (f: Folha): string => lista(f.norma?.nomes ?? []);

/** A linha inteira, com as quebras que sobrariam. */
function linhaToda(t: string, l: Trecho): Trecho {
  const antes = /\n*$/.exec(t.slice(0, l.ini))![0].length;
  const depois = /^\n*/.exec(t.slice(l.fim))![0].length;
  if (!depois || (antes && antes <= depois)) return { ini: l.ini - antes, fim: l.fim };
  return { ini: l.ini, fim: l.fim + depois };
}
function fraseToda(t: string, s: Trecho): Trecho | null {
  const l = dentro(linhas(t), s)!;
  if (s.ini > l.ini) return { ini: s.ini - /\s*$/.exec(t.slice(l.ini, s.ini))![0].length, fim: s.fim };
  if (s.fim < l.fim) return { ini: s.ini, fim: s.fim + /^\s*/.exec(t.slice(s.fim, l.fim))![0].length };
  // O título em cima, "Exames:", não fica sozinho.
  const ll = linhas(t);
  const cima = ll[ll.findIndex((y) => y.ini === l.ini) - 1];
  if (cima && cima.fim === l.ini - 1 && /:\s*$/.test(t.slice(cima.ini, cima.fim))) {
    return camposDe(t.slice(cima.ini, cima.fim)).length ? null : linhaToda(t, { ini: cima.ini, fim: l.fim });
  }
  return linhaToda(t, l);
}
/** O menor pedaço que sai sem deixar a frase manca. Nulo quando não há. */
function corte(t: string, x: Trecho, pedidos: Trecho[]): Trecho | null {
  const c = coberto(t);
  const s = dentro(todas(t), x);
  if (!s) return null;
  const outros = (y: Trecho): boolean => lugares(t).some((k) => dentro([y], k) && !dentro(pedidos, k));
  const antes = c.slice(s.ini, x.ini), depois = c.slice(x.fim, s.fim);
  // "em [data]" no fim do pedaço sai com a palavra que o liga.
  const liga = c[x.ini] === '#' && /^(?:[,;.]|$)/.test(depois) && /\s(?:em|para|com|por|desde|no dia)\s$/.exec(antes);
  if (liga && antes.slice(0, liga.index).split(' ').length >= 4) return { ini: s.ini + liga.index, fim: x.fim };
  const cortes = [...c.slice(s.ini, s.fim).matchAll(/[,;](?=\s)/g)].map((m) => s.ini + m.index);
  const k = cortes.filter((v) => v < x.ini).length;
  if (!k) return outros(s) ? null : fraseToda(t, s);
  const ini = cortes[k - 1]!, ultimo = k === cortes.length;
  if (c.slice(s.ini, cortes[0]).trim().split(/\s+/).length < 2 && k === 1 && !/:/.test(c.slice(s.ini, cortes[0]))) return null;
  const fim = ultimo ? s.fim - (/[.!?;:]$/.test(c.slice(s.ini, s.fim)) ? 1 : 0) : cortes[k]!;
  const pedaco = c.slice(ini + 1, fim);
  if (/^\s(?:que|onde|quando|o que)\s/.test(pedaco)) return ultimo ? { ini, fim } : null;
  if (/^\se\s/.test(pedaco)) return ultimo ? { ini, fim } : null;
  const e = ultimo ? pedaco.indexOf(' e ') : -1;
  if (e > 0) return x.fim <= ini + 1 + e ? { ini, fim: ini + 1 + e } : x.ini >= ini + 1 + e ? { ini: ini + 1 + e, fim } : { ini, fim };
  return { ini, fim };
}

const ORDEM = ['primeir', 'segund', 'terceir', 'quart', 'quint'];
/** "O último parágrafo", "a segunda frase". Indefinido quando não é isso; nulo quando não existe. */
function qual(t: string, x: string): Trecho | null | undefined {
  const m = /^(?:o |a )?(primeir|segund|terceir|quart|quint|penultim|ultim)[oa] (paragrafo|frase|linha)$/.exec(plano(x).trim());
  if (!m) return undefined;
  const l = m[2] === 'paragrafo' ? blocos(t) : m[2] === 'linha' ? linhas(t) : todas(t);
  return (m[1] === 'ultim' ? l.at(-1) : m[1] === 'penultim' ? l.at(-2) : l[ORDEM.indexOf(m[1]!)]) ?? null;
}
const semPontas = (x: string): string => x.trim().replace(/[\s.,;:!?]+$/, '').replace(/^["“'](.*)["”']$/, '$1').trim();
/** Sem o artigo, sem "a parte do" e sem "daqui". */
function alvo(x: string): string {
  let v = semPontas(x);
  const corta = (r: RegExp): void => {
    const m = r.exec(plano(v));
    if (m) v = semPontas(v.slice(0, m.index) + v.slice(m.index + m[0].length));
  };
  corta(/\s+(?:daqui|dai|(?:do|deste|desse) (?:texto|modelo|documento)|da folha|por favor|tambem)$/);
  corta(/^(?:a |o |essa? |esta? )?(?:parte|trecho|frase|linha|pedaco|campo) (?:que fala )?(?:d[oae]s? |sobre (?:[oa]s? )?|com (?:[oa]s? )?)/);
  corta(/^(?:[oa]s?|um|uma) (?=\S)/);
  return v;
}

type Saida = { partes: Parte[]; nao: string[]; notas: string[] };
const nada = (): Saida => ({ partes: [], nao: [], notas: [] });
const naoSei = (t: string): Saida => ({ ...nada(), nao: [t] });
const fraseDaNorma = (f: Folha): string => `Este trecho segue a ${segue(f)} e não sai por frase.`;

function tira(f: Folha, dito: string): Saida {
  const t = f.texto;
  const ref = qual(t, dito);
  if (ref === null) return naoSei(`Esta folha não tem ${semPontas(dito)}.`);
  if (ref) {
    const x = blocos(t).length < 2 && ref.ini === 0 && ref.fim === t.length ? null : /paragrafo|linha/.test(plano(dito)) ? linhaToda(t, ref) : fraseToda(t, ref);
    if (!x) return naoSei('Tirar isso deixaria a folha vazia.');
    if (daNorma(f, x)) return naoSei(fraseDaNorma(f));
    return { ...nada(), partes: [{ ...x, entra: '', porque: `É ${/frase|linha/.test(plano(dito)) ? 'a' : 'o'} ${semPontas(dito).replace(/^[oa] /i, '')}, como você pediu.` }] };
  }
  const so = /^(?:a |o )?(?:palavra|termo|expressao) /.exec(plano(dito));
  const v = so ? semPontas(dito.slice(so[0].length)) : alvo(dito);
  if (so) {
    const l = acha(t, v);
    if (!l.length) return naoSei(`Não achei ${aspas(v)} no texto desta folha.`);
    const bons = l.filter((x) => !daNorma(f, x));
    return { ...nada(), nao: bons.length < l.length ? [fraseDaNorma(f)] : [], partes: bons.map((x) => ({ ini: x.ini - (t[x.ini - 1] === ' ' ? 1 : 0), fim: x.fim, entra: '', porque: `Sai só a palavra ${aspas(v)}. Confira se a frase continua inteira.` })) };
  }
  const nome = chave(v.replace(/^\[|\]$/g, ''));
  const campos = lugares(t);
  let onde: Trecho[] = [...acha(t, v), ...campos.filter((c) => chave(c.campo) === nome)];
  if (!onde.length && nome) onde = campos.filter((c) => new RegExp(`(?:^| )${literal(nome)}(?: |$)`).test(chave(c.campo)));
  if (!onde.length) {
    const p = v.split(/\s*,\s*|\s+e\s+/).filter(Boolean);
    if (p.length > 1) return p.map((x) => tira(f, x)).reduce(soma);
    return naoSei(`Não achei ${aspas(v)} nesta folha.`);
  }
  const r = nada();
  for (const x of onde.sort((a, b) => a.ini - b.ini)) {
    const c = corte(t, x, onde);
    if (!c || !/[a-z0-9]/i.test(t.slice(0, c.ini) + t.slice(c.fim))) {
      const d = `Tirar ${aspas(v)} desmonta a frase onde está. Mude essa no texto, embaixo.`;
      if (!r.nao.includes(d)) r.nao.push(d);
    } else if (daNorma(f, c)) {
      if (!r.nao.includes(fraseDaNorma(f))) r.nao.push(fraseDaNorma(f));
    } else if (!r.partes.some((y) => y.ini <= c.ini && c.fim <= y.fim)) {
      const junto = [...new Set(camposDe(t.slice(c.ini, c.fim)).filter((k) => chave(k) !== nome && !chave(k).includes(nome)))];
      r.partes.push({ ...c, entra: '', porque: `É o trecho que fala de ${v}.`, ...(junto.length && { aviso: `Leva junto ${lista(junto.map((k) => `[${k}]`))}.` }) });
    }
  }
  return r;
}

/** Campo bem escrito fica; colchete solto sai, para nunca virar campo pela metade. */
export const limpaCampos = (t: string): string => pedacos(t).map((p) => ('campo' in p ? `[${p.campo.trim()}]` : p.t.replace(/[[\]]/g, ''))).join('');
const comoEsta = (de: string, y: string): string => (de.length > 1 && de === de.toUpperCase() && /\p{L}/u.test(de) ? y.toUpperCase() : /^\p{Lu}/u.test(de) ? alta(y) : y);
/** O campo com o nome como a Silvea escreve. */
function campoDe(f: Folha, x: string): string | undefined {
  const n = chave(x.replace(/^\[|\]$/g, ''));
  return [...f.conhecidos, ...camposDe(f.texto)].find((c) => chave(c) === n);
}

function troca(f: Folha, deDito: string, paraDito: string): Saida {
  const t = f.texto;
  const x = alvo(deDito.replace(/^(?:a |o )?(?:palavra|termo|expressão|expressao) /i, ''));
  const y = limpaCampos(alvo(paraDito.replace(/^(?:a |o )?(?:palavra|termo|expressão|expressao) /i, '')));
  if (!y) return naoSei('Diga o que entra no lugar.');
  if (!x) return naoSei('Diga o que sai.');
  if (/\bcid(?:10|11)?\b/.test(plano(x)) && !/\bcid(?:10|11)?\b/.test(plano(y))) return naoSei('O nome CID fica: é por ele que a Silvea pede a autorização antes de o código sair no papel.');
  const nome = chave(x.replace(/^\[|\]$/g, ''));
  const r = nada();
  const campos = lugares(t).filter((c) => chave(c.campo) === nome);
  const vira = campoDe(f, y);
  for (const c of campos) {
    if (vira) r.partes.push({ ini: c.ini, fim: c.fim, entra: `[${vira}]`, porque: `O campo [${vira}] entra inteiro no lugar de [${c.campo}].` });
    else if (sozinho(c.campo)) r.nao.push(`[${c.campo}] se preenche sozinho e não vira texto.`);
    else r.partes.push({ ini: c.ini, fim: c.fim, entra: `[${y.replace(/[[\]]/g, '')}]`, porque: 'A pergunta feita na hora muda de nome.' });
  }
  for (const o of acha(t, x)) {
    const de = t.slice(o.ini, o.fim);
    const p = comoEsta(de, o.plural && /[aeiou]$/.test(plano(y)) ? `${y}s` : y);
    // "do paciente" não combina com "pessoa": quem lê ajusta a palavra de antes.
    const art = /(?:^|\s)(o|do|no|ao|pelo|um|[dn]?es[ts]e|a|da|na|pela|uma|[dn]?es[ts]a)s?\s$/.exec(coberto(t).slice(Math.max(0, o.ini - 9), o.ini))?.[1];
    const fem = plano(y).split(' ')[0]!.replace(/s$/, '').endsWith('a'), masc = plano(y).split(' ')[0]!.replace(/s$/, '').endsWith('o');
    const briga = art && ((/^(?:o|do|no|ao|pelo|um|[dn]?es[ts]e)$/.test(art) && fem) || (/^(?:a|da|na|pela|uma|[dn]?es[ts]a)$/.test(art) && masc));
    const aviso = [briga && `Veja se ${aspas(art)}, antes dela, ainda combina.`, daNorma(f, o) && `O trecho segue a ${segue(f)}: confira antes de aceitar.`].filter(Boolean).join(' ');
    r.partes.push({ ini: o.ini, fim: o.fim, entra: p, porque: `${aspas(p)} no lugar de ${aspas(de)}.`, ...(aviso && { aviso }) });
  }
  const presos = [...new Set(lugares(t).filter((c) => chave(c.campo) !== nome && new RegExp(`(?:^| )${literal(nome)}s?(?: |$)`).test(chave(c.campo))).map((c) => c.campo))];
  if (!r.partes.length && !r.nao.length) r.nao.push(presos.length ? `${aspas(x)} só aparece dentro de ${lista(presos.map((c) => `[${c}]`))}, e o campo fica inteiro.` : `Não achei ${aspas(x)} nesta folha.`);
  else if (presos.length && r.partes.length) r.notas.push(`${lista(presos.map((c) => `[${c}]`))} ${presos.length > 1 ? 'são campos e ficam' : 'é campo e fica'} como ${presos.length > 1 ? 'estão' : 'está'}.`);
  return r;
}

const FECHO = /^(?:fico a disposicao|feito em duas vias|este documento e sigiloso|atenciosamente|[#\s,.]+$)/;
/** Onde acaba o assunto e começa o fecho da folha. */
function fimDoCorpo(t: string): { em: number; so: boolean } {
  const b = blocos(t), c = coberto(t);
  let i = b.length - 1;
  while (i > 0 && FECHO.test(c.slice(b[i]!.ini, b[i]!.fim))) i--;
  return { em: b[i]?.fim ?? 0, so: b.length < 2 };
}
type Lugar = 'alto' | 'fim' | undefined;
function poe(f: Folha, dito: string, lugar: Lugar): Saida {
  const t = f.texto;
  const entra = (x: string, porque: string, frase = false): Saida => {
    if (lugar === 'alto') return { ...nada(), partes: [{ ini: 0, fim: 0, entra: `${x}\n\n`, porque }] };
    const { em, so } = lugar === 'fim' ? { em: t.trimEnd().length, so: false } : fimDoCorpo(t);
    if (!em) return { ...nada(), partes: [{ ini: 0, fim: 0, entra: x, porque }] };
    return { ...nada(), partes: [{ ini: em, fim: em, entra: so && frase ? `${/[.!?]$/.test(t.slice(0, em)) ? '' : '.'} ${x}` : `\n\n${x}`, porque }] };
  };
  const ref = qual(t, dito);
  if (ref === null) return naoSei(`Esta folha não tem ${semPontas(dito)}.`);
  const muda = (x: Trecho): Saida => {
    const p = t.slice(x.ini, x.fim);
    if (!lugar) return naoSei('Diga para onde vai: no alto ou no fim.');
    if (lugar === 'alto' ? !t.slice(0, x.ini).trim() : !t.slice(x.fim).trim()) return naoSei(`Isso já está ${lugar === 'alto' ? 'no alto' : 'no fim'}.`);
    const r = entra(p, `Vai para ${lugar === 'alto' ? 'o alto' : 'o fim'} da folha.`);
    if (daNorma(f, x)) return { ...r, notas: [`O trecho de antes também fica: segue a ${segue(f)}.`] };
    r.partes.push({ ...linhaToda(t, x), entra: '', porque: `Sai daqui, porque foi para ${lugar === 'alto' ? 'o alto' : 'o fim'}.` });
    return r;
  };
  if (ref) return /frase/.test(plano(dito)) && !linhas(t).some((l) => l.ini === ref.ini && l.fim === ref.fim) ? naoSei('Só sei mudar de lugar uma linha ou um parágrafo inteiro.') : muda(ref);

  const que = /^(?:(?:a frase|o texto|escrito|dizendo) )?(?:que |:\s*)/.exec(plano(dito));
  const citado = /^\s*["“].+["”]\s*$/.test(dito);
  const v = limpaCampos(que ? semPontas(dito.slice(que[0].length)) : alvo(dito));
  if (!v) return naoSei('Diga o que entra.');
  const campo = campoDe(f, v);
  if (campo && !que && !citado) {
    const sozinha = linhas(t).find((l) => camposDe(t.slice(l.ini, l.fim)).length === 1 && chave(camposDe(t.slice(l.ini, l.fim))[0]!) === chave(campo) && todas(t).filter((s) => s.ini >= l.ini && s.fim <= l.fim).length === 1 && palavras(t.slice(l.ini, l.fim)).length <= 4);
    if (sozinha && lugar) return muda(sozinha);
    const tem = camposDe(t).some((c) => chave(c) === chave(campo));
    if (tem && !lugar) return naoSei(`[${campo}] já está na folha. Para mudar de lugar, diga no alto ou no fim.`);
    const r = entra(chave(campo) === 'data' ? `[${campo}]` : `${alta(campo)}: [${campo}]`, `Entra ${lugar === 'alto' ? 'no alto' : 'no fim'} e ${sozinho(campo) ? 'se preenche sozinho' : 'vira uma pergunta na hora'}.`);
    if (tem) r.notas.push(`[${campo}] continua também na frase onde já estava.`);
    return r;
  }
  const c = camposDe(v);
  if (c.length === 1 && `[${c[0]}]` === v) return entra(`${alta(c[0]!)}: ${v}.`, 'Vira uma pergunta na hora de fazer o documento.');
  if (!que && !citado && !c.length) return naoSei(`Não invento texto sobre ${aspas(v)}. Diga a frase, como "acrescenta que precisa de jejum", ou crie a pergunta com colchetes: [${v}].`);
  return entra(alta(/[.!?]$/.test(v) ? v : `${v}.`), 'É o que você pediu para acrescentar, com as suas palavras.', true);
}

/** Jeitos compridos que dizem o mesmo com menos. Só o que não muda o sentido. */
const COMPRIDO: [RegExp, string][] = [
  [/, para os devidos fins,/g, ''], [/\s?,? para os devidos fins(?=[.,])/g, ''], [/para fins de/g, 'para'], [/com (?:o objetivo|a finalidade|o intuito) de/g, 'para'], [/a fim de/g, 'para'],
  [/(?:tendo em vista|em virtude do fato de|devido ao fato de) que|devido ao fato de/g, 'porque'], [/em virtude de|em razao de|em decorrencia de/g, 'por'], [/(?:venho|vimos) por meio dest[ea](?: documento)? /g, ''],
  [/ate o presente momento|ate a presente data/g, 'até agora'], [/no presente momento|neste momento/g, 'agora'], [/(?:faz-se|se faz) necessari[oa]/g, 'é preciso'], [/caso haja necessidade/g, 'se precisar'], [/ou seja, /g, ''],
  [/durante o periodo de/g, 'por'], [/com relacao a|no que diz respeito a/g, 'sobre'], [/tem a necessidade de|necessita de/g, 'precisa de'], [/a partir do meu pedido/g, 'quando eu pedir'], [/, inclusive /g, ', '],
];
function encurta(f: Folha, dito: string): Saida {
  const t = f.texto;
  const m = /(?:o |a )?(?:primeir|segund|terceir|quart|quint|penultim|ultim)[oa] (?:paragrafo|frase|linha)/.exec(plano(dito));
  const ref = m ? qual(t, m[0]) : { ini: 0, fim: t.length };
  if (!ref) return naoSei(`Esta folha não tem ${m![0].replace(/^[oa] /, '').replace('ultimo', 'último').replace('paragrafo', 'parágrafo')}.`);
  const r = nada();
  const c = coberto(t);
  for (const [de, para] of COMPRIDO)
    for (const x of c.slice(ref.ini, ref.fim).matchAll(de)) {
      const y = { ini: ref.ini + x.index, fim: ref.ini + x.index + x[0].length };
      if (r.partes.some((p) => p.ini < y.fim && y.ini < p.fim)) continue;
      if (daNorma(f, y)) r.nao.includes(fraseDaNorma(f)) || r.nao.push(fraseDaNorma(f));
      else {
        // O que abria a frase com maiúscula passa a vez para a palavra seguinte.
        const maiuscula = /^\p{Lu}/u.test(t.slice(y.ini)) && !para && /\p{Ll}/u.test(t[y.fim] ?? '');
        r.partes.push({ ini: y.ini, fim: y.fim + (maiuscula ? 1 : 0), entra: maiuscula ? t[y.fim]!.toUpperCase() : comoEsta(t.slice(y.ini, y.fim), para), porque: 'Diz o mesmo com menos palavras.' });
      }
    }
  if (!r.partes.length && !r.nao.length) r.nao.push(`Não achei palavra sobrando ${m ? 'aí' : 'nesta folha'}. Encurtar mais mudaria o sentido: diga o que sai, como "tira o motivo".`);
  return r;
}

const VERBO = 'tira|tire|remove|remova|apaga|apague|retira|retire|exclui|exclua|troca|troque|substitui|substitua|muda|mude|poe|ponha|coloca|coloque|bota|bote|acrescenta|acrescente|adiciona|adicione|inclui|inclua|encurta|encurte|deixa|deixe';
const TIRA = /^(?:tir(?:a|e|ar)|remov(?:e|a|er)|apag(?:a|ue|ar)|retir(?:a|e|ar)|exclu(?:i|a|ir)|cort(?:a|e|ar)) /;
const TROCA = /^(?:troc(?:a|ar)|troque|substitu(?:i|a|ir)|mud(?:a|e|ar)|alter(?:a|e|ar)) /;
const POE = /^(?:poe|ponha|por|coloc(?:a|ar)|coloque|bot(?:a|e|ar)|mov(?:e|a|er)|pass(?:a|e|ar)|lev(?:a|e|ar)|acrescent(?:a|e|ar)|adicion(?:a|e|ar)|inclu(?:i|a|ir)|inser(?:e|ir)|insira|escrev(?:e|a|er)|sob(?:e)|suba|desc(?:e|a)) /;
const CURTO = /^(?:(?:deix(?:a|e|ar)|faz|faca|torn(?:a|e|ar)) (?=.*\b(?:curt|enxut|breve)[oa]?)|(?:encurt(?:a|e|ar)|resum(?:e|a|ir)|enxug(?:a|ue|ar))(?: |$))/;
const ALTO = /,?\s*(?:(?:n|pr|a|para )o |l[aá] n?o? ?)?(?:alto|topo|comeco|inicio)(?: d[aeo] ?(?:folha|texto|pagina|modelo|documento))?$|,?\s*(?:la )?em cima$/;
const FIM = /,?\s*(?:(?:n|pr|a|para )o |la n?o? ?)?(?:fim|final|pe|rodape)(?: d[aeo] ?(?:folha|texto|pagina|modelo|documento))?$|,?\s*(?:la )?embaixo$|,?\s*por ultimo$/;
export const SABE = 'Sei tirar, trocar, pôr no alto ou no fim, acrescentar e encurtar.';

/** Uma frase pode trazer mais de um pedido: "tira o CID e põe a data no alto". */
function pedidos(frase: string): string[] {
  const o = frase.normalize('NFC').replace(/\s+/g, ' ').trim();
  const liso = plano(o).replace(/["“][^"”]*["”]/g, (x) => '"'.repeat(x.length));
  if (/^(?:onde|em vez|no lugar)/.test(liso)) return [o];
  const r: string[] = [];
  let ini = 0;
  for (const m of liso.matchAll(new RegExp(`(?:[,;.]\\s*)?(?:\\s(?:e|depois|e depois|e tambem)\\s|(?<=[,;.])\\s)(?=(?:${VERBO})\\s)`, 'g'))) {
    r.push(o.slice(ini, m.index));
    ini = m.index + m[0].length;
  }
  return [...r, o.slice(ini)].map((x) => x.replace(/^[\s,;.]+|[\s,;.]+$/g, '')).filter(Boolean);
}
const soma = (a: Saida, b: Saida): Saida => ({ partes: [...a.partes, ...b.partes], nao: [...new Set([...a.nao, ...b.nao])], notas: [...new Set([...a.notas, ...b.notas])] });

function um(f: Folha, dito: string): Saida {
  const cortesia = /^(?:por favor,? |pode |voce pode |(?:eu )?(?:quero|queria|preciso) )+/.exec(plano(dito))?.[0].length ?? 0;
  const o = dito.slice(cortesia);
  const p = plano(o);
  const resto = (r: RegExp): string => o.slice(r.exec(p)![0].length);
  const vez = /^(?:onde (?:diz|esta|fala|tem)|em vez de|no lugar de) (.+?)(?:,\s*|\s+)(?:poe|ponha|coloca|coloque|bota|escreve|escreva|usa|use) (.+)$/d.exec(p);
  if (vez) return troca(f, o.slice(...vez.indices![1]!), o.slice(...vez.indices![2]!));
  if (CURTO.test(p)) return encurta(f, resto(CURTO));
  if (TIRA.test(p)) return tira(f, resto(TIRA));
  const lugar = (x: string): [string, Lugar] => {
    const l = plano(x);
    const a = ALTO.exec(l), b = FIM.exec(l);
    return a ? [x.slice(0, a.index), 'alto'] : b ? [x.slice(0, b.index), 'fim'] : [x, undefined];
  };
  if (TROCA.test(p)) {
    const r = resto(TROCA);
    const m = /^(["“].+?["”]|.+?) (?:por|para|pra) (.+)$/d.exec(plano(r));
    if (m && !ALTO.test(` ${plano(r).slice(m.indices![2]![0])}`)) return troca(f, r.slice(...m.indices![1]!), r.slice(...m.indices![2]!));
    const [x, onde] = lugar(r);
    return onde ? poe(f, x.replace(/ (?:para|pra|de lugar)$/, ''), onde) : naoSei('Diga o que sai e o que entra, como "troca paciente por cliente".');
  }
  if (POE.test(p)) {
    const [x, onde] = lugar(semPontas(resto(POE)));
    return poe(f, x, onde ?? (/^(?:sob|suba)/.test(p) ? 'alto' : /^desc/.test(p) ? 'fim' : undefined));
  }
  return naoSei(`Não sei fazer ${aspas(dito)}. ${SABE}`);
}

export function ajusta(frase: string, f: Folha): Ajuste {
  const l = pedidos(frase);
  if (!l.length) return nada();
  const r = l.map((x) => um(f, x)).reduce(soma);
  const partes: Parte[] = [];
  for (const p of [...r.partes].sort((a, b) => a.ini - b.ini || a.fim - b.fim)) {
    const u = partes.at(-1);
    if (u && p.ini < u.fim) r.nao.push('Dois pedidos mexem no mesmo trecho. Responda este e peça o outro depois.');
    else if (partes.length < 60) partes.push(p);
  }
  return { partes, nao: [...new Set(r.nao)], notas: r.notas };
}

/** O que a pessoa escreveu ao ajustar serve? Campo do sistema não some por engano, nem fica pela metade. */
export function confere(p: Parte, entra: string): string {
  if (limpaCampos(entra) !== entra) return 'Um campo ficou com o colchete aberto.';
  const tem = new Set(camposDe(entra).map(chave));
  const falta = camposDe(p.entra).filter((c) => sozinho(c) && !tem.has(chave(c)));
  return falta.length ? `Faltou ${lista(falta.map((c) => `[${c}]`))}, que se preenche sozinho.` : '';
}
/** Põe uma parte no texto e acerta o lugar das que ainda esperam. */
export function aceita(texto: string, partes: Parte[], i: number, entra = partes[i]!.entra): { texto: string; partes: Parte[] } {
  const p = partes[i]!;
  const d = entra.length - (p.fim - p.ini);
  return {
    texto: texto.slice(0, p.ini) + entra + texto.slice(p.fim),
    partes: partes.filter((_, k) => k !== i).map((q, k) => (k >= i ? { ...q, ini: q.ini + d, fim: q.fim + d } : q)),
  };
}

export type Traco = { t: string } | { campo: string } | { i: number; sai: string; entra: string } | { nota: number };
/** A folha com as mudanças dentro. A nota da parte viva entra embaixo da linha dela. */
export function desenha(texto: string, partes: Parte[], viva = -1): Traco[] {
  const r: Traco[] = [];
  let nota = -1;
  const v = partes[viva];
  if (v) {
    const base = v.fim > v.ini && texto[v.fim - 1] === '\n' ? v.fim - 1 : v.fim;
    const n = v.ini === v.fim ? v.fim : texto.indexOf('\n', base);
    nota = Math.max(v.fim, n < 0 ? texto.length : n);
    for (const p of partes) if (p.ini < nota && nota < p.fim) nota = p.fim;
  }
  let i = 0;
  const texta = (ate: number): void => {
    r.push(...pedacos(texto.slice(i, ate)));
    i = ate;
  };
  const poeNota = (ate: number): void => {
    if (nota < i || nota > ate) return;
    texta(nota);
    r.push({ nota: viva });
    if (texto[i] === '\n' && i < ate) i++;
    nota = -1;
  };
  partes.forEach((p, k) => {
    if (k > viva && nota >= 0 && nota <= p.ini) poeNota(p.ini);
    texta(p.ini);
    const u = r.at(-1);
    // A nota já quebra a linha: a quebra que viria depois dela não abre um buraco.
    r.push({ i: k, sai: texto.slice(p.ini, p.fim).replace(u && 'nota' in u ? /^\n/ : /^$/, ''), entra: p.entra });
    i = p.fim;
  });
  if (nota >= 0) poeNota(texto.length);
  texta(texto.length);
  return r;
}
/** Frases que dão certo nesta folha. Exemplo que não funciona aqui não aparece. */
export function exemplos(f: Folha, dono = 'paciente'): string[] {
  const serve = (x: string): boolean => ajusta(x, f).partes.length > 0;
  const tirar = camposDe(f.texto).filter((c) => !sozinho(c)).map((c) => `tira ${c}`).find(serve);
  const outros = [`troca ${dono} por ${dono === 'paciente' ? 'cliente' : 'responsável'}`, 'põe a data no alto', 'acrescenta que precisa de acompanhante', 'deixa mais curto o último parágrafo'];
  return [...(tirar ? [tirar] : []), ...outros.filter(serve)].slice(0, 4);
}
