import { busca, le } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Alergia, AlergiaContada, AlergiasDele, Atendimento, Id, Instante, Lista, PassoDaLinha, RespostasDele } from '../nucleo/tipos';

/** O começo da linha do tempo do paciente. */
export const linhaDe = (p: Id): Promise<PassoDaLinha[]> => le<{ itens: PassoDaLinha[] }>(`/pacientes/${p}/linha`).then((r) => r.itens);
/** O que veio do sistema antigo, como estava lá. */
export interface Trazido { id: Id; tipo: 'evolucao' | 'anotacao' | 'remedio' | 'horario' | 'cadastro'; quando: Instante; quando_texto: string | null; autor: string | null; titulo: string | null; texto: string; fonte: string; conferido_em: Instante | null; conferido_por: string | null }
/** As consultas de antes que valem ler: as encerradas daqui e as evoluções que vieram do sistema antigo. */
export const antesDesta = (l: PassoDaLinha[], esta?: Id): PassoDaLinha[] => l.filter((x) => x.id !== esta && (x.tipo === 'atendimento' ? x.situacao === 'encerrado' : x.tipo === 'trazido' && x.situacao === 'evolucao'));
/** As consultas de antes, da mais nova à mais antiga. A linha vem em levas, com receita e papel no meio: enquanto não achou
 * uma consulta e ainda há leva, lê a seguinte. Só assim "Primeira vez aqui" é verdade. */
export async function consultasDe(p: Id, esta?: Id): Promise<PassoDaLinha[]> {
  for (let cursor: string | null = null; ; ) {
    const l: Lista<PassoDaLinha> = await le<Lista<PassoDaLinha>>(`/pacientes/${p}/linha${busca({ cursor })}`);
    const antes = antesDesta(l.itens, esta);
    if (antes.length || !l.cursor) return antes;
    cursor = l.cursor;
  }
}
/** Abre uma consulta de antes, daqui ou do sistema antigo, na mesma forma. */
export async function leAnterior(p: PassoDaLinha): Promise<Atendimento & { trazido?: Trazido }> {
  if (p.tipo !== 'trazido') return atendimento(p.id);
  const t = await le<Trazido>(`/trazidos/${p.id}`);
  const vazio = { situacao: 'encerrado', marcas: [], exame: {}, alergias: [], alergias_contadas: [], adendos: [], receitas: [], ajuda_ia: [], ajuda_ia_contada_em: null, compromisso_id: null, encerrado_em: null } as unknown as Atendimento;
  return { ...vazio, id: t.id, texto: t.texto, comecou_em: t.quando, profissional: { id: '', nome: t.autor ?? 'quem atendia' }, trazido: t };
}
export const atendimento = (id: Id): Promise<Atendimento> => le<Atendimento>(`/atendimentos/${id}`);
/** O que a pessoa respondeu no celular antes desta consulta. Sem envio, nada. */
export const respostasDe = (compromisso: Id): Promise<RespostasDele | null> => le<RespostasDele>(`/preconsultas/${compromisso}`).then((x) => (x.respostas && x.enviada_em ? x : null));
/** Alergia que a pessoa contou e ainda não está na ficha. A tela aponta; quem registra é quem atende. */
export const alergiaContada = (contadas: AlergiaContada[], ficha: Alergia[]): string | undefined =>
  contadas.find((q) => !ficha.some((y) => semAcento(y.substancia) === semAcento(q.substancia)))?.substancia;
/** As da ficha, as contadas e as escritas em outro texto, de uma vez. `consulta`: o texto dela já está na tela, e não conta. */
export const alergiasDe = (p: Id, consulta?: Id | null): Promise<AlergiasDele> => le<AlergiasDele>(`/pacientes/${p}/alergias${busca({ consulta })}`);
