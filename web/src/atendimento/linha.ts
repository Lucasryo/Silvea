import { le } from '../nucleo/api';
import type { Atendimento, Id, PassoDaLinha } from '../nucleo/tipos';

/** O começo da linha do tempo do paciente. */
export const linhaDe = (p: Id): Promise<PassoDaLinha[]> => le<{ itens: PassoDaLinha[] }>(`/pacientes/${p}/linha`).then((r) => r.itens);
export const atendimento = (id: Id): Promise<Atendimento> => le<Atendimento>(`/atendimentos/${id}`);
