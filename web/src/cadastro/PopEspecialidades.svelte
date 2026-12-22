<script lang="ts">
  import { recado } from '../nucleo/api';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  type Rqe = { nome: string; rqe: string | null };
  const { tem, de, onguarda, onfecha }: { tem: Rqe[]; de: Origem; onguarda: (l: Rqe[]) => Promise<void>; onfecha: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let l = $state(tem.length ? tem.map((e) => ({ nome: e.nome, rqe: e.rqe ?? '' })) : [{ nome: '', rqe: '' }]);
  let erro = $state('');
  let indo = $state(false);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    indo = true;
    erro = '';
    try {
      await onguarda(l.filter((x) => x.nome.trim()).map((x) => ({ nome: x.nome.trim(), rqe: x.rqe.trim() || null })));
      fecha();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop titulo="Especialidades" sub="O RQE é o número que o conselho dá ao especialista." {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      {#each l as e, i (i)}
        <div class="uma sobe"><label class="campo cresce"><span>Especialidade</span><input class="entrada" maxlength="80" data-foco={i === 0 || undefined} bind:value={e.nome} /></label><label class="campo n"><span>RQE</span><input class="entrada" inputmode="numeric" maxlength="10" bind:value={e.rqe} oninput={() => (e.rqe = e.rqe.replace(/\D/g, ''))} /></label><button type="button" class="bt solto so" aria-label="Tirar {e.nome || 'esta'}" onclick={() => (l = l.filter((_, j) => j !== i))}><Icone nome="x" t={18} /></button></div>
      {/each}
      {#if l.length < 6}<button type="button" class="bt link" onclick={() => l.push({ nome: '', rqe: '' })}><Icone nome="mais" t={16} />Outra especialidade</button>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>Guardar</button>
    </form>
  {/snippet}
</Pop>

<style>
  .uma {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .n {
    width: 104px;
  }
  .bt.link {
    justify-self: start;
    margin-left: -10px;
  }
</style>
