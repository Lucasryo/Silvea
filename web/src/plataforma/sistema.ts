import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Alerta { nivel: 'mal' | 'olhar'; titulo: string; texto: string; recurso: string | null }
export interface Servidor { servidor: string; versao: string; calado_min: number; pedidos: number; falhas: number; recusas: number; p95_ms: number; banco_ms: number; telas: number; vagas_livres: number; conexoes: number; conexoes_livres: number; memoria_mb: number | null }
/** Cinco minutos de todos os servidores somados. `i` vai de 1, há 24 horas, a 288, agora. */
export interface Trecho { i: number; pedidos: number; falhas: number; recusas: number; p95_ms: number; telas: number }
export interface Marca { quando: Instante; certo: boolean; detalhe: string | null; numero: number | null }
export interface Fato { quando: Instante; acao: string; quem: string | null; clinica: string | null; detalhe: Record<string, unknown> }
export interface Sistema {
  agora: Instante;
  alertas: Alerta[];
  servidores: Servidor[];
  linha: Trecho[];
  fatos: Fato[];
  marcas: Partial<Record<'copia' | 'prova' | 'vigia' | 'troca', Marca>>;
  movimento: { id: Id; nome: string; pedidos: number; falhas: number; pessoas: number; agora: boolean }[];
  banco: { tamanho_mb: number; conexoes: number; cabem: number; copia_ligada: boolean };
  falhas: { rota: string; quantas: number; ultima: Instante }[];
}
export type Medida = 'pedidos' | 'falhas' | 'p95_ms' | 'telas';
export const PEDACOS = 288;
/** Os 288 pedaços do dia, com zero onde ninguém contou. */
export function inteira(linha: Trecho[]): Trecho[] {
  const m = new Map(linha.map((t) => [t.i, t]));
  return Array.from({ length: PEDACOS }, (_, k) => m.get(k + 1) ?? { i: k + 1, pedidos: 0, falhas: 0, recusas: 0, p95_ms: 0, telas: 0 });
}
/** Em que pedaço do dia caiu um fato. Fora das 24 horas é nulo. */
export function pedacoDe(quando: Instante, agora: Instante): number | null {
  const i = PEDACOS - Math.round((Date.parse(agora) - Date.parse(quando)) / 300_000);
  return i >= 1 && i <= PEDACOS ? i : null;
}
/** Uma linha que diz como está. Sem alerta, conta o que está acontecendo; com alerta, ele fala primeiro. */
export function resume(s: Sistema): string {
  const vivos = s.servidores.filter((x) => x.calado_min < 3);
  const telas = vivos.reduce((t, x) => t + x.telas, 0);
  const tempo = Math.max(0, ...s.linha.filter((t) => t.i > PEDACOS - 3).map((t) => t.p95_ms));
  return [vivos.length ? plural(vivos.length, 'servidor no ar', 'servidores no ar') : 'Nenhum servidor deu notícia', plural(telas, 'tela aberta', 'telas abertas'), ...(tempo ? [`a maioria das respostas em até ${tempoDe(tempo)}`] : [])].join(', ');
}
export const tempoDe = (ms: number): string => (ms >= 1000 ? `${(ms / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s` : `${ms} ms`);
export const tamanho = (mb: number): string => (mb >= 1024 ? `${(mb / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB` : `${mb} MB`);

export type SituacaoFatura = 'aberta' | 'paga' | 'perdoada';
export interface Fatura { id: Id; nome: string; responsavel: string; telefone: string | null; email: string | null; contrato: string; plano: string; valor: Centavos; combinado: boolean; vence: Dia; situacao: SituacaoFatura; em: Dia | null; como: string | null; versao: number }
export interface Mes { mes: Dia; hoje: Dia; itens: Fatura[]; meses: { mes: Dia; recebido: Centavos }[] }
export const atraso = (f: Pick<Fatura, 'situacao' | 'vence'>, hoje: Dia): number => (f.situacao === 'aberta' ? Math.max(0, Math.round((Date.parse(hoje) - Date.parse(f.vence)) / 86_400_000)) : 0);
/** O lembrete que uma pessoa manda, com as palavras já prontas. Nunca sai sozinho. */
export function lembrete(f: Fatura, hoje: Dia, nomeMes: string): string {
  const d = atraso(f, hoje);
  const quando = d ? `venceu ${d === 1 ? 'ontem' : `há ${d} dias`}` : `vence no dia ${Number(f.vence.slice(8))}`;
  return `${f.responsavel.split(' ')[0]}, tudo bem? A mensalidade da Silvea da ${f.nome}, de ${nomeMes}, no valor de ${reais(f.valor)}, ${quando}. Se já pagou, me mande o comprovante, por favor.`;
}
export const conversa = (telefone: string, texto: string): string => `https://wa.me/${telefone.length <= 11 ? '55' : ''}${telefone}?text=${encodeURIComponent(texto)}`;
