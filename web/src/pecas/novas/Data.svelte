<script lang="ts">
  import { sessao } from '../../nucleo/sessao.svelte';
  import { alta, diaCheio, diaDaSemana, diaFalado, SEMANA } from '../../nucleo/tempo';
  import type { Dia } from '../../nucleo/tipos';
  import Icone from '../Icone.svelte';
  import { origemDe, type Origem } from '../lugar';
  import Pop from '../Pop.svelte';
  import Calendario from './Calendario.svelte';
  /** Campo de data nosso, igual em todo aparelho. */
  interface Props { nome: string; valor: Dia | null; onmuda: (d: Dia) => void; min?: Dia | undefined; max?: Dia | undefined; dica?: string; curto?: boolean }
  const { nome, valor, onmuda, min, max, dica = 'Escolher o dia', curto = false }: Props = $props();
  let de = $state.raw<Origem | null>(null);
  const perto = $derived(valor ? diaFalado(valor, sessao.hoje) : '');
  const diz = $derived(!valor ? dica : perto.includes(',') ? `${curto ? '' : `${alta(SEMANA[diaDaSemana(valor)]!)}, `}${diaCheio(valor)}` : alta(perto));
</script>

<button type="button" class={['data', { vazia: !valor }]} aria-label="{nome}: {diz}. Mudar" onclick={(e) => (de = origemDe(e))}><Icone nome="agenda" t={16} /><span>{diz}</span><Icone nome="baixo" t={14} /></button>
{#if de}<Pop titulo={nome} {de} largura={matchMedia('(pointer: coarse)').matches ? 360 : 300} onfecha={() => (de = null)}>{#snippet children(fecha)}<Calendario dia={valor} {min} {max} foca onescolhe={(d) => { fecha(); onmuda(d); }} />{/snippet}</Pop>{/if}

<style>
  .data {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    padding: 4px 11px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: #fff;
    box-shadow: var(--sombra-p);
    font-weight: 550;
    white-space: nowrap;
  }
  .data:hover {
    background: var(--nevoa);
  }
  .data :global(svg) {
    color: var(--tinta-3);
  }
  .vazia span {
    color: var(--tinta-3);
  }
</style>
