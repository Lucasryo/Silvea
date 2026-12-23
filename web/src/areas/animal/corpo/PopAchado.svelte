<script lang="ts">
  import type { Origem } from '../../../pecas/lugar';
  import Pop from '../../../pecas/Pop.svelte';
  import { centimetros, ehDor, escreveTipo, fraseDoAchado, leTipo, QUANTO, TIPOS, type Achado } from './dados';

  /** O achado num ponto do animal: o que é, quanto é, desde quando. */
  interface Props { m: Achado; nova: boolean; par: boolean; de: Origem; leitura: boolean; onmuda: (m: Achado) => void; onfecha: () => void; onguarda: (m: Achado) => void; ontira: (m: Achado) => void }
  const { m, nova, par, de, leitura, onmuda, onfecha, onguarda, ontira }: Props = $props();
  const DESDE = ['hoje', 'há 1 semana', 'há 1 mês', 'há mais de 3 meses'];
  const lido = $derived(leTipo(m.tipo));
  const tipo = $derived(TIPOS.find((t) => t.k === lido.k));
  // svelte-ignore state_referenced_locally
  let cm = $state(lido.k === 'nodulo' ? lido.mais : '');
  const torto = $derived(cm.trim() !== '' && centimetros(cm) === null);
  let tentou = $state(false);
  const nome = $derived(fraseDoAchado({ ...m, tipo: null, desde: null, nota: null }));
  function escolhe(k: string): void {
    const nada = lido.k === k;
    onmuda({ ...m, tipo: nada ? null : escreveTipo(k, k === 'nodulo' ? (centimetros(cm) ?? '') : ''), forca: k === 'dor' && !nada ? (m.forca ?? 4) : null });
  }
  function mede(t: string): void {
    cm = t;
    onmuda({ ...m, tipo: escreveTipo('nodulo', centimetros(t) ?? '') });
  }
</script>

{#snippet fichas(rotulo: string, l: string[], qual: string | null, muda: (v: string) => void)}
  <div class="fichas" role="group" aria-label={rotulo}>
    {#each l as t (t)}<button type="button" class={{ sim: qual === t }} aria-pressed={qual === t} disabled={leitura} onclick={() => muda(t)}>{t}</button>{/each}
  </div>
{/snippet}

<Pop titulo={nome} sub={leitura ? '' : 'O que você achou aqui?'} {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (leitura) return fecha(); tentou = true; if (!m.tipo || torto) return; onguarda(m); fecha(); }}>
      {#if par}{@render fichas('Lado', ['direito', 'esquerdo'], m.lado, (v) => onmuda({ ...m, lado: m.lado === v ? null : v }))}{/if}
      <div class="fichas tipos" role="group" aria-label="Achado">
        {#each TIPOS as t (t.k)}<button type="button" class={{ sim: lido.k === t.k }} aria-pressed={lido.k === t.k} disabled={leitura} onclick={() => escolhe(t.k)}>{t.nome}</button>{/each}
      </div>
      {#if tipo?.mais === 'dor' && ehDor(m)}
        <label class="regua"><span>Dor, de 0 a 10</span><output>{m.forca ?? 0}</output><input type="range" min="0" max="10" step="1" disabled={leitura} value={m.forca ?? 0} oninput={(e) => onmuda({ ...m, forca: Number(e.currentTarget.value) })} style:--v="{(m.forca ?? 0) * 10}%" /></label>
      {:else if tipo?.mais === 'tamanho'}
        <label class="campo"><span>Tamanho, em centímetros</span><input class="entrada" inputmode="decimal" placeholder="2,5" maxlength="5" readonly={leitura} value={cm} aria-invalid={torto} oninput={(e) => mede(e.currentTarget.value)} /></label>
        {#if torto}<p class="erro">Escreva um número de 0,1 a 60. Exemplo: 2,5.</p>{/if}
      {:else if tipo?.mais === 'quanto'}
        {@render fichas('Quanto', QUANTO, lido.mais || null, (v) => onmuda({ ...m, tipo: escreveTipo(lido.k, lido.mais === v ? '' : v) }))}
      {/if}
      {@render fichas('Desde quando', DESDE, m.desde, (v) => onmuda({ ...m, desde: m.desde === v ? null : v }))}
      {#if !leitura || m.nota}<input class="entrada" aria-label="Observação" placeholder="Observação, se tiver" maxlength="200" readonly={leitura} value={m.nota ?? ''} oninput={(e) => onmuda({ ...m, nota: e.currentTarget.value.trim() || null })} />{/if}
      {#if tentou && !m.tipo}<p class="erro" role="alert">Escolha o que você achou.</p>{/if}
      <div class="linha">
        {#if !leitura && !nova}<button type="button" class="bt critico" onclick={() => { ontira(m); fecha(); }}>Tirar</button>{/if}
        <button class="bt tinta cresce">{leitura ? 'Fechar' : nova ? 'Marcar' : 'Pronto'}</button>
      </div>
    </form>
  {/snippet}
</Pop>

<style>
  .fichas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tipos {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .fichas button {
    min-height: var(--alvo);
    padding: 0 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 550;
    text-align: center;
  }
  .fichas button::first-letter {
    text-transform: uppercase;
  }
  .fichas .sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  .regua {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: baseline;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .regua output {
    font-size: 24px;
    font-weight: 600;
    color: var(--tinta);
    font-variant-numeric: tabular-nums;
  }
  .regua input {
    grid-column: 1 / -1;
    width: 100%;
    height: var(--alvo);
    margin: 0;
    accent-color: var(--cor);
  }
</style>
