/** As contas da tela do paciente, sem tela. A regra do que falta é a mesma do servidor. */
import type { Dia } from '../nucleo/tipos';
import type { Respostas } from './tipos';

export const vazias = (r: Partial<Respostas> = {}): Respostas => ({ dados_certos: false, cadastro: {}, alergias: [], sem_remedio: false, remedios: [], ajudas: [], ...r });
export const PASSOS = ['dados', 'motivo', 'alergia', 'remedios', 'autorizacao', 'chamar'] as const;
export type Passo = (typeof PASSOS)[number];
export function faltam(r: Respostas): Passo[] {
  const tem: Record<Passo, boolean> = {
    dados: r.dados_certos,
    motivo: Boolean(r.motivo?.trim()),
    alergia: Boolean(r.alergia) && (r.alergia !== 'sim' || r.alergias.some((a) => a.substancia.trim().length > 1)),
    remedios: r.sem_remedio || r.remedios.length > 0,
    autorizacao: Boolean(r.autorizacao),
    chamar: Boolean(r.chamar?.trim()),
  };
  return PASSOS.filter((p) => !tem[p]);
}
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
