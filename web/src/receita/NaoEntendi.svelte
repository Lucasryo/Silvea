<script lang="ts">
  import type { Ficou } from './ficou';

  /** O pedaço do texto que fala de remédio e não está na receita. Um toque abre um item com ele; outro deixa de fora. */
  interface Props { l: Ficou[]; onabre: (x: Ficou) => void; onfora: (l: Ficou[]) => void; acao?: string }
  const { l, onabre, onfora, acao = 'Abrir item' }: Props = $props();
</script>

{#if l.length}
  <ul class="nao sobe" aria-label="Do texto, fora da receita" role="status">
    {#each l as x (x.trecho)}
      <li><p><b>{x.entendi ? 'Está no texto e não na receita:' : 'Não entendi:'}</b> “{x.trecho}”</p>
        <div class="linha"><button type="button" class="bt" onclick={() => onabre(x)}>{acao}</button><button type="button" class="bt solto" onclick={() => onfora([x])}>Deixar de fora</button></div></li>
    {/each}
    {#if l.length > 1}<li><button type="button" class="bt todo" onclick={() => onfora(l)}>Deixar os {l.length} de fora</button></li>{/if}
  </ul>
{/if}

<style>
  .nao {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13.5px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 14px;
  }
  li + li {
    padding-top: 10px;
    border-top: 1px solid color-mix(in srgb, var(--atencao) 22%, transparent);
  }
  p {
    flex: 1 1 220px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  b {
    font-weight: 600;
  }
</style>
