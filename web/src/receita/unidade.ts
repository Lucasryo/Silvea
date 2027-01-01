import type { Id, Medicamento, TipoMedicamento } from '../nucleo/tipos';
import { unidadeDaForma } from './palavras';
import { leInstrucao } from './tomar';

/** O remédio escolhido. Fora do catálogo não há `tipo`: quem diz é a pessoa, e só quando a Silvea não conhece o nome. */
export type Escolha = Pick<Medicamento, 'nome' | 'unidade'> & { id: Id | null; tipo?: TipoMedicamento | undefined; tipo_dito?: boolean | undefined };
/** A unidade que a pessoa usou: "20 gotas" não é comprimido. Quando ela não diz, fica vazia, e a tela pergunta. */
export function unidadeDita(como: string, nome = ''): string {
  return leInstrucao(como).un || unidadeDaForma(`${nome} ${como}`);
}
/** O que se engole inteiro se conta igual: comprimido e cápsula. Jato, dose e inalação também. Gota e ml, nunca. */
const IGUAIS = [['comprimido', 'cápsula', 'drágea', 'pastilha'], ['jato', 'dose', 'inalação', 'aplicação'], ['ampola', 'aplicação', 'dose'], ['unidade', 'adesivo', 'supositório', 'óvulo', 'sachê', 'dose', 'aplicação']];
/** Inteiro, comprimido e cápsula se contam igual. Em pedaço, não: meio comprimido não é meia cápsula, e a dose espera a pessoa. */
export const mesmaUnidade = (a: string, b: string, dose = 1): boolean => a === b || (Number.isInteger(dose) && IGUAIS.some((g) => g.includes(a) && g.includes(b)));
/** O servidor guarda "unidade" quando ninguém disse qual é. Só vale se foi a pessoa que escreveu. */
export const semUnidade = (i: { medicamento_id: Id | null; unidade: string; instrucao: string }): boolean => !i.medicamento_id && (!i.unidade || (i.unidade === 'unidade' && leInstrucao(i.instrucao).un !== 'unidade'));
