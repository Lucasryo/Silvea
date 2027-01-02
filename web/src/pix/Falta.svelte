<script lang="ts">
  import { untrack } from 'svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { contas, ficou, type Balcao } from './chave';

  /** No horário aberto: quanto falta receber desta visita, ou quanto já entrou. */
  interface Props { compromisso: Id; /** Visita que não aconteceu, ou que se está cancelando: só aparece se já entrou dinheiro. */ so_veio?: boolean }
  const { compromisso, so_veio = false }: Props = $props();
  let b = $state.raw<Balcao | null>(null);
  let pop = $state<Origem | null>(null);
  let devolvendo = $state.raw<{ id: Id; de: Origem } | null>(null);
  const ve = $derived(sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro'));
  const busca = (): void => void le<Balcao>(`/balcao/${compromisso}`).then((x) => (b = x), () => {});
  // Todo passo dado ou desfeito pode mexer no que entrou.
  $effect(() => {
    void passos.vez;
    if (ve) untrack(busca);
  });
  /** Um valor só vai direto à devolução. Com vários, a pessoa escolhe qual. Quem não cuida do caixa desfaz o que recebeu. */
  async function toca(o: Origem): Promise<void> {
    const l = so_veio && b ? ficou(b) : [];
    const um = l.length === 1 ? l[0] : undefined;
    if (um && sessao.pode('EditarFinanceiro')) devolvendo = { id: um.id, de: o };
    else if (!um || !(await passos.voltaDa(um.id, o))) pop = o;
  }
  const falta = $derived(b ? contas(b).reduce((s, c) => s + c.valor, 0) : 0);
  const veio = $derived(b ? (so_veio ? ficou(b) : b.recebidas).reduce((s, r) => s + r.valor - r.devolvido, 0) : 0);
  const venceu = $derived(b?.abertas.some((a) => a.atrasado) ?? false);
</script>

{#if b && (veio || !so_veio)}
  <button class={['falta sobe', { venceu }]} onclick={(e) => void toca(origemDe(e))}><span class="cresce"><b>{so_veio ? `${reais(veio)} já entraram por esta visita` : falta ? `Receber ${reais(falta)}` : veio ? `${reais(veio)} recebidos hoje` : 'Receber um valor'}</b>{#if so_veio}<small>Cancelar não devolve o dinheiro. Toque para devolver</small>{:else if venceu}<small>Tem conta vencida</small>{:else if falta && b.credito}<small>Tem {reais(b.credito)} de crédito para usar</small>{:else if falta && veio}<small>{reais(veio)} já entraram hoje</small>{:else if !falta && !veio && b.devolvidos?.length}<small>O dinheiro foi devolvido, e nada se cobra sozinho</small>{:else if !falta && !veio && b.no_pacote}<small>O pacote paga esta visita</small>{:else if !falta && !veio && b.coberta}<small>{b.coberta === 'plano' ? 'O plano da clínica já cobre esta visita' : 'O orçamento fechado já cobre esta visita'}</small>{:else if !falta && !veio && b.convenio}<small>{b.convenio} paga esta visita</small>{/if}</span></button>
{/if}
<!-- Fora da faixa: devolvido tudo, ela some, e a janela ainda tem o recibo da devolução para dar. -->
{#if pop && b}{const de = $derived(pop)}{const x = $derived(b)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber {compromisso} b={x} {de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}
{#each devolvendo ? [devolvendo] : [] as v (v)}{#await import('./PopDevolver.svelte') then { default: PopDevolver }}<PopDevolver id={v.id} de={v.de} onfecha={() => (devolvendo = null)} onmudou={busca} />{/await}{/each}

<style>
  .falta {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 46px;
    padding: 7px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    text-align: left;
    transition: background 160ms, border-color 160ms;
  }
  .falta:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .venceu small {
    color: var(--critico);
  }
</style>
