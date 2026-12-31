export interface Cena { rotulo: string; quem: string; frase: string; pensa: string; resp: Record<string, unknown>[] }
export const GARANTIA: number;
export const CENAS: Cena[];
export const ATUALIZADO: string;
export const MUDA: { dono: string; dias: string[]; horas: string[]; de: string; mostra: string; para: string; espera: string; vizinhos: [string, string, string][] };
export const PEDIDOS: { quem: string; chave: string; frases: [string, string][] }[];
export const PROFISSOES: { id: string; area: string; caminho: string; nome: string; cenas: Cena[]; casa: { texto: string } }[];
