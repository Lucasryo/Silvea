<script lang="ts">
  import { plural } from '../nucleo/texto';
  import { GUARDAR, respostas, type Coluna } from './regra';

  /**
   * As colunas que a Silvea não reconheceu. Nada entra antes de alguém dizer o que são: um toque em cada uma, ou um só para
   * todas. Quem não abre o prontuário sabe que há algo escrito, sem ler.
   */
  interface Props { colunas: readonly Coluna[]; mapa: readonly (string | null)[]; tipo: string; ondiz: (i: number, campo: string) => void; onguarda: () => void }
  const { colunas, mapa, tipo, ondiz, onguarda }: Props = $props();
  const faz = $derived(colunas.flatMap((c, i) => (c.pergunta ? [{ c, i }] : [])));
  const faltam = $derived(faz.filter((x) => !mapa[x.i]).length);
  const op = $derived(respostas(tipo));
</script>

<section class="sobe" aria-label="Colunas que não reconheci">
  <h2>{faltam ? (faltam === 1 ? 'Há uma coluna que não reconheci' : `Há ${faltam} colunas que não reconheci`) : 'Anotado'}</h2>
  <p class="apoio">Diga o que é. Até lá, só quem vê prontuário lê.</p>
  <ul>{#each faz as { c, i } (i)}<li>
    <span class="dela"><b>{c.nome}</b>{#if c.fechada}<small>{plural(c.cheias ?? 0, 'linha tem', 'linhas têm')} algo escrito. Só quem vê prontuário lê.</small>{:else}<small>{c.exemplos.filter(Boolean).slice(0, 3).map((x) => `“${x}”`).join(', ')}</small>{/if}</span>
    <span class="linha quebra" role="radiogroup" aria-label="O que é {c.nome}">{#each op as o (o.v)}<button type="button" class="pilula" role="radio" aria-checked={mapa[i] === o.v} title={o.d} onclick={() => ondiz(i, o.v)}>{o.t}</button>{/each}</span>
  </li>{/each}</ul>
  {#if faltam && op.some((o) => o.v === GUARDAR)}<button type="button" class="bt" onclick={onguarda}>{faltam === 1 ? 'Guardar fechada' : 'Guardar todas fechadas'}</button>{/if}
</section>

<style>
  section {
    margin-bottom: 34px;
    padding: 18px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  h2 {
    margin-bottom: 4px;
  }
  li {
    display: grid;
    gap: 8px;
    padding: 12px 0;
    border-top: 1px solid var(--linha);
  }
  ul {
    margin: 12px 0;
  }
  b {
    display: block;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
</style>
