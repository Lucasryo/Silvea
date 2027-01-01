<script lang="ts">
  import { onMount } from 'svelte';
  import { SISTEMAS } from '../areas/sistemas';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import type { Lista } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Interesse } from './abertura';
  import { ha } from './console';

  /** Quem pediu para ser avisado quando a profissão abrir. Só e-mail e profissão, e some sozinho em um ano. */
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
  const f = new Fonte<Lista<Interesse>>(() => '/plataforma/abertura/interesses');
  onMount(() => void f.olha());
  const areas = $derived([...new Set((f.v?.itens ?? []).map((i) => i.area))]);
  const da = (a: Interesse['area']): Interesse[] => (f.v?.itens ?? []).filter((i) => i.area === a);
  const copia = (a: Interesse['area']): Promise<void> => navigator.clipboard.writeText(da(a).map((i) => i.email).join(', ')).then(() => avisos.mostra('E-mails copiados. Cole em cópia oculta.'), () => avisos.ruim('O navegador não deixou copiar.'));
  async function tira(i: Interesse): Promise<void> {
    try {
      await pede('DELETE', `/plataforma/abertura/interesses/${i.id}`);
      if (f.v) f.v = { ...f.v, itens: f.v.itens.filter((x) => x.id !== i.id) };
      onmudou();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

<Pop capa="aviso" titulo="Querem ser avisados" sub="Cada um deixou o e-mail no site e aceitou receber um aviso quando a profissão abrir. Serve só para isso." {de} largura={460} {onfecha}>
  {#snippet children()}
    <Espera {f} n={3} />
    {#each areas as a (a)}<section aria-label={SISTEMAS[a].nome}>
      <div class="linha larga"><h3>{SISTEMAS[a].nome}</h3><button class="bt" onclick={() => copia(a)}>Copiar os e-mails</button></div>
      <ul>{#each da(a) as i (i.id)}<li><span class="cresce corta">{i.email}<small>{ha(i.em)}</small></span><button class="bt solto" aria-label="Tirar {i.email} da lista" onclick={() => tira(i)}>Tirar</button></li>{/each}</ul>
    </section>{:else}{#if f.v}<p class="apoio">Ninguém na lista.</p>{/if}{/each}
  {/snippet}
</Pop>

<style>
  section + section {
    margin-top: 20px;
  }
  h3 {
    font-size: 15px;
    font-weight: 600;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 48px;
    border-top: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-2);
  }
</style>
