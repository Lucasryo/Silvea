import type { Instante } from '../nucleo/tipos';
/** A senha estava certa, mas falta a segunda chave. */
export interface Falta { falta: 'codigo' | 'ligar'; passe: string; segundos: number }
export interface MeuFator {
  ligado: boolean;
  desde: Instante | null;
  exigido: boolean;
  reservas: number;
  aparelhos: { id: string; nome: string; desde: Instante; visto_em: Instante; expira_em: Instante }[];
  disponivel: boolean;
}
/** Um lugar onde a própria pessoa está dentro. */
export interface TelaAberta { id: string; aparelho: { tipo: string; nome: string }; desde: Instante; visto_em: Instante; esta: boolean }
export interface QuemLiga { cargos: string[]; versao: number; faltam_ligar: number }
export interface Qr { otpauth: string; segredo: string }
