import type { Id, Medicamento, TipoMedicamento } from '../nucleo/tipos';

/** O remédio escolhido. Fora do catálogo não há `tipo`: quem diz é a pessoa, e só quando a Silvea não conhece o nome. */
export type Escolha = Pick<Medicamento, 'nome' | 'unidade'> & { id: Id | null; tipo?: TipoMedicamento | undefined; tipo_dito?: boolean | undefined };
/** A palavra que a pessoa usou: "20 gotas" não é comprimido. */
export const unidadeDita = (como: string): string => (/gota/i.test(como) ? 'gota' : /\d ?ml\b/i.test(como) ? 'ml' : /c[aá]psula/i.test(como) ? 'cápsula' : /aplica/i.test(como) ? 'aplicação' : 'comprimido');
