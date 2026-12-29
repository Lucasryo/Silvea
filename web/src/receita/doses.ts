/** Quanto a pessoa toma em cada hora do dia, quando a frase diz mais de uma dose. Conta só o que tem certeza: no resto, quem receita escreve a quantidade. */

/** Número como se escreve em receita: `7`, `2,5`, `dez`, `vinte e um`, `cento e vinte`. */
const N: Record<string, number> = {
  um: 1, uma: 1, meio: 0.5, meia: 0.5, dois: 2, duas: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8, nove: 9, dez: 10, onze: 11, doze: 12, treze: 13, quatorze: 14, catorze: 14, quinze: 15, dezesseis: 16, dezessete: 17, dezoito: 18, dezenove: 19,
  vinte: 20, trinta: 30, quarenta: 40, cinquenta: 50, sessenta: 60, setenta: 70, oitenta: 80, noventa: 90, cem: 100, cento: 100,
};
const DEZENAS = 'vinte|trinta|quarenta|cinquenta|sessenta|setenta|oitenta|noventa';
export const PAL = `\\d+(?:,\\d+)?|(?:cento\\s+e\\s+)?(?:${DEZENAS})(?:\\s+e\\s+(?:uma?|dois|duas|tres|quatro|cinco|seis|sete|oito|nove))?|${Object.keys(N).filter((x) => N[x]! < 20 || x === 'cem').join('|')}`;
export const num = (t: string): number => (/^\d/.test(t) ? parseFloat(t.replace(',', '.')) : t.split(/\s+e\s+/).reduce((s, x) => s + (N[x] ?? 0), 0)) || 0;
export const UNIDADE = 'comprimidos?|capsulas?|gotas?|unidades?|ml|jatos?|ampolas?|saches?|colher(?:es)?|aplicac(?:ao|oes)|adesivos?|doses?';

const REFEICAO = '(?:(?:n[oa]|(?:antes|depois) d[oa]|apos [oa]|junto (?:com|d)[ oa]+|e d?[oa]?) ?)?';
const HORAS: [number, string][] = [
  [8, `${REFEICAO}cafe da manha|(?:no|antes do|depois do|apos o|junto com o) cafe|(?:(?:de|pela|na|a) )?\\bmanha|em jejum|ao acordar`],
  [12, `${REFEICAO}\\balmoco|ao meio.dia`], [16, '(?:a|de|pela) tarde|no lanche(?: da tarde)?'],
  [19, `${REFEICAO}\\bjanta(?:r\\b|\\b)`], [21, '(?:a|de|pela|e) noite|ao (?:se )?deitar|antes de (?:dormir|deitar)'],
];
const MOMENTO = new RegExp(HORAS.map(([, r]) => `(${r})`).join('|'), 'g');
const QUANTO = `(${PAL})(\\s+e\\s+mei[oa])?(?:\\s+(?:${UNIDADE})\\b)?(\\s+e\\s+mei[oa]\\b)?`;
const LOGO_ANTES = new RegExp(`(?:^|[\\s,;])${QUANTO}(?:\\s+(?:por )?via oral)?[\\s,:]*$`);
const LOGO_DEPOIS = new RegExp(`^[\\s,:]*(?:(?:tomar|dar|usar|mais) )?${QUANTO}`);
/** Dose escrita com a unidade. "Com 200 ml de água" e "até 4 comprimidos" não são dose. */
const DOSE = new RegExp(`(?:^|\\s)(?:${PAL})(?:\\s+e\\s+mei[oa])?\\s*(?:${UNIDADE})\\b(?!\\s+de\\s+(?:agua|leite|suco|soro))`, 'g');
const OUTRA_COISA = /\b(?:com|em|ate|maximo(?: de)?|total(?: de)?|dispensar|cada|caixas?(?: de)?|frascos?(?: de)?)$/;
/** O que muda de dose no meio do tratamento. */
const MUDA = new RegExp(`\\b(?:primeir[oa]s?|1o|demais dias|dias seguintes|dose de ataque|desmam\\w*|(?:reduz|diminu|aument)\\w*\\s+(?:para|a dose|em|ate))\\b|(?:\\bdepois\\b(?! d[aeo]s?\\b)|\\bem seguida\\b|\\ba seguir\\b|\\bapos isso\\b).*?(?<![\\d,])(?:${PAL})(?!\\s*(?:\\([^)]*\\)\\s*)?(?:dias?|semanas?|mes(?:es)?)\\b)\\b`);
const dose = (m: RegExpExecArray): number => { const n = num(m[1]!); return (m[2] || m[3]) && n >= 1 ? n + 0.5 : n; };

export interface Tomadas {
  tomadas: { h: number; dose: number }[];
  /** A dose muda e a frase não deixa somar com certeza: em etapas, ou com mais de uma dose na mesma hora. */
  incerta: boolean;
}
/** `t` vem sem acento e em minúscula. `cada` é a dose da frase, que vale no momento que não diz a sua. */
export function lesTomadas(t: string, cada: number, porIntervalo: boolean): Tomadas {
  // "Não tomar à noite" fala de uma hora em que o remédio não entra.
  const sim = t.replace(/(?<!\bdia )\b(?:nao|nunca|evit\w*)\b[^.,;]*/g, ' ').replace(/\bmanha e noite\b/g, 'manha e a noite');
  const escritas = [...sim.matchAll(DOSE)].filter((d) => !OUTRA_COISA.test(sim.slice(0, d.index).trimEnd()));
  const quando = [...sim.matchAll(MOMENTO)].map((m) => ({ de: m.index, ate: m.index + m[0].length, h: HORAS[m.slice(1).findIndex((x) => x !== undefined)]![0] }));
  // "De manhã, 1 comprimido; à noite, 2": a dose vem depois da hora, e não antes.
  const primeira = escritas[0]?.index ?? 0, invertida = quando.length > 1 && quando[0]!.de < primeira;
  const tomadas: { h: number; dose: number; sua: boolean }[] = [];
  let incerta = MUDA.test(sim), suas = 0, ultima = cada;
  for (const q of quando) {
    const m = invertida ? LOGO_DEPOIS.exec(sim.slice(q.ate)) : LOGO_ANTES.exec(sim.slice(0, q.de));
    if (m) { suas++; ultima = dose(m); }
    const ja = tomadas.find((x) => x.h === q.h);
    if (!ja) tomadas.push({ h: q.h, dose: ultima, sua: Boolean(m) });
    else if (m && ja.sua) incerta = true;
    else if (m) Object.assign(ja, { dose: ultima, sua: true });
  }
  // Dose que não é de hora nenhuma, ou que se soma a "de 8 em 8 horas": a conta não é nossa.
  if (escritas.length > Math.max(1, suas) || (porIntervalo && suas > 1)) incerta = true;
  return { tomadas: tomadas.map(({ h, dose: d }) => ({ h, dose: d })).sort((a, b) => a.h - b.h), incerta };
}
