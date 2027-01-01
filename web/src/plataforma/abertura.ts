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
export interface Visita { id: Id; passo: number; area: AreaId | null; pediu: boolean; em: string; mexida_em: string; para: string | null; clinica: string | null; paciente: boolean; consulta: boolean; /** Criou e ainda não pagou. */ a_pagar: boolean; pessoa: string | null; telefone: string | null; email: string | null }
export interface Porta { porta: 'fechada' | 'fila' | 'aberta'; plano: string; teste_dias: number; por_dia: number; versao: number; /** As profissões que a compra pelo site aceita. Convite abre qualquer uma. */ areas: AreaId[]; /** Está aberta e parou sozinha de receber. */ parou?: Parou | null; /** Quantas contam no limite de hoje, e quantas nasceram e não pagaram. */ hoje?: { contam: number; sem_pagar: number; sem_pagar_ate: number } }
export type Parou = 'dia_cheio' | 'muitas_sem_pagar' | 'sem_como_pagar';
/** Quem quer comprar e a profissão ainda não abriu. */
export interface Interesse { id: Id; email: string; area: AreaId; em: string }
export interface EmTeste { id: Id; nome: string; slug: string; situacao: string; responsavel: string | null; telefone: string | null; email: string | null; versao: number; desde: string; teste_ate: string; dias: number; teste_aviso_em: string | null; pode_leitura: boolean; usada_em: string | null }
export const DEGRAUS = ['abriu', 'profissao', 'clinica', 'senha', 'criou', 'aberta', 'paciente', 'consulta'] as const;
export type Degrau = (typeof DEGRAUS)[number];
export type Funil = Record<Degrau, number> & { dias: number; visitas: Visita[] };
export interface Abertura { porta: Porta; convites: ConviteFeito[]; pedidos: Pedido[]; funil: Funil; testes: EmTeste[]; areas?: { id: AreaId; nome: string }[]; /** Quantos esperam cada profissão. */ interesses?: Partial<Record<AreaId, number>> }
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

export const NOME: Record<Degrau, string> = { abriu: 'Abriu o link', profissao: 'Profissão', clinica: 'Dados da clínica', senha: 'E-mail e senha', criou: 'Clínica criada', aberta: 'Clínica no ar', paciente: 'Primeiro paciente', consulta: 'Primeira consulta' };
export const PORTA: Record<Porta['porta'], { t: string; faz: string }> = {
  fechada: { t: 'Fechada', faz: 'Só entra quem recebeu convite. É assim que ela nasce.' },
  fila: { t: 'Por pedido', faz: 'Qualquer pessoa pede. A clínica só nasce quando alguém daqui aprova e manda o link.' },
  aberta: { t: 'Aberta', faz: 'Qualquer pessoa abre a clínica na hora, e o site mostra o botão de comprar. O e-mail de quem compra se confirma por um link, depois de pagar.' },
};
/** Por que a porta aberta parou de receber, e quando volta. */
export function dizParou(p: Pick<Porta, 'parou' | 'por_dia' | 'hoje'>): { t: string; s: string } | null {
  if (!p.parou) return null;
  return {
    dia_cheio: { t: 'A porta parou: o limite de hoje encheu', s: `${plural(p.por_dia, 'clínica paga abriu', 'clínicas pagas abriram')} nas últimas 24 horas. Ela volta sozinha, ou aumente o limite agora.` },
    muitas_sem_pagar: { t: 'A porta parou: muita gente abriu e não pagou', s: `${plural(p.hoje?.sem_pagar ?? 0, 'clínica nasceu', 'clínicas nasceram')} nas últimas 24 horas sem pagar. Pode ser o cartão que não passa, ou alguém abusando. Ela volta sozinha.` },
    sem_como_pagar: { t: 'A porta parou: ninguém consegue pagar', s: 'A cobrança está desligada, ou o plano da porta está sem preço.' },
  }[p.parou] as { t: string; s: string };
}
/** Até onde a visita chegou, contando o que veio depois de a clínica nascer. */
type Passos = Pick<Visita, 'passo' | 'paciente' | 'consulta' | 'a_pagar'>;
export function chegou(v: Passos): Degrau {
  if (v.consulta) return 'consulta';
  if (v.paciente) return 'paciente';
  if (v.passo >= 6) return v.a_pagar ? 'criou' : 'aberta';
  return v.passo >= 5 ? 'senha' : v.passo >= 3 ? 'clinica' : v.passo === 2 ? 'profissao' : 'abriu';
}
/** Onde a pessoa está agora, que é o passo seguinte ao último que ela fez. */
export function parou(v: Passos & Pick<Visita, 'area' | 'pediu'>): string {
  const d = chegou(v);
  if (d === 'consulta') return 'Já atende';
  if (d === 'paciente') return 'Falta a primeira consulta';
  if (d === 'aberta') return 'Falta o primeiro paciente';
  if (d === 'criou') return 'Parou no pagamento';
  if (v.pediu) return 'Pediu para entrar';
  if (d === 'abriu' && !v.area) return 'Parou na profissão';
  return { abriu: 'Parou nos dados da clínica', profissao: 'Parou nos dados da clínica', clinica: 'Parou no e-mail e senha', senha: 'Parou ao criar' }[d];
}
/** Por onde falar com quem parou, com o recado já escrito. Quem chegou sozinho e não criou a clínica não deixou contato. */
export function chamado(v: Passos & Pick<Visita, 'pediu' | 'clinica' | 'para' | 'pessoa' | 'telefone' | 'email'>): { href: string; por: string } | null {
  const d = chegou(v);
  if (d === 'consulta' || (!v.telefone && !v.email && !v.para)) return null;
  const clinica = v.clinica ?? v.para ?? '';
  const texto = `${v.pessoa ? `Oi, ${primeiro(v.pessoa)}` : 'Oi'}. Aqui é da Silvea. ${
    d === 'criou' ? `A ${clinica} já está criada, e falta só o pagamento para ela abrir. Ficou alguma dúvida, ou algo não passou?`
    : d === 'aberta' ? `A ${clinica} já está aberta. Quer ajuda para marcar o primeiro paciente?`
    : d === 'paciente' ? `Vi que a ${clinica} já tem paciente marcado. Como está indo? Se quiser, ajudo na primeira consulta.`
    : 'Vi que a abertura da sua clínica ficou no meio. Posso ajudar a terminar?'}`;
  if (v.email && !v.telefone) return { href: `mailto:${encodeURIComponent(v.email)}?subject=${encodeURIComponent('Sua clínica na Silvea')}&body=${encodeURIComponent(texto)}`, por: 'por e-mail' };
  return { href: zap(texto, v.telefone ?? undefined), por: 'no WhatsApp' };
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
