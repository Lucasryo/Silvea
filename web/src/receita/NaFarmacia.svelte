<script lang="ts">
  import { diaCheio } from '../nucleo/tempo';
  import type { FolhaDaReceita } from '../nucleo/tipos';
  import { naFarmacia } from './leitura';

  /** Antes de assinar: o que a farmácia aceita pelo celular, até quando, e o que precisa ir em papel. A regra e a data vêm do servidor. */
  const { folhas }: { folhas: FolhaDaReceita[] } = $props();
  const linhas = $derived(naFarmacia(folhas));
</script>

{#if linhas.length}
  <section class="cartao" aria-label="Na farmácia">
    <h3>Na farmácia</h3>
    <ul>
      {#each linhas as l, i (l.nome)}
        <li class="surge">
          <p class="linha larga"><b>{l.nome}</b><span class={['etiqueta', { atencao: !l.eletronica }]}>{l.eletronica ? (l.ate ? `Pelo celular até ${diaCheio(l.ate)}` : 'Pelo celular ou papel') : 'Só em papel'}</span></p>
          {#if (l.ate || !l.eletronica) && l.texto !== linhas[i + 1]?.texto}<small>{l.texto}</small>{/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  section {
    padding: 12px 16px 14px;
  }
  h3 {
    font-size: 13px;
    color: var(--tinta-2);
  }
  li {
    padding-top: 10px;
  }
  li + li {
    margin-top: 10px;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    margin-top: 3px;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--tinta-2);
  }
  .atencao {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
</style>
