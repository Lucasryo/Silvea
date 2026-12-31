/** Marcar pelo celular: a semana, os turnos e o convite para o calendário. Sem tela. */
import { diaDaSemana, partes, SEMANA, somaDias } from '../nucleo/tempo';
import type { Dia, Id, Instante, ItemReceita } from '../nucleo/tipos';
import { semAcento } from '../nucleo/texto';
import { leInstrucao } from '../receita/tomar';

export interface Vaga { profissional_id: Id; inicio: Instante; fim: Instante }
/** Um horário do dia, com quem pode atender nele. */
export interface Hora { inicio: Instante; min: number; quem: Id[] }
export interface DiaLivre { dia: Dia; horas: Hora[] }

/** O servidor manda no máximo isto por vez. Se veio cheio, o último dia pode estar pela metade: a busca segue dele. Um dia só, que já encheu a conta, fica, e a busca segue do dia seguinte. */
export const CHEIO = 60;
export function porDia(vagas: Vaga[], fuso: string): { dias: DiaLivre[]; continua: Dia | null } {
  const m = new Map<Dia, Map<number, Hora>>();
  for (const v of vagas) {
    const p = partes(v.inicio, fuso);
    const d = m.get(p.dia) ?? new Map<number, Hora>();
    const h = d.get(p.min) ?? { inicio: v.inicio, min: p.min, quem: [] };
    if (!h.quem.includes(v.profissional_id)) h.quem.push(v.profissional_id);
    m.set(p.dia, d.set(p.min, h));
  }
  const dias = [...m].sort(([a], [b]) => (a < b ? -1 : 1)).map(([dia, h]) => ({ dia, horas: [...h.values()].sort((a, b) => a.min - b.min) }));
  const continua = vagas.length < CHEIO ? null : dias.length > 1 ? dias.pop()!.dia : somaDias(dias[0]!.dia, 1);
  return { dias, continua };
}
export const TURNOS: [string, number, number][] = [['Manhã', 0, 720], ['Tarde', 720, 1080], ['Noite', 1080, 1440]];
export const porTurno = (h: Hora[]): [string, Hora[]][] => TURNOS.map(([n, de, ate]): [string, Hora[]] => [n, h.filter((x) => x.min >= de && x.min < ate)]).filter(([, l]) => l.length);
export const semana = (d: Dia): string => SEMANA[diaDaSemana(d)]!;

const utc = (q: number): string => new Date(q).toISOString().replace(/[-:]|\.\d+/g, '');
const limpa = (t: string): string => t.replace(/[\\;,]/g, (c) => `\\${c}`).replace(/\r?\n/g, '\\n');
/** Linha de calendário tem até 75 bytes. O resto desce, com um espaço na frente. */
function dobra(l: string): string {
  const e = new TextEncoder();
  let [saida, linha] = ['', ''];
  for (const c of l) {
    if (e.encode(linha + c).length > 73) [saida, linha] = [`${saida}${linha}\r\n `, ''];
    linha += c;
  }
  return saida + linha;
}
/** O convite que o calendário do celular entende, com aviso na véspera e duas horas antes. */
export function convite(c: { id: string; inicio: Instante; min?: number | undefined; titulo: string; nota?: string | null }, agora = Date.now()): string {
  const de = Date.parse(c.inicio);
  const avisa = (t: string): string[] => ['BEGIN:VALARM', 'ACTION:DISPLAY', `DESCRIPTION:${limpa(c.titulo)}`, `TRIGGER:-${t}`, 'END:VALARM'];
  return [
    'BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//Silvea//PT', 'BEGIN:VEVENT',
    `UID:${c.id}@silvea`, `DTSTAMP:${utc(agora)}`, `DTSTART:${utc(de)}`, ...(c.min ? [`DTEND:${utc(de + c.min * 60_000)}`] : []),
    `SUMMARY:${limpa(c.titulo)}`, ...(c.nota ? [`DESCRIPTION:${limpa(c.nota)}`] : []),
    ...avisa('P1D'), ...avisa('PT2H'), 'END:VEVENT', 'END:VCALENDAR', '',
  ].map(dobra).join('\r\n');
}

/** Em que hora do dia cada remédio entra. Só o que a frase diz: intervalo de horas a tela não traduz em relógio. */
export const MOMENTOS = ['Ao acordar', 'No almoço', 'À tarde', 'No jantar', 'À noite', 'Ao longo do dia', 'Só se precisar'] as const;
export function momentos(i: Pick<ItemReceita, 'instrucao' | 'se_precisar'>): number[] {
  const t = semAcento(i.instrucao ?? '');
  if (i.se_precisar || leInstrucao(t).seNecessario) return [6];
  if (/de \d+ em \d+|a cada \d+/.test(t)) return [5];
  // "Não tomar à noite" fala de um lugar onde o remédio não entra.
  const sim = t.split(/[.,;]/).filter((x) => !/\b(nao|nunca|evit\w*|sem)\b/.test(x)).join('.');
  const r = [/\bmanha|jejum|acordar|\b(?:no|do|o) cafe\b/, /almoco|meio.dia/, /(?:a|de|pela) tarde/, /jantar/, /(?:a|de|pela) noite|e noite|deitar|dormir/].flatMap((x, k) => (x.test(sim) ? [k] : []));
  // "Três vezes ao dia, uma de manhã": a frase pede mais do que os lugares que ela diz.
  return r.length && leInstrucao(t).vezes <= r.length ? r : [5];
}
