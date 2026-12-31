import { untrack } from 'svelte';
import { sessao } from '../nucleo/sessao.svelte';
import { agenda } from './estado.svelte';
import { vagas } from './vagas.svelte';

/**
 * A agenda acompanha quem está na sessão enquanto a moldura existe. Reler a sessão com os mesmos acessos não mexe em nada:
 * ligar de novo voltaria a semana aberta para hoje e tiraria da tela a vaga que a pessoa está preenchendo.
 */
export function segueAgenda(): void {
  const ve = $derived(sessao.pode('VerAgenda'));
  const edita = $derived(ve && sessao.pode('EditarAgenda'));
  $effect(() => {
    if (!ve) return;
    untrack(() => agenda.liga());
    return () => agenda.desliga();
  });
  // Virou o dia com a tela aberta: na segunda-feira, a semana nova ainda não está na memória, e o dia pareceria vazio.
  $effect(() => {
    const hoje = sessao.hoje;
    if (ve) untrack(() => agenda.leu(hoje) || agenda.traz(hoje));
  });
  $effect(() => {
    if (!edita) return;
    untrack(() => vagas.liga());
    return () => vagas.desliga();
  });
}
