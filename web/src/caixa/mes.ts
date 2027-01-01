import type { Falta } from '../contador/regra';
import type { Mes } from '../dinheiro/tipos';
import { diaCurto, horaDe } from '../nucleo/tempo';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O caixa de um mês: fechado, os números não mudam mais, e o que vem depois cai no mês aberto. */
export interface CaixaDoMes {
  mes: Mes;
  corre: boolean;
  fechado: { id: Id; em: Instante; por: string | null } | null;
  reabertos: { fechado_em: Instante; em: Instante; por: string | null; motivo: string }[];
  entrou: Centavos;
  saiu: Centavos;
  taxas: Centavos;
  sobra: Centavos;
  falta: Falta[];
}
const diaDe = (i: Instante, fuso: string): Dia => new Intl.DateTimeFormat('en-CA', { timeZone: fuso, year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date(i));
export const quandoFoi = (i: Instante, fuso: string): string => `${diaCurto(diaDe(i, fuso))} às ${horaDe(i, fuso)}`;
export const quemFechou = (f: { em: Instante; por: string | null }, fuso: string): string => `Fechado em ${quandoFoi(f.em, fuso)}${f.por ? ` por ${f.por}` : ''}`;
/** O que o servidor fez no lugar de cancelar: o dinheiro de um mês fechado sai no mês aberto. */
export const dizAcerto = (descricao: string, dia: Dia, valor: string): string => `${descricao}: o mês deste pagamento já fechou. Saíram ${valor} em ${diaCurto(dia)}, e aquele mês ficou igual`;
