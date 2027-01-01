<script lang="ts">
  import { onMount } from 'svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { donoDe, lugarDe, type Campo, type Guia, type Tabelas } from './guia';

  /** Escrever um campo da guia ali mesmo. Diz até onde vale e onde se conserta de vez. */
  interface Props { c: Campo; g: Guia; tabelas: Tabelas; /** `null` é que mudou em mais de uma: a lista se relê. */ onpronto: (g: Guia | null) => void; onsai: () => void }
  const { c, g, tabelas, onpronto, onsai }: Props = $props();
  const id = $props.id();
  const cbo = $derived(c.tabela === 'cbo');
  const lista = $derived(c.tabela ? (tabelas[c.tabela] ?? []) : []);
  const lugar = $derived(lugarDe(c.onde, g));
  // svelte-ignore state_referenced_locally
  let v = $state(c.valor || (c.sugere ?? ''));
  let erro = $state('');
  let indo = $state(false);
  let campo = $state<HTMLInputElement | HTMLSelectElement>();
  onMount(() => campo?.focus());
  async function guarda(valor: string | null): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      // A ocupação é da pessoa: dita uma vez, vale em todas as guias dela.
      if (cbo) {
        await pede('PUT', `/guias/ocupacao/${g.profissional_id}`, { cbo: valor });
        onpronto(null);
      } else onpronto(await pede<Guia>('PUT', `/guias/${g.id}`, { versao: g.versao, campos: { [c.n]: valor } }));
      onsai();
    } catch (e) {
      const velha = ehErro(e, 'versao_antiga');
      erro = velha ? 'Alguém mexeu nesta guia agora. Confira e tente de novo.' : recado(e);
      if (velha) onpronto(null);
    }
    indo = false;
  }
</script>

<form class="edita surge" onsubmit={(e) => { e.preventDefault(); void guarda(v.trim() || null); }}>
  <label for={id}>{c.nome}</label>
  {#if lista.length && !cbo}
    <select {id} class="entrada" bind:this={campo} bind:value={v}>{#if !c.valor || !c.falta}<option value="">Em branco</option>{/if}{#each lista as [k, t] (k)}<option value={k}>{k}, {t}</option>{/each}</select>
  {:else}
    <input {id} class="entrada" bind:this={campo} maxlength={c.tam} autocomplete="off" inputmode={cbo ? 'numeric' : undefined} list={cbo ? `${id}l` : undefined} bind:value={v} />
    {#if cbo}<datalist id="{id}l">{#each lista as [k, t] (k)}<option value={k}>{t}</option>{/each}</datalist>{/if}
  {/if}
  {#if cbo && v && lista.some(([k]) => k === v)}<p class="miudo">{lista.find(([k]) => k === v)![1]}{v === c.sugere ? ', pela especialidade da ficha. Confira.' : ''}</p>{/if}
  <p class="miudo">{cbo ? `Vale em todas as guias de ${g.profissional}.` : 'Vale só nesta guia.'}{#if lugar}{' '}<a href={lugar.vai} {@attach liga}>{lugar.t}</a> muda em todas.{:else if c.onde !== 'guia' && !cbo}{' '}Para valer em todas, muda {donoDe(c.onde)}.{/if}</p>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <div class="linha"><button class="bt tinta" disabled={indo || v.trim() === c.valor}>Guardar</button>{#if c.mudou}<button type="button" class="bt" disabled={indo} onclick={() => guarda(null)}>Voltar ao da ficha</button>{/if}<button type="button" class="bt solto" onclick={onsai}>Cancelar</button></div>
</form>

<style>
  .edita {
    display: grid;
    grid-column: 1 / -1;
    gap: 6px;
    padding: 12px 14px;
    border: 1px solid var(--cor);
    border-radius: var(--r);
    background: var(--papel);
  }
  label {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .entrada {
    max-width: 420px;
  }
  a {
    color: var(--tinta);
    font-weight: 550;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .linha {
    flex-wrap: wrap;
    margin-top: 4px;
  }
</style>
