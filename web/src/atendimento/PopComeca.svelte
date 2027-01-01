<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { comeca } from './comeca.svelte';

  /** A pergunta antes de abrir uma segunda folha para a mesma pessoa no mesmo dia. */
  const x = comeca.duvida!;
  let indo = $state(false);
</script>

<Pop titulo="Começar outra {pal.ato}?" sub={x.diz} de={x.de} largura={400} onfecha={() => (comeca.duvida = null)}>
  {#snippet children(fecha)}
    <div class="pilha">
      <p class="apoio">{x.jaFoi ? `O que foi escrito está guardado na ficha. Para completar, abra a ${pal.ato} de hoje e escreva um complemento (adendo).` : `Se você começar, fica aberta uma ${pal.ato} sua ao mesmo tempo.`}</p>
      <div class="linha"><button class="bt cresce" data-foco onclick={fecha}>Voltar</button><button class="bt tinta cresce" disabled={indo} onclick={async () => { indo = true; fecha(); await comeca.abre(x.corpo, x.de, true); }}>Começar outra</button></div>
    </div>
  {/snippet}
</Pop>
