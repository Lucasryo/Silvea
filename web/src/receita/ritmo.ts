import { semAcento } from '../nucleo/texto';
import { entre } from './tomar';

const NUMERO = new RegExp(`^(?:\\d+|${entre(1, 999)})$`);
const TEMPO = /^(?:dias?|semanas?|mes(?:es)?)$/;
const SEMANA = /^(?:segunda|terca|quarta|quinta|sexta|sabado|domingo)$/;
/** O pedaço que fala de outra coisa: "medir a pressão 2 vezes por semana" não diz quando tomar. */
const OUTRA = /\b(?:medir|meca|medidas?|pressao|glicemia|pesar|caminh\w*|exercicios?|exames?|retorn\w*|volt\w*|consultas?)\b/;

/** A frase dá os dias certos de tomar, e não todo dia: "1 dia sim, 1 dia não", "a cada 3 dias", "5 dias por semana", "às segundas", "pausa de 7 dias". O servidor lê igual, em `clinico/src/ritmo.rs`, e as frases de prova são as mesmas: mudou um, muda o outro. */
export function temDiasCertos(frase: string): boolean {
  const p = semAcento(frase).split(/[.,;\n]/).filter((x) => !OUTRA.test(x)).join(' ').split(/[^a-z0-9]+/).filter(Boolean);
  const em = (n: number): string => p[n] ?? '';
  const tempo = (n: number): boolean => TEMPO.test(em(n));
  /** Depois de "a cada" ou "de 3 em": passa de um dia? */
  const espaca = (n: number): boolean => {
    let k = n;
    // "Vinte e um" é um número só.
    while (NUMERO.test(em(k)) || (k > n && em(k) === 'e' && NUMERO.test(em(k + 1)))) k++;
    if (tempo(k)) return !em(k).startsWith('dia') || (k > n && !/^(?:1|uma?)$/.test(em(n)));
    const h = /^(\d+)(?:h|hs|horas?)$/.exec(em(n) + (k > n ? em(k) : ''));
    return Boolean(h && +h[1]! > 24);
  };
  return p.some((x, n) => {
    const a = em(n - 1), d = em(n + 1);
    if (x === 'sim') return tempo(n - 1);
    if (/^(?:alterna|intercala)/.test(x)) return tempo(n - 1) || tempo(n + 1) || tempo(n + 2);
    if (x === 'pares' || x === 'impares') return a === 'dias';
    if (x === 'cada' && espaca(n + 1)) return true;
    if (x === 'em' && a === d && NUMERO.test(a)) return espaca(n + 1);
    if (/^(?:semanal|mensal|quinzenal|pausa|descanso|ciclos?$)/.test(x)) return true;
    if (x === 'intervalo') return d === 'de' && espaca(n + 2);
    if (/^(?:por|na|no|ao|a|tod[ao]s?)$/.test(x)) {
      const k = d === 'as' || d === 'os' ? n + 2 : n + 1;
      if (/^(?:semanas?|mes(?:es)?)$/.test(em(k))) return x === 'por' || x.startsWith('tod') ? !(a === 'dias' && /^(?:7|sete)$/.test(em(n - 2))) : /^(?:\d*x|vez(?:es)?|dias?)$/.test(a) && !/^(?:7|sete)$/.test(em(n - 2));
    }
    if (x.endsWith('s') && SEMANA.test(x.slice(0, -1))) return true;
    if (!SEMANA.test(x)) return false;
    if (/^(?:tod[ao]|cada|so|somente|apenas|exceto|menos)$/.test(a)) return true;
    let k = n + 1;
    while (/^(?:feira|e|a|as|na|no|ou)$/.test(em(k))) k++;
    return SEMANA.test(em(k)) && !(x === 'segunda' && em(k) === 'domingo');
  });
}
