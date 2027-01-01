export interface Artigo { caminho: string; revisto?: string; nome: string; area: string | null; titulo: string; busca: string; descricao: string; curta: string; partes: [string, string][]; aqui: string; saude?: boolean; fontes?: [string, string][] }
export const ESCRITO: string;
export const ARTIGOS: Artigo[];
