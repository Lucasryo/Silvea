import type { Instante, Dia } from '../nucleo/tipos';

/** Um limite do plano: quanto já foi, quanto cabe e o que acontece no fim. A clínica e o painel leem as mesmas palavras. */
export type IdLimite = 'pessoas' | 'profissionais' | 'arquivos_mb' | 'mensagens_mes' | 'chamadas_dia' | 'avisos' | 'ia_mes';
export interface Limite { id: IdLimite; nome: string; usado: number; teto: number | null; passou: 'barra' | 'avisa'; renova_em: Instante | Dia | null }
export const LIMITES: Record<IdLimite, { t: string; um: string; varios: string; passou: string }> = {
  pessoas: { t: 'Pessoas que entram', um: 'pessoa', varios: 'pessoas', passou: 'Quem já entra continua entrando. Só não dá para convidar outra.' },
  profissionais: { t: 'Quem atende', um: 'profissional', varios: 'profissionais', passou: 'Quem já atende continua com a agenda. Só não dá para criar outra.' },
  arquivos_mb: { t: 'Arquivos', um: '', varios: '', passou: 'Exame e documento continuam entrando. É hora de conversar sobre mais espaço.' },
  mensagens_mes: { t: 'Mensagens automáticas', um: 'mensagem', varios: 'mensagens', passou: 'As automáticas esperam o mês virar. A que alguém manda à mão sai na hora.' },
  chamadas_dia: { t: 'Chamadas de outros sistemas', um: 'chamada', varios: 'chamadas', passou: 'O outro sistema espera até amanhã. Na tela, nada muda.' },
  avisos: { t: 'Avisos para outros sistemas', um: 'aviso', varios: 'avisos', passou: 'Os que já existem continuam. Só não dá para criar outro.' },
  ia_mes: { t: 'Ajudas da IA', um: 'ajuda', varios: 'ajudas', passou: 'A ajuda da IA para até o mês virar, e a tela avisa. O trabalho segue.' },
};
export const ORDEM = Object.keys(LIMITES) as IdLimite[];
export const espaco = (mb: number): string => (mb >= 1024 ? `${(mb / 1024).toLocaleString('pt-BR', { maximumFractionDigits: 1 })} GB` : `${mb.toLocaleString('pt-BR')} MB`);
/** `5 pessoas`, `8,4 GB`. */
export function quanto(id: IdLimite, n: number): string {
  if (id === 'arquivos_mb') return espaco(n);
  const l = LIMITES[id];
  return `${n.toLocaleString('pt-BR')} ${n === 1 ? l.um : l.varios}`;
}
/** Só o número, para quando a palavra já está ao lado. */
export const so = (id: IdLimite, n: number): string => (id === 'arquivos_mb' ? espaco(n) : n.toLocaleString('pt-BR'));
export const parte = (usado: number, teto: number | null): number => (teto === null ? 0 : teto <= 0 ? 1 : Math.min(1, usado / teto));
export type Folga = 'livre' | 'cabe' | 'perto' | 'cheio';
/** Oitenta por cento é a hora de avisar, a mesma conta do servidor. */
export const folgaDe = (l: Pick<Limite, 'usado' | 'teto'>): Folga => (l.teto === null ? 'livre' : l.usado >= l.teto ? 'cheio' : l.usado >= l.teto * 0.8 ? 'perto' : 'cabe');
/** Quanto ainda cabe, dito como gente fala. */
export function resta(l: Pick<Limite, 'id' | 'usado' | 'teto'>): string {
  if (l.teto === null) return 'Sem limite no seu plano';
  const n = l.teto - l.usado;
  if (n < 0) return `Passou em ${quanto(l.id, -n)}`;
  if (!n) return 'Chegou ao limite';
  return `${n === 1 ? 'Cabe' : 'Cabem'} mais ${quanto(l.id, n)}`;
}
