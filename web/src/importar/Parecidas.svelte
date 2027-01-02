<script lang="ts">
  import type { Mudanca, Parecida } from './mudanca';
  import { chaveDe, type Ditas } from './mudanca';

  /** Quem pode ser a mesma pessoa de outra linha ou de uma ficha daqui. Nada entra antes de alguém dizer. */
  const { de, resposta, onmuda }: { de: Mudanca['parecidas']; resposta: Ditas; onmuda: (r: Ditas) => void } = $props();
  const todas = $derived(de.quantas > 1);
  const dela = (l: Parecida): boolean | null => resposta.uma[chaveDe(l)] ?? resposta.todas;
</script>

<section aria-label="Podem ser a mesma pessoa">
  <h3>{todas ? `${de.quantas.toLocaleString('pt-BR')} fichas podem ser de alguém que já veio` : '1 ficha pode ser de alguém que já veio'}</h3>
  <p class="apoio">A mesma pessoa fica com uma ficha só, com tudo que veio das duas. Outra pessoa ganha a própria ficha.</p>
  {#if todas}<div class="linha quebra" role="group" aria-label="Responder por todas"><button class="pilula" aria-pressed={resposta.todas === false} onclick={() => onmuda({ todas: false, uma: {} })}>São as mesmas pessoas</button><button class="pilula" aria-pressed={resposta.todas === true} onclick={() => onmuda({ todas: true, uma: {} })}>São outras pessoas</button></div>{/if}
  <ul>{#each de.itens as l (chaveDe(l))}<li><span><b>{l.nome}</b><small>{l.porque}</small></span>
    <span class="linha" role="radiogroup" aria-label="{l.nome}, linha {l.linha}">{#each [[false, 'É a mesma'], [true, 'É outra']] as const as [x, t] (t)}<button class="pilula" role="radio" aria-checked={dela(l) === x} onclick={() => onmuda({ ...resposta, uma: { ...resposta.uma, [chaveDe(l)]: x } })}>{t}</button>{/each}</span></li>{/each}</ul>
  {#if de.quantas > de.itens.length}<p class="apoio">Aqui estão as primeiras {de.itens.length}. Responda por todas, e mude só as que forem diferentes.</p>{/if}
</section>

<style>
  section {
    margin: 18px 0;
  }
  h3 {
    margin-bottom: 4px;
  }
  .apoio {
    margin-bottom: 10px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 14px;
    padding: 10px 0;
    border-top: 1px solid var(--linha);
  }
  li > span:first-child {
    flex: 1 1 220px;
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
