<script lang="ts">
  import { onMount } from 'svelte';
  import { naAba } from '../nucleo/caixa';
  import { leReais } from '../nucleo/dinheiro';
  import { recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { comeco } from './chegada.svelte';
  import { PRECO } from './espera';
  import { primeiroDia } from './montado';
  import { completa, dita, PERGUNTAS, type Respostas as AsTres } from './respostas';
  import Respostas from './Respostas.svelte';

  /** O minuto em que o pagamento se confirma já adianta o primeiro dia: as respostas que faltam e o preço da consulta. */
  let tres = $state<AsTres>({ com: null, recebe: null, vem: null });
  let veio = $state(false);
  let erro = $state('');
  let preco = $state(naAba.le(PRECO) ?? '');
  const so = $derived(sessao.jeito === 'sozinho' || comeco.v?.com === 'sozinho');
  const ruim = $derived(Boolean(preco.trim()) && leReais(preco) === null);
  onMount(() => void comeco.olha(sessao.clinica!.id).then(() => {
    if (comeco.v) tres = { com: comeco.v.com, recebe: comeco.v.recebe, vem: comeco.v.vem };
    veio = true;
  }));
  async function responde(): Promise<void> {
    erro = '';
    try {
      await comeco.responde(tres);
    } catch (e) {
      erro = recado(e);
    }
  }
  function guarda(): void {
    if (preco.trim() && !ruim) naAba.poe(PRECO, preco.trim());
    else naAba.tira(PRECO);
  }
</script>

{#if veio && comeco.v}
  <section class="sobe" aria-label="Enquanto isso">
    {#if comeco.v.respondido && completa(tres)}
      <h2>O seu primeiro dia já está montado</h2>
      <p class="apoio">Aqui {PERGUNTAS.map((p) => dita(p.q, tres)).join(', ').replace(/, ([^,]*)$/, ' e $1')}.</p>
      <ol>{#each primeiroDia(tres) as d, i (d)}<li class="sobe" style:--i={i}>{d}{#if d === 'Quanto custa'}<label class="preco"><span>A consulta, em reais</span><input class="entrada" inputmode="decimal" autocomplete="off" placeholder="0,00" aria-invalid={ruim} bind:value={preco} oninput={guarda} /></label>{/if}</li>{/each}</ol>
      <p class="apoio">{preco.trim() && !ruim ? 'Anotado: quando a clínica abrir, o preço já está no lugar.' : 'Se quiser, adiante o preço: ele já entra escrito.'}</p>
    {:else}
      <h2>Enquanto isso, três toques</h2>
      <p class="apoio">O primeiro dia se monta com eles.</p>
      <Respostas r={tres} jeito={so ? 'sozinho' : 'equipe'} h="h3" onmuda={(r) => (tres = r)} onpronto={responde} />
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  </section>
{/if}

<style>
  section {
    display: grid;
    gap: 10px;
    max-width: 560px;
    margin-bottom: 28px;
    padding: 20px 22px;
    border: 1px solid var(--linha);
    border-radius: 20px;
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  h2 {
    font-size: 18px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  ol {
    display: grid;
    margin: 4px 0;
  }
  li {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 14px;
    min-height: 40px;
    padding: 6px 0 6px 26px;
    font-weight: 500;
  }
  li::before {
    content: '';
    position: absolute;
    top: 15px;
    left: 3px;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--cor);
  }
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 29px;
    bottom: -11px;
    left: 7px;
    width: 2px;
    background: var(--linha);
  }
  .preco {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
  }
  .preco input {
    width: 104px;
  }
  .preco input[aria-invalid='true'] {
    border-color: var(--critico);
  }
</style>
