/** Lê a frase de como tomar: quanto, quantas vezes e até quando. À parte da receita: a consulta e o celular só precisam disto. */
import type { ItemReceita } from '../nucleo/tipos';
import { semAcento } from '../nucleo/texto';
import { lesTomadas, num, PAL, UNIDADE } from './doses';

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
}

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
  let m = new RegExp(`(?:^|\\s)(${PAL})(\\s+e\\s+mei[oa])?\\s*(?:${UNIDADE})\\b(\\s+e\\s+mei[oa]\\b)?`).exec(t);
  let dose = m ? num(m[1]!) : 0;
  if (m && (m[2] || m[3]) && dose >= 1) dose += 0.5;
  let vezes = 0;
  let horas: number[] = [];
  let quando = '';
  const intervalo = new RegExp(`\\b(?:de|(?:a )?cada)\\s+(${PAL})\\s*(?:h|hs|horas?)?(?:\\s*(?:em|/)\\s*(?:${PAL}))?\\s*(?:h|hs|horas?)\\b|(?<![\\d/])(\\d+)\\s*h?/\\2\\s*(?:h|hs|horas?)\\b|\\bde\\s+(\\d+)/\\3\\b`).exec(t);
  const deTantas = intervalo ? num((intervalo[1] ?? intervalo[2] ?? intervalo[3])!) : 0;
  const lidas = lesTomadas(t, dose, deTantas > 0 || /\b(?:vezes|vez|x)\s*(?:por|ao|no|a)\s*dia/.test(t));
  const { tomadas } = lidas;
  // De dois em dois dias ou mais, vezes por dia não diz quantos são.
  const incerta = lidas.incerta || deTantas > 24;
  if (deTantas > 0 && deTantas <= 24) {
    vezes = Math.max(1, Math.round(24 / deTantas));
    horas = POR_INTERVALO[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if ((m = new RegExp(`(?:^|\\s)(${PAL})\\s*(?:vezes|vez|x)\\s*(?:por|ao|no|a)\\s*dia`).exec(t))) {
    vezes = Math.round(num(m[1]!));
    horas = POR_DIA[vezes] ?? [];
    quando = `${vezes}x por dia`;
  } else if (tomadas.length) {
    vezes = tomadas.length;
    horas = tomadas.map((x) => x.h);
    // Só manhã e noite: doze horas entre uma e outra.
    if (String(horas) === '8,21') horas = [8, 20];
    quando = vezes > 1 ? `${vezes}x por dia` : ({ 8: 'de manhã', 12: 'no almoço', 16: 'à tarde', 19: 'no jantar', 21: 'à noite' } as Record<number, string>)[horas[0]!]!;
    // "De manhã 1 comprimido": a primeira hora diz a dose que a frase traz sem unidade.
    dose ||= tomadas[0]!.dose;
  } else if (/todos os dias|por dia|ao dia|diariamente/.test(t)) {
    vezes = 1;
    horas = [8];
    quando = '1x por dia';
  }
  const pelaHora = !deTantas && !m && tomadas.length > 0;
  const doses = horas.map((_, i) => (pelaHora ? tomadas[i]!.dose : 0) || dose);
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
  const porDia = incerta || !dose ? 0 : pelaHora ? doses.reduce((s, d) => s + d, 0) : dose * vezes;
  return {
    dose, vezes, horas, doses, porDia, incerta, quando, dias, continuo, seNecessario,
    extras: EXTRAS.filter(([, r]) => r.test(t)).map(([n]) => n),
    quantidade: Math.ceil(porDia * dias),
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
