/** As contas da tela do paciente, sem tela. A regra do que falta é a mesma do servidor. */
import type { Dia } from '../nucleo/tipos';
import type { Pergunta, Resposta, Respostas } from './tipos';

export const vazias = (r: Partial<Respostas> = {}): Respostas => ({ dados_certos: false, cadastro: {}, alergias: [], sem_remedio: false, remedios: [], ajudas: [], ...r });
const PASSOS = ['dados', 'motivo', 'alergia', 'remedios', 'autorizacao', 'chamar'] as const;
export type Fixo = (typeof PASSOS)[number];
export type Passo = Fixo | Pergunta;
/** As da profissão entram logo depois do motivo, que é onde a conversa está. A principal toma o lugar dele. */
export function passosDe(l: Pergunta[]): Passo[] {
  const p = l.find((x) => x.principal);
  return PASSOS.flatMap((x): Passo[] => (x === 'motivo' ? [p ?? x, ...l.filter((y) => y !== p)] : [x]));
}
export const disse = (r: Respostas, p: Pergunta): boolean => r.perguntas?.[p.id] !== undefined;
export function faltam(r: Respostas, l: Pergunta[] = []): Fixo[] {
  const tem: Record<Fixo, boolean> = {
    dados: r.dados_certos,
    motivo: Boolean(r.motivo?.trim()) || l.some((p) => p.principal && disse(r, p)),
    alergia: Boolean(r.alergia) && (r.alergia !== 'sim' || r.alergias.some((a) => a.substancia.trim().length > 1)),
    remedios: r.sem_remedio || r.remedios.length > 0,
    autorizacao: Boolean(r.autorizacao),
    chamar: Boolean(r.chamar?.trim()),
  };
  return PASSOS.filter((p) => !tem[p]);
}
/** Onde retomar: a primeira que falta. A que a pessoa pulou antes de seguir adiante não volta a ser feita. */
export function ondeParou(r: Respostas, l: Pergunta[]): number {
  const passos = passosDe(l), falta = faltam(r, l);
  const fixo = (p: Passo): Fixo | null => (typeof p === 'string' ? p : p.principal ? 'motivo' : null);
  const feito = (p: Passo): boolean => (fixo(p) ? !falta.includes(fixo(p)!) : disse(r, p as Pergunta));
  const pede = passos.findIndex((p) => fixo(p) && !feito(p));
  return Math.min(pede < 0 ? passos.length - 1 : pede, passos.findLastIndex(feito) + 1);
}
/** Guarda ou tira uma resposta da profissão. Quem conta o que trouxe não precisa mais do motivo. */
export function comResposta(r: Respostas, p: Pergunta, v: Resposta | null): Partial<Respostas> {
  const { [p.id]: _, ...resto } = r.perguntas ?? {};
  return { perguntas: v === null ? resto : { ...resto, [p.id]: v }, ...(p.principal && v !== null && { motivo: null }) };
}
/** `5,2` vira 5.2. Fora do que a pergunta aceita, nada. */
export function leNumero(t: string, p: Pick<Pergunta, 'de' | 'ate'>): number | null {
  const n = Number(t.trim().replace(',', '.'));
  return t.trim() && Number.isFinite(n) && n >= (p.de ?? -Infinity) && n <= (p.ate ?? Infinity) ? n : null;
}
/** O fim do telefone do tutor. */
export const quatro = (t: string): string => t.replace(/\D/g, '').slice(0, 4);
/** Vai pondo as barras enquanto a pessoa digita só números. */
export function mascaraData(t: string): string {
  const n = t.replace(/\D/g, '').slice(0, 8);
  return [n.slice(0, 2), n.slice(2, 4), n.slice(4)].filter(Boolean).join('/');
}
/** `14/03/1985` vira o dia, ou nada se a data não existe. */
export function leData(t: string): Dia | null {
  const m = /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(t);
  if (!m) return null;
  const dia = `${m[3]}-${m[2]}-${m[1]}`;
  const d = new Date(`${dia}T00:00:00Z`);
  return !Number.isNaN(d.getTime()) && d.toISOString().slice(0, 10) === dia && d.getTime() < Date.now() ? dia : null;
}
/** Data inteira que não serve: por que não. Pela metade, a pessoa ainda está digitando. */
export function erroDaData(t: string): string {
  if (t.length < 10 || leData(t)) return '';
  const [d, m, a] = t.split('/').map(Number) as [number, number, number];
  const q = new Date(Date.UTC(a, m - 1, d));
  return q.getUTCMonth() === m - 1 && q.getUTCDate() === d ? 'Essa data ainda não chegou. Confira o ano.' : `O dia ${t} não existe. Confira o dia e o mês.`;
}
export const nomeInteiro = (t: string): boolean => t.trim().split(/\s+/).filter((p) => /\p{L}/u.test(p)).length > 1;
/** Doutora e doutor levam artigo. Os outros, só o nome: a tela não adivinha. */
export const quem = (nome: string): string => (/^dra\./i.test(nome) ? `a ${nome}` : /^dr\./i.test(nome) ? `o ${nome}` : nome);

/** `pela Dra. Marina`, `pelo Dr. Davi`, `por Paula`. */
export const por = (nome: string): string => (/^dra\./i.test(nome) ? `pela ${nome}` : /^dr\./i.test(nome) ? `pelo ${nome}` : `por ${nome}`);

/** O desenho da assinatura: pontos perto demais não contam, e o caminho cabe no limite do servidor. */
export class Traco {
  d = '';
  #x = 0;
  #y = 0;
  static LIMITE = 40_000;
  comeca(x: number, y: number): void {
    this.d += `${this.d && ' '}M${this.#n(x)} ${this.#n(y)}`;
    [this.#x, this.#y] = [x, y];
  }
  anda(x: number, y: number): void {
    if (Math.hypot(x - this.#x, y - this.#y) < 1.2 || this.d.length > Traco.LIMITE) return;
    this.d += ` L${this.#n(x)} ${this.#n(y)}`;
    [this.#x, this.#y] = [x, y];
  }
  /** Um toque sem querer não é assinatura. */
  get vale(): boolean {
    return (this.d.match(/L/g)?.length ?? 0) > 7;
  }
  #n(v: number): number {
    return Math.round(v * 10) / 10;
  }
}
