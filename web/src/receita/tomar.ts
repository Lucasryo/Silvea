/** Lê a frase de como tomar: quanto, quantas vezes e até quando. À parte da receita: a consulta e o celular só precisam disto. */
import type { ItemReceita } from '../nucleo/tipos';
import { semAcento } from '../nucleo/texto';
import { lesTomadas, num, OUTRA_COISA, PAL, UNIDADE } from './doses';
import { comoSeEscreve, divideODia } from './escrita';
import { doseFalada } from './palavras';

export { doseFalada, feminina, unidades } from './palavras';

export interface Leitura {
  dose: number;
  vezes: number;
  /** Horas do dia sugeridas, só para desenhar o dia. */
  horas: number[];
  /** Quanto em cada uma das horas, na mesma ordem. */
  doses: number[];
  /** Quanto no dia inteiro. Zero quando a frase não deixa somar com certeza. */
  porDia: number;
  /** A dose muda no meio do tratamento, ou a frase diz mais de uma e não dá para somar. */
  incerta: boolean;
  quando: string;
  dias: number;
  continuo: boolean;
  /** Só se precisar: não entra no horário fixo. */
  seNecessario: boolean;
  extras: string[];
  quantidade: number;
  completa: boolean;
  /** A unidade da dose, na palavra da frase: `comprimido`, `jato`. Vazia quando ela não diz. */
  un: string;
  /** A dose ou o ritmo muda no caminho: só a frase inteira diz como tomar, e nenhum campo fala por ela. */
  esquema: boolean;
  /** A frase já por extenso. */
  escrito: string;
  /** A mesma frase, sem acento e com espaço no lugar de tudo o que foi lido: o que ficou ninguém entendeu. */
  resto: string;
}

const POR_INTERVALO: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [6, 14, 22], 4: [6, 12, 18, 24], 6: [2, 6, 10, 14, 18, 22] };
const POR_DIA: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [8, 14, 20], 4: [8, 12, 16, 20] };
const EXTRAS: [string, RegExp][] = [
  ['junto com a comida', /(junto )?com a (comida|racao)|na comida/], ['depois de comer', /depois de comer|apos (as )?refeic/], ['em jejum', /jejum/], ['com um copo de água', /agua/], ['se tiver dor', /\bse (?:tiver |houver )?dor\b|em caso de dor/],
];

/** `7 dias`, `sete dias` e, como se escreve em receita, `7 (sete) dias`. "Meio dia" é hora. */
export const PRAZO = `(?!mei[oa]\\b)(${PAL})(?:\\s*\\([^)]*\\))?\\s*(dias?|semanas?|mes(?:es)?)\\b`;
/** `2 semanas` em dias: 14. */
export const emDias = (n: string, tempo: string): number => Math.round(num(n) * (tempo.startsWith('sem') ? 7 : tempo.startsWith('mes') ? 30 : 1));

