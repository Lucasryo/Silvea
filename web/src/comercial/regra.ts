import { primeiro, plural } from '../nucleo/texto';
import { diaCurto, partes } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
import type { Campanha, Contato, DaOrigem, Passo, Publico, Quadro } from './tipos';

export const PASSOS: { v: Passo; t: string; vazio: string }[] = [
  { v: 'novo', t: 'Sem resposta', vazio: 'Todo mundo que escreveu já teve resposta.' },
  { v: 'conversa', t: 'Conversando', vazio: 'Ninguém em conversa agora.' },
  { v: 'marcou', t: 'Marcaram', vazio: 'Quem marcar horário aparece aqui sozinho.' },
  { v: 'veio', t: 'Vieram', vazio: 'Quem chegar na clínica aparece aqui sozinho.' },
  { v: 'perdido', t: 'Desistiram', vazio: 'Ninguém desistiu nos últimos 30 dias.' },
];
export const nomePasso = (p: Passo): string => PASSOS.find((x) => x.v === p)!.t;
export const MOTIVOS = ['Achou caro', 'Marcou em outro lugar', 'Não respondeu mais', 'Não atende o convênio', 'Desistiu de tratar'];

/** Há quanto tempo, na maior unidade que cabe. */
export function espera(desde: string, agora: number): string {
  const min = Math.max(0, Math.floor((agora - Date.parse(desde)) / 60_000));
  if (min < 60) return min < 2 ? 'agora' : `${min} min`;
  const h = Math.floor(min / 60);
  return h < 24 ? `${h} h` : plural(Math.floor(h / 24), 'dia', 'dias');
}

/** Quem pede resposta agora: primeiro quem nunca foi atendido, do que espera mais; depois quem combinou para hoje ou antes. */
export function agora(q: Quadro, hoje: Dia): Contato[] {
  const de = (p: Passo): Contato[] => q.colunas.find((c) => c.passo === p)?.itens ?? [];
  const novos = de('novo').filter((c) => !c.chamar_em || c.chamar_em <= hoje).sort((a, b) => a.criado_em.localeCompare(b.criado_em));
  const combinados = de('conversa').filter((c) => c.chamar_em && c.chamar_em <= hoje).sort((a, b) => a.chamar_em!.localeCompare(b.chamar_em!));
  return [...novos, ...combinados];
}

/** Por que este cartão está aqui, numa linha. */
export function porque(c: Contato, hoje: Dia, relogio: number, fuso: string): { t: string; tarde: boolean } {
  if (c.passo === 'marcou' && c.marcado_para) return { t: `Vem em ${diaCurto(partes(c.marcado_para, fuso).dia)}`, tarde: false };
  if (c.passo === 'veio') return { t: 'Já veio', tarde: false };
  if (c.passo === 'perdido') return { t: c.motivo ?? 'Desistiu', tarde: false };
  if (c.chamar_em && c.chamar_em < hoje) return { t: `Era para chamar em ${diaCurto(c.chamar_em)}`, tarde: true };
  if (c.chamar_em === hoje) return { t: 'Combinado para hoje', tarde: false };
  if (c.passo === 'novo') return { t: `Espera resposta há ${espera(c.criado_em, relogio)}`.replace('há agora', 'desde agora'), tarde: relogio - Date.parse(c.criado_em) > 3_600_000 };
  return c.chamar_em ? { t: `Chamar em ${diaCurto(c.chamar_em)}`, tarde: false } : { t: 'Sem dia para chamar', tarde: false };
}

/** Texto pronto para copiar. A pessoa lê e ajusta antes. */
export function mensagem(c: Contato, clinica: string): string {
  const oi = `Oi, ${primeiro(c.nome)}! Aqui é da ${clinica}.`;
  const sobre = c.interesse ? ` sobre ${c.interesse[0]!.toLowerCase()}${c.interesse.slice(1)}` : '';
  if (c.passo === 'novo') return `${oi} Recebemos sua mensagem${sobre}. Prefere manhã ou tarde? Já vejo um horário para você.`;
  if (c.passo === 'perdido') return `${oi} Passando para dizer que, se mudar de ideia${sobre}, é só responder aqui.`;
  return `${oi} Conversamos${sobre}. Ainda quer marcar? Posso separar um horário esta semana.`;
}
/** Começando com +, o número já traz o país. */
export function zap(telefone: string, texto: string): string {
  const n = telefone.replace(/\D/g, '');
  return `https://wa.me/${telefone.trim().startsWith('+') || n.length > 11 ? n : `55${n}`}?text=${encodeURIComponent(texto)}`;
}
export function mostraFone(t: string | null): string {
  if (!t) return 'Sem telefone';
  const n = t.length > 11 && t.startsWith('55') ? t.slice(2) : t;
  return `(${n.slice(0, 2)}) ${n.slice(2, -4)}-${n.slice(-4)}`;
}

export interface Faixa { o: DaOrigem; chave: string; nome: string; y: number[]; a: number[] }
/**
 * O rio: cada origem é uma faixa que afina de quem falou para quem marcou e quem veio. Alturas de 0 a 100, somadas de
 * cima para baixo, com a mesma escala nas três paradas: a largura é a conta.
 */
export function rio(itens: DaOrigem[]): { faixas: Faixa[]; totais: [number, number, number] } {
  const v = itens.filter((o) => o.contatos > 0).sort((a, b) => b.contatos - a.contatos);
  const totais = [0, 1, 2].map((k) => v.reduce((s, o) => s + conta(o)[k]!, 0)) as [number, number, number];
  const vao = v.length > 1 ? Math.min(3, 24 / (v.length - 1)) : 0;
  const escala = (100 - vao * Math.max(0, v.length - 1)) / Math.max(1, totais[0]);
  const alto = totais.map((t) => t * escala + vao * Math.max(0, v.length - 1));
  const topo = alto.map((h) => (100 - h) / 2);
  const faixas = v.map((o) => {
    const a = conta(o).map((n) => n * escala);
    const y = [...topo];
    a.forEach((h, k) => (topo[k] = topo[k]! + h + vao));
    return { o, chave: o.origem_id ?? 'sem', nome: o.nome ?? 'Não disse', y, a };
  });
  return { faixas, totais };
}
const conta = (o: DaOrigem): [number, number, number] => [o.contatos, o.marcaram, o.vieram];

export const PUBLICOS: { v: Publico; t: string; diz: string; dias: number[]; texto: string }[] = [
  { v: 'aniversario', t: 'Aniversário', diz: 'Quem faz anos nos próximos dias', dias: [7, 15, 30], texto: 'Oi, {nome}! A equipe da {clinica} deseja um feliz aniversário.' },
  { v: 'sumiu', t: 'Faz tempo', diz: 'Quem já veio e não voltou', dias: [90, 180, 365], texto: 'Oi, {nome}! Faz um tempo que você não vem à {clinica}. Quer que a gente veja um horário?' },
  { v: 'orcamento_parado', t: 'Orçamento parado', diz: 'Quem recebeu um orçamento e não respondeu', dias: [7, 15, 30], texto: 'Oi, {nome}! Ficou alguma dúvida sobre o orçamento que enviamos? A {clinica} pode ajudar.' },
];
export function paraQuem(c: Pick<Campanha, 'publico' | 'dias'>): string {
  if (c.publico === 'aniversario') return `Faz anos nos próximos ${c.dias} dias`;
  return c.publico === 'sumiu' ? `Não vem há mais de ${c.dias} dias` : `Orçamento sem resposta há mais de ${c.dias} dias`;
}
