<script lang="ts">
  import { dita, falta, opcoes, PERGUNTAS, sabida, type Qual, type Respostas } from './respostas';

  /**
   * As três respostas em três toques: a frase se escreve com elas, e cada parte já dita volta a ser pergunta quando se
   * toca nela. Serve antes de haver clínica, então não depende de sessão.
   */
  interface Props { r: Respostas; /** O plano é de uma pessoa: com quem trabalha já se sabe. */ umaSo?: boolean; onmuda: (r: Respostas) => void; /** As três estão respondidas. */ onpronto?: () => void; h?: 'h2' | 'h3' }
  const { r, umaSo = false, onmuda, onpronto, h = 'h2' }: Props = $props();
  const v = $derived(sabida(r, umaSo));
  let volta = $state<Qual | null>(null);
  const agora = $derived(volta ?? falta(v));
  const p = $derived(PERGUNTAS.find((x) => x.q === agora));
  /** A parte que só tem uma resposta possível não abre. */
  const fixa = (q: Qual): boolean => q === 'com' && umaSo;
  function escolhe(valor: string): void {
    const novo = { ...v, [agora!]: valor } as Respostas;
    volta = null;
    onmuda(novo);
    if (!falta(novo)) onpronto?.();
  }
</script>

<div class="respostas">
  <p class="frase" aria-live="polite">Aqui
    {#each PERGUNTAS as x, i (x.q)}{const t = $derived(dita(x.q, v))}{#if t && fixa(x.q)}<b class="dita">{t}</b>{:else if t}<button type="button" class={['dita toca', { aqui: agora === x.q }]} title="Trocar" onclick={() => (volta = x.q)}>{t}</button>{:else}<span class={['falta', { aqui: agora === x.q }]}>{x.vazio}</span>{/if}{i === 0 ? ', ' : i === 1 ? ' e ' : '.'}{/each}
  </p>
  {#if p}
    {#key p.q}
      <div class="pergunta" role="group" aria-labelledby="qual">
        <svelte:element this={h} id="qual" class="qual surge">{p.t}</svelte:element>
        {#each opcoes(p, umaSo) as o, i (o.v)}
          <button type="button" class="opcao sobe" style:--i={i} aria-pressed={v[p.q] === o.v} data-foco={i === 0 || undefined} onclick={() => escolhe(o.v)}><b>{o.t}</b><small>{o.sub}</small></button>
        {/each}
      </div>
    {/key}
  {/if}
</div>

<style>
  .respostas {
    display: grid;
    gap: 22px;
  }
  .frase {
    font-size: clamp(19px, 2vw, 23px);
    font-weight: 500;
    letter-spacing: -0.02em;
    line-height: 1.6;
    text-wrap: pretty;
  }
  .dita {
    font: inherit;
    font-weight: 600;
    letter-spacing: inherit;
    text-align: left;
  }
  .toca {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 5px;
    cursor: pointer;
  }
  .toca:hover {
    text-decoration-thickness: 3px;
  }
  .falta {
    display: inline-block;
    padding: 1px 10px 2px;
    line-height: 1.3;
    border-radius: 9px;
    border: 1.5px dashed var(--linha-forte);
    color: var(--tinta-3);
    font-size: 0.82em;
  }
  .falta.aqui,
  .toca.aqui {
    border-radius: 9px;
    background: var(--suave);
  }
  .falta.aqui {
    border: 1.5px solid var(--cor);
    color: var(--tinta);
  }
  .toca.aqui {
    padding: 0 6px;
  }
  .pergunta {
    display: grid;
    gap: 9px;
  }
  .qual {
    margin-bottom: 3px;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .opcao {
    display: grid;
    gap: 2px;
    min-height: 62px;
    padding: 12px 16px;
    border: 1px solid var(--linha-forte);
    border-radius: 14px;
    background: var(--papel);
    text-align: left;
    align-content: center;
    transition: translate 220ms var(--curva), box-shadow 220ms var(--curva), border-color 180ms;
  }
  /* No dedo, o realce ficaria preso na pergunta seguinte, parecendo resposta. */
  @media (hover: hover) {
    .opcao:hover {
      translate: 0 -2px;
      border-color: var(--cor);
      box-shadow: var(--sombra);
    }
  }
  .opcao[aria-pressed='true'] {
    border-color: var(--cor);
    box-shadow: 0 0 0 2px var(--cor);
  }
  .opcao b {
    font-size: 15px;
    font-weight: 600;
  }
  .opcao small {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.4;
  }
  @media (prefers-reduced-motion: reduce) {
    .opcao {
      transition: none;
    }
  }
</style>
