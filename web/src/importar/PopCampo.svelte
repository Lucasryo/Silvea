<script lang="ts">
  import { semAcento } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { CADASTRO, GUARDAR, noBalcao, respostas, SAUDE, type Coluna, type Importacao } from './regra';

  /** O que é esta coluna. Os exemplos dela ficam à vista enquanto a pessoa escolhe. */
  interface Props { coluna: Coluna; atual: string | null; usados: (string | null)[]; campos: Importacao['campos']; de: Origem; nada?: string; /** O que diz `não trazer`, onde a coluna sem campo também entra. */ fora?: string; /** A lista que vira ficha: coluna sem campo pode ser do cadastro, de saúde ou só guardada. */ tipo?: string; onescolhe: (c: string | null) => void; onfecha: () => void }
  const { coluna, atual, usados, campos, de, nada = 'Não trazer esta coluna', fora, tipo, onescolhe, onfecha }: Props = $props();
  let busca = $state('');
  const ditas = $derived(tipo ? respostas(tipo).filter((r) => [CADASTRO, SAUDE, GUARDAR].includes(r.v)) : []);
  const vista = $derived(campos.filter((c) => semAcento(c.nome).includes(semAcento(busca))));
</script>

<Pop titulo="O que é “{coluna.nome}”?" sub={coluna.fechada ? 'O que está escrito só abre para quem vê prontuário' : coluna.exemplos.slice(0, 3).join(', ')} {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    {#if campos.length > 9}<input class="entrada" type="search" placeholder="Achar" aria-label="Achar um campo" data-foco bind:value={busca} />{/if}
    <ul>
      {#each vista as c (c.id)}<li><button aria-pressed={atual === c.id} onclick={() => { onescolhe(c.id); fecha(); }}><span class="cresce">{c.nome}</span>{#if atual === c.id}<Icone nome="certo" />{:else if usados.includes(c.id)}<small>já é outra coluna</small>{:else if noBalcao(c.id)}<small>a recepção lê</small>{/if}</button></li>{/each}
      {#each ditas as r (r.v)}<li class="fim"><button aria-pressed={atual === r.v} onclick={() => { onescolhe(r.v); fecha(); }}><span class="cresce">{r.t}</span><small>{r.d}</small></button></li>{/each}
      <li class="fim"><button aria-pressed={atual === null} onclick={() => { onescolhe(null); fecha(); }}><span class="cresce">{nada}</span></button></li>
      {#if fora}<li class="fim"><button aria-pressed={atual === fora} onclick={() => { onescolhe(fora); fecha(); }}><span class="cresce">Não trazer esta coluna</span></button></li>{/if}
    </ul>
  {/snippet}
</Pop>

<style>
  ul {
    max-height: 340px;
    margin: 10px -8px 0;
    overflow: auto;
  }
  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: var(--alvo);
    padding: 6px 12px;
    border-radius: var(--r-p);
  }
  button:hover {
    background: var(--nevoa);
  }
  button[aria-pressed='true'] {
    background: var(--suave);
    font-weight: 600;
  }
  li.fim button {
    color: var(--tinta-2);
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
</style>
