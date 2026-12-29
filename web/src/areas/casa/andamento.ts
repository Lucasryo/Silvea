import type { Dia } from '../../nucleo/tipos';
import { diaCurto } from '../../nucleo/tempo';
import type { Programa } from './regra';

// Fica fora de regra.ts porque é só isto que a consulta mostra antes de alguém abrir a parte de casa.
/** "3 de 7 em sete dias". Programa que ainda não teve dia nenhum não é zero de zero. */
export const andamento = (p: Pick<Programa, 'de' | 'resumo'>, hoje: Dia): string =>
  p.resumo.esperados_7d ? `${p.resumo.feitos_7d} de ${p.resumo.esperados_7d} em sete dias` : p.de > hoje ? `Começa em ${diaCurto(p.de)}` : p.de === hoje ? 'Começa hoje' : 'Nada para fazer nestes sete dias';
