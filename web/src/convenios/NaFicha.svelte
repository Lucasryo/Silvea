<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio } from '../nucleo/tempo';
  import type { Paciente } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import PopDoPaciente from './PopDoPaciente.svelte';

  /** A linha do convênio na ficha: quem paga, a carteirinha e até quando vale. Tocar abre a escolha. */
  interface Props { p: Paciente; carteirinha: string | null; onmudou: (p: Paciente, carteirinha: string | null) => void }
  const { p, carteirinha, onmudou }: Props = $props();
  const edita = $derived(sessao.pode('EditarPaciente'));
  const solto = $derived(Boolean(p.convenio && p.convenio_id === null));
  const venceu = $derived(Boolean(p.convenio_validade && p.convenio_validade < sessao.hoje));
  let pop = $state.raw<Origem | null>(null);
  let linha = $state<HTMLElement>();
  export const abre = (): void => void (edita && (pop = origemDe(linha)));
</script>

<svelte:element this={edita ? 'button' : 'p'} bind:this={linha} class="ver" role={edita ? 'button' : undefined} onclick={edita ? abre : undefined}>
  <span>Convênio</span>
  <b>{p.convenio ?? 'Particular'}
    {#if p.convenio}<small class={{ ruim: venceu, falta: solto }}>{solto ? 'Só escrito. Escolha na lista para ligar ao financeiro' : [carteirinha ? `Carteirinha ${carteirinha}` : 'Sem número da carteirinha', p.convenio_validade && `${venceu ? 'venceu em' : 'até'} ${diaCheio(p.convenio_validade)}`].filter(Boolean).join(', ')}</small>{/if}
  </b>
</svelte:element>
{#if pop}<PopDoPaciente {p} de={pop} onfecha={() => (pop = null)} {onmudou} />{/if}

<style>
  .ver {
    display: flex;
    align-items: baseline;
    gap: 10px;
    width: calc(100% + 20px);
    min-height: var(--alvo);
    margin: 0 -10px;
    padding: 7px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  button.ver:hover {
    background: var(--nevoa);
  }
  span {
    flex: none;
    width: 112px;
    color: var(--tinta-2);
  }
  b {
    flex: 1;
    min-width: 0;
    font-weight: 500;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .ruim {
    color: var(--critico);
    font-weight: 550;
  }
  .falta {
    color: var(--atencao);
    font-weight: 550;
  }
</style>
