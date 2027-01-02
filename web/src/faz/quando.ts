import { alta, diaCheio, diaCurto, diaDaSemana, diaFalado, hora, MESES, SEMANA, segunda, somaDias } from '../nucleo/tempo';
import { semAcento } from '../nucleo/texto';
import type { Dia } from '../nucleo/tipos';
import type { Riscada } from './frase';

export interface Dito<T> { v: T; /** O pedaço da frase de onde veio. */ trecho: string; /** Dava para ler de outro jeito: a tela pede para conferir. */ palpite?: true }
export interface Turno { de: number; ate: number; diz: string }
export interface Tempo { dia?: Dito<Dia>; ate?: Dito<Dia>; hora?: Dito<number>; fim?: Dito<number>; turno?: Dito<Turno>; /** "Em 15 dias": perto disso, não nisso. */ perto?: true; /** O dia que não serve: "31/02" não existe, "ontem" já passou. Diz por quê, e a tela pergunta outro. */ naoServe?: Dito<string> }

const D7 = 'domingo|segunda|terca|quarta|quinta|sexta|sabado';
const UNID: Record<string, number> = { d: 1, s: 7, q: 15, m: 30 };
const fimDoMes = (a: number, m: number): number => new Date(Date.UTC(a, m, 0)).getUTCDate();
const dois = (n: number): string => String(n).padStart(2, '0');

/** O dia do mês sem mês é o próximo que ainda vem. Dia que não existe no mês devolve nada. */
export function diaDoMes(d: number, m: number | null, a: number | null, hoje: Dia): Dia | null {
  let ano = a ? (a < 100 ? 2000 + a : a) : Number(hoje.slice(0, 4));
  let mes = m ?? Number(hoje.slice(5, 7));
  if (d < 1 || mes < 1 || mes > 12) return null;
  for (let i = 0; i < 13; i++) {
    const dia = `${ano}-${dois(mes)}-${dois(d)}`;
    if (d <= fimDoMes(ano, mes) && (a || dia >= hoje)) return dia;
    if (a) return null;
    if (m) ano++;
    else if (++mes > 12) (mes = 1), ano++;
    if (m && i > 4) return null;
  }
  return null;
}

/** "Às 2" numa clínica é da tarde; "às 7" é da manhã. */
const daClinica = (h: number): number => (h >= 1 && h <= 6 ? h + 12 : h);
const minutos = (h: string, m: string | undefined, parte: string | undefined): { v: number; palpite?: true } | null => {
  let x = Number(h);
  const mm = m === ' e meia' || m === 'e meia' ? 30 : m === ' e 15' ? 15 : Number((m ?? '0').replace(/\D/g, '') || 0);
  if (x > 23 || mm > 59) return null;
  const antes = x;
  if (parte && /tarde|noite/.test(parte)) x = x < 12 ? x + 12 : x;
  else if (!parte) x = daClinica(x);
  return { v: x * 60 + mm, ...(!parte && x !== antes ? { palpite: true as const } : {}) };
};
const H = '(\\d{1,2})(?:(?::|h| h)(\\d{2})|( e meia| e 15)|(?: ?h(?:oras?|s|rs)?))?(?: (da manha|da tarde|da noite))?';

