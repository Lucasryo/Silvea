import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Alerta { nivel: 'mal' | 'olhar'; titulo: string; texto: string; recurso: string | null; regra: string; chave: string; erro_id: Id | null; incidente: Id | null }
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
/** Todos os pedaços do período, com zero onde ninguém contou. */
export function inteira(linha: Trecho[], pedacos = PEDACOS): Trecho[] {
  const m = new Map(linha.map((t) => [t.i, t]));
  return Array.from({ length: pedacos }, (_, k) => m.get(k + 1) ?? { i: k + 1, pedidos: 0, falhas: 0, recusas: 0, p95_ms: 0, telas: 0 });
}
/** Em que pedaço caiu um fato. Fora do período é nulo. */
export function pedacoDe(quando: Instante, agora: Instante, pedacos = PEDACOS, passo = 300_000): number | null {
  const i = pedacos - Math.round((Date.parse(agora) - Date.parse(quando)) / passo);
  return i >= 1 && i <= pedacos ? i : null;
}
/** Uma linha que diz como está. Sem alerta, conta o que está acontecendo; com alerta, ele fala primeiro. */
export function resume(s: Sistema): string {
  const vivos = s.servidores.filter((x) => x.calado_min < 3);
  const telas = vivos.reduce((t, x) => t + x.telas, 0);
  const tempo = Math.max(0, ...s.linha.filter((t) => t.i > PEDACOS - 3).map((t) => t.p95_ms));
  return [vivos.length ? plural(vivos.length, 'servidor no ar', 'servidores no ar') : 'Nenhum servidor deu notícia', plural(telas, 'tela aberta', 'telas abertas'), ...(tempo ? [`a maioria das respostas em até ${tempoDe(tempo)}`] : [])].join(', ');
}
export const tempoDe = (ms: number): string => (ms >= 1000 ? `${(ms / 1000).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} s` : `${ms} ms`);
/** Bytes contados pelo banco, da menor tabela à maior. */
export const peso = (b: number): string => (b >= 1 << 20 ? tamanho(Math.round(b / (1 << 20))) : `${Math.ceil(b / 1024)} KB`);
export interface SaudeInteira {
  dias: { dia: Dia; bom: number; perdidos: number; pedidos: number; falhas: number; recusas: number; p95_ms: number | null; banco_mb: number | null; fora: number }[];
  meta: { alvo: number; bom: number; gasto_min: number; cabe_min: number };
  versoes: { versao: string; desde: Instante; ate: Instante; pedidos: number; falhas: number; p95_ms: number | null; erros_novos: number }[];
  tarefas: { nome: string; servidor: string; ultima: Instante; certo: boolean; ms: number; cada_s: number; falhas: number; parada: boolean }[];
  tabelas: { nome: string; bytes: number; indices: number; linhas: number; mortas: number; limpa_em: Instante | null }[];
  banco: { acertos: number | null; travas: number; desfeitas: number; desde: Instante | null; esperando: number; mais_longa_s: number };
  consultas: { texto: string; vezes: number; media_ms: number; total_ms: number; linhas: number }[] | null;
}
export const tamanho = (mb: number): string => (mb >= 1024 ? `${(mb / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB` : `${mb} MB`);

export type SituacaoFatura = 'aberta' | 'paga' | 'perdoada';
export interface Fatura { id: Id; nome: string; responsavel: string; telefone: string | null; email: string | null; contrato: string; plano: string; valor: Centavos; combinado: boolean; vence: Dia; situacao: SituacaoFatura; em: Dia | null; como: string | null; versao: number; /** O Stripe cobra: ninguém marca o pagamento à mão. */ sozinha?: boolean }
export interface Mes { mes: Dia; hoje: Dia; itens: Fatura[]; meses: { mes: Dia; recebido: Centavos }[] }
export const atraso = (f: Pick<Fatura, 'situacao' | 'vence'>, hoje: Dia): number => (f.situacao === 'aberta' ? Math.max(0, Math.round((Date.parse(hoje) - Date.parse(f.vence)) / 86_400_000)) : 0);
/** O lembrete que uma pessoa manda, com as palavras já prontas. Nunca sai sozinho. */
export function lembrete(f: Fatura, hoje: Dia, nomeMes: string): string {
  const d = atraso(f, hoje);
  const quando = d ? `venceu ${d === 1 ? 'ontem' : `há ${d} dias`}` : `vence no dia ${Number(f.vence.slice(8))}`;
  return `${f.responsavel.split(' ')[0]}, tudo bem? A mensalidade da Silvea da ${f.nome}, de ${nomeMes}, no valor de ${reais(f.valor)}, ${quando}. Se já pagou, me mande o comprovante, por favor.`;
}
/** `11900000000` se lê `(11) 90000-0000`. O que não tem dez ou onze números fica como veio. */
export const telefone = (t: string): string => t.replace(/^(\d\d)(\d{4,5})(\d{4})$/, '($1) $2-$3');
export const conversa = (telefone: string, texto: string): string => `https://wa.me/${telefone.length <= 11 ? '55' : ''}${telefone}?text=${encodeURIComponent(texto)}`;
