<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, horaDe, partes, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, Dia, Id } from '../nucleo/tipos';
  import { fichas } from '../pecas/fichas.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import { disca, telefone } from '../pacientes/diz';
  import { agenda } from './estado.svelte';
  import { espera } from './grade';
  import { faixaNoDia } from './visao.svelte';

  /** Quem está marcado no pedaço do dia, ou nos dias seguidos, que vai fechar, com o telefone de cada um. Sem pessoa e sem sala, é a clínica toda. */
  interface Props { dia: Dia; ultimo?: Dia | null; de?: number; ate?: number; prof?: Id | null; sala?: Id | null; onconta?: (n: number) => void }
  const { dia, ultimo = null, de = 0, ate = 1440, prof = null, sala = null, onconta }: Props = $props();
  const CABEM = 6;
  let todos = $state(false);
  const dias = $derived.by(() => {
    const v = dia ? [dia] : [];
    while (ultimo && v.length && v.at(-1)! < ultimo) v.push(somaDias(v.at(-1)!, 1));
    return v;
  });
  $effect(() => dias.filter((d) => !agenda.leu(d)).forEach((d) => void agenda.traz(d)));
  const lista = $derived<Compromisso[]>(dias.flatMap((d) => agenda.doDia(d).filter((c) => {
    const f = faixaNoDia(c.inicio, c.fim, d, sessao.fuso);
    return f && espera(c) && f.de < ate && f.ate > de && (!prof || c.profissional_id === prof) && (!sala || c.sala_id === sala);
  })));
  const vistos = $derived(todos || lista.length <= CABEM + 1 ? lista : lista.slice(0, CABEM));
  $effect(() => onconta?.(lista.length));
  $effect(() => {
    if (sessao.pode('VerFichaPaciente')) for (const c of vistos) fichas.busca(c.paciente.id);
  });
</script>

{#if lista.length}
  <section class="surge" aria-label="Quem está marcado">
    <p><b>{plural(lista.length, `${pal.pessoa} está marcada`, `${pal.pessoas} estão marcadas`)} {ultimo ? 'nestes dias' : 'neste horário'}.</b> {lista.length === 1 ? 'Fica' : 'Ficam'} em Hoje, em Espera por você, até alguém remarcar.</p>
    <ul>
      {#each vistos as c (c.id)}
        {const fone = $derived(fichas.de(c.paciente.id)?.telefone)}
        <li><span class="h">{ultimo ? `${diaCurto(partes(c.inicio, sessao.fuso).dia)}, ` : ''}{horaDe(c.inicio, sessao.fuso)}</span><span class="cresce corta"><Pessoa id={c.paciente.id} nome={c.paciente.nome} /></span>{#if fone}<a href="tel:{disca(fone)}">{telefone(fone)}</a>{:else if fichas.de(c.paciente.id)}<small>sem telefone</small>{/if}</li>
      {/each}
    </ul>
    {#if vistos.length < lista.length}<button type="button" class="bt solto" onclick={() => (todos = true)}>Mais {lista.length - vistos.length}</button>{/if}
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-size: 13px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
  }
  .h {
    font-variant-numeric: tabular-nums;
    color: var(--tinta-2);
  }
  a {
    display: inline-flex;
    align-items: center;
    min-height: var(--alvo);
    color: var(--link);
    font-weight: 550;
    white-space: nowrap;
  }
  small {
    color: var(--tinta-2);
  }
</style>
