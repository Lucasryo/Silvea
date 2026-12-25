<script lang="ts">
  import Frase from './Frase.svelte';
  import { conversa, type Conteudo, type Fala } from './conversa.svelte';

  /** A resposta de uma pergunta, com a lista curta e o caminho para a tela que mostra tudo. */
  const { f, c }: { f: Fala; c: Extract<Conteudo, { t: 'resposta' }> } = $props();
  const vivas = $derived(f.resposta?.linhas);
  const abre = $derived(f.resposta?.abre);
</script>

<section class="resposta" aria-label="Resposta">
  <p class="frase"><Frase t={c.frase} viva={f.fresca} /></p>
  {#if c.sub}<p class={['apoio', { sobe: f.fresca }]} style:--i={3}>{c.sub}</p>{/if}
  {#if c.linhas.length}
    <ul>
      {#each c.linhas as l, i (i)}
        {const vai = $derived(vivas?.[i]?.vai)}
        <li class={{ sobe: f.fresca }} style:--i={i + 3}>
          <svelte:element this={vai ? 'button' : 'div'} class="linha-r" role={vai ? undefined : 'presentation'} onclick={vai}><b class="corta">{l.nome}</b><span class="miudo cresce corta">{l.sub}</span>{#if l.valor}<span class="valor-r">{l.valor}</span>{/if}</svelte:element>
        </li>
      {/each}
    </ul>
  {/if}
  {#if abre}<button class={['bt', { sobe: f.fresca }]} style:--i={8} onclick={abre}>{c.mais ? `Ver mais ${c.mais} em ${c.fonte}` : `Abrir ${c.fonte}`}</button>
  {:else if !f.resposta}<button class="bt" disabled={conversa.indo} onclick={() => conversa.manda(c.pergunta)}>Perguntar de novo</button>{/if}
</section>

<style>
  .resposta {
    display: grid;
    justify-items: start;
    gap: 6px;
  }
  .frase {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.01em;
    line-height: 1.35;
    text-wrap: balance;
  }
  ul {
    width: 100%;
    max-width: 560px;
    margin: 4px 0 6px;
    border-block: 1px solid var(--linha);
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .linha-r {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: max(40px, var(--alvo));
    padding: 4px 6px;
    text-align: left;
  }
  button.linha-r:hover {
    background: var(--nevoa);
  }
  b {
    flex: 0 1 auto;
    font-weight: 600;
  }
  .valor-r {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
