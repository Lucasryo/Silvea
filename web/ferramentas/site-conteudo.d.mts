export interface Cena { rotulo: string; quem: string; frase: string; pensa: string; resp: Record<string, unknown>[] }
export const GARANTIA: number;
export const CENAS: Cena[];
export const ATUALIZADO: string;
export const MUDA: { dono: string; dias: string[]; horas: string[]; de: string; mostra: string; para: string; espera: string; vizinhos: [string, string, string][] };
export const PEDIDOS: { quem: string; chave: string; frases: [string, string][] }[];
export const PROFISSOES: { id: string; area: string; caminho: string; nome: string; cenas: Cena[]; casa: { texto: string } }[];
export const COMPARA: [string, [string, string | null, (0 | 1 | string)[]][]][];
export const SEM_NO_PLANO: string[][];
export const PLANOS: { id: string; nome: string; tamanho: string; para: string; resolve: string; antes: string; mais: string[] }[];
