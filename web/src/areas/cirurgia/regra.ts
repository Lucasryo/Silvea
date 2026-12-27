import { hora, partes } from '../../nucleo/tempo';
import type { Id, Instante } from '../../nucleo/tipos';
import { escreve } from '../numero';
import type { Especie, TutorCurto } from '../tipos';

/** O contrato é docs/API-AREAS.md, em Cirurgia e anestesia. */
export type Situacao = 'preparo' | 'andando' | 'recuperacao' | 'encerrada';
export type PapelNaSala = 'cirurgia' | 'anestesia' | 'auxiliar' | 'instrumentacao' | 'apoio';
export interface DaEquipe { papel: PapelNaSala; nome: string }
export type Parada = 'antes' | 'pausa' | 'fim';
export type Checagem = Record<Parada, string[]>;
export interface Etapa { id: Parada; titulo: string; quando: string; itens: { id: string; texto: string }[] }
export type Medida = 'fc' | 'fr' | 'spo2' | 'temp' | 'pas' | 'etco2';
/** De `de` a `ate` entra sem pergunta. Acima de `max` não existe na espécie. As faixas vêm do servidor. */
export type Faixas = Partial<Record<Medida | 'peso', { de: number; ate: number; max: number }>>;
export type Medidas = Partial<Record<Medida, number | null>>;
export interface Ponto extends Medidas { id: Id; quando: Instante; chegou_em?: Instante; tipo: 'medida' | 'remedio' | 'evento'; nota?: string | null; remedio?: string | null; dose?: string | null; por?: string | null; pode_tirar?: boolean; /** Ainda não chegou ao servidor. */ preso?: boolean }
export interface Cirurgia {
  id: Id; paciente: { id: Id; nome: string; especie: Especie | null; raca: string | null; tutor: TutorCurto | null; peso: { kg: number; em: Instante } | null; alergias: string[] };
  atendimento_id: Id | null; procedimento: string; situacao: Situacao; marcada_para: Instante | null; jejum_desde: Instante | null; risco: number | null; equipe: DaEquipe[]; checagem: Checagem;
  comecou_em: Instante | null; terminou_em: Instante | null; descricao: string | null; encerrada: { quando: Instante; por: string; conselho: string | null } | null; pontos: number; versao: number;
  linha?: Ponto[]; roteiro?: Etapa[]; faixas?: Faixas | null;
}

export const SITUACAO: Record<Situacao, string> = { preparo: 'Preparo', andando: 'Em cirurgia', recuperacao: 'Recuperação', encerrada: 'Encerrada' };
export const PASSOS: Situacao[] = ['preparo', 'andando', 'recuperacao', 'encerrada'];
export const PAPEIS: { v: PapelNaSala; t: string }[] = [
  { v: 'cirurgia', t: 'Cirurgia' }, { v: 'anestesia', t: 'Anestesia' }, { v: 'auxiliar', t: 'Auxiliar' }, { v: 'instrumentacao', t: 'Instrumentação' }, { v: 'apoio', t: 'Apoio' },
];
/** Na ordem em que se lê o monitor. Os limites são os do servidor: servem para o erro de dedo, não para dizer o que é normal. */
export const MEDIDAS: { k: Medida; nome: string; un: string; casas: 0 | 1; min: number; max: number; folga: number; /** Onde o nome inteiro não cabe. */ curto?: string }[] = [
  { k: 'fc', nome: 'Coração', un: 'bpm', casas: 0, min: 0, max: 1000, folga: 20 },
  { k: 'fr', nome: 'Respiração', un: 'rpm', casas: 0, min: 0, max: 400, folga: 10 },
  { k: 'spo2', nome: 'Saturação', un: '%', casas: 0, min: 0, max: 100, folga: 6 },
  { k: 'temp', nome: 'Temperatura', un: '°C', casas: 1, min: 15, max: 50, folga: 1 },
  { k: 'pas', nome: 'Pressão', un: 'mmHg', casas: 0, min: 0, max: 400, folga: 20 },
  { k: 'etco2', nome: 'Gás carbônico', curto: 'CO₂', un: 'mmHg', casas: 0, min: 0, max: 200, folga: 10 },
];
export const medida = (k: Medida): (typeof MEDIDAS)[number] => MEDIDAS.find((m) => m.k === k)!;

