<script lang="ts">
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Completa from './Completa.svelte';
  import EditaCampo from './EditaCampo.svelte';
  import { brancos, camposDe, deQuem, doCadastro, juntos, lugarDe, semCadastro, type Guias } from './guia';

  /** A guia no papel, uma ou o maço. O que sai em branco é dito antes, e numa guia só se preenche ali. */
  interface Props { /** O mesmo pedido de `GET /guias`, sem a interrogação. */ pedido: string; de: Origem; onfecha: () => void }
  const { pedido, de, onfecha }: Props = $props();
  let r = $state.raw<Guias | null>(null);
  let erro = $state('');
  let vez = $state(0);
  let edita = $state<string | null>(null);
  async function busca(): Promise<void> {
    try {
      r = await le<Guias>(`/guias?${pedido}`);
      vez++;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(busca);
  const uma = $derived(r?.guias.length === 1 ? r.guias[0]! : null);
  const incompleta = $derived(r?.guias.find((g) => doCadastro(g).length) ?? null);
  const resto = $derived(r ? brancos(semCadastro(r.guias)) : []);
  const falta = $derived(uma ? resto : juntos(resto));
  const cabem = $derived(uma ? 12 : 6);
  const nomes = $derived(uma ? uma.paciente : plural(r?.guias.length ?? 0, 'guia', 'guias'));
</script>

{#snippet antes()}
  {#if r && incompleta}{#key incompleta.id + incompleta.versao}<Completa g={incompleta} quantas={r.guias.length} tabelas={r.tabelas} onpronto={busca} />{/key}{/if}
  {#if r && falta.length}
    <div class="sai" role="status">
      <b>{uma ? (falta.length === 1 ? 'Um campo sai em branco' : `${falta.length} campos saem em branco`) : 'O que sai em branco'}</b>
      <ul>
        {#each falta.slice(0, cabem) as b (b)}
          {const c = $derived(uma ? camposDe(uma).find((x) => x.falta && x.nome === b.nome) : undefined)}
          {const lugar = $derived(lugarDe(b.onde, b.guias[0]!))}
          <li>{#if uma && c && edita === c.n}<EditaCampo {c} g={uma} tabelas={r.tabelas} onpronto={() => void busca()} onsai={() => (edita = null)} />
            {:else}<span class="cresce">{b.nome}{#if !uma}<small>{deQuem(b)}</small>{/if}</span>{#if uma && c?.muda}<button class="bt" onclick={() => (edita = c.n)}>Preencher</button>{:else if lugar}<a class="bt" href={lugar.vai} {@attach liga}>{lugar.t}</a>{/if}{/if}</li>
        {/each}
      </ul>
      {#if falta.length > cabem}<p class="miudo">E mais {falta.length - cabem}.</p>{/if}
    </div>
  {/if}
  <p class="miudo">Este papel serve para conferir, assinar e digitar. Não é a guia eletrônica: o envio você faz no portal da operadora.</p>
{/snippet}

{#if r?.guias.length}
  {#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo={uma ? `Guia de ${uma.convenio}` : `Guias de ${r.guias[0]!.convenio}`} sub={nomes} folhas={[{ nome: 'Guia', caminho: `/guias/papel?${pedido}&v=${vez}` }]} {de} {onfecha} escolha={antes} />{/await}
{:else if erro || r}
  <Pop capa="papel" titulo="Não deu para montar a guia" tipo="centro" largura={400} {de} {onfecha}>
    {#snippet children(fecha)}<div class="pilha"><p class={erro ? 'erro' : 'apoio'} role="alert">{erro || 'Não há guia para imprimir aqui.'}</p><button class="bt todo" data-foco onclick={fecha}>Fechar</button></div>{/snippet}
  </Pop>
{/if}

<style>
  .sai {
    display: grid;
    gap: 4px;
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .sai > b {
    color: var(--atencao);
    font-weight: 600;
  }
  ul {
    display: grid;
    gap: 6px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo);
  }
  li > :global(form) {
    flex: 1;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
