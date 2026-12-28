/** Lê a frase de como tomar: quanto, quantas vezes e até quando. À parte da receita: a consulta e o celular só precisam disto. */
import type { ItemReceita } from '../nucleo/tipos';
import { semAcento } from '../nucleo/texto';

export interface Leitura {
  dose: number;
  vezes: number;
  /** Horas do dia sugeridas, só para desenhar o dia. */
  horas: number[];
  quando: string;
  dias: number;
  continuo: boolean;
  /** Só se precisar: não entra no horário fixo. */
  seNecessario: boolean;
  extras: string[];
  quantidade: number;
  completa: boolean;
}

const N: Record<string, number> = { meio: 0.5, meia: 0.5, uma: 1, duas: 2, catorze: 14, cento: 100 };
const conta = (de: number, passo: number, nomes: string): void => nomes.split(' ').forEach((p, i) => (N[p] = de + i * passo));
conta(1, 1, 'um dois tres quatro cinco seis sete oito nove dez onze doze treze quatorze quinze dezesseis dezessete dezoito dezenove');
conta(20, 10, 'vinte trinta quarenta cinquenta sessenta setenta oitenta noventa');
conta(100, 100, 'cem duzentos trezentos');
/** `7`, `1,5`, `sete` e, somando as partes, `cento e vinte e um`. */
const num = (t: string): number => parseFloat(t.replace(',', '.')) || t.split(/\s+e\s+/).reduce((s, p) => s + (N[p] ?? 0), 0);
export const entre = (de: number, ate: number): string => Object.keys(N).filter((p) => N[p]! >= de && N[p]! < ate).join('|');
/** Um número, em algarismo ou por extenso. O composto vem antes: em "vinte e um dias" são 21, e não 1. O servidor lê igual, em `clinico/src/avisos.rs`. */
export const PAL = `\\d+(?:,\\d+)?|(?:(?:${entre(100, 999)})\\s+e\\s+)?(?:(?:${entre(20, 100)})\\s+e\\s+(?:${entre(1, 10)})|${entre(0, 999)})`;
const UNIDADE = 'comprimidos?|capsulas?|gotas?|unidades?|ml|jatos?|ampolas?|saches?|colher(?:es)?|aplicac(?:ao|oes)|adesivos?|doses?';
const POR_INTERVALO: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [6, 14, 22], 4: [6, 12, 18, 24], 6: [2, 6, 10, 14, 18, 22] };
const POR_DIA: Record<number, number[]> = { 1: [8], 2: [8, 20], 3: [8, 14, 20], 4: [8, 12, 16, 20] };
const EXTRAS: [string, RegExp][] = [
  ['junto com a comida', /(junto )?com a (comida|racao)|na comida/], ['depois de comer', /depois de comer|apos (as )?refeic/], ['em jejum', /jejum/], ['com um copo de água', /agua/], ['se tiver dor', /se tiver dor|em caso de dor/],
];

/** `7 dias`, `sete dias` e, como se escreve em receita, `7 (sete) dias`. "Meio dia" é hora. */
export const PRAZO = `(?!mei[oa]\\b)(${PAL})(?:\\s*\\([^)]*\\))?\\s*(dias?|semanas?|mes(?:es)?)\\b`;
/** `2 semanas` em dias: 14. */
export const emDias = (n: string, tempo: string): number => Math.round(num(n) * (tempo.startsWith('sem') ? 7 : tempo.startsWith('mes') ? 30 : 1));

export function leInstrucao(frase: string): Leitura {
  const t = semAcento(frase).replace(/\s+/g, ' ');
  let m = new RegExp(`(?:^|\\s)(${PAL})\\s+(?:${UNIDADE})\\b`).exec(t);
  let dose = m ? num(m[1]!) : 0;
  if (m && /\be meio\b|\be meia\b/.test(t.slice(m.index, m.index + m[0].length + 8)) && dose >= 1) dose += 0.5;
  let vezes = 0;
  let horas: number[] = [];
  let quando = '';
  if ((m = /(?:\bde|\ba cada)\s+(\d+)(?:\s+em\s+\d+)?\s*(?:h\b|hs\b|horas?)/.exec(t)) && +m[1]! > 0 && +m[1]! <= 24) {
    vezes = Math.max(1, Math.round(24 / +m[1]!));
    horas = POR_INTERVALO[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if ((m = new RegExp(`(?:^|\\s)(${PAL})\\s*(?:vezes|vez|x)\\s*(?:por|ao|no|a)\\s*dia`).exec(t))) {
    vezes = Math.round(num(m[1]!));
    horas = POR_DIA[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else {
    const v = /de manha e (?:a|de) noite|manha e noite/.test(t) ? [8, 20] : [];
    if (!v.length) {
      if (/de manha|pela manha|em jejum|cafe da manha/.test(t)) v.push(8);
      if (/no almoco|ao meio.dia/.test(t)) v.push(12);
      if (/a noite|ao deitar|antes de dormir/.test(t)) v.push(21);
    }
    if (v.length) {
      vezes = v.length;
      horas = v;
      quando = v.length > 1 ? `${v.length}x por dia` : v[0] === 8 ? 'de manhã' : v[0] === 12 ? 'no almoço' : 'à noite';
    } else if (/todos os dias|por dia|ao dia|diariamente/.test(t)) {
      vezes = 1;
      horas = [8];
      quando = '1x por dia';
    }
  }
  const continuo = /continuo/.test(t);
  let dias = 0;
  if ((m = new RegExp(`(?:^|\\s)${PRAZO}`).exec(t))) {
    dias = emDias(m[1]!, m[2]!);
  }
  if (continuo && !dias) dias = 30;
  const seNecessario = /se (tiver|precisar|necessario|houver)|em caso/.test(t);
  if (seNecessario && !vezes && dose) {
    vezes = 1;
    quando = 'se precisar';
  }
  return {
    dose, vezes, horas, quando, dias, continuo, seNecessario,
    extras: EXTRAS.filter(([, r]) => r.test(t)).map(([n]) => n),
    quantidade: dose && vezes && dias ? Math.ceil(dose * vezes * dias) : 0,
    completa: Boolean(dose && vezes && dias),
  };
}

const INVARIAVEL = /^(ml|mg|g)$/;
export function unidades(un: string, n: number): string {
  if (n <= 1 || INVARIAVEL.test(un)) return un;
  return un.endsWith('ão') ? `${un.slice(0, -2)}ões` : /[rz]$/.test(un) ? `${un}es` : `${un}s`;
}
export const feminina = (un: string): boolean => /a$|ão$|^colher|^dose/.test(un);
/** `meio comprimido`, `2 cápsulas`. */
export function doseFalada(dose: number, un: string): string {
  if (dose === 0.5) return `${feminina(un) ? 'meia' : 'meio'} ${un}`;
  return `${String(dose).replace('.', ',')} ${unidades(un, dose)}`;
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