/** O número enquanto se digita, só com algarismos: em temperatura, "384" é 38,4. */
export const valorDe = (k: Medida, d: string): number | null => (d === '' ? null : medida(k).casas && d.length > 2 ? Number(d) / 10 : Number(d));
export const cabe = (k: Medida, d: string): boolean => d.length <= 4 && (medida(k).casas ? d.length <= 3 && (d.length < 3 || valorDe(k, d)! <= medida(k).max) : Number(d) <= medida(k).max);
/** Nenhum algarismo a mais caberia: a vez passa sozinha para a próxima medida. */
export const completo = (k: Medida, d: string): boolean => d !== '' && Number(d) > 0 && !cabe(k, `${d}0`);
export const foraDoPossivel = (k: Medida, v: number): boolean => v < medida(k).min || v > medida(k).max;

/** O que está fora do que a espécie costuma ter, em palavras. Zero é parada, e se anota sem pergunta. */
export function estranhos(m: Medidas, faixas: Faixas | null | undefined): { k: Medida; diz: string; existe: boolean }[] {
  return MEDIDAS.flatMap(({ k, nome }) => {
    const v = m[k], f = faixas?.[k];
    if (!v || !f || (v >= f.de && v <= f.ate)) return [];
    return [{ k, diz: `${nome.toLowerCase()} ${escreve(v, 1)}`, existe: v <= f.max }];
  });
}

export const FREQUENCIA = 5;
/** Minutos desde a última medida, ou desde o começo quando ainda não houve nenhuma. */
export function semMedida(linha: Ponto[], comecou: Instante | null, agora: number): number | null {
  const u = linha.filter((p) => p.tipo === 'medida').reduce((t, p) => Math.max(t, Date.parse(p.quando)), comecou ? Date.parse(comecou) : 0);
  return u ? Math.max(0, Math.floor((agora - u) / 60_000)) : null;
}
/** O último valor de cada medida, e quando foi. */
export function ultimas(linha: Ponto[]): Partial<Record<Medida, { v: number; em: number }>> {
  const r: Partial<Record<Medida, { v: number; em: number }>> = {};
  for (const p of linha) for (const m of MEDIDAS) {
    const v = p[m.k], em = Date.parse(p.quando);
    if (typeof v === 'number' && em >= (r[m.k]?.em ?? 0)) r[m.k] = { v, em };
  }
  return r;
}
/** O que já foi dado nesta cirurgia, para dar de novo num toque. Dose de outro animal nunca entra aqui: o peso é outro. */
export function repetir(linha: Ponto[]): { remedio: string; dose: string; vezes: number }[] {
  const m = new Map<string, { remedio: string; dose: string; vezes: number }>();
  for (const p of [...linha].reverse()) {
    if (p.tipo !== 'remedio' || !p.remedio || !p.dose) continue;
    const k = `${p.remedio}|${p.dose}`.toLowerCase();
    m.set(k, { remedio: p.remedio, dose: p.dose, vezes: (m.get(k)?.vezes ?? 0) + 1 });
  }
  return [...m.values()].slice(0, 6);
}
/** O que quase toda cirurgia tem, até a clínica ter os dela. */
export const EVENTOS = ['Intubação', 'Início do corte', 'Fim do corte', 'Extubação', 'Mudou de posição', 'Acordou'];

