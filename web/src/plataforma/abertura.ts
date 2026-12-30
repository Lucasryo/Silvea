import type { Jeito } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import { diaCurto, partes } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';
import { FUSO } from './dados';

/** A abertura vista pelo painel: convites, a porta, quem pediu, onde cada um parou e quem está em teste. */
export type Estado = 'vale' | 'usado' | 'vencido' | 'cortado';
export interface ConviteFeito { id: Id; para: string; plano: string; teste_dias: number | null; area: AreaId | null; jeito: Jeito | null; usos: number; usos_ate: number; vale_ate: string; em: string; quem: string | null; estado: Estado; aberturas: number; foi_ate: number | null }
export interface Pedido { id: Id; nome: string; telefone: string; clinica: string; area: AreaId; plano: string | null; em: string }
export interface Visita { id: Id; passo: number; area: AreaId | null; pediu: boolean; em: string; mexida_em: string; para: string | null; clinica: string | null; paciente: boolean; consulta: boolean }
export interface Porta { porta: 'fechada' | 'fila' | 'aberta'; plano: string; teste_dias: number; por_dia: number; versao: number }
export interface EmTeste { id: Id; nome: string; slug: string; situacao: string; responsavel: string | null; telefone: string | null; email: string | null; versao: number; desde: string; teste_ate: string; dias: number; teste_aviso_em: string | null; pode_leitura: boolean; usada_em: string | null }
export const DEGRAUS = ['abriu', 'profissao', 'clinica', 'pessoa', 'senha', 'criou', 'paciente', 'consulta'] as const;
export type Degrau = (typeof DEGRAUS)[number];
export type Funil = Record<Degrau, number> & { dias: number; visitas: Visita[] };
export interface Abertura { porta: Porta; convites: ConviteFeito[]; pedidos: Pedido[]; funil: Funil; testes: EmTeste[] }
export interface Feito { id: Id; para: string; endereco: string; segredo: string; vale_dias: number; teste_dias: number | null; nome?: string; telefone?: string; email?: { foi: boolean } | null }

/** Como a clínica começa. Zero dias é pagar antes de entrar; nulo é a cobrança que alguém combinou por fora do site. */
export const GRATIS = [7, 14, 30, 60];
export function dizEntrada(dias: number | null): string {
  if (dias === null) return 'Entra direto, sem ver preço. A cobrança fica como vocês combinaram, em Mensalidades.';
  if (!dias) return 'Preenche os dados, paga na página do Stripe e só então a clínica começa.';
  return `Usa ${plural(dias, 'dia', 'dias')} sem pagar. No fim nada é cobrado sozinho: ela aparece em Dias grátis, e alguém decide.`;
}
/** O mesmo, em poucas palavras, na linha de cada convite. */
export const entradaDoConvite = (dias: number | null): string => (dias === null ? 'cobrança à parte' : dias ? plural(dias, 'dia grátis', 'dias grátis') : 'paga antes de entrar');

export const NOME: Record<Degrau, string> = { abriu: 'Abriu o link', profissao: 'Profissão', clinica: 'Nome da clínica', pessoa: 'Quem é', senha: 'Senha e PIN', criou: 'Clínica no ar', paciente: 'Primeiro paciente', consulta: 'Primeira consulta' };
export const PORTA: Record<Porta['porta'], { t: string; faz: string }> = {
  fechada: { t: 'Fechada', faz: 'Só entra quem recebeu convite. É assim que ela nasce.' },
  fila: { t: 'Por pedido', faz: 'Qualquer pessoa pede. A clínica só nasce quando alguém daqui aprova e manda o link.' },
  aberta: { t: 'Aberta', faz: 'Qualquer pessoa abre a clínica na hora, e o site mostra o botão de comprar. Nenhum e-mail é conferido ainda: quem entra é quem disse que é.' },
};
/** Até onde a visita chegou, contando o que veio depois de a clínica nascer. */
export const chegou = (v: Pick<Visita, 'passo' | 'paciente' | 'consulta'>): Degrau => (v.consulta ? 'consulta' : v.paciente ? 'paciente' : DEGRAUS[Math.min(6, Math.max(1, v.passo)) - 1]!);
/** Onde a pessoa está agora, que é o passo seguinte ao último que ela fez. */
export function parou(v: Pick<Visita, 'passo' | 'paciente' | 'consulta' | 'area' | 'pediu'>): string {
  const d = chegou(v);
  if (d === 'consulta') return 'Já atende';
  if (d === 'paciente') return 'Falta a primeira consulta';
  if (d === 'criou') return 'Falta o primeiro paciente';
  if (v.pediu) return 'Pediu para entrar';
  if (d === 'abriu' && !v.area) return 'Parou na profissão';
  return { abriu: 'Parou no nome da clínica', profissao: 'Parou no nome da clínica', clinica: 'Parou em quem é', pessoa: 'Parou na senha', senha: 'Parou ao abrir' }[d];
}
/** O segredo vai depois do `#`, que não chega a servidor nenhum. */
export const linkDoConvite = (c: Pick<Feito, 'segredo'>): string => `${location.protocol}//abrir.${location.host.replace(/^painel\./, '')}/abrir/#${c.segredo}`;
export function recadoDoConvite(c: Feito, link: string): string {
  const oi = c.nome ? `${primeiro(c.nome)}, a` : 'A';
  return `${oi} sua clínica na Silvea está a três minutos de abrir.\n\n${link}\n\nVocê escolhe a profissão, o nome e a sua senha${c.teste_dias === 0 ? ', faz o primeiro pagamento e entra com a agenda pronta. Não gostou em 7 dias, devolvemos tudo.' : ', e já entra com a agenda pronta.'}${c.teste_dias ? ` ${c.teste_dias === 1 ? 'É 1 dia grátis' : `São ${c.teste_dias} dias grátis`}, e tudo o que você escrever continua seu.` : ''}\n\nO link vale ${plural(c.vale_dias, 'dia', 'dias')} e é só para você.`;
}
export const zap = (texto: string, telefone?: string): string => `https://wa.me/${telefone ? `55${telefone.replace(/\D/g, '')}` : ''}?text=${encodeURIComponent(texto)}`;
export function dizConvite(c: ConviteFeito): string {
  if (c.estado === 'cortado') return 'Cortado';
  if (c.estado === 'usado') return c.usos_ate > 1 ? `Abriu as ${c.usos_ate} clínicas` : 'Virou clínica';
  const usos = c.usos_ate > 1 ? `, ${c.usos} de ${c.usos_ate} clínicas` : '';
  const dia = diaCurto(partes(c.vale_ate, FUSO).dia);
  if (c.estado === 'vencido') return `Venceu em ${dia}${usos}`;
  return `${c.aberturas ? 'Já abriu o link' : 'Ainda não abriu'}, vale até ${dia}${usos}`;
}
export function dizTeste(t: Pick<EmTeste, 'dias' | 'situacao' | 'teste_aviso_em'>): string {
  if (t.situacao === 'suspensa') return 'Só leitura';
  const n = t.dias < 0 ? `Venceu há ${plural(-t.dias, 'dia', 'dias')}` : t.dias === 0 ? 'Termina hoje' : `${t.dias === 1 ? 'Falta' : 'Faltam'} ${plural(t.dias, 'dia', 'dias')}`;
  return t.dias <= 7 ? `${n}, ${t.teste_aviso_em ? 'clínica avisada' : 'clínica sem aviso'}` : n;
}
