import { agenda } from '../agenda/estado.svelte';
import { podePedir, type Contexto, type Faz, type Passo } from '../faz/entende';
import { ia, pergunta } from '../ia/pede.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { vira, type Lido } from './lido';

const TODOS: Faz[] = ['receita', 'atestado', 'exame', 'encaminha', 'marcar', 'remarcar', 'desmarcar', 'volta', 'bloquear', 'receber', 'pix', 'despesa', 'recado', 'tarefa', 'baixa', 'mensagem', 'ficha', 'imprimir', 'atraso', 'chegou', 'faltou', 'confirmou', 'espera', 'cadastra'];

export async function podeIa(): Promise<boolean> {
  if (!sessao.tem('ia_conversa')) return false;
  if (!ia.s) await ia.busca().catch(() => {});
  return ia.pronta;
}
/** O que a conversa disse por último, sem nome nem número de ninguém além do que o servidor já esconde. */
export async function leIa(texto: string, c: Contexto, antes: { quem: 'pessoa' | 'silvea'; texto: string }[], aberto: boolean, sinal?: AbortSignal): Promise<{ passos: Passo[]; fala: string; pergunta: Lido['pergunta'] }> {
  const { resultado: r } = await pergunta<Lido>('/ia/conversa', {
    texto: texto.slice(0, 600), hoje: c.hoje, minuto: c.minuto, faz: TODOS.filter((f) => podePedir(f, c)),
    temas: ['entrou', 'saiu', 'deve', 'confirmar', 'faltou', 'atendidos', 'livre', 'esperando', 'acabando', 'quem_vem', 'proximo', 'repasse'],
    profissionais: agenda.profissionais.map((p) => ({ id: p.id, nome: p.nome, diz: (p.especialidades ?? []).join(', ') })), tipos: c.tipos.map((t) => ({ id: t.id, nome: t.nome, ...(t.especialidade && { diz: t.especialidade }) })),
    equipe: c.equipe.map((p) => ({ id: p.id, nome: p.nome })), antes: antes.slice(-8).map((x) => ({ ...x, texto: x.texto.slice(0, 300) })), aberto,
  }, sinal);
  return { passos: (r.passos ?? []).filter((p) => podePedir(p.faz, c)).map((p) => vira(p, c)), fala: r.fala ?? '', pergunta: r.pergunta };
}
