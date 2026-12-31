import { semAcento } from '../nucleo/texto';
import type { ModeloDocumento } from '../nucleo/tipos';

/** O pouco que a consulta precisa saber de um documento. Fica à parte para a tela dela não baixar os textos todos. */
/** `[Hora de saída]` e `hora de saida` são o mesmo campo, aqui e no servidor. */
export const chave = (nome: string): string => semAcento(nome.trim()).replace(/\s+/g, ' ');
export const clinico = (m: Pick<ModeloDocumento, 'assina' | 'tipo'>): boolean => m.assina === 'profissional' || m.assina === 'os_dois' || ['atestado', 'exame', 'encaminhamento'].includes(m.tipo);
