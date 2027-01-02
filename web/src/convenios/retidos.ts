import { parteDe } from '../nucleo/dinheiro';
import type { Centavos } from '../nucleo/tipos';

/** O imposto que o convênio desconta antes de pagar. Vem da ficha em porcentagem, e o valor se corrige pelo demonstrativo. */
export interface Imposto { nome: string; por: number | null; valor: Centavos | null }

export const quantoReteve = (r: Imposto, reconheceu: Centavos): Centavos => r.valor ?? (r.por === null ? 0 : parteDe(reconheceu, r.por));
export const somaRetida = (l: Imposto[], reconheceu: Centavos): Centavos => l.reduce((s, r) => s + quantoReteve(r, reconheceu), 0);
/** Todo imposto com valor tem nome, e sobra alguma coisa para cair na conta. */
export const retidoVale = (l: Imposto[], reconheceu: Centavos): boolean => reconheceu - somaRetida(l, reconheceu) > 0 && l.every((r) => !quantoReteve(r, reconheceu) || Boolean(r.nome.trim()));
export const corpoRetidos = (l: Imposto[], reconheceu: Centavos): { nome: string; valor: Centavos }[] =>
  l.filter((r) => quantoReteve(r, reconheceu) > 0).map((r) => ({ nome: r.nome.trim(), valor: quantoReteve(r, reconheceu) }));
