/** Quem deve, com jeito. O tom muda com o tempo; ameaça, constrangimento e recado para outra pessoa não existem aqui. */
import { reais } from '../nucleo/dinheiro';
import { diaCurto } from '../nucleo/tempo';
import { plural, primeiro } from '../nucleo/texto';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export type Passo = 'voltar' | 'falar' | 'decidir' | 'esperar' | 'prometeu' | 'parado';
export type Como = 'falou' | 'sem_resposta' | 'prometeu' | 'parou' | 'voltou';
export interface Conta { id: Id; versao: number; descricao: string; valor: Centavos; vence_em: Dia; parcela: number | null; parcelas: number | null; resto_de?: Id | null }
export interface Dito { id: Id; como: Como; texto: string | null; promete: Dia | null; dia: Dia; por: string }
export interface Deve { paciente_id: Id; nome: string; telefone: string | null; soma: Centavos; dias: number; passo: Passo; hoje: boolean; contas: Conta[]; ditos: Dito[] }
export interface AVencer { contas: number; pessoas: number; soma: Centavos }
export interface Fila { hoje: Dia; soma: Centavos; prometido: Centavos; /** Ainda não venceu: não se cobra, mas também não está pago. */ a_vencer: AVencer; itens: Deve[] }

/** Com quem falar vem antes de com quem esperar. Dentro de cada grupo, a ordem do servidor: o atraso maior primeiro. */
export const GRUPOS: { v: Passo; t: string; diz: string }[] = [
  { v: 'voltar', t: 'Prometeu, e o dia passou', diz: 'Uma pergunta gentil: ficou para quando?' },
  { v: 'falar', t: 'Falar hoje', diz: 'A mensagem já está escrita' },
  { v: 'decidir', t: 'Já se falou o bastante', diz: 'Três conversas sem combinado. Parcelar ou parar' },
  { v: 'prometeu', t: 'Prometeu', diz: 'Ninguém fala antes do dia' },
  { v: 'esperar', t: 'Alguém falou há pouco', diz: 'Volta para a fila em três dias' },
  { v: 'parado', t: 'A clínica parou de cobrar', diz: 'A conta continua escrita' },
];
export const HOJE: Passo[] = ['voltar', 'falar', 'decidir'];

/** Só a própria pessoa lê: sem valor no começo, sem palavra dura e com a porta aberta para combinar. */
export function mensagem(d: Deve, clinica: string): string {
  const oi = `Oi, ${primeiro(d.nome)}! Aqui é da ${clinica}.`;
  const conta = d.contas.length === 1 ? `${reais(d.soma)}, de ${diaCurto(d.contas[0]!.vence_em)}` : `${plural(d.contas.length, 'conta', 'contas')}, ${reais(d.soma)} no total`;
  const ficou = d.contas.length === 1 ? 'ficou em aberto' : 'ficaram em aberto';
  const fim = 'Se já pagou, me avise e desconsidere.';
  if (d.passo === 'voltar') return `${oi} Tínhamos combinado para ${diaCurto(d.ditos.find((x) => x.promete)!.promete!)} e ainda não vi por aqui (${conta}). Quer escolher outro dia? ${fim}`;
  if (d.dias <= 7) return `${oi} Acho que passou despercebido: ${ficou} ${conta}. Quer que eu mande o Pix? ${fim}`;
  if (d.dias <= 30) return `${oi} ${ficou[0]!.toUpperCase()}${ficou.slice(1)} ${conta}. Qual é o melhor dia para você? ${fim}`;
  return `${oi} Vi que ${ficou} ${conta}. Se ajudar, dá para dividir. Me diga como fica melhor para você. ${fim}`;
}
/** "Ainda vai vencer R$ 320, de 1 pessoa." Vazio quando não há nada. */
export const aVencer = (v: AVencer): string => (v.contas ? `${v.contas === 1 ? 'Ainda vai vencer' : 'Ainda vão vencer'} ${reais(v.soma)}, de ${plural(v.pessoas, 'pessoa', 'pessoas')}` : '');
export const atraso = (n: number): string => (n === 1 ? 'desde ontem' : n < 60 ? `há ${n} dias` : `há ${Math.floor(n / 30)} meses`);
export const COMO: Record<Como, string> = { falou: 'Conversaram', sem_resposta: 'Sem resposta', prometeu: 'Prometeu', parou: 'Parou de cobrar', voltou: 'Voltou a cobrar' };
export const oDito = (x: Dito): string => `${COMO[x.como]}${x.promete ? ` para ${diaCurto(x.promete)}` : ''}${x.texto ? `: ${x.texto}` : ''}`;
/** As parcelas de um combinado, com o centavo que sobra na primeira. A mesma conta do servidor. */
export function divide(soma: Centavos, vezes: number): Centavos[] {
  const n = Math.max(1, Math.min(24, Math.floor(vezes) || 1));
  const cada = Math.floor(soma / n);
  return Array.from({ length: n }, (_, i) => cada + (i < soma % n ? 1 : 0));
}
