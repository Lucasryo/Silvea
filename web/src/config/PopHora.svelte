<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { efeito, type Fuso } from './fuso';

  /** A hora da clínica: as quatro do país, cada uma já com o relógio de agora, e o efeito antes de trocar. */
  const { de, onfecha, onpronto }: { de: Origem; onfecha: () => void; onpronto: () => void } = $props();
  let f = $state.raw<Fuso | null>(null);
  let para = $state('');
  let erro = $state('');
  let indo = $state(false);
  const busca = (): Promise<void> => le<Fuso>('/clinica/fuso').then((x) => { f = x; para = x.fuso; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const poe = async (fuso: string): Promise<void> => {
    await pede('PUT', '/clinica/fuso', { fuso });
    sessao.veste({ ...(sessao.clinica as Clinica), fuso });
    void agenda.recarrega();
  };
  async function troca(fecha: () => void): Promise<void> {
    if (!f || indo) return;
    indo = true;
    erro = '';
    const era = f.fuso;
    try {
      await poe(para);
      fecha();
      onpronto();
      avisos.mostra(`Agora são ${horaDe(sessao.agora, para)} na clínica.`, () => void poe(era).catch((e: unknown) => avisos.ruim(recado(e))));
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="agenda" titulo="Hora da clínica" sub="Agenda, avisos e papéis saem nesta hora." {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if !f}{#if !erro}<Osso n={4} />{/if}
    {:else}
      <div class="pilha">
        <div class="ops" role="radiogroup" aria-label="Hora da clínica">
          {#each f.escolhas as e, i (e.id)}
            <button type="button" class="sobe" style:--i={i} role="radio" aria-checked={para === e.id} onclick={() => (para = e.id)}>
              <strong>{horaDe(sessao.agora, e.id)}</strong>
              <span class="cresce"><b>{e.nome}</b><small>{e.diz}</small>{#if e.do_lugar}<small class="lugar">É a do seu endereço.</small>{/if}</span>
            </button>
          {/each}
        </div>
        {#if para !== f.fuso}<ul class="surge" role="status">{#each efeito(f, para, sessao.agora) as x (x)}<li>{x}</li>{/each}</ul>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        {#if para === f.fuso}<button type="button" class="bt todo" onclick={fecha}>Fica como está</button>
        {:else}<button type="button" class="bt tinta todo" disabled={indo} onclick={() => troca(fecha)}>{#if indo}<span class="girando"></span>{/if}Trocar a hora</button>{/if}
      </div>
    {/if}
    {#if !f && erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {/snippet}
</Pop>

<style>
  .ops {
    display: grid;
    gap: 8px;
  }
  .ops button {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 58px;
    padding: 8px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    text-align: left;
    transition: border-color 180ms, background-color 180ms;
  }
  .ops button:hover {
    border-color: var(--linha-forte);
  }
  .ops button[aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  strong {
    flex: none;
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .lugar {
    color: var(--tinta);
    font-weight: 550;
  }
  ul {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--bandeja);
    font-size: 13.5px;
  }
</style>
