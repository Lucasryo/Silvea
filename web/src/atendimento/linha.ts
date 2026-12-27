import { le } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Alergia, Atendimento, Id, Instante, PassoDaLinha, RespostasDele } from '../nucleo/tipos';

/** O começo da linha do tempo do paciente. */
export const linhaDe = (p: Id): Promise<PassoDaLinha[]> => le<{ itens: PassoDaLinha[] }>(`/pacientes/${p}/linha`).then((r) => r.itens);
/** O que veio do sistema antigo, como estava lá. */
export interface Trazido { id: Id; tipo: 'evolucao' | 'anotacao' | 'remedio' | 'horario' | 'cadastro'; quando: Instante; quando_texto: string | null; autor: string | null; titulo: string | null; texto: string; fonte: string; conferido_em: Instante | null; conferido_por: string | null }
/** As consultas de antes que valem ler: as encerradas daqui e as evoluções que vieram do sistema antigo. */
export const antesDesta = (l: PassoDaLinha[], esta?: Id): PassoDaLinha[] => l.filter((x) => x.id !== esta && (x.tipo === 'atendimento' ? x.situacao === 'encerrado' : x.tipo === 'trazido' && x.situacao === 'evolucao'));
/** Abre uma consulta de antes, daqui ou do sistema antigo, na mesma forma. */
export async function leAnterior(p: PassoDaLinha): Promise<Atendimento & { trazido?: Trazido }> {
  if (p.tipo !== 'trazido') return atendimento(p.id);
  const t = await le<Trazido>(`/trazidos/${p.id}`);
  const vazio = { situacao: 'encerrado', marcas: [], exame: {}, alergias: [], adendos: [], receitas: [], ajuda_ia: [], ajuda_ia_contada_em: null, compromisso_id: null, encerrado_em: null } as unknown as Atendimento;
  return { ...vazio, id: t.id, texto: t.texto, comecou_em: t.quando, profissional: { id: '', nome: t.autor ?? 'quem atendia' }, trazido: t };
}
export const atendimento = (id: Id): Promise<Atendimento> => le<Atendimento>(`/atendimentos/${id}`);
/** O que a pessoa respondeu no celular antes desta consulta. Sem envio, nada. */
export const respostasDe = (compromisso: Id): Promise<RespostasDele | null> => le<RespostasDele>(`/preconsultas/${compromisso}`).then((x) => (x.respostas && x.enviada_em ? x : null));
/** Alergia que a pessoa contou e ainda não está na ficha. A tela aponta; quem registra é quem atende. */
export function alergiaContada(x: RespostasDele | null, ficha: Alergia[]): string | undefined {
  const t = x?.respostas;
  return t?.alergia === 'sim' ? t.alergias?.find((q) => !ficha.some((y) => semAcento(y.substancia) === semAcento(q.substancia)))?.substancia : undefined;
}
