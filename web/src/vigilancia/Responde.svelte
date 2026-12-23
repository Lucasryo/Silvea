<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion';
  import { recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, partes } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { cria, type Ocorrencia, type Resposta, type Roteiro, type Sinal } from './dados';

  /** Uma pergunta embaixo da outra, três botões grandes em cada. Respondeu, a próxima sobe para o dedo. */
  interface Props { r: Roteiro; pronta: Resposta | null; de: Origem; onmudou: () => void; onfecha: () => void }
  const { r, pronta, de, onmudou, onfecha }: Props = $props();
  // svelte-ignore state_referenced_locally
  let feita = $state.raw(pronta);
  let s = $state<Record<string, Sinal>>({});
  let notas = $state<Record<string, string>>({});
  let indo = $state('');
  let erro = $state('');
  let lista = $state<HTMLElement>();
  const id = uuid7();
  const SINAIS: { v: Sinal; t: string }[] = [{ v: 'sim', t: 'Sim' }, { v: 'nao', t: 'Não' }, { v: 'nao_se_aplica', t: 'Não se aplica' }];
  const n = $derived(Object.keys(s).length);
  const naoS = $derived(feita?.itens.filter((i) => i.resposta === 'nao') ?? []);
  function marca(i: number, item: string, v: Sinal): void {
    const nova = !(item in s);
    s[item] = v;
    if (nova && v !== 'nao') lista?.children[i + 1]?.scrollIntoView({ block: 'center', behavior: prefersReducedMotion.current ? 'auto' : 'smooth' });
  }
  async function guarda(): Promise<void> {
    indo = 'guarda';
    erro = '';
    try {
      feita = await cria<Resposta>(`/listas/${r.id}/respostas`, { id, respostas: s, notas: Object.fromEntries(Object.entries(notas).filter(([k, t]) => t.trim() && s[k] === 'nao')) });
      onmudou();
      avisos.mostra(feita.nao ? 'Roteiro guardado. Falta dar dono ao que está fora de ordem.' : 'Roteiro guardado, tudo em ordem.');
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = '';
    }
  }
  async function vira(item: string): Promise<void> {
    if (!feita) return;
    indo = item;
    erro = '';
    try {
      const o = await cria<Ocorrencia>('/ocorrencias', { resposta_id: feita.id, item });
      feita = { ...feita, itens: feita.itens.map((i) => (i.id === item ? { ...i, ocorrencia_id: o.id } : i)) };
      onmudou();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = '';
    }
  }
</script>

<Pop titulo={r.nome} sub={feita ? `${alta(diaFalado(partes(feita.quando, sessao.fuso).dia, sessao.hoje))}, por ${feita.por.nome}` : (r.norma?.nome ?? '')} tipo="gaveta" largura={520} {de} {onfecha}>
  {#if feita}
    <p class="conta"><b>{feita.sim} de {feita.sim + feita.nao}</b> em ordem{feita.por_cento !== null ? `, ${feita.por_cento}%` : ''}{feita.itens.length - feita.sim - feita.nao ? `. ${feita.itens.length - feita.sim - feita.nao} não se aplicam e ficam fora da conta` : ''}.</p>
    {#if naoS.length}
      <h3>Fora de ordem</h3>
      <ul class="fora">{#each naoS as i (i.id)}<li><div class="cresce"><p>{i.texto}</p>{#if i.nota}<p class="apoio">{i.nota}</p>{/if}{#if i.onde}<p class="miudo">{r.norma?.nome}, {i.onde.toLowerCase()}</p>{/if}</div>{#if i.ocorrencia_id}<span class="etiqueta feito">Ocorrência aberta</span>{:else}<button class="bt" disabled={Boolean(indo)} onclick={() => vira(i.id)}>Virar ocorrência</button>{/if}</li>{/each}</ul>
    {/if}
    <details><summary>Ver todas as respostas</summary><ul class="todas">{#each feita.itens as i (i.id)}<li><span class="cresce">{i.texto}</span><b>{SINAIS.find((x) => x.v === i.resposta)!.t}</b></li>{/each}</ul></details>
  {:else}
    <div class="barra" role="progressbar" aria-label="Respondidas" aria-valuemin="0" aria-valuemax={r.itens.length} aria-valuenow={n}><i style:width="{(n / r.itens.length) * 100}%"></i></div>
    <ol bind:this={lista}>
      {#each r.itens as i, k (i.id)}
        <li>
          <p id="q-{i.id}">{i.texto}</p>{#if i.onde}<p class="miudo">{i.onde}</p>{/if}
          <div class="sinais" role="group" aria-labelledby="q-{i.id}">{#each SINAIS as x (x.v)}<button aria-pressed={s[i.id] === x.v} onclick={() => marca(k, i.id, x.v)}>{x.t}</button>{/each}</div>
          {#if s[i.id] === 'nao'}<input class="entrada surge" maxlength="300" aria-label="O que falta" placeholder="O que falta, se quiser" bind:value={notas[i.id]} />{/if}
        </li>
      {/each}
    </ol>
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#snippet pe(fecha)}
    {#if feita}<button class="bt" onclick={fecha}>Fechar</button>
    {:else}<span class="apoio cresce" aria-live="polite">{n === r.itens.length ? 'Tudo respondido' : `${n} de ${r.itens.length}`}</span><button class="bt tinta" disabled={n < r.itens.length || Boolean(indo)} onclick={guarda}>Guardar</button>{/if}
  {/snippet}
</Pop>

<style>
  .barra {
    position: sticky;
    top: -16px;
    z-index: 1;
    height: 4px;
    margin: -16px -18px 6px;
    background: var(--linha);
  }
  .barra i {
    display: block;
    height: 100%;
    background: var(--cor);
    transition: width 320ms var(--curva);
  }
  ol li {
    display: grid;
    gap: 6px;
    padding: 14px 0;
    border-bottom: 1px solid var(--linha);
  }
  ol li > p:first-child {
    font-size: 15px;
    font-weight: 550;
  }
  .sinais {
    display: grid;
    grid-template-columns: 1fr 1fr 1.3fr;
    gap: 6px;
    margin-top: 2px;
  }
  .sinais button {
    min-height: 48px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-weight: 550;
    text-align: center;
    touch-action: manipulation;
  }
  .sinais [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  .conta {
    margin-bottom: 14px;
    font-size: 15px;
  }
  .fora li,
  .todas li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 0;
    border-bottom: 1px solid var(--linha);
  }
  .fora .bt {
    flex: none;
  }
  details {
    margin-top: 16px;
  }
  summary {
    min-height: var(--alvo);
    padding: 7px 0;
    font-weight: 550;
    cursor: pointer;
  }
  .todas b {
    font-weight: 600;
    white-space: nowrap;
  }
</style>
