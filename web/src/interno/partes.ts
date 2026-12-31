export type Aba = 'conversas' | 'tarefas' | 'mensagens' | 'passagem' | 'mural' | 'respostas' | 'ia';
const DA_EQUIPE: Aba[] = ['conversas', 'passagem', 'mural'];

/** As partes de Recados. Quem trabalha só não tem com quem conversar nem para quem passar o dia: abre nas tarefas. */
export const partesDe = (sozinho: boolean, pode: { mensagens: boolean; respostas: boolean; ia: boolean }): Aba[] =>
  (['conversas', 'tarefas', 'mensagens', 'passagem', 'mural', 'respostas', 'ia'] as Aba[]).filter((a) => (DA_EQUIPE.includes(a) ? !sozinho : a === 'tarefas' || pode[a as 'mensagens' | 'respostas' | 'ia']));