/** O nome único da unidade: "gts", "gotas" e "gota" são gota. */
const UN: [RegExp, string][] = [
  [/^comprimido/, 'comprimido'], [/^capsula/, 'cápsula'], [/^gota/, 'gota'], [/^(?:unidade|ui)/, 'unidade'], [/^(?:jato|puff)/, 'jato'], [/^ampola/, 'ampola'], [/^(?:sache|envelope)/, 'sachê'], [/^aplicac/, 'aplicação'],
  [/^supositorio/, 'supositório'], [/^ovulo/, 'óvulo'], [/^dragea/, 'drágea'], [/^inalac/, 'inalação'], [/^colher/, 'colher'],
];
const unidadeDe = (t: string): string => UN.find(([r]) => r.test(t))?.[1] ?? t.replace(/s$/, '');
const NO = '(?:^|(?<=[\\s,;:(]))';
const DOSE = new RegExp(`${NO}(${PAL})(\\s+e\\s+mei[oa])?\\s*(${UNIDADE})\\b(\\s+e\\s+mei[oa]\\b)?`, 'g');
/** "1 a 2 comprimidos", "1-2 gotas", "1 comprimido ou 2": quem escolhe é quem toma, e a conta não é nossa. */
const FAIXA = new RegExp(`${NO}(${PAL})\\s*(?:(?:${UNIDADE})\\s+)?(?:-|a|ou|ate)\\s*(${PAL})\\s*(${UNIDADE})\\b|${NO}(${PAL})\\s*(${UNIDADE})\\s+(?:a|ou)\\s+(?:${PAL})\\b(?!\\s*(?:h|horas?|vez(?:es)?|x|dias?)\\b)`);
const HORA = '(?:h|hs|horas?)';
const INTERVALO = new RegExp(`\\b(?:de\\s+)?(?<![\\d/.,])(${PAL})\\s*${HORA}?\\s*em\\s+(${PAL})\\s*${HORA}\\b|\\b(?:a\\s+)?cada\\s+(${PAL})\\s*${HORA}\\b|\\bde\\s+(hora) em hora\\b|\\b(?:a )?cada (hora)\\b`, 'g');
/** "A cada 4 a 6 horas": é ritmo, mas não diz quantas vezes. */
const FAIXA_H = new RegExp(`\\b(?:de|(?:a\\s+)?cada|${PAL})\\s*(?:${PAL})?\\s*${HORA}?\\s*(?:-|a|ou|ate)\\s*(?:cada\\s+)?(?:${PAL})\\s*${HORA}\\b`);
const VEZES = new RegExp(`${NO}(${PAL})\\s*(?:vezes|vez|x)\\s*(?:por|ao|no|a|/)\\s*dia\\b|${NO}(${PAL})\\s*vez(?:es)?\\s*diarias?\\b`, 'g');
/** O número que está na frase e não é dose, nem ritmo, nem prazo: o teto, a água, a data, a medida que manda tomar. */
const MEDIDA = '\\d[\\d.,]*(?:\\s*/\\s*\\d+)?\\s*(?:mg/dl|mmhg|graus|o?c\\b|%|bpm)?';
const AO_LADO: RegExp[] = [
  new RegExp(`\\b(?:no\\s+|dose\\s+)?max(?:imo|ima)?\\.?\\s*(?:de\\s+|ate\\s+)?(?:${PAL})(?:\\s*(?:${UNIDADE}|vez(?:es)?|x|mg|g)\\b)?(?:\\s*(?:por|ao|em|a cada|/)\\s*(?:dia|24\\s*${HORA}))?`, 'g'),
  new RegExp(`\\bnao\\s+(?:passar|ultrapassar|exceder)\\s+(?:de\\s+)?(?:${PAL})(?:\\s*(?:${UNIDADE}|vez(?:es)?|x|mg|g)\\b)?(?:\\s*(?:por|ao|em|a cada|/)\\s*(?:dia|24\\s*${HORA}))?`, 'g'),
  new RegExp(`\\bate\\s+(?:${PAL})\\s*(?:${UNIDADE})\\s*(?:por|ao|em|/)\\s*(?:dia|24\\s*${HORA})`, 'g'),
  new RegExp(`\\b(?:com|em|n[oa]|dilui\\w*\\s+em|dissolv\\w+\\s+em)\\s+(?:(?:${PAL})\\s*)?(?:ml|copos?(?:\\s+cheios?)?)?\\s*(?:de\\s+|d.)?(?:agua|leite|suco|soro)\\b`, 'g'),
  new RegExp(`${NO}(?:${PAL}|meia)\\s*(?:min(?:utos?)?|${HORA})\\s+(?:antes|depois|apos)\\b|\\b(?:por|durante)\\s+(?:${PAL})\\s*(?:min(?:utos?)?|segundos?)\\b|\\bapos\\s+(?:${PAL})\\s*(?:min(?:utos?)?|${HORA})\\b`, 'g'),
  /\b(?:a partir(?: d[eoa])?|desde|ate|(?:no )?dia|em|inici\w*(?: em)?|comec\w*(?: em)?|retorn\w*(?: em)?)\s*(?:o )?(?:dia )?\d{1,2}\s?\/\s?\d{1,2}(?:\s?\/\s?\d{2,4})?\b(?!\s*(?:h|horas?|comprimidos?|capsulas?)\b)/g,
];
const CONDICAO = new RegExp(`\\b(?:se|caso|quando)\\b[^,.;]*?(?:[<>≥≤]=?|(?:acima|abaixo)\\s+de|maior\\s+(?:do\\s+)?que|menor\\s+(?:do\\s+)?que|passar\\s+de|mais\\s+de)\\s*${MEDIDA}`, 'g');
const SE = /\bse (?:tiver |houver |muita |muito |for |estiver )?(?:precis\w+|necessario|dor\b|dores|febr\w+|enjoo|nausea\w*|vomit\w*|colica\w*|coceira|coçar|cocar|prurido|tosse|insonia|crise\w*|azia|tont\w+|falta de ar|chiado|chiar|cansaco|dispneia|ansiedade|agitac\w+|alergia|diarreia|gases|espirro\w*|congest\w+|enxaqueca|ardor|espasmo\w*|soluco\w*)\b|em caso|\bquando (?:precis\w+|necessario|tiver|doer)\b|\bconforme (?:a )?necess\w+/g;
/** Dose única é uma tomada e acabou. "Dose única diária" é todo dia. */
const UNICA = /\b(?:em )?(?:(?:dose|tomada|aplicacao) unica|(?:uma )?unica (?:dose|vez|tomada))\b(?!\s*(?:ao|por)? ?(?:diari|dia\b|seman|mes))|\b(?:de|tudo de) uma (?:so )?vez\b(?! (?:ao|por))/;

