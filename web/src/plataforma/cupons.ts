import { reais } from '../nucleo/dinheiro';
import { diaCurto } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O desconto com nome: quem digita paga menos por um tempo, e depois o preço cheio volta sozinho. */
export interface Desconto { por_cento: number | null; valor: Centavos | null; meses: number }
export interface Cupom extends Desconto {
  id: Id; codigo: string; vale_ate: Dia | null; usos_ate: number | null; em: Instante; quem: string | null; versao: number; digitaram: number; assinaram: number;
  estado: 'vale' | 'parado' | 'vencido' | 'esgotado'; clinicas: { id: Id; nome: string; em: Instante; usado_em: Instante | null }[];
}
export interface Cupons { link: string; porta: 'fechada' | 'fila' | 'aberta'; itens: Cupom[] }

/** A primeira cobrança nunca sai por menos que isto: o cartão não passa. */
const MINIMO = 50;
/** `20% a menos por 3 meses`. */
export const quanto = (c: Desconto): string => `${c.por_cento !== null ? `${c.por_cento}%` : reais(c.valor ?? 0)} a menos ${c.meses === 1 ? 'no primeiro mês' : `por ${c.meses} meses`}`;
/** Quanto a clínica paga com ele. É a conta do servidor, só para a prévia; `null` é que o desconto não cabe neste preço. */
export function com(preco: Centavos, c: Desconto): Centavos | null {
  const menos = c.por_cento !== null ? Math.floor((preco * c.por_cento + 50) / 100) : (c.valor ?? 0);
  return menos > 0 && preco - menos >= MINIMO ? preco - menos : null;
}
export function estado(c: Pick<Cupom, 'estado' | 'vale_ate'>): { t: string; tom: string } {
  if (c.estado === 'parado') return { t: 'Parado', tom: '' };
  if (c.estado === 'vencido') return { t: c.vale_ate ? `Venceu em ${diaCurto(c.vale_ate)}` : 'Venceu', tom: '' };
  if (c.estado === 'esgotado') return { t: 'Acabaram as vagas', tom: 'atencao' };
  return { t: c.vale_ate ? `Vale até ${diaCurto(c.vale_ate)}` : 'Valendo', tom: 'feito' };
}
/** Quem digitou guarda a vaga; quem pagou é que usou. */
export function usos(c: Pick<Cupom, 'digitaram' | 'assinaram' | 'usos_ate'>): string {
  if (!c.digitaram) return c.usos_ate ? `Ninguém ainda, cabem ${c.usos_ate}` : 'Ninguém ainda';
  const pagam = c.assinaram ? plural(c.assinaram, 'assinou', 'assinaram') : 'Ninguém assinou';
  const espera = c.digitaram - c.assinaram;
  return `${pagam}${espera ? `, ${plural(espera, 'ainda não', 'ainda não')}` : ''}${c.usos_ate ? `, de ${c.usos_ate}` : ''}`;
}
export const recadoDoCupom = (c: Desconto & { codigo: string }, link: string): string => `Com o cupom ${c.codigo}, a Silvea sai com ${quanto(c)}.\n\n${link}\n\nO desconto já vem no preço quando você abre a clínica por este link.`;

/** A tira no alto e a janela de entrada do site. */
export interface Banner { lugar: 'faixa' | 'entrada'; ligado: boolean; titulo: string; texto: string | null; botao: string; cupom_id: Id | null; cupom: string | null; de: Dia | null; ate: Dia | null; versao: number; estado: 'desligado' | 'acabou' | 'marcado' | 'sem_cupom' | 'no_ar' }
export interface Banners { itens: Banner[]; porta: Cupons['porta']; aberta: boolean }
export const LUGAR: Record<Banner['lugar'], { t: string; faz: string }> = {
  faixa: { t: 'Faixa no alto', faz: 'Uma linha em cima de todas as páginas do site. Quem fecha não vê de novo a mesma.' },
  entrada: { t: 'Janela de entrada', faz: 'Abre uma vez para cada visitante, um pouco depois de a página carregar.' },
};
export function noAr(b: Pick<Banner, 'estado' | 'de' | 'ate' | 'cupom'>): { t: string; tom: string } {
  if (b.estado === 'no_ar') return { t: b.ate ? `No ar até ${diaCurto(b.ate)}` : 'No ar', tom: 'feito' };
  if (b.estado === 'marcado') return { t: b.de ? `Entra em ${diaCurto(b.de)}` : 'Marcado', tom: 'cor' };
  if (b.estado === 'acabou') return { t: b.ate ? `Acabou em ${diaCurto(b.ate)}` : 'Acabou', tom: '' };
  if (b.estado === 'sem_cupom') return { t: `Fora do ar: o cupom ${b.cupom ?? ''} não vale mais`, tom: 'atencao' };
  return { t: 'Desligado', tom: '' };
}
