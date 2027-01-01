/** Quanto a pessoa toma em cada hora do dia, quando a frase diz mais de uma dose. Conta só o que tem certeza: no resto, quem receita escreve a quantidade. */

const N: Record<string, number> = { meio: 0.5, meia: 0.5, uma: 1, duas: 2, catorze: 14, cento: 100 };
const conta = (de: number, passo: number, nomes: string): void => nomes.split(' ').forEach((p, i) => (N[p] = de + i * passo));
conta(1, 1, 'um dois tres quatro cinco seis sete oito nove dez onze doze treze quatorze quinze dezesseis dezessete dezoito dezenove');
conta(20, 10, 'vinte trinta quarenta cinquenta sessenta setenta oitenta noventa');
conta(100, 100, 'cem duzentos trezentos');
/** `7`, `1,5`, `sete` e, somando as partes, `cento e vinte e um`. */
export const num = (t: string): number => (/^\d/.test(t) ? parseFloat(t.replace(',', '.')) : t.split(/\s+e\s+/).reduce((s, p) => s + (N[p] ?? 0), 0));
export const entre = (de: number, ate: number): string => Object.keys(N).filter((p) => N[p]! >= de && N[p]! < ate).join('|');
/** Um número, em algarismo ou por extenso. O composto vem antes: em "vinte e um dias" são 21, e não 1. O servidor lê igual, em `clinico/src/avisos.rs`. */
export const PAL = `\\d+(?:,\\d+)?|(?:(?:${entre(100, 999)})\\s+e\\s+)?(?:(?:${entre(20, 100)})\\s+e\\s+(?:${entre(1, 10)})|${entre(0, 999)})`;
export const UNIDADE = 'comprimidos?|capsulas?|gotas?|unidades?|ui|ml|jatos?|puffs?|ampolas?|saches?|envelopes?|colher(?:es)?|aplicac(?:ao|oes)|inalac(?:ao|oes)|adesivos?|supositorios?|ovulos?|drageas?|pastilhas?|doses?';

const REFEICAO = '(?:(?:n[oa]|(?:antes|depois) d[oa]|apos [oa]|junto (?:com|d)[ oa]+|e d?[oa]?) ?)?';
const HORAS: [number, string][] = [
  [8, `${REFEICAO}cafe da manha|(?:no|antes do|depois do|apos o|junto com o) cafe|(?:(?:de|pela|na|a) )?\\bmanha|em jejum|ao acordar|(?<!mais )\\bcedo\\b`],
  [12, `${REFEICAO}\\balmoco|ao meio.dia`], [16, '(?:a|de|pela) tarde|no lanche(?: da tarde)?'],
  [19, `${REFEICAO}\\bjanta(?:r\\b|\\b)`], [21, '(?:a|de|pela|e) noite|ao (?:se )?deitar|antes de (?:dormir|deitar)'],
];
const MOMENTO = new RegExp(HORAS.map(([, r]) => `(${r})`).join('|'), 'g');
const QUANTO = `(${PAL})(\\s+e\\s+mei[oa])?(?:\\s+(?:${UNIDADE})\\b)?(\\s+e\\s+mei[oa]\\b)?`;
const LOGO_ANTES = new RegExp(`(?:^|[\\s,;])${QUANTO}(?:\\s+(?:por )?via oral)?[\\s,:]*(?:\\bas?\\s+)?$`);
const LOGO_DEPOIS = new RegExp(`^[\\s,:]*(?:(?:tomar|dar|usar|mais) )?${QUANTO}`);
/** Dose escrita com a unidade. "Com 200 ml de água" e "até 4 comprimidos" não são dose. */
const DOSE = new RegExp(`(?:^|\\s)(?:${PAL})(?:\\s+e\\s+mei[oa])?\\s*(?:${UNIDADE})\\b(?!\\s+de\\s+(?:agua|leite|suco|soro))`, 'g');
export const OUTRA_COISA = /\b(?:com|em|ate|maximo(?: de)?|total(?: de)?|dispensar|cada|caixas?(?: de)?|frascos?(?: de)?)$/;
/** O que muda de dose no meio do tratamento. */
const MUDA = new RegExp(`\\brepet\\w+\\s+(?:a dose |mais uma |outra )?(?:em|apos|depois|daqui|dia)\\b|\\b(?:primeir[oa]s?|1o|demais dias|dias seguintes|dose de ataque|desmam\\w*|(?:reduz|diminu|aument)\\w*\\s+(?:para|a dose|em|ate))\\b|(?:\\bdepois\\b(?! d[aeo]s?\\b)|\\bem seguida\\b|\\ba seguir\\b|\\bapos isso\\b).*?(?<![\\d,])(?:${PAL})(?!\\s*(?:\\([^)]*\\)\\s*)?(?:dias?|semanas?|mes(?:es)?)\\b)\\b`);
const dose = (m: RegExpExecArray): number => { const n = num(m[1]!); return (m[2] || m[3]) && n >= 1 ? n + 0.5 : n; };