export function leInstrucao(frase: string): Leitura {
  const escrito = comoSeEscreve(frase.normalize('NFC')), todo = semAcento(escrito);
  // `t` é o que se lê; `resto`, o que ainda não tem dono. Os dois têm sempre o tamanho da frase, e o que já foi lido vira espaço.
  let t = todo, resto = todo;
  const branco = (x: string, de: number, ate: number): string => x.slice(0, de) + ' '.repeat(ate - de) + x.slice(ate);
  const leu = (de: number, ate: number): void => void (resto = branco(resto, de, ate));
  const ja = (m: RegExpExecArray | RegExpMatchArray): void => { leu(m.index!, m.index! + m[0].length); t = branco(t, m.index!, m.index! + m[0].length); };
  // "30 (trinta)": o número entre parênteses é o mesmo.
  for (const m of t.matchAll(new RegExp(`(?<=(?:${PAL})\\s*)\\((?:${PAL})\\)`, 'g'))) ja(m);
  const medida = [...t.matchAll(CONDICAO)];
  medida.forEach(ja);
  for (const r of AO_LADO) for (const m of t.matchAll(r)) ja(m);
  // "1/4 de comprimido" é 0,25, no mesmo tamanho.
  for (const m of t.matchAll(/(?:\b(\d{1,2}) e )?(?<![\d/])([13])\/4 de (?=[a-z])/g)) {
    const n = String(Number(m[1] ?? 0) + Number(m[2]) / 4).replace('.', ',');
    t = t.slice(0, m.index) + n.padEnd(m[0].length) + t.slice(m.index + m[0].length);
    resto = resto.slice(0, m.index) + n.padEnd(m[0].length) + resto.slice(m.index + m[0].length);
  }
  const faixa = FAIXA.exec(t), faixaDeHoras = [...t.matchAll(INTERVALO)].some((x) => divideODia(x[3] ? num(x[3]) : 0) || x[4] || x[5] || (x[1] && x[1] === x[2])) ? null : FAIXA_H.exec(t);
  let un = '', dose = 0;
  if (faixa) {
    dose = num((faixa[1] ?? faixa[4])!);
    un = unidadeDe((faixa[3] ?? faixa[5])!);
    ja(faixa);
  } else {
    const m = [...t.matchAll(DOSE)].find((d) => !OUTRA_COISA.test(t.slice(0, d.index).trimEnd()));
    if (m) {
      dose = num(m[1]!);
      if ((m[2] || m[4]) && dose >= 1) dose += 0.5;
      un = unidadeDe(m[3]!);
      leu(m.index, m.index + m[0].length);
    }
  }
  if (faixaDeHoras) ja(faixaDeHoras);
  let vezes = 0;
  let horas: number[] = [];
  let quando = '';
  // Intervalo é o mesmo número dos dois lados, e um que divide o dia. "De 1 em 2 horas" e "de 5 em 5" ninguém segue.
  const deTantas = (x: RegExpMatchArray): number => { const [a, b] = [x[1], x[2]].map((v) => (v ? num(v) : 0)); const n = x[4] || x[5] ? 1 : x[3] ? num(x[3]) : a === b ? a! : 0; return divideODia(n) ? n : 0; };
  const ritmos = [...t.matchAll(INTERVALO)].filter(deTantas), porDiaDito = [...t.matchAll(VEZES)];
  const { tomadas, incerta, usou, ou } = lesTomadas(t, dose, ritmos.length > 0 || porDiaDito.length > 0);
  const unica = UNICA.exec(t);
  const dito = (m: RegExpMatchArray): number => Math.round(num((m[1] ?? m[2])!));
  if (ritmos.length) {
    vezes = 24 / deTantas(ritmos[0]!);
    horas = POR_INTERVALO[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if (porDiaDito.length) {
    vezes = dito(porDiaDito[0]!);
    horas = POR_DIA[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if (tomadas.length && !ou) {
    vezes = tomadas.length;
    horas = tomadas.map((x) => x.h);
    // Só manhã e noite: doze horas entre uma e outra.
    if (String(horas) === '8,21') horas = [8, 20];
    quando = vezes > 1 ? `${vezes}x por dia` : (({ 8: 'de manhã', 12: 'no almoço', 16: 'à tarde', 19: 'no jantar', 21: 'à noite' } as Record<number, string>)[horas[0]!] ?? `às ${horas[0]! % 24}h`);
    // "De manhã 1 comprimido": a primeira hora diz a dose que a frase traz sem unidade.
    dose ||= tomadas[0]!.dose;
  } else if (unica) {
    vezes = 1;
    horas = [8];
    quando = 'dose única';
  } else if (/todos os dias|por dia|ao dia|diariamente/.test(t) && (dose <= 1 || incerta)) {
    // "3 comprimidos por dia" pode ser um de cada vez: quem receita diz.
    vezes = 1;
    horas = [8];
    quando = '1x por dia';
  }
  // O mesmo ritmo dito de dois jeitos é um só. Dois ritmos diferentes ficam na frase, sem dono.
  for (const m of ritmos) if (incerta || 24 / deTantas(m) === vezes) leu(m.index, m.index + m[0].length);
  for (const m of porDiaDito) if (incerta || dito(m) === vezes) leu(m.index, m.index + m[0].length);
  for (const [de, ate] of usou) leu(de, ate);
  const pelaHora = !ritmos.length && !porDiaDito.length && tomadas.length > 0;
  const doses = horas.map((_, i) => (pelaHora ? tomadas[i]!.dose : 0) || dose);
  const continuo = /continuo/.test(t);
  let dias = 0;
  const m = new RegExp(`(?:^|\\s)${PRAZO}`).exec(t);
  if (m) dias = emDias(m[1]!, m[2]!);
  else if (unica && quando === 'dose única') dias = 1;
  if (continuo && !dias) dias = 30;
  const condicoes = [...t.matchAll(SE)];
  for (const m of condicoes) leu(m.index, m.index + m[0].length);
  const seNecessario = medida.length > 0 || condicoes.length > 0;
  if (seNecessario && !vezes && dose) {
    vezes = 1;
    quando = 'se precisar';
  }
  // Sem dizer quantas vezes, nenhuma conta é certa: a quantidade quem diz é quem receita.
  const solta = Boolean(faixa || faixaDeHoras) || quando === 'se precisar';
  const porDia = incerta || solta || !dose ? 0 : pelaHora ? doses.reduce((s, d) => s + d, 0) : dose * vezes;
  return {
    dose, vezes, horas, doses, porDia, incerta: incerta || Boolean(faixa), quando, dias, continuo, seNecessario, un, esquema: incerta, escrito, resto,
    extras: EXTRAS.filter(([, r]) => r.test(todo)).map(([n]) => n),
    quantidade: Math.ceil(porDia * dias),
    completa: Boolean(dose && vezes && dias),
  };
}

/** A frase inteira de como tomar. Quando ela não diz a dose que está nos campos, a dose vem na frente, como no papel. */
export function comoTomar(i: ItemReceita): string {
  const t = (i.instrucao ?? '').trim();
  const l = leInstrucao(t);
  const falta = (i.dose && !l.dose) || (i.vezes && !l.vezes) || (i.se_precisar && !l.seNecessario) || (i.dias && !l.dias) || (i.continuo && !l.continuo);
  if (!falta || !i.dose) return t;
  const v = i.vezes;
  const vezes = !v ? '' : v === 1 ? ' uma vez por dia' : i.se_precisar ? ` até ${v} vezes por dia` : v <= 12 && 24 % v === 0 ? ` de ${24 / v} em ${24 / v} horas` : ` ${v} vezes por dia`;
  const ateQuando = i.dias ? `por ${i.dias} ${i.dias === 1 ? 'dia' : 'dias'}` : i.continuo ? 'uso contínuo' : '';
  return [doseFalada(i.dose, i.unidade) + vezes, i.se_precisar ? 'se precisar' : '', ateQuando, t && t[0]!.toLowerCase() + t.slice(1)].filter(Boolean).join(', ');
}
