export interface Cena { rotulo: string; quem: string; frase: string; pensa: string; resp: Record<string, unknown>[] }
export const TESTE: number;
export const CENAS: Cena[];
export const PEDIDOS: { quem: string; chave: string; frases: [string, string][] }[];
export const PROFISSOES: { id: string; area: string; caminho: string; nome: string; cenas: Cena[]; casa: { texto: string } }[];
export const COMPARA: [string, [string, string | null, (0 | 1 | string)[]][]][];
export const SEM_NO_PLANO: string[][];
