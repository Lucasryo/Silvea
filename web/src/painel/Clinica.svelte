<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { NaClinica } from '../gestao/tipos';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** Quem está na clínica agora. O nível de cada um é o tempo: na sala, contra o combinado; na recepção, contra a hora marcada. */
  const { v, veio, onabre }: { v: NaClinica[]; veio: number; onabre: (c: Compromisso, de: Origem) => void } = $props();
  // Entre uma busca e outra o relógio anda aqui.
  const ha = (x: NaClinica): number => (x.ha_min ?? 0) + Math.max(0, Math.floor((sessao.agora - veio) / 60_000));
  const salas = $derived(v.filter((x) => x.situacao === 'atendimento'));
  const espera = $derived(v.filter((x) => x.situacao === 'chegou').sort((a, b) => ha(b) - ha(a)));
  const nivel = (x: NaClinica): number => Math.min(1, ha(x) / (x.situacao === 'atendimento' ? x.dura_min : 30));
  const passou = (x: NaClinica): boolean => (x.situacao === 'atendimento' ? ha(x) > x.dura_min : sessao.agora > Date.parse(x.inicio) + 15 * 60_000);
</script>

{#snippet gente(x: NaClinica, i: number)}
  {const c = $derived(agenda.comps.get(x.compromisso_id))}
  <li class="sobe" style:--i={i}>
    <span class={['copo', { passou: passou(x), sala: x.situacao === 'atendimento' }]} style:--nivel={nivel(x)}><Rosto nome={x.nome} t={42} /></span>
    <span class="cresce"><b><Pessoa id={x.paciente_id} nome={x.nome} /></b>
      <small>{x.situacao === 'atendimento' ? `${x.profissional}, ${x.sala ?? 'sem sala'}` : `${horaDe(x.inicio, sessao.fuso)} com ${x.profissional}`}</small></span>
    <button class={['tempo', { passou: passou(x) }]} disabled={!c} aria-label="{x.nome}: {x.situacao === 'atendimento' ? 'na sala' : 'espera'} há {duracao(ha(x))}. Abrir o horário" onclick={(e) => c && onabre(c, origemDe(e))}><strong>{duracao(ha(x))}</strong><small>{x.situacao === 'atendimento' ? `de ${duracao(x.dura_min)}` : 'de espera'}</small></button>
  </li>
{/snippet}

<section class="cartao sobe" style:--i={1} aria-labelledby="t-cli">
  <h2 id="t-cli">Na clínica agora</h2>
  {#if espera.length}<h3>{plural(espera.length, 'pessoa espera', 'pessoas esperam')}</h3><ul>{#each espera as x, i (x.compromisso_id)}{@render gente(x, i)}{/each}</ul>{/if}
  {#if salas.length}<h3>{salas.length === 1 ? 'Em atendimento' : `${salas.length} em atendimento`}</h3><ul>{#each salas as x, i (x.compromisso_id)}{@render gente(x, espera.length + i)}{/each}</ul>{/if}
  {#if !v.length}<p class="apoio">Ninguém por aqui neste momento.</p>{/if}
</section>

<style>
  section {
    padding: 18px 12px 14px 20px;
  }
  h3 {
    margin: 12px 0 2px;
    font-size: 13.5px;
    font-weight: 500;
    color: var(--tinta-2);
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
  }
  li > span {
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
  .copo {
    display: grid;
    place-items: center;
    width: 50px;
    height: 50px;
    flex: none;
    border-radius: 50%;
    background: conic-gradient(var(--feito) calc(var(--nivel) * 1turn), var(--linha) 0);
  }
  .copo.sala {
    background: conic-gradient(var(--cor) calc(var(--nivel) * 1turn), var(--linha) 0);
  }
  .copo.passou {
    background: var(--atencao);
  }
  .copo :global(.rosto) {
    outline: 2.5px solid #fff;
  }
  .tempo {
    display: grid;
    justify-items: end;
    min-width: 72px;
    min-height: 48px;
    align-content: center;
    padding: 0 10px;
    border-radius: 12px;
  }
  .tempo:hover:not(:disabled) {
    background: var(--nevoa);
  }
  strong {
    font-weight: 600;
    white-space: nowrap;
  }
  .tempo.passou strong {
    color: var(--atencao);
  }
</style>
