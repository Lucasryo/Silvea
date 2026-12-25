import { tick } from 'svelte';

const calmo = (): boolean => !('startViewTransition' in document) || matchMedia('(prefers-reduced-motion: reduce)').matches;
/** Muda a tela com a gota e a caixa andando de um lugar para o outro, em vez de piscar. */
export async function desliza(troca: () => void | Promise<void>): Promise<void> {
  if (calmo()) return void (await troca());
  const raiz = document.documentElement;
  raiz.classList.add('gota-voa');
  const t = document.startViewTransition(async () => {
    await troca();
    await tick();
  });
  await t.finished.catch(() => {});
  raiz.classList.remove('gota-voa');
}
