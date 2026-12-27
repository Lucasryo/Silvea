<script lang="ts">
  import { tick } from 'svelte';
  import { ehErro, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Contas } from './estado.svelte';
  import NoTempo from './NoTempo.svelte';
  import Numeros from './Numeros.svelte';
  import Regua from './Regua.svelte';
  import { oQueFalta, paraGuardar, quer } from './regra';
  import type { Calculo } from './tipos';

  /** Uma conta inteira: o número, a faixa de quem publicou, com o que foi feita, e a frase que entra no texto. */
  interface Props { c: Calculo; contas: Contas; atendimento: string | null; leitura: boolean; ontexto?: ((frase: string) => unknown) | undefined; onpronto: () => void; onguardou?: (() => void) | undefined }
  const { c, contas, atendimento, leitura, ontexto, onpronto, onguardou }: Props = $props();
  const l = $derived([...c.usou, ...c.falta]);
  const guardar = $derived(paraGuardar([c]));
  const podeGuardar = $derived(!leitura && guardar.size > 0 && sessao.tem('modelos_especialidade') && sessao.pode('EditarProntuario'));
  const gestante = $derived(c.id === 'gestacao' && c.usou.some((x) => x.de === 'ficha') && !leitura && sessao.tem('modelos_especialidade'));
  let indo = $state(false);
  let terminou = $state('');
  let pergunta = $state(false);
  let dia = $state<HTMLInputElement>();

  function poe(): void {
    if (!c.frase || !ontexto) return;
    const volta = ontexto(c.frase);
    onpronto();
    avisos.mostra('Entrou no texto da consulta', typeof volta === 'function' ? (volta as () => void) : undefined);
  }
  async function guarda(f: Map<string, Record<string, number | string>>, conferido = false): Promise<void> {
    indo = true;
    try {
      await contas.guarda(f, atendimento, conferido);
      pergunta = false;
      onguardou?.();
    } catch (e) {
      if (ehErro(e, 'confira_medida')) avisos.ruim(recado(e), () => void guarda(f, true), 'Está certo, guardar');
      else avisos.ruim(recado(e));
    }
    indo = false;
  }
</script>

<div class="conta">
  <div class="topo" aria-live="polite">
    {#if c.resultado}<p class={['valor', { longo: c.resultado.texto.length > 9 }]}><b>{c.resultado.texto}</b>{#if c.resultado.unidade} <span>{c.resultado.unidade}</span>{/if}</p>
    {:else}<p class="sem">{c.nao_vale ?? `${oQueFalta(c)}.`}</p>{/if}
    <p class="miudo">{c.metodo}</p>
  </div>
  {#if c.regua && c.resultado}<Regua r={c.regua} valor={c.resultado.valor} />{/if}
  {#if c.mais.length}<dl>{#each c.mais as m (m.nome)}<div><dt>{m.nome}</dt><dd>{m.texto}</dd></div>{/each}</dl>{/if}
  {#each c.avisos as a (a)}<p class="aviso" role="alert">{a}</p>{/each}
  {#if l.length}<section aria-label="Com o que a conta foi feita"><h3>{quer(c).length ? 'Complete e a conta sai' : 'Feita com'}</h3><Numeros {l} {contas} foco={quer(c).length > 0} /></section>{/if}
  {#if podeGuardar}<p class="guarda"><span>Estes números ainda não estão na ficha.</span><button type="button" class="bt" disabled={indo} onclick={() => guarda(guardar)}>Guardar na ficha</button></p>{/if}
  {#if gestante}
    {#if pergunta}<form class="guarda" onsubmit={(e) => { e.preventDefault(); if (terminou) void guarda(new Map([['gestacao', { terminou }]])); }}><label>Terminou em <input class="entrada" type="date" max={sessao.hoje} required bind:this={dia} bind:value={terminou} /></label><button class="bt" disabled={indo || !terminou}>Guardar</button><button type="button" class="bt solto" onclick={() => (pergunta = false)}>Deixar</button></form>
    {:else}<button type="button" class="bt link" onclick={() => { pergunta = true; void tick().then(() => dia?.focus()); }}>A gestação terminou</button>{/if}
  {/if}
  {#if c.no_tempo.length > 1 && c.regua && c.resultado}<NoTempo pontos={c.no_tempo} regua={c.regua} unidade={c.resultado.unidade} nome={c.nome} />{/if}
  <section class="fonte" aria-label="De onde vem">
    <p>{c.ressalva}</p>
    <p class="miudo">{c.formula}.</p>
    <p class="miudo"><a href={c.fonte.url} target="_blank" rel="noreferrer">{c.fonte.texto}</a></p>
  </section>
  {#if c.frase && ontexto && !leitura}
    <div class="poe"><p>{c.frase}</p><button type="button" class="bt tinta" data-foco onclick={poe}>Pôr no texto</button></div>
  {/if}
</div>

<style>
  .conta {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  .valor {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 7px;
  }
  .valor b {
    font-size: 40px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.05;
  }
  .valor.longo b {
    font-size: 26px;
  }
  .valor span {
    color: var(--tinta-2);
    font-size: 15px;
  }
  .sem {
    font-size: 17px;
    font-weight: 600;
    line-height: 1.35;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 13px;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  dl > div:last-child {
    border-bottom: 1px solid var(--linha);
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    font-weight: 550;
    text-align: right;
  }
  .aviso {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-size: 13px;
  }
  .guarda {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .guarda > span {
    flex: 1 1 180px;
  }
  .guarda label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .guarda .entrada {
    width: auto;
  }
  .bt.link {
    justify-self: start;
    margin-left: -10px;
  }
  .fonte {
    display: grid;
    gap: 4px;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .fonte p {
    overflow-wrap: anywhere;
  }
  a {
    text-decoration: underline;
    text-decoration-color: var(--linha-forte);
    text-underline-offset: 3px;
  }
  .poe {
    position: sticky;
    bottom: -18px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 14px;
    margin: 0 -18px -18px;
    padding: 12px 18px;
    border-top: 1px solid var(--linha);
    background: var(--papel);
  }
  .poe p {
    flex: 1 1 200px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    .poe .bt {
      flex: 1 1 100%;
    }
  }
</style>