export interface Tomadas {
  tomadas: { h: number; dose: number }[];
  /** A dose muda e a frase não deixa somar com certeza: em etapas, ou com mais de uma dose na mesma hora. */
  incerta: boolean;
  /** Onde estão, na frase, os números que são dose de uma hora ou a própria hora. */
  usou: [number, number][];
  /** "De manhã ou à noite": a frase não escolhe. */
  ou: boolean;
}
const NUM_DE_HORA = /(?<![\d/.,:])(\bas )?\b([01]?\d|2[0-4])(:[0-5]\d| horas?(?: (?:e )?(?:15|30|45)\b(?! (?:min|horas))| e meia\b)?| ?h[0-5]\d)?(?![\d/:]|[.,]\d)/g;
const NAO_E_RELOGIO = new RegExp(`^\\s*(?:antes|depois|apos|em|as|a|de|no|na|pela|dias?|semanas?|mes|meses|vez|vezes|x|min\\w*|mg|mcg|g|%|${UNIDADE})\\b(?! (?:manha|tarde|noite|madrugada|por|ate|durante|uso|todo|sem)\\b)`);
/** "Às 8 horas e às 14 horas", "às 7, 13 e 21 horas", "22 horas": a hora do relógio, e não de quantas em quantas. */
function relogios(t: string): { de: number; ate: number; h: number }[] {
  const l = [...t.matchAll(NUM_DE_HORA)].map((m) => ({ de: m.index, ate: m.index + m[0].length, as: Boolean(m[1]), marca: Boolean(m[3]), h: Number(m[2]) || 24 }))
    .filter((x) => !NAO_E_RELOGIO.test(t.slice(x.ate)) && (x.as || !/\b(?:de|em|cada|por|durante|ha|apos|ate|a|dentro de)\s*$/.test(t.slice(0, x.de))));
  const grupos: (typeof l)[] = [];
  for (const x of l) {
    const g = grupos.at(-1);
    if (g && /^\s*(?:,|e|\/|,\s*e)\s*$/.test(t.slice(g.at(-1)!.ate, x.de))) g.push(x);
    else grupos.push([x]);
  }
  return grupos.filter((g) => g.some((x) => x.as) || (g.at(-1)!.marca && (g.length > 1 || g[0]!.h > 4))).flat();
}
/** `t` vem sem acento e em minúscula. `cada` é a dose da frase, que vale no momento que não diz a sua. */
export function lesTomadas(t: string, cada: number, porIntervalo: boolean): Tomadas {
  // "Não tomar à noite" fala de uma hora em que o remédio não entra.
  const sim = t.replace(/(?<!\bdia )\b(?:nao|nunca|evit\w*|lavar|lave|enxagu\w+|retir\w+|remov\w+)\b[^.,;]*/g, (x) => ' '.repeat(x.length));
  const escritas = [...sim.matchAll(DOSE)].filter((d) => !OUTRA_COISA.test(sim.slice(0, d.index).trimEnd()));
  const relogio = relogios(sim), usou = relogio.map((x): [number, number] => [x.de, x.ate]);
  const doDia = [...sim.matchAll(MOMENTO)].map((m) => ({ de: m.index, ate: m.index + m[0].length, h: HORAS[m.slice(1).findIndex((x) => x !== undefined)]![0] }));
  // "À noite, às 22 horas" é uma tomada só.
  const quando = [...doDia, ...relogio.filter((r) => !doDia.some((d) => Math.abs(d.h - r.h) < 5))].sort((a, b) => a.de - b.de);
  const ou = quando.some((q, i) => i > 0 && /^[\s,]*ou\s*$/.test(sim.slice(quando[i - 1]!.ate, q.de)));
  // "De manhã, 1 comprimido; à noite, 2": a dose vem depois da hora, e não antes.
  const primeira = escritas[0]?.index ?? 0, invertida = quando.length > 1 && quando[0]!.de < primeira;
  const tomadas: { h: number; dose: number; sua: boolean }[] = [];
  let incerta = MUDA.test(sim), suas = 0, ultima = cada;
  for (const q of quando) {
    const m = invertida ? LOGO_DEPOIS.exec(sim.slice(q.ate)) : LOGO_ANTES.exec(sim.slice(0, q.de));
    if (m) {
      suas++;
      ultima = dose(m);
      usou.push(invertida ? [q.ate + m.index, q.ate + m.index + m[0].length] : [m.index, q.de]);
    }
    const ja = tomadas.find((x) => x.h === q.h);
    if (!ja) tomadas.push({ h: q.h, dose: ultima, sua: Boolean(m) });
    else if (m && ja.sua) incerta = true;
    else if (m) Object.assign(ja, { dose: ultima, sua: true });
  }
  // Dose que não é de hora nenhuma, ou que se soma a "de 8 em 8 horas": a conta não é nossa.
  if (escritas.length > Math.max(1, suas) || (porIntervalo && suas > 1)) incerta = true;
  return { tomadas: tomadas.map(({ h, dose: d }) => ({ h, dose: d })).sort((a, b) => a.h - b.h), incerta, usou, ou };
}
