<script lang="ts">
  import { ESCORE, faixa, FONTE_ESCORE } from './dados';
  import type { Esp3d } from './modelo';
  import Regua from './Regua.svelte';

  /** A régua de 1 a 9 e o que se vê e se sente em cada nota. O corpo ao lado muda junto. */
  interface Props { esp: Esp3d; nota: number | null; muda: boolean; desenho: boolean; onvive: (n: number) => void; onpronto: (n: number) => void }
  const { esp, nota, muda, desenho, onvive, onpronto }: Props = $props();
  const n = $derived(nota === null ? null : Math.round(nota));
  const x = $derived(n === null ? null : ESCORE[esp][n - 1]!);
</script>

{#if muda || n !== null}
  <div class="escore">
    <div class="linha larga"><h3>Escore corporal</h3>{#if n !== null}<p class="nota" aria-hidden="true"><b>{n}</b> de 9 <span class={['etiqueta', { atencao: faixa(esp, n) !== 'Ideal', feito: faixa(esp, n) === 'Ideal' }]}>{faixa(esp, n)}</span></p>{/if}</div>
    {#if muda}
      <Regua nome="Escore corporal, de 1 a 9" diz={n === null ? 'sem nota' : `${n} de 9, ${faixa(esp, n).toLowerCase()}`} min={1} max={9} valor={n ?? 5} vazia={n === null} {onvive} {onpronto} />
      <div class="numeros" aria-hidden="true">{#each [1, 2, 3, 4, 5, 6, 7, 8, 9] as i (i)}<span class={{ sim: i === n }}>{i}</span>{/each}</div>
    {/if}
    {#if x}
      <dl><div><dt>Se vê</dt><dd>{x.ve}</dd></div><div><dt>Se sente</dt><dd>{x.sente}</dd></div></dl>
      <p class="miudo">{muda && desenho ? 'Arraste a barriga do animal ou a régua. ' : ''}Escala da <a href={FONTE_ESCORE[esp]} target="_blank" rel="noreferrer">WSAVA</a>.</p>
    {:else}<p class="apoio">Sem nota hoje. {desenho ? 'Arraste a barriga do animal ou a régua até ficar parecido.' : 'Escolha na régua.'}</p>{/if}
  </div>
{/if}

<style>
  .escore {
    display: grid;
    gap: 8px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .nota {
    display: flex;
    align-items: baseline;
    gap: 5px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .nota b {
    font-size: 20px;
    color: var(--tinta);
    font-variant-numeric: tabular-nums;
  }
  .nota .etiqueta {
    margin-left: 5px;
  }
  .numeros {
    display: flex;
    justify-content: space-between;
    margin-top: -6px;
    padding: 0 6px;
    font-size: 12px;
    color: var(--tinta-3);
    font-variant-numeric: tabular-nums;
  }
  .numeros span {
    width: 10px;
    text-align: center;
  }
  .numeros .sim {
    font-weight: 700;
    color: var(--tinta);
  }
  dl {
    display: grid;
    gap: 6px;
    /* A altura fica: a frase muda a cada nota, e o que vem embaixo não pode pular no meio do arrasto. */
    min-height: 104px;
    align-content: start;
    font-size: 13.5px;
    line-height: 1.45;
  }
  dl div {
    display: grid;
    grid-template-columns: 62px minmax(0, 1fr);
  }
  dt {
    color: var(--tinta-3);
  }
  a {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
</style>
