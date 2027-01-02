import { hora, partes } from '../nucleo/tempo';
import type { Id, Instante } from '../nucleo/tipos';

/** O certificado que mora no aplicativo do prestador, e a autorização desta entrada. */
export interface Nuvem {
  prestadores: { id: string; nome: string; como: string }[];
  horas: number[];
  estado: 'nenhuma' | 'pedida' | 'viva' | 'papel';
  prestador: string | null;
  nome: string | null;
  vale_ate: Instante | null;
  certificado: { id: Id; titular: string; documento: string; emissor: string; vale_ate: Instante; prestador: string; nome: string | null } | null;
}
export const ROTA = '/eu/nuvem';
/** Quatro horas é um turno: nem pede o celular a cada consulta, nem fica aberto o dia todo. */
export const HORAS = 4;
export const dizHoras = (n: number): string => (n === 1 ? '1 hora' : n >= 12 ? 'O dia todo' : `${n} horas`);
/** O que já vem escolhido: o do certificado que a pessoa usa, ou o único que há. Entre vários, quem escolhe é ela. */
export function comeca(n: Nuvem): string {
  const meu = n.prestadores.find((p) => p.id === n.certificado?.prestador);
  return meu?.id ?? (n.prestadores.length === 1 ? n.prestadores[0]!.id : '');
}
/** Há o que mostrar? Sem prestador ligado e sem nada guardado, a clínica nem fica sabendo que existe. */
export const mostra = (n: Nuvem): boolean => n.prestadores.length > 0 || n.certificado !== null || n.estado !== 'nenhuma';
export const ate = (n: Nuvem, fuso: string): string => (n.vale_ate ? hora(partes(n.vale_ate, fuso).min) : '');
/** Só se vai a uma página https, ou ao computador de quem desenvolve. */
export const podeIr = (vai: string): boolean => /^https:\/\/[^/]+\//.test(vai) || /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?\//.test(vai);
