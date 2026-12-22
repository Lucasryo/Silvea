import type { Forma } from '../dinheiro/tipos';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

/** Uma linha do banco. `valor` negativo saiu da conta. */
export interface LinhaBanco { id: string; dia: Dia; valor: Centavos; texto: string }
export type Jeito = 'certo' | 'provavel' | 'duvida' | 'ja' | 'sem';
export interface ContaPar { id: Id; nome: string | null; descricao: string; vence_em: Dia; versao: number }
export interface Par { id: string; jeito: Jeito; porque: string; forma: Forma; opcoes: ContaPar[] }

/**
 * Lê o arquivo OFX que todo banco exporta. Os antigos não fecham as etiquetas, e o valor vem com ponto ou vírgula.
 * O arquivo é lido aqui no computador: para o servidor vão só dia, valor e descrição de cada linha.
 */
export function leOfx(t: string): LinhaBanco[] {
  const r: LinhaBanco[] = [];
  const vezes = new Map<string, number>();
  for (const bloco of t.split(/<STMTTRN>/i).slice(1)) {
    const b = bloco.split(/<\/STMTTRN>|<\/BANKTRANLIST>/i)[0]!;
    const campo = (n: string): string => new RegExp(`<${n}>([^<\\r\\n]*)`, 'i').exec(b)?.[1]?.trim() ?? '';
    const d = /^(\d{4})(\d\d)(\d\d)/.exec(campo('DTPOSTED'));
    const valor = centavos(campo('TRNAMT'));
    if (!d || !valor) continue;
    const dia = `${d[1]}-${d[2]}-${d[3]}`;
    const texto = [campo('NAME'), campo('MEMO')].filter((x, i, v) => x && v.indexOf(x) === i).join(' ').replace(/&amp;/g, '&').replace(/\s+/g, ' ').slice(0, 300);
    // Há banco que repete o número da linha: dia, valor e a vez desempatam.
    const base = `${campo('FITID').slice(0, 90)}/${dia}/${valor}`;
    const n = (vezes.get(base) ?? 0) + 1;
    vezes.set(base, n);
    r.push({ id: n > 1 ? `${base}/${n}` : base, dia, valor, texto });
  }
  return r;
}
/** `1234.56`, `1.234,56` e `-35,5` no mesmo inteiro. */
export function centavos(t: string): Centavos {
  const m = /^([+-]?)([\d.,]+)$/.exec(t.replace(/\s/g, ''));
  if (!m) return 0;
  const [, sinal, n] = m;
  const fim = /[.,](\d{1,2})$/.exec(n!);
  const inteiro = (fim ? n!.slice(0, -fim[0].length) : n!).replace(/\D/g, '');
  const v = Number(inteiro || 0) * 100 + (fim ? Number(fim[1]!.padEnd(2, '0')) : 0);
  return sinal === '-' ? -v : v;
}
/** Banco brasileiro ainda manda arquivo antigo em Latin 1. */
export function abreTexto(b: ArrayBuffer): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(b);
  } catch {
    return new TextDecoder('windows-1252').decode(b);
  }
}
/** O texto do banco grita e se repete. Aqui ele vira frase curta. */
export function doBanco(t: string): string {
  const v = t.replace(/\b\d{6,}\b/g, '').replace(/\s+/g, ' ').trim().toLowerCase();
  return v ? v.replace(/(^|\s)(\p{L})(?=\p{L}{2})/gu, (_, e: string, l: string) => e + l.toUpperCase()) : 'Sem descrição';
}

/** O que a pessoa decidiu de cada linha. Certeza já vem marcada; palpite espera o toque. */
export interface Escolha { l: LinhaBanco; p: Par; sim: boolean; conta: Id | null; novo: string }
export const comeca = (l: LinhaBanco, p: Par): Escolha => ({ l, p, sim: p.jeito === 'certo', conta: p.jeito === 'certo' || p.jeito === 'provavel' ? p.opcoes[0]!.id : null, novo: '' });
export const resolvida = (e: Escolha): boolean => e.p.jeito !== 'ja' && e.sim && (Boolean(e.conta) || e.novo.trim().length > 1);
export function manda(e: Escolha, id: () => Id): Record<string, unknown> {
  const base = { id: e.l.id, dia: e.l.dia, valor: e.l.valor, forma: e.p.forma };
  const c = e.p.opcoes.find((o) => o.id === e.conta);
  return c ? { ...base, lancamento_id: c.id, versao: c.versao } : { ...base, novo: { id: id(), descricao: e.novo.trim(), categoria: 'outros' } };
}
/** Uma conta serve a uma linha só: quem escolhe numa tira das outras. */
export const livres = (e: Escolha, v: Escolha[]): ContaPar[] => e.p.opcoes.filter((o) => !v.some((x) => x !== e && x.sim && x.conta === o.id));
