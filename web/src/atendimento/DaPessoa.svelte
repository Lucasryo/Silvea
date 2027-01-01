<script lang="ts">
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { lista } from '../nucleo/texto';
  import type { Alergia, Id, Perguntada } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { registraAlergia, semAlergia, soCuida } from './alergia';

  /** Na janela do horário, para quem lê prontuário: a alergia à vista e, para a enfermagem, os sinais. O resto continua fechado. */
  const { paciente, nome }: { paciente: Id; nome: string } = $props();
  let alergias = $state.raw<Alergia[] | null>(null);
  let perguntada = $state.raw<Perguntada | null>(null);
  let falhou = $state(false);
  let pop = $state.raw<{ q: 'alergia' | 'sinais'; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      const a = await le<{ itens: Alergia[]; perguntada?: Perguntada | null }>(`/pacientes/${paciente}/alergias`);
      [alergias, perguntada, falhou] = [a.itens, a.perguntada ?? null, false];
    } catch {
      falhou = true;
    }
  }
  void busca();
</script>

{#if falhou}<p class="miudo">Não deu para ver as alergias. <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if alergias}
  <div class="linha quebra">
    <button class={['etiqueta dedo sobe', { critico: alergias.length }]} onclick={(e) => (pop = { q: 'alergia', de: origemDe(e) })}>{#if alergias.length}<Icone nome="alerta" />Alergia a {lista(alergias.map((a) => a.substancia.toLowerCase()))}{:else}{semAlergia(perguntada)}{#if !perguntada && registraAlergia()}. <u>Perguntar</u>{/if}{/if}</button>
    {#if soCuida() && sessao.tem('modelos_especialidade')}<button class="bt" onclick={(e) => (pop = { q: 'sinais', de: origemDe(e) })}>Sinais e peso</button>{/if}
  </div>
{/if}
{#if pop?.q === 'alergia'}{const de = $derived(pop.de)}{#await import('./PopAlergia.svelte') then { default: P }}<P {paciente} alergias={alergias ?? []} {perguntada} {de} leitura={!registraAlergia()} onfecha={() => (pop = null)} onmuda={busca} />{/await}
{:else if pop}{const de = $derived(pop.de)}{#await import('../areas/ficha/PopFicha.svelte') then { default: P }}<P {paciente} {nome} leitura {de} onfecha={() => (pop = null)} />{/await}{/if}

<style>
  /* Alergia nunca aparece cortada: a lista comprida quebra a linha. */
  .etiqueta {
    min-height: var(--alvo);
    text-align: left;
    white-space: normal;
  }
</style>
