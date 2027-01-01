<script lang="ts">
  import { le } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Dia, Id } from '../nucleo/tipos';
  import { fazGuia } from './guia';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { faltas, sessoes } from './regra';
  import type { Aviso } from './tipos';

  /**
   * O que falta para o convênio pagar, dito a tempo: ao marcar, na chegada e no pé do atendimento. Sem valor nenhum.
   * Clínica que só atende particular nem pergunta ao servidor. Com `linha`, vira uma frase só.
   */
  interface Props { compromisso?: Id | undefined; paciente?: Id | null | undefined; tipo?: Id | undefined; dia?: Dia | undefined; linha?: boolean; vez?: unknown }
  const { compromisso, paciente, tipo, dia, linha = false, vez }: Props = $props();
  let a = $state.raw<Aviso | null>(null);
  $effect(() => {
    void vez;
    const r = compromisso ? `compromisso_id=${compromisso}` : paciente && tipo && dia ? `paciente_id=${paciente}&tipo_id=${tipo}&dia=${dia}` : '';
    if (!r || !sessao.eu?.convenios) return void (a = null);
    const para = new AbortController();
    // Aviso que não chega não atrapalha quem está marcando.
    le<Aviso | null>(`/convenios/aviso?${r}`, { sinal: para.signal }).then((x) => (a = x), () => {});
    return () => para.abort();
  });
  const falta = $derived(a && !a.nao_cobra ? faltas(a, sessao.hoje) : []);
  const resta = $derived(a && !a.nao_cobra ? sessoes(a) : '');
  /** A guia já sai na chegada, com o mesmo número que terá depois da consulta. */
  const guia = $derived(Boolean(compromisso && a?.convenio_id && !a.nao_cobra) && fazGuia());
  let papel = $state.raw<Origem | null>(null);
  const ultima = $derived(a?.autorizacao?.restam === 1 && !a.feita);
</script>

{#if a && linha}
  {#if falta[0]}<span class="frase sobe" role="status" title={falta.join('. ')}><i></i>{a.convenio}: {falta[0].charAt(0).toLowerCase() + falta[0].slice(1)}{falta.length > 1 ? ` e mais ${falta.length - 1}` : ''}</span>{/if}
{:else if a}
  <div class={['aviso sobe', { falta: falta.length }]} role="status">
    <b>{a.convenio}</b>
    {#if a.nao_cobra}<p>Não paga este tipo de atendimento.</p>
    {:else}
      {#each falta as t (t)}<p class="tem">{t}</p>{/each}
      {#if compromisso && a.falta.includes('senha') && sessao.pode('LancarAtendimento')}<a href="/orcamentos/autorizacoes" {@attach liga}>Abrir as autorizações</a>{/if}
      {#if resta}<p class={{ ultima }}>{resta}</p>{/if}
      {#if a.senha && !falta.length}<p>Senha {a.senha}</p>{/if}
      {#if a.papel}<p>Vai junto: {a.papel.toLowerCase()}</p>{/if}
      {#if !falta.length && !resta && !a.papel}<p>Nada pendente para este atendimento.</p>{/if}
      {#if guia}<button type="button" class="bt" onclick={(e) => (papel = origemDe(e))}>Guia preenchida</button>{/if}
    {/if}
  </div>
  {#if papel && compromisso}{const de = $derived(papel)}{#await import('./PapelDaGuia.svelte') then { default: PapelDaGuia }}<PapelDaGuia pedido="visita={compromisso}" {de} onfecha={() => (papel = null)} />{/await}{/if}
{/if}

<style>
  .aviso {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 13px;
  }
  .aviso b {
    color: var(--tinta);
    font-weight: 600;
  }
  .falta {
    background: var(--atencao-suave);
  }
  .tem {
    color: var(--atencao);
    font-weight: 550;
  }
  .aviso .bt {
    margin-top: 7px;
  }
  .aviso a {
    display: inline-flex;
    align-items: center;
    min-height: var(--alvo);
    color: var(--tinta);
    font-weight: 550;
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .ultima {
    color: var(--tinta);
    font-weight: 550;
  }
  .frase {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    color: var(--atencao);
    font-size: 13px;
    font-weight: 550;
  }
  .frase i {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--atencao);
  }
</style>
