import { pal } from '../areas/palavras.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { partes } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export type Tipo = 'espera' | 'campanha' | 'falta' | 'contato' | 'orcamento';
export interface Caso {
  tipo: Tipo; compromisso_id: Id | null; orcamento_id: Id | null; paciente_id: Id | null; paciente: string | null; profissional: string | null;
  desde: Instante; quando: Instante; recebido: Centavos | null;
}
interface Soma { quantos: number; recebido: Centavos | null }
export interface Retorno { de: Dia; ate: Dia; total: Soma; grupos: (Soma & { tipo: Tipo })[]; casos: Caso[]; cortada: boolean; mensalidade: Centavos | null }

const contatos = (modulo: string, para: string): string => (sessao.tem(modulo) && sessao.pode('GerenciarCampanhas') ? para : '');
/** `vai` é onde se faz mais daquilo. Vazio quando a clínica não tem a parte ou a pessoa não a abre: aí não há botão. */
export const TIPOS: Record<Tipo, { t: string; diz: string; foi: string; vazio: string; vai: string; botao: string }> = {
  espera: { t: 'Vaga ocupada', diz: 'Alguém desmarcou e a lista de espera entrou no lugar', foi: 'Entrou na espera', vazio: 'Nenhuma vaga foi ocupada pela espera.', vai: '/agenda', botao: 'Ver quem espera' },
  campanha: { t: 'Respondeu à mensagem', diz: 'Recebeu uma mensagem e marcou em até 30 dias', foi: 'Recebeu a mensagem', get vazio() { return `Nenhuma mensagem virou ${pal.ato} ainda.`; }, get vai() { return contatos('campanhas', '/contatos/campanhas'); }, botao: 'Chamar quem sumiu' },
  falta: { t: 'Faltou e voltou', diz: 'Faltou, e alguém remarcou em até 30 dias', foi: 'Faltou', vazio: 'Ninguém que faltou voltou neste mês.', vai: '/hoje', botao: 'Ver faltas de hoje' },
  contato: { get t() { return pal.bicho ? 'Ganhou ficha' : 'Virou paciente'; }, diz: 'Procurou a clínica e veio pela primeira vez', foi: 'Falou com a clínica', vazio: 'Nenhum contato novo veio neste mês.', get vai() { return contatos('novos_contatos', '/contatos'); }, botao: 'Responder contatos' },
  orcamento: { t: 'Orçamento que fechou', diz: 'Estava parado, alguém chamou e a pessoa fechou', foi: 'Última conversa', vazio: 'Nenhum orçamento chamado fechou neste mês.', vai: '/orcamentos', botao: 'Ver quem chamar' },
};

export interface Degrau { dia: Dia; casos: Caso[]; soma: Centavos }
/** O que foi somando, dia a dia, e o dia em que passou da mensalidade. Dia que ainda não chegou fica de fora. */
export function escada(r: Retorno, dias: Dia[], hoje: Dia, fuso: string): { degraus: Degrau[]; pagou: number } {
  const por = new Map<Dia, Caso[]>();
  for (const c of r.casos) {
    const d = partes(c.quando, fuso).dia;
    por.set(d, [...(por.get(d) ?? []), c]);
  }
  let soma = 0;
  const degraus = dias.filter((d) => d <= hoje).map((dia) => {
    const casos = por.get(dia) ?? [];
    soma += casos.reduce((s, c) => s + (c.recebido ?? 0), 0);
    return { dia, casos, soma };
  });
  const pagou = r.mensalidade ? degraus.findIndex((d) => d.soma >= r.mensalidade!) : -1;
  return { degraus, pagou };
}

/** A frase do topo: gente primeiro, sem dizer que foi o sistema que trouxe. */
export function frase(r: Retorno): string {
  const o = r.grupos.find((g) => g.tipo === 'orcamento')?.quantos ?? 0;
  const c = r.total.quantos - o;
  const partes = [c ? plural(c, pal.ato, pal.ato === 'sessão' ? 'sessões' : 'consultas') : '', o ? plural(o, 'orçamento', 'orçamentos') : ''].filter(Boolean);
  if (!partes.length) return 'Ninguém voltou por aqui neste mês ainda';
  return `${partes.join(' e ')} ${r.total.quantos === 1 ? 'aconteceu' : 'aconteceram'} porque alguém foi atrás`;
}
