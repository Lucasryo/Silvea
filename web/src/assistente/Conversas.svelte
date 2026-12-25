<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes, somaDias } from '../nucleo/tempo';
  import { semAcento } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import { conversa, type NaLista } from './conversa.svelte';

  /** As conversas desta pessoa, por dia. Ninguém mais lê, e elas somem sozinhas. */
  const { onnova, onabriu }: { onnova: () => void; onabriu: () => void } = $props();
  let acha = $state('');
  if (!conversa.lista) void conversa.busca();
  const grupo = (x: NaLista): string => {
    const d = partes(x.mexido_em, sessao.fuso).dia;
    return d >= somaDias(sessao.hoje, -1) ? alta(diaFalado(d, sessao.hoje)) : d > somaDias(sessao.hoje, -7) ? 'Nesta semana' : 'Antes';
  };
  const grupos = $derived([...Map.groupBy((conversa.lista ?? []).filter((x) => semAcento(x.titulo).includes(semAcento(acha.trim()))), grupo)]);
  function abre(x: NaLista): void {
    rota.vai(`/assistente/${x.id}`);
    onabriu();
  }
</script>

<div class="cabeca"><div class="cresce"><Acha nome="Achar uma conversa" dica="Achar uma conversa" bind:valor={acha} /></div><button class="bt" onclick={onnova}>Nova</button></div>
{#if !conversa.lista}<Osso n={5} alto={34} />
{:else if !conversa.lista.length}<p class="miudo">As suas conversas ficam aqui. Só você lê, e elas somem depois de 90 dias paradas.</p>
{:else}
  {#if !grupos.length}<p class="apoio">Nenhuma com esse nome.</p>{/if}
  {#each grupos as [g, l] (g)}
    <h3>{g}</h3>
    <ul>
      {#each l as x (x.id)}
        <li class={{ aqui: x.id === conversa.id }}><button class="cresce corta" title={x.titulo} aria-current={x.id === conversa.id ? 'true' : undefined} onclick={() => abre(x)}>{x.titulo}</button><button class="tira" aria-label="Apagar a conversa {x.titulo}" onclick={() => conversa.apaga(x)}><Icone nome="x" /></button></li>
      {/each}
    </ul>
  {/each}
  {#if conversa.cursor}<button class="bt solto" onclick={() => conversa.busca(true)}>Ver mais antigas</button>{/if}
{/if}

<label class="antes"><input type="checkbox" checked={conversa.antes} onchange={(e) => conversa.prefere(e.currentTarget.checked)} /><span><b>Conferir tudo antes</b><span class="miudo">{conversa.antes ? 'Nada acontece sem o seu toque.' : 'Hoje, marcar, mudar de horário e lembrete são feitos na hora quando está tudo claro. Tudo tem volta.'}</span></span></label>

<style>
  .cabeca {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .cabeca .cresce {
    min-width: 0;
  }
  .antes {
    display: flex;
    gap: 10px;
    margin-top: 18px;
    padding: 14px 8px 4px;
    border-top: 1px solid var(--linha);
    cursor: pointer;
  }
  .antes input {
    flex: none;
    width: 16px;
    height: 16px;
    margin-top: 2px;
    accent-color: var(--cor);
  }
  .antes b,
  .antes .miudo {
    display: block;
  }
  h3 {
    margin: 16px 8px 4px;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: var(--r-p);
  }
  li:hover,
  li.aqui {
    background: var(--bandeja);
  }
  li .cresce {
    min-height: var(--alvo);
    padding: 0 8px;
    text-align: left;
    white-space: nowrap;
  }
  .aqui .cresce {
    font-weight: 600;
  }
  .tira {
    display: grid;
    flex: none;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    color: var(--tinta-2);
    opacity: 0;
  }
  li:hover .tira,
  .tira:focus-visible {
    opacity: 1;
  }
  @media (hover: none) {
    .tira {
      opacity: 1;
    }
  }
</style>
