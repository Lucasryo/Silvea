<script lang="ts">
  import { onMount } from 'svelte';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { lista } from '../nucleo/texto';
  import Osso from '../pecas/novas/Osso.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { casa, ordemDe } from './areas.svelte';
  import { FAZ, VE } from './dados';
  import type { AreaId } from './tipos';

  /** A pessoa toca na área e vê, antes de confirmar, o que muda na tela. A primeira manda na palavra. */
  const { acao = 'Usar assim', onpronto }: { acao?: string; onpronto: () => void } = $props();
  let sel = $state<AreaId[]>([]);
  let erro = $state('');
  let indo = $state(false);
  const v = $derived(casa.v);
  const antes = $derived(v ? ordemDe(v) : []);
  onMount(() => void casa.busca(true).then((r) => { sel = ordemDe(r); }, (e: unknown) => (erro = recado(e))));
  const mudou = $derived(sel.join() !== antes.join());
  const bicho = $derived(sel[0] === 'veterinaria');
  const vista = $derived(sel[0] ?? null);
  const jaTem = $derived(new Set(antes.flatMap((s) => v?.itens.find((a) => a.id === s)?.modulos ?? [])));
  const entra = $derived([...new Set(sel.flatMap((s) => v?.itens.find((a) => a.id === s)?.modulos ?? []))].filter((m) => FAZ[m]).map((m) => ({ id: m, t: FAZ[m]!, nova: !jaTem.has(m) })));
  const fichas = $derived(sel.map((s) => VE[s].ficha).filter(Boolean));
  function toca(id: AreaId): void {
    sel = sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id];
  }
  async function guarda(): Promise<void> {
    if (!mudou && antes.length) return onpronto();
    indo = true;
    erro = '';
    try {
      const r = await casa.guarda(sel);
      const nomes = r.fora.map((m) => FAZ[m]?.split(',')[0]?.toLowerCase()).filter((x): x is string => Boolean(x));
      if (nomes.length) avisos.mostra(`O plano de vocês não leva: ${lista(nomes)}.`);
      onpronto();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if !v}{#if erro}<p class="erro" role="alert">{erro}</p>{:else}<Osso n={6} alto={52} />{/if}
{:else}
  <div class="escolha">
    <ul aria-label="Áreas da clínica">
      {#each v.itens as a (a.id)}{const n = $derived(sel.indexOf(a.id))}
        <li class={{ sim: n >= 0 }}>
          <button role="checkbox" aria-checked={n >= 0} onclick={() => toca(a.id)}><span><b>{a.nome}</b><small>{a.texto}</small></span></button>
          {#if n === 0 && sel.length > 1}<em>Principal</em>{:else if n > 0}<button class="bt solto" onclick={() => (sel = [a.id, ...sel.filter((x) => x !== a.id)])}>Pôr primeiro</button>{/if}
        </li>
      {/each}
    </ul>
    <section class="bandeja" aria-label="O que muda na tela" aria-live="polite">
      <header>O que muda na tela</header>
      <div class="miolo">
        {#if vista}
          {#key vista}<div class="quem surge"><Rosto nome={VE[vista].nome} t={38} /><span><b>{VE[vista].nome}</b><small>{VE[vista].sub}</small></span></div>{/key}
          <p>A tela diz <b>{bicho ? 'animal' : 'paciente'}</b>{#if bicho}, e o recado, a conta e o papel vão para o <b>tutor</b>{/if}.</p>
          {#if fichas.length}<p>No atendimento, quando você quiser: {fichas.map((f) => f.toLowerCase()).join('; ')}.</p>{/if}
          {#if entra.length}<ul>{#each entra as m (m.id)}<li class={['sobe', { nova: m.nova }]}>{m.t}{#if m.nova && antes.length}<small>entra agora</small>{/if}</li>{/each}</ul>{/if}
          <p class="miudo">Nada que já existe se apaga. Dá para mudar depois, em Módulos.</p>
        {:else}<p class="apoio">Escolha uma área. Dá para escolher mais de uma: a primeira manda na palavra que a tela usa.</p>{/if}
      </div>
    </section>
  </div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <div class="pe"><button class="bt tinta" disabled={indo || !sel.length} onclick={guarda}>{acao}</button></div>
{/if}

<style>
  .escolha {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }
  .escolha > ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .escolha > ul li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 10px;
    box-shadow: inset 0 0 0 var(--cor);
    transition: background-color 180ms, box-shadow 280ms var(--curva);
  }
  .escolha > ul li + li {
    border-top: 1px solid var(--linha);
  }
  .escolha > ul li:hover {
    background: var(--nevoa);
  }
  .escolha > ul li.sim {
    background: var(--suave);
    box-shadow: inset 3px 0 0 var(--cor);
  }
  li > button:first-child {
    flex: 1;
    min-height: 52px;
    padding: 7px 14px;
    outline-offset: -3px;
  }
  li small,
  li b,
  .quem b,
  .quem small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  em {
    font-size: 12.5px;
    font-style: normal;
    font-weight: 550;
  }
  section {
    position: sticky;
    top: 0;
  }
  .miolo {
    display: grid;
    gap: 12px;
  }
  .quem {
    display: flex;
    align-items: center;
    gap: 11px;
  }
  .miolo ul {
    display: grid;
    border-top: 1px solid var(--linha);
  }
  .miolo li {
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
    font-weight: 550;
  }
  .miolo li small {
    font-weight: 400;
  }
  .pe {
    display: flex;
    justify-content: flex-end;
    margin-top: 16px;
  }
  @media (max-width: 760px) {
    .escolha {
      grid-template-columns: minmax(0, 1fr);
    }
    section {
      position: static;
    }
  }
</style>
