import { sessao } from '../nucleo/sessao.svelte';

/** A clínica que ainda não marcou ninguém vê a prévia das telas do dia. Marcou o primeiro, este aparelho não pergunta mais. */
export const CHAVE = 'silvea.comecou';
export async function clinicaNova(): Promise<boolean> {
  const id = sessao.clinica!.id;
  if (localStorage.getItem(CHAVE) === id || !sessao.pode('VerAgenda')) return false;
  try {
    const { primeiroMarcado } = await import('./busca');
    if (!(await primeiroMarcado())) return true;
    localStorage.setItem(CHAVE, id);
  } catch {
    /* sem resposta, a tela fica como sempre foi */
  }
  return false;
}
