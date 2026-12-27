/** Datas na hora da clínica, seja qual for o fuso do computador. Aqui um dia é texto `2026-12-21` e uma hora é minuto. */
import type { Dia, Instante } from './tipos';

const FORMAS = new Map<string, Intl.DateTimeFormat>();
function forma(fuso: string): Intl.DateTimeFormat {
  let f = FORMAS.get(fuso);
  if (!f) {
    f = new Intl.DateTimeFormat('en-CA', {
      timeZone: fuso, hourCycle: 'h23', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit',
    });
    FORMAS.set(fuso, f);
  }
  return f;
}
const GUARDADOS = new Map<string, { dia: Dia; min: number }>();

export function partes(quando: Instante | number, fuso: string): { dia: Dia; min: number } {
  const ms = typeof quando === 'number' ? quando : Date.parse(quando);
  const chave = `${fuso}${Math.floor(ms / 60_000)}`;
  const ja = GUARDADOS.get(chave);
  if (ja) return ja;
  const p: Record<string, string> = {};
  for (const x of forma(fuso).formatToParts(ms)) p[x.type] = x.value;
  const r = { dia: `${p.year}-${p.month}-${p.day}`, min: Number(p.hour) * 60 + Number(p.minute) };
  if (GUARDADOS.size > 4000) GUARDADOS.clear();
  GUARDADOS.set(chave, r);
  return r;
}

/** O instante de um dia e minuto na clínica. Duas voltas bastam para acertar a virada do horário de verão. */
export function instante(dia: Dia, min: number, fuso: string): Instante {
  const alvo = Date.parse(`${dia}T00:00:00Z`) + min * 60_000;
  let t = alvo;
  for (let i = 0; i < 2; i++) {
    const p = partes(t, fuso);
    t += alvo - (Date.parse(`${p.dia}T00:00:00Z`) + p.min * 60_000);
  }
  return new Date(t).toISOString().replace('.000Z', 'Z');
}

const utc = (dia: Dia): Date => new Date(`${dia}T12:00:00Z`);
export const somaDias = (dia: Dia, n: number): Dia => new Date(utc(dia).getTime() + n * 86_400_000).toISOString().slice(0, 10);
export const diaDaSemana = (dia: Dia): number => utc(dia).getUTCDay();
/** A segunda-feira da semana deste dia. */
/** Retorno não cai no domingo: passa para a segunda. */
export const semDomingo = (dia: Dia): Dia => (diaDaSemana(dia) === 0 ? somaDias(dia, 1) : dia);
export const segunda = (dia: Dia): Dia => somaDias(dia, -((diaDaSemana(dia) + 6) % 7));

export const SEMANA = ['domingo', 'segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado'];
export const MESES = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];
export const alta = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);

export const hora = (min: number): string => `${String(Math.floor(min / 60)).padStart(2, '0')}:${String(min % 60).padStart(2, '0')}`;
export const horaDe = (q: Instante | number, fuso: string): string => hora(partes(q, fuso).min);
export function diaLongo(dia: Dia): string {
  return `${SEMANA[diaDaSemana(dia)]}, ${Number(dia.slice(8))} de ${MESES[Number(dia.slice(5, 7)) - 1]}`;
}
export const diaCurto = (dia: Dia): string => `${dia.slice(8)}/${dia.slice(5, 7)}`;
export const diaCheio = (dia: Dia): string => `${dia.slice(8)}/${dia.slice(5, 7)}/${dia.slice(0, 4)}`;

/** `hoje`, `amanhã`, `ontem` ou o dia por extenso. */
export function diaFalado(dia: Dia, hoje: Dia): string {
  if (dia === hoje) return 'hoje';
  if (dia === somaDias(hoje, 1)) return 'amanhã';
  if (dia === somaDias(hoje, -1)) return 'ontem';
  return diaLongo(dia);
}
export function idade(nascimento: Dia | null | undefined, hoje: Dia): number | null {
  if (!nascimento) return null;
  const n = Number(hoje.slice(0, 4)) - Number(nascimento.slice(0, 4));
  return hoje.slice(5) < nascimento.slice(5) ? n - 1 : n;
}
export const anos = (n: number | null): string => (n === null ? '' : n === 1 ? '1 ano' : `${n} anos`);
/** Meses inteiros pelo calendário: quem nasceu em 27/12 faz anos em 27/12, com ou sem ano bissexto no meio. */
export function mesesDe(a: Dia, b: Dia): number {
  const [x, y] = [a, b].map((d) => d.split('-').map(Number) as [number, number, number]);
  return (y![0] - x![0]) * 12 + y![1] - x![1] - (y![2] < x![2] ? 1 : 0);
}
/** Idade de bicho e de criança: em semanas e meses enquanto é nova, em anos depois. */
export function idadeCurta(nasceu: Dia | null | undefined, hoje: Dia): string {
  if (!nasceu) return '';
  const d = Math.round((Date.parse(hoje) - Date.parse(nasceu)) / 86_400_000);
  if (d < 0) return '';
  if (!d) return 'nasceu hoje';
  const m = mesesDe(nasceu, hoje);
  if (m < 2) return d < 14 ? `${d} ${d === 1 ? 'dia' : 'dias'}` : `${Math.floor(d / 7)} semanas`;
  return m < 24 ? `${m} meses` : `${Math.floor(m / 12)} anos`;
}
/** A idade ao lado do nome. De quem morreu, o dia: a idade parou de contar. */
export const idadeDe = (p: { nascimento?: Dia | null | undefined; falecido_em?: Dia | null | undefined }, hoje: Dia): string => (p.falecido_em ? `morreu em ${diaCheio(p.falecido_em)}` : idadeCurta(p.nascimento, hoje));
/** Quanto falta para tentar de novo, com as mesmas palavras do servidor. Arredonda para cima, para ninguém voltar cedo demais. */
export function demora(segundos: number): string {
  const conta = (n: number, um: string): string => `${n} ${um}${n === 1 ? '' : 's'}`;
  const s = Math.max(1, Math.ceil(segundos));
  if (s <= 90) return conta(s, 'segundo');
  const m = Math.ceil(s / 60);
  const h = Math.floor(m / 60);
  return !h ? conta(m, 'minuto') : m % 60 ? `${conta(h, 'hora')} e ${conta(m % 60, 'minuto')}` : conta(h, 'hora');
}
export const duracao = (min: number): string => (min < 60 ? `${min} min` : min % 60 ? `${Math.floor(min / 60)} h ${min % 60}` : `${min / 60} h`);
export function saudacao(min: number): string {
  return min >= 300 && min < 720 ? 'Bom dia' : min >= 720 && min < 1080 ? 'Boa tarde' : 'Boa noite';
}