/** De quando a quando a linha vai. Anda de 15 em 15 minutos, para o desenho não tremer a cada segundo. */
export function janela(c: Pick<Cirurgia, 'comecou_em' | 'terminou_em' | 'encerrada'>, linha: Ponto[], agora: number): { de: number; ate: number } {
  const ts = [...linha.map((p) => Date.parse(p.quando)), ...(c.comecou_em ? [Date.parse(c.comecou_em)] : [])];
  const fim = c.encerrada ? Math.max(...ts, ...(c.terminou_em ? [Date.parse(c.terminou_em)] : [])) : agora;
  const de = ts.length ? Math.min(...ts) : agora;
  const q = 15 * 60_000;
  return { de, ate: de + Math.max(c.encerrada ? 1 : 2, Math.ceil((fim - de + (c.encerrada ? 0 : 90_000)) / q)) * q };
}
/** Os riscos da régua, em hora cheia de relógio. */
export function riscos(de: number, ate: number, largura: number, fuso: string): { t: number; diz: string }[] {
  const passo = [5, 10, 15, 30, 60, 120, 240].find((p) => ((p * 60_000) / (ate - de)) * largura >= 64) ?? 480;
  const p0 = partes(de, fuso).min;
  const comeca = de - (de % 60_000) + (Math.ceil(p0 / passo) * passo - p0) * 60_000;
  const r = [];
  for (let t = comeca; t <= ate; t += passo * 60_000) if (t >= de) r.push({ t, diz: hora(partes(t, fuso).min) });
  return r;
}
/** Quanto a faixa mostra de alto a baixo. Variação pequena não vira montanha: cada medida tem uma folga mínima. */
export function escala(vs: number[], folga: number): { a: number; b: number } {
  const a = Math.min(...vs), b = Math.max(...vs), falta = Math.max(0, folga - (b - a)) / 2;
  return { a: a - falta, b: b + falta };
}
export const relogio = (ms: number): string => {
  const s = Math.max(0, Math.floor(ms / 1000)), h = Math.floor(s / 3600);
  return `${h ? `${h}:` : ''}${String(Math.floor(s / 60) % 60).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
};
export const dizPonto = (p: Ponto): string =>
  p.tipo === 'remedio' ? [p.remedio, p.dose].filter(Boolean).join(', ') : p.tipo === 'evento' ? (p.nota ?? '') : MEDIDAS.filter((m) => typeof p[m.k] === 'number').map((m) => `${m.nome} ${escreve(p[m.k], 1)}${m.un === '%' ? '%' : ''}`).join(', ');

export const faltam = (e: Etapa, c: Checagem): number => e.itens.filter((i) => !c[e.id].includes(i.id)).length;

/** O começo da descrição, só com o que já foi anotado. Quem operou escreve o resto. */
export function rascunho(c: Cirurgia, linha: Ponto[], fuso: string): string {
  const h = (t: Instante): string => hora(partes(t, fuso).min);
  const dito = (l: Ponto[]): string => l.map((p) => `${dizPonto(p)}${p.tipo === 'remedio' ? ` às ${h(p.quando)}` : ` (${h(p.quando)})`}`).join('; ');
  const rem = linha.filter((p) => p.tipo === 'remedio'), ev = linha.filter((p) => p.tipo === 'evento');
  return [
    `${c.procedimento}.${c.comecou_em ? ` Começou às ${h(c.comecou_em)}${c.terminou_em ? ` e terminou às ${h(c.terminou_em)}` : ''}.` : ''}`,
    rem.length ? `Remédios: ${dito(rem)}.` : '',
    ev.length ? `Durante: ${dito(ev)}.` : '',
    'Como foi: ',
  ].filter(Boolean).join('\n');
}
/** Na lista do dia: quem está na mesa, quem acorda, quem espera e quem já foi. */
export const PRIMEIRO: Record<Situacao, number> = { andando: 0, recuperacao: 1, preparo: 2, encerrada: 3 };
export const quandoDe = (c: Cirurgia): Instante | null => c.comecou_em ?? c.marcada_para;
export const emOrdem = (l: Cirurgia[]): Cirurgia[] => [...l].sort((a, b) => PRIMEIRO[a.situacao] - PRIMEIRO[b.situacao] || (quandoDe(a) ?? '9').localeCompare(quandoDe(b) ?? '9'));
