<script lang="ts">
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { sobra, type Inteira } from './regra';

  /** No balcão, antes de cobrar: esta pessoa já paga um plano, e isto é o que ela ainda pode usar. */
  const { paciente, compromisso, onmudou }: { paciente: Id; compromisso?: Id | undefined; onmudou?: () => void } = $props();
  let d = $state.raw<Inteira | null>(null);
  let pop = $state<Origem | null>(null);
  const ve = $derived(sessao.tem('planos') && sessao.pode('VerFichaPaciente') && sessao.pode('VenderPacote'));
  const busca = (): void => void le<{ clube: Inteira | null }>(`/pacientes/${paciente}/clube`).then((r) => (d = r.clube), () => {});
  $effect(() => {
    if (ve) busca();
  });
  const livre = $derived(d ? d.saldo.map((s) => ({ s, i: d!.adesao.contrato.inclui.find((x) => x.procedimento_id === s.procedimento_id) })).filter((x) => x.i && sobra(x.s) !== 0) : []);
  const diz = $derived(!d ? '' : d.adesao.atrasadas ? `${plural(d.adesao.atrasadas, 'mensalidade atrasada', 'mensalidades atrasadas')}` : livre.length ? `Pode usar: ${livre.map((x) => `${x.i!.nome.toLowerCase()}${x.s.vezes === null ? '' : `, ${sobra(x.s)}`}`).join('; ')}` : 'Já usou tudo deste período');
</script>

{#if d}
  <button class={['plano sobe', { deve: d.adesao.atrasadas }]} onclick={(e) => (pop = origemDe(e))}><Icone nome="coracao" t={17} /><span class="cresce"><b>{d.adesao.contrato.nome}</b><small>{diz}</small></span><Icone nome="dir" t={16} /></button>
  {#if pop}{const de = $derived(pop)}{#await import('./PopAdesao.svelte') then { default: PopAdesao }}<PopAdesao id={d.adesao.id} {compromisso} {de} onfecha={() => (pop = null)} onmudou={() => { busca(); onmudou?.(); }} />{/await}{/if}
{/if}

<style>
  .plano {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 48px;
    padding: 7px 12px;
    border-radius: var(--r);
    background: var(--suave);
    color: var(--link);
    text-align: left;
  }
  .plano:hover {
    filter: brightness(0.98);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .deve {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .deve small {
    color: inherit;
  }
</style>
