import { semAcento } from '../nucleo/texto';
import { entre } from './doses';

const NUMERO = new RegExp(`^(?:\\d+|${entre(1, 999)})$`);
const TEMPO = /^(?:dias?|semanas?|mes(?:es)?)$/;
const DIA = ['domingo', 'segunda', 'terca', 'quarta', 'quinta', 'sexta', 'sabado'];
/** `sexta`, `sextas`, `sex`, `6a` e `6as`: 5. O que não é dia da semana: -1. */
const daSemana = (x: string): number => {
  const o = /^([2-6])as?$/.exec(x);
  return o ? +o[1]! - 1 : DIA.findIndex((d) => x === d || x === `${d}s` || x === d.slice(0, 3));
};
/** Trinta horas ou mais, por extenso. */
const LONGE = new RegExp(`^(?:${entre(30, 999)})$`);
/** O pedaço que fala de outra coisa: "medir a pressão 2 vezes por semana" não diz quando tomar. */
const OUTRA = /\b(?:medir|meca|medidas?|pressao|glicemia|pesar|caminh\w*|exercicios?|exames?|retorn\w*|volt\w*|consultas?)\b/;
/** Em "na segunda semana", segunda é ordem, e não dia. */
const ORDEM = /^(?:semana|quinzena|mes|doses?|vez|fase|etapa|metade|caixa|cartela|hora|noite)$/;

/** A barra de receita, por extenso: `3x/sem` é por semana, `48/48h` é 48 em 48h. */
function barra(t: string): string {
  return t.split('/').reduce((antes, x) => {
    const p = /[a-z0-9]*$/.exec(antes.trimEnd())![0], d = /^\s*([a-z0-9]*)/.exec(x)![1]!;
    if (/^(?:semanas?|mes)$/.test(d)) return `${antes} por ${x}`;
    if (d === 'sem' && !/^(?:c|com)$/.test(p)) return `${antes} por semana${x.trimStart().slice(3)}`;
    return `${antes}${/^\d+$/.test(p) && d.replace(/[a-z]+$/, '') === p ? ' em ' : ' '}${x}`;
  });
}

/** A frase dá os dias certos de tomar, e não todo dia: "1 dia sim, 1 dia não", "a cada 3 dias", "3x/semana", "seg, qua e sex", "2ª a 6ª", "no fim de semana", "pausa de 7 dias". O servidor lê igual, em `clinico/src/ritmo.rs`, e as frases de prova são as mesmas: mudou um, muda o outro. */
export function temDiasCertos(frase: string): boolean {
  const p = barra(semAcento(frase).replace(/ª/g, 'a')).split(/[.,;\n]/).filter((x) => !OUTRA.test(x)).join(' ').split(/[^a-z0-9]+/).filter(Boolean);
  const em = (n: number): string => p[n] ?? '';
  const tempo = (n: number): boolean => TEMPO.test(em(n));
  /** Depois de "a cada" ou "de 3 em": passa de um dia? */
  const espaca = (n: number): boolean => {
    let k = n;
    // "Vinte e um" é um número só.
    while (NUMERO.test(em(k)) || (k > n && em(k) === 'e' && NUMERO.test(em(k + 1)))) k++;
    if (tempo(k)) return !em(k).startsWith('dia') || (k > n && !/^(?:1|uma?)$/.test(em(n)));
    if (LONGE.test(em(n)) && /^(?:h|hs|horas?)$/.test(em(k))) return true;
    const h = /^(\d+)(?:h|hs|horas?)$/.exec(em(n) + (k > n ? em(k) : ''));
    return Boolean(h && +h[1]! > 24);
  };
  /** "Até sexta" é prazo, e "inclusive aos domingos" é todo dia. */
  const solto = (n: number): boolean => {
    let k = n - 1;
    while (/^(?:[ao]s?|aos?|n[ao]s?|de)$/.test(em(k))) k--;
    return /^(?:ate|inclusive|tambem|mesmo)$/.test(em(k));
  };
  return p.some((x, n) => {
    const a = em(n - 1), d = em(n + 1);
    // As sete vezes da semana são todo dia.
    const sete = (k: number): boolean => em(k) === '7x' || (/^(?:dias|vez(?:es)?)$/.test(em(k)) && /^(?:7|sete)$/.test(em(k - 1)));
    if (x === 'sim') return tempo(n - 1);
    if (/^(?:alterna|intercala)/.test(x)) return tempo(n - 1) || tempo(n + 1) || tempo(n + 2);
    if (x === 'pares' || x === 'impares' || x === 'uteis') return a === 'dias';
    if (x === 'cada' && espaca(n + 1)) return true;
    if (x === 'em' && NUMERO.test(a) && (a === d || a === d.replace(/[a-z]+$/, ''))) return espaca(n + 1);
    if (/^(?:semana(?:l|is)|mensa(?:l|is)|quinzena(?:l|is)|pausa|descanso|ciclos?$)/.test(x)) return true;
    if (x === 'quinzena') return /^(?:cada|por|toda)$/.test(a);
    if (x === 'intervalo') return d === 'de' && espaca(n + 2);
    if (/^(?:fim|fins|final|finais)$/.test(x)) return d === 'de' && em(n + 2) === 'semana' && !solto(n);
    if (/^(?:\d*x|vez(?:es)?)$/.test(x) && /^semanas?$/.test(d)) return !sete(n);
    if (/^(?:por|na|no|ao|a|tod[ao]s?)$/.test(x)) {
      const k = d === 'as' || d === 'os' ? n + 2 : n + 1;
      if (/^(?:semanas?|mes(?:es)?)$/.test(em(k))) return !sete(n - 1) && (x === 'por' || x.startsWith('tod') || /^(?:\d*x|vez(?:es)?|dias?)$/.test(a));
    }
    const dia = daSemana(x);
    if (dia < 0 || solto(n)) return false;
    if (x.endsWith('s')) return true;
    if (/^(?:tod[ao]|cada|so|somente|apenas|exceto|menos)$/.test(a)) return x !== 'ter';
    let k = n + 1;
    while (/^(?:feira|e|a|as|aos?|n[ao]s?|ou|ate)$/.test(em(k))) k++;
    const outro = daSemana(em(k)), vao = p.slice(n + 1, k);
    // "De segunda a domingo" são os sete.
    if (outro >= 0) return !(vao.some((v) => v === 'a' || v === 'ate') && !vao.includes('e') && (outro + 1) % 7 === dia);
    return /^(?:n[ao]|ao)$/.test(a) && !ORDEM.test(d) && !/^(?:comec|inici|termin)/.test(em(n - 2));
  });
}
