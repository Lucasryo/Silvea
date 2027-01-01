/** Um plano como o painel manda. `ate` nulo é sem limite, `preco` zero é sem preço, em centavos por mês. */
export interface PlanoNoSite { id: string; nome: string; ate: number | null; preco: number; pessoa: number | null; fora: string[]; para: string | null; resolve: string | null; destaque: boolean }
export interface CupomNoSite { meses: number | null; precos: Record<string, number> }
export interface Empresa { razao_social: string | null; cnpj: string | null; endereco: string | null; email: string | null; encarregado: string | null }
export const COMPARA: [string, [string, string | null][]][];
export const AINDA_NAO: string[];
export const MOLDES: Record<string, unknown>;
export const fecha: (area: string) => string;
export const reais: (centavos: number) => string;
export const tamanho: (ate: number | null) => string;
export const paraQuem: (ate: number | null) => string;
export function cartao(p: PlanoNoSite, vizinho: PlanoNoSite | undefined, cupom: CupomNoSite | null, h?: string, aberta?: boolean): string;
export function frases(planos: PlanoNoSite[]): Record<string, string>;
export const dono: (c: Empresa) => string;
export function pedacos(v: { planos: PlanoNoSite[]; cupom?: CupomNoSite | null; empresa: Empresa; aberta?: boolean; areas?: string[] }): Record<string, string>;
export const marca: (nome: string, reserva: string, como?: string) => string;
export const semMarca: (texto: string) => string;
