/** Pacote de sessões que também é dinheiro. O servidor faz a conta; aqui ela vira fita e frase. */
import { reais } from '../nucleo/dinheiro';
import { diaCurto } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Orcamento } from '../dinheiro/tipos';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export interface Pacote {
  id: Id; versao: number; paciente_id: Id; paciente: string; nome: string; tipo_id: Id | null; tipo: string | null;
  total: number; preco: Centavos; validade: Dia | null; vendido_em: Dia; antes: number; feitas: number; pago: Centavos;
  a_receber: Centavos; atrasado: Centavos; ultima: Dia | null; proxima: Dia | null; parado_em: Dia | null; parado_motivo: string | null; devolvido: Centavos | null; a_devolver: Centavos; venceu: boolean;
  feito: Centavos; a_atender: Centavos; passou: Centavos;
}
export interface Uso { id: Id; versao: number; dia: Dia; nota: string | null; sozinha: boolean; com: string | null }
export interface Parcela { id: Id; valor: Centavos; vence_em: Dia; situacao: 'previsto' | 'confirmado'; entrada: boolean }
export interface Aberto { pacote: Pacote; usos: Uso[]; parcelas: Parcela[] }
export interface Lista { itens: Pacote[]; soma: { a_atender: Centavos; passou: Centavos; sessoes: number; a_receber: Centavos } | null; /** Os que passaram do limite da lista. */ mais: number }
/** Avisa que a lista não traz todos. Vazio quando traz. */
export const deFora = (l: Pick<Lista, 'mais' | 'soma'>): string =>
  l.mais > 0 ? `Mais ${l.mais} ${l.mais === 1 ? 'pacote não aparece' : 'pacotes não aparecem'} aqui.${l.soma ? ' O total conta todos.' : ''}` : '';

/** O nome de quem não escreveu nome: "10 sessões de fisioterapia", sem repetir a palavra quando o serviço já se chama sessão. */
export function nomeDoPacote(total: number, tipo?: string): string {
  const oque = tipo?.replace(/^sess(?:ão|ões) (?:de |do |da )?/i, '').trim();
  const baixo = oque && /^.[a-zà-ú]/.test(oque) ? oque[0]!.toLowerCase() + oque.slice(1) : oque;
  return (baixo ? `${plural(total, 'sessão', 'sessões')} de ${baixo}` : `Pacote de ${plural(total, 'sessão', 'sessões')}`).slice(0, 120);
}

export type Casa = 'feita' | 'deve' | 'paga' | 'livre';
/**
 * Uma casa por sessão. Feita e paga é tinta; feita e ainda não paga é o que a pessoa deve; paga e não feita é o que a
 * clínica deve em atendimento; o resto ainda não é de ninguém. A sessão paga pela metade conta como paga só inteira.
 */
export function fita(p: Pick<Pacote, 'total' | 'preco' | 'feitas' | 'pago'>): Casa[] {
  const pagas = Math.min(p.total, Math.floor((p.pago * p.total) / p.preco + 1e-9));
  return Array.from({ length: p.total }, (_, i) => (i < p.feitas ? (i < pagas ? 'feita' : 'deve') : i < pagas ? 'paga' : 'livre'));
}
export const faltam = (p: Pacote): number => Math.max(0, p.total - p.feitas);
export const vivo = (p: Pacote): boolean => !p.parado_em && faltam(p) > 0;
/** A frase de cada pacote: o que mais importa saber agora, uma coisa só. */
export function situacao(p: Pacote): { t: string; pesa: boolean } {
  if (p.parado_em && p.a_receber) return { t: `Parou em ${diaCurto(p.parado_em)}, falta pagar ${reais(p.a_receber)}`, pesa: true };
  if (p.parado_em) return { t: `Parou em ${diaCurto(p.parado_em)}${p.a_devolver ? `, ${reais(p.a_devolver)} a devolver` : p.devolvido ? `, ${reais(p.devolvido)} de volta à pessoa` : ''}`, pesa: false };
  if (p.venceu) return { t: `Venceu em ${diaCurto(p.validade!)} com ${plural(faltam(p), 'sessão', 'sessões')}`, pesa: true };
  if (p.atrasado) return { t: `${reais(p.atrasado)} em atraso`, pesa: true };
  if (!faltam(p)) return { t: p.passou ? `Terminou, falta pagar ${reais(p.passou)}` : 'Terminou', pesa: Boolean(p.passou) };
  if (p.passou) return { t: `Já fez ${reais(p.passou)} a mais do que pagou`, pesa: true };
  if (!p.proxima) return { t: 'Nada marcado', pesa: true };
  return { t: `Próxima em ${diaCurto(p.proxima)}`, pesa: false };
}
/** O que acontece com as parcelas abertas ao parar. O já atendido fica a receber, menos quando a clínica devolve dinheiro. */
export function dasParcelas(p: Pick<Pacote, 'a_receber' | 'passou'>, devolver: Centavos | null): string {
  if (!p.a_receber) return '';
  const fica = devolver ? 0 : Math.min(p.passou, p.a_receber);
  if (!fica) return 'As parcelas abertas saem do caixa.';
  return `${reais(fica)} continuam a receber.${fica < p.a_receber ? ' O resto das parcelas sai do caixa.' : ''}`;
}
export function resumo(p: Pacote): string {
  const f = faltam(p);
  return `${p.feitas} de ${p.total} feitas${f ? `, ${f === 1 ? 'falta 1' : `faltam ${f}`}` : ''}`;
}

/** O orçamento fechado de um serviço só, feito mais de uma vez, é um pacote com outro nome. Devolve quantas sessões e do quê. */
export function viraPacote(o: Pick<Orcamento, 'itens' | 'situacao' | 'pacote_id'>): { total: number; nome: string } | null {
  const [x, ...resto] = o.itens;
  return x && !resto.length && x.quantidade > 1 && x.quantidade <= 200 && o.situacao === 'fechado' && !o.pacote_id ? { total: x.quantidade, nome: x.descricao } : null;
}
