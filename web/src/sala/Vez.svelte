<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import { chamadas } from './chamadas.svelte';
  import { passoDaEspera } from './passo';

  /** O botão da recepção para quem espera: põe o nome na televisão, e depois diz que a pessoa entrou. */
  const { c, forte }: { c: Compromisso; forte: boolean } = $props();
  $effect(chamadas.usa);
  const passo = $derived(passoDaEspera({ televisao: chamadas.televisao, ja: chamadas.de.has(c.id), chama: sessao.pode('MovimentarFila') }));
  let indo = $state(false);
  async function faz(): Promise<void> {
    if (indo) return;
    indo = true;
    await (passo === 'chama' ? chamadas.chama(c.id, c.paciente.nome) : agenda.passa(c.id, 'atendimento'));
    indo = false;
  }
</script>

<button class={['bt', { tinta: forte }]} disabled={indo} aria-label={passo === 'chama' ? `Chamar ${c.paciente.nome} na tela da sala` : `${c.paciente.nome} entrou na sala`} onclick={faz}>{passo === 'chama' ? 'Chamar' : 'Entrou na sala'}</button>
