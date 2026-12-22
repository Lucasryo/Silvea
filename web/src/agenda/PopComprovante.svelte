<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Compromisso } from '../nucleo/tipos';
  import { lembrado, lembra, type Tamanho } from '../papel/tamanho';
  import VerPapel from '../papel/VerPapel.svelte';
  import type { Origem } from '../pecas/lugar';
  import Segmento from '../pecas/Segmento.svelte';

  /** O que a pessoa leva na mão. Quem já chegou costuma pedir a declaração, então ela vem primeiro. */
  const { c, de, onfecha }: { c: Compromisso; de: Origem; onfecha: () => void } = $props();
  const veio = $derived(Boolean(c.chegou_em));
  // svelte-ignore state_referenced_locally
  let qual = $state<'agendamento' | 'comparecimento'>(c.chegou_em ? 'comparecimento' : 'agendamento');
  let tamanho = $state<Tamanho>(lembrado());
  const nome = $derived(qual === 'agendamento' ? 'Comprovante de agendamento' : 'Declaração de comparecimento');
</script>

<VerPapel titulo={nome} bobina={tamanho === 'bobina'} sub="{c.paciente.nome}, {alta(diaFalado(partes(c.inicio, sessao.fuso).dia, sessao.hoje)).toLowerCase()} às {horaDe(c.inicio, sessao.fuso)}" folhas={[{ nome, caminho: `/compromissos/${c.id}/comprovante?de=${qual}&papel=${tamanho}` }]} {de} {onfecha}>
  {#snippet escolha()}
    <div class="linha quebra">
      {#if veio}<Segmento nome="Qual papel" opcoes={[{ v: 'comparecimento', t: 'Comparecimento' }, { v: 'agendamento', t: 'Agendamento' }]} valor={qual} onmuda={(v) => (qual = v)} />{/if}
      <Segmento nome="Tamanho" opcoes={[{ v: 'folha', t: 'Folha' }, { v: 'bobina', t: 'Bobina 80 mm' }]} valor={tamanho} onmuda={(v) => lembra((tamanho = v))} />
    </div>
  {/snippet}
</VerPapel>
