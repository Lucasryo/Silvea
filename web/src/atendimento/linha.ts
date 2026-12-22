import { le } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Alergia, Atendimento, Id, PassoDaLinha, RespostasDele } from '../nucleo/tipos';

/** O começo da linha do tempo do paciente. */
export const linhaDe = (p: Id): Promise<PassoDaLinha[]> => le<{ itens: PassoDaLinha[] }>(`/pacientes/${p}/linha`).then((r) => r.itens);
export const atendimento = (id: Id): Promise<Atendimento> => le<Atendimento>(`/atendimentos/${id}`);
/** O que a pessoa respondeu no celular antes desta consulta. Sem envio, nada. */
export const respostasDe = (compromisso: Id): Promise<RespostasDele | null> => le<RespostasDele>(`/preconsultas/${compromisso}`).then((x) => (x.respostas && x.enviada_em ? x : null));
/** Alergia que a pessoa contou e ainda não está na ficha. A tela aponta; quem registra é quem atende. */
export function alergiaContada(x: RespostasDele | null, ficha: Alergia[]): string | undefined {
  const t = x?.respostas;
  return t?.alergia === 'sim' ? t.alergias?.find((q) => !ficha.some((y) => semAcento(y.substancia) === semAcento(q.substancia)))?.substancia : undefined;
}
