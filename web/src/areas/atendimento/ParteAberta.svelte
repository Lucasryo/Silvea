<script lang="ts">
  import Osso from '../../pecas/novas/Osso.svelte';
  import type { Parte, ParteId } from '../sistemas';
  import NaFolha from './NaFolha.svelte';
  import type { Vivo } from './vivo.svelte';

  /** O meio da folha, conforme a parte. Cada ferramenta é a mesma que abre por cima em outras telas, aqui morando na consulta. */
  interface Props { p: Parte; paciente: string; nome: string; atendimento: string; leitura: boolean; vivo: Vivo; ontexto: (t: string) => (() => void) | undefined; onmediu: () => void; onvai: (p: ParteId) => void; frases: () => Promise<string[]>; onreceita: () => void }
  const { p, paciente, nome, atendimento, leitura, vivo, ontexto, onmediu, onvai, frases, onreceita }: Props = $props();
  /** A ferramenta que terminou nasce de novo, pronta para a próxima. */
  let vez = $state(0);
  const denovo = (): void => void vez++;
  const mudou = (): void => vivo.le(p.id);
</script>

{#snippet espera()}<Osso n={6} alto={40} />{/snippet}
{#if p.fichas}{#await import('./Medir.svelte')}{@render espera()}{:then { default: P }}<P quais={p.fichas} {paciente} {atendimento} {leitura} {ontexto} onpronto={() => { mudou(); onmediu(); }} />{/await}
{:else if p.id === 'plano'}{#await import('./DoPlano.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {vivo} />{/await}
{:else if p.id === 'entrega'}{#await import('./Entrega.svelte')}{@render espera()}{:then { default: P }}<P {nome} {vivo} onplano={() => onvai('plano')} />{/await}
{:else if p.id === 'internacao'}{#await import('./NoBox.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {leitura} {vivo} />{/await}
{:else if p.id === 'remedios'}{#await import('./DaReceita.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} {vivo} {frases} onmudou={onreceita} onsai={() => onvai('texto')} />{/await}
{:else if p.id === 'cuidado'}{#await import('../cuidado/NaSessao.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} {vivo} onmudou={onreceita} onsai={() => onvai('texto')} />{/await}
{:else if p.id === 'casa'}{#await import('../casa/Casa.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {leitura} onmudou={mudou} />{/await}
{:else if p.id === 'ontem'}{#await import('../nutricao/ontem/Ontem.svelte')}{@render espera()}{:then { default: P }}<div class="coluna"><P {paciente} {nome} {leitura} onmudou={mudou} onplano={() => { vivo.le('plano'); onvai('plano'); }} /></div>{/await}
{:else if p.id === 'relacoes'}{#await import('../relacoes/Relacoes.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {leitura} onmudou={mudou} />{/await}
{:else if p.id === 'tempo'}{#await import('../relacoes/Entre.svelte')}{@render espera()}{:then { default: P }}<P {paciente} />{/await}
{:else if p.id === 'cirurgia'}{#await import('../cirurgia/NaMesa.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} onmudou={mudou} />{/await}
{:else if p.id === 'fotos'}{#await import('../fotos/Fotos.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} onmudou={mudou} />{/await}
{:else if p.id === 'imagens'}{#await import('../../imagens/NaConsulta.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} {ontexto} onmudou={mudou} />{/await}
{:else if p.id === 'calculos'}{#await import('../calculos/Contas.svelte')}{@render espera()}{:then { default: P }}{#if vivo.contas}<P contas={vivo.contas} {atendimento} {leitura} {ontexto} onmudou={() => { mudou(); onmediu(); }} />{:else}{@render espera()}{/if}{/await}
{:else if p.id === 'pes'}{#await import('../pe/MapaPe.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} onmudou={mudou} />{/await}
{:else if p.id === 'garganta'}{#await import('../garganta/Garganta.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} {ontexto} onmudou={mudou} />{/await}
{:else if p.id === 'comodos'}{#await import('../comodos/Comodos.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} {ontexto} onmudou={mudou} />{/await}
{:else if p.id === 'boca'}{#await import('./DaBoca.svelte')}{@render espera()}{:then { default: P }}<P {paciente} onmudou={(b) => { if (vivo.boca) vivo.boca = { ...vivo.boca, ...b }; }} />{/await}
{:else}
  <h2>{p.nome}</h2>
  <NaFolha>{#key vez}
    {#if p.id === 'vacinas'}{#await import('../vacinas/PopVacinas.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} onfecha={denovo} onmudou={mudou} />{/await}
    {:else if p.id === 'tratamento'}{#await import('../sessoes/PopSessoes.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} onfecha={denovo} onmudou={mudou} />{/await}
    {:else if p.id === 'sigilosa'}{#await import('../sigilosa/PopSigilosa.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} onfecha={denovo} onmudou={mudou} />{/await}
    {:else if p.id === 'mapa'}{#await import('../mapa/PopMapa.svelte')}{@render espera()}{:then { default: P }}<P {paciente} {nome} {atendimento} {leitura} ontexto={leitura ? undefined : ontexto} onfecha={denovo} onmudou={mudou} />{/await}{/if}
  {/key}</NaFolha>
{/if}

<style>
  h2 {
    margin-bottom: 14px;
  }
  .coluna {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }
</style>