export function quandoDito(r: Riscada, hoje: Dia, minuto: number): Tempo {
  const t: Tempo = {};
  const poe = <K extends 'dia' | 'ate'>(k: K, v: Dia | null, trecho: string, palpite = false): void => {
    if (v) t[k] = { v, trecho, ...(palpite && { palpite: true as const }) };
    else if (k === 'dia') t.naoServe = { v: `${alta(trecho.replace(/^(?:n?o |do |para o |pro |at[eé] o )/i, ''))} não existe.`, trecho };
  };
  // Prazo: "em 15 dias", "daqui a 2 semanas", "daqui a um mês".
  let p = r.pega(/\b(?:daqui a|daqui|em|dentro de|pra daqui a|para daqui a) (uma?|\d{1,3}) (dias?|semanas?|quinzenas?|mes(?:es)?)\b/) ?? r.pega(/\b(\d{1,3}) (dias?|semanas?|mes(?:es)?)\b(?= *(?:$|[,.|]))/);
  if (p) {
    const n = (/^um/.test(p.m[1]!) ? 1 : Number(p.m[1])) * UNID[p.m[2]![0]!]!;
    if (n > 0 && n <= 730) {
      poe('dia', somaDias(hoje, n), p.trecho);
      if (n > 2) t.perto = true;
    }
  }
  if (!t.dia && (p = r.pega(/\b(?:daqui a|daqui|em) (meia hora|uma hora|\d{1,3} ?(?:min(?:utos?)?|h(?:oras?)?))\b/))) {
    const n = p.m[1] === 'meia hora' ? 30 : p.m[1] === 'uma hora' ? 60 : parseInt(p.m[1]!, 10) * (/h/.test(p.m[1]!) ? 60 : 1);
    const m = minuto + n;
    poe('dia', somaDias(hoje, Math.floor(m / 1440)), p.trecho);
    t.hora = { v: m % 1440, trecho: p.trecho };
  }
  // Intervalo de dias: "de segunda a quarta", "do dia 10 ao dia 15".
  if (!t.dia && (p = r.pega(new RegExp(`\\b(?:de |da )?(${D7})(?:-feira)? (?:a|ate|ate a) (${D7})(?:-feira)?( da semana que vem| da proxima semana)?\\b`)))) {
    const de = p.m[3] ? proximo(p.m[1]!, somaDias(segunda(hoje), 6)) : proximo(p.m[1]!, hoje);
    poe('dia', de, p.trecho);
    poe('ate', proximo(p.m[2]!, de), p.trecho);
  }
  // "Quinta e sexta" são dias seguidos. "Segunda e quinta" não: a segunda parte sobra, e a tela diz.
  const par = !t.dia && r.acha(new RegExp(`\\b(?:n?a )?(${D7})(?:-feira)? e (?:n?a )?(${D7})(?:-feira)?\\b`));
  if (par) {
    const de = proximo(par[1]!, hoje);
    if (proximo(par[2]!, de) === somaDias(de, 1)) {
      const trecho = r.risca(par.index, par.index + par[0].length);
      poe('dia', de, trecho);
      poe('ate', somaDias(de, 1), trecho);
    }
  }
  if (!t.dia && (p = r.pega(/\b(?:d[eo] )?(?:dia )?(\d{1,2})(?:\/(\d{1,2}))? (?:a|ao|ate|ate o) (?:dia )?(\d{1,2})(?:\/(\d{1,2})| de ([a-z]+))(?!\d)/) ?? r.pega(/\bd[eo] dia (\d{1,2})(?:\/(\d{1,2}))? (?:a|ao|ate|ate o) (?:dia )?(\d{1,2})(?!\d| ?h)/))) {
    const mes = p.m[5] ? MESES.findIndex((x) => semAcento(x) === p!.m[5]) + 1 : Number(p.m[4] ?? 0);
    const m = Number(p.m[2] ?? 0) || mes || null;
    const de = diaDoMes(Number(p.m[1]), m, null, hoje);
    poe('dia', de, p.trecho);
    if (de) poe('ate', diaDoMes(Number(p.m[3]), mes || null, null, de), p.trecho);
  }
  if (!t.dia && (p = r.pega(/\b(?:para |pra |ate )?(depois de amanha|amanha|hoje|agora)\b/))) poe('dia', somaDias(hoje, p.m[1] === 'depois de amanha' ? 2 : p.m[1] === 'amanha' ? 1 : 0), p.trecho);
  // "dia 25", "25/12", "25 de dezembro".
  if (!t.dia && (p = r.pega(/\b(?:(?:no |do |para o |pro |ate o )?dia )?(\d{1,2})\/(\d{1,2})(?:\/(\d{2,4}))?\b/))) poe('dia', diaDoMes(Number(p.m[1]), Number(p.m[2]), p.m[3] ? Number(p.m[3]) : null, hoje), p.trecho);
  if (!t.dia && (p = r.pega(new RegExp(`\\b(?:(?:no |do |para o |pro |ate o )?dia )?(\\d{1,2}|primeiro) de (${MESES.map(semAcento).join('|')})\\b`)))) poe('dia', diaDoMes(p.m[1] === 'primeiro' ? 1 : Number(p.m[1]), MESES.findIndex((x) => semAcento(x) === p!.m[2]) + 1, null, hoje), p.trecho);
  if (!t.dia && (p = r.pega(/\b(?:no |do |para o |pro |ate o |todo )?dia (\d{1,2}|primeiro)( do mes que vem| do proximo mes)?\b(?! ?h)/))) {
    const d = p.m[1] === 'primeiro' ? 1 : Number(p.m[1]);
    const [a, m] = [Number(hoje.slice(0, 4)), Number(hoje.slice(5, 7))];
    poe('dia', p.m[2] ? diaDoMes(d, m === 12 ? 1 : m + 1, m === 12 ? a + 1 : a, hoje) : diaDoMes(d, null, null, hoje), p.trecho);
  }
  if (!t.dia && (p = r.pega(new RegExp(`\\b(?:n[ao] |d[ao] |para (?:a |o )?|pra |pro |ate |ess[ea] |est[ea] |minha |meu |toda |a |o )?(?:proxim[ao] )?(${D7})(?:[- ]feira)?( da semana que vem| da proxima semana| que vem| sem ser essa| agora)?\\b(?! (?:passad[ao]|via|parte|dose|parcela|vez|opiniao|chamada)\\b)`)))) {
    const w = proximo(p.m[1]!, hoje);
    const outra = p.m[2] && /semana|sem ser/.test(p.m[2]);
    const alvo = outra ? somaDias(segunda(hoje), 7 + ((SEMANA.findIndex((x) => semAcento(x) === p!.m[1]) + 6) % 7)) : w;
    // "Segunda que vem" dita na segunda, ou "sexta que vem" na segunda: cada um entende de um jeito.
    poe('dia', alvo, p.trecho, !outra && (Boolean(p.m[2] && / que vem$/.test(p.m[2])) || SEMANA.findIndex((x) => semAcento(x) === p!.m[1]) === diaDaSemana(hoje)));
  }
  if (!t.dia && (p = r.pega(/\b(?:n?a |para a |pra |pro )?(semana que vem|proxima semana|outra semana)\b/))) {
    poe('dia', somaDias(segunda(hoje), 7), p.trecho);
    poe('ate', somaDias(segunda(hoje), 11), p.trecho);
    t.perto = true;
  }
  if (!t.dia && (p = r.pega(/\b(?:n?o |para o |pra o |pro )?(mes que vem|proximo mes)\b/))) {
    const [a, m] = [Number(hoje.slice(0, 4)), Number(hoje.slice(5, 7))];
    poe('dia', `${m === 12 ? a + 1 : a}-${dois(m === 12 ? 1 : m + 1)}-01`, p.trecho);
    t.perto = true;
  }
  // Intervalo de horas antes da hora só: "das 14 às 16".
  if ((p = r.pega(new RegExp(`\\b(?:d[ae]s? |entre )?(?:as )?${H} (?:a|as|ate as|ate|e) ${H}(?![\\d/])`)))) {
    const i = minutos(p.m[1]!, p.m[2] ?? p.m[3], p.m[4] ?? (Number(p.m[1]) >= 7 ? undefined : p.m[8]));
    const f = minutos(p.m[5]!, p.m[6] ?? p.m[7], p.m[8]);
    if (i && f) {
      if (f.v <= i.v) f.v += f.v + 720 > i.v && f.v < 720 ? 720 : 0;
      if (f.v > i.v) {
        t.hora = { v: i.v, trecho: p.trecho, ...(i.palpite && { palpite: true }) };
        t.fim = { v: f.v, trecho: p.trecho };
      }
    }
  }
  if (!t.hora && (p = r.pega(new RegExp(`\\b(depois|a partir|antes|ate) (?:d?[ae]s?|da) ?(?:as )?${H}\\b`)))) {
    const x = minutos(p.m[2]!, p.m[3] ?? p.m[4], p.m[5]);
    if (x) {
      const antes = /antes|ate/.test(p.m[1]!);
      t.turno = { v: antes ? { de: 0, ate: x.v, diz: `antes das ${hora(x.v)}` } : { de: x.v, ate: 1440, diz: `depois das ${hora(x.v)}` }, trecho: p.trecho };
    }
  }
  if (!t.hora && !t.turno) {
    if ((p = r.pega(/\b(?:a[os]? |ao )?(meio[- ]dia|meia[- ]noite)( e meia)?\b/))) t.hora = { v: (p.m[1]!.endsWith('dia') ? 720 : 0) + (p.m[2] ? 30 : 0), trecho: p.trecho };
    else if ((p = r.pega(new RegExp(`\\b(?:as|a|pras|para as|pelas|la pelas|umas) ${H}(?![\\d/%]| ?(?:mg|ml|reais|dias?|x|vezes))`)) ?? r.pega(/\b(\d{1,2})(?::|h)(\d{2})()(?: (da manha|da tarde|da noite))?\b/) ?? r.pega(/\b(\d{1,2}) ?h(?:oras?|s|rs)?\b()()(?: (da manha|da tarde|da noite))?/) ?? r.pega(/\b(\d{1,2})()()(?: (da manha|da tarde|da noite))\b/) ?? r.pega(/\b(\d{1,2})()( e meia)\b(?: (da manha|da tarde|da noite))?/))) {
      const x = minutos(p.m[1]!, p.m[2] || p.m[3], p.m[4]);
      if (x) t.hora = { v: x.v, trecho: p.trecho, ...(x.palpite && { palpite: true }) };
    } else if ((p = r.pega(/\b(?:as|a) uma(?: hora)?(?: da tarde)?\b(?= *(?:$|[,.|]))/))) t.hora = { v: 780, trecho: p.trecho };
  }
  if (!t.hora && !t.turno) {
    if ((p = r.pega(/\b(?:o dia (?:todo|inteiro)|dia inteiro|dia todo)\b/))) t.turno = { v: { de: 0, ate: 1440, diz: 'o dia todo' }, trecho: p.trecho };
    else if ((p = r.pega(/\b(?:d?[aeo] |pela |na |a |de )?(manha|tardinha|tarde|noite|final do dia|fim do dia|fim da tarde)\b(?:zinha)?/))) {
      const q = p.m[1]!;
      t.turno = { v: q === 'manha' ? { de: 0, ate: 720, diz: 'de manhã' } : q === 'noite' ? { de: 1080, ate: 1440, diz: 'à noite' } : /fi|dinha/.test(q) ? { de: 960, ate: 1200, diz: 'no fim do dia' } : { de: 720, ate: 1080, diz: 'à tarde' }, trecho: p.trecho };
    }
  }
  // Um pedaço que não era data não estraga a que veio depois.
  if (t.dia) delete t.naoServe;
  return t;
}
function proximo(nome: string, hoje: Dia): Dia {
  const w = SEMANA.findIndex((x) => semAcento(x) === nome);
  return somaDias(hoje, (w - diaDaSemana(hoje) + 7) % 7 || 7);
}
/** `Sexta, 25/12`: o nome e a data juntos, para a pessoa conferir sem fazer conta. */
/** Em outro ano e a mais de três meses: a data sem o ano deixa dúvida. */
export const longe = (d: Dia, hoje: Dia): boolean => d.slice(0, 4) !== hoje.slice(0, 4) && Math.abs(Date.parse(d) - Date.parse(hoje)) > 92 * 86_400_000;
export function diaClaro(d: Dia, hoje: Dia): string {
  const f = diaFalado(d, hoje);
  // Longe o bastante para o ano fazer falta: "18/10" dito em dezembro é do ano que vem.
  const q = longe(d, hoje) ? diaCheio(d) : diaCurto(d);
  const nome = SEMANA[diaDaSemana(d)]!;
  return /^(hoje|amanhã|ontem)$/.test(f) ? `${alta(f)}, ${nome}, ${q}` : `${alta(nome)}, ${q}`;
}
