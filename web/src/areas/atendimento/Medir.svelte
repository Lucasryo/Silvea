<script lang="ts">
  import { recado } from '../../nucleo/api';
  import Abas from '../../pecas/novas/Abas.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import { fichasDaClinica } from '../ficha/estado.svelte';
  import NoTempo from '../ficha/NoTempo.svelte';
  import Preenche from '../ficha/Preenche.svelte';
  import type { Avaliacao, Ficha } from '../tipos';

  /** A ficha da profissão dentro da consulta: preencher e ver no tempo, uma ao lado da outra em dois toques. */
  interface Props { quais: string[]; paciente: string; atendimento: string; leitura: boolean; onpronto: () => void; ontexto: (t: string) => void }
  const { quais, paciente, atendimento, leitura, onpronto, ontexto }: Props = $props();
  let l = $state.raw<Ficha[] | null>(null);
  let erro = $state('');
  let qual = $state('');
  // svelte-ignore state_referenced_locally
  let ver = $state<'medir' | 'tempo'>(leitura ? 'tempo' : 'medir');
  function busca(): void {
    erro = '';
    fichasDaClinica().then((r) => { l = r.filter((f) => quais.includes(f.id)); qual ||= l[0]?.id ?? ''; }, (e: unknown) => (erro = recado(e)));
  }
  busca();
  const f = $derived(l?.find((x) => x.id === qual));
  /** A antropometria se mede olhando: o corpo fica ao lado dos campos e muda com o que se digita. */
  const comCorpo = $derived(qual === 'antropometria');
  let vivo = $state.raw<{ valores: Record<string, unknown>; antes: Avaliacao[] } | null>(null);
  let foco = $state<string | null>(null);
  let campos = $state<HTMLElement>();
  const celula = (e: FocusEvent): string | null => (e.target as HTMLElement).dataset['cel'] ?? null;
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !l}<Osso n={8} alto={36} />
{:else if f}
  <div class="linha larga quebra alto">
    {#if l.length > 1}<div class="linha quebra" role="group" aria-label="Qual ficha">{#each l as x (x.id)}<button class="pilula" aria-pressed={x.id === qual} onclick={() => (qual = x.id)}>{x.nome}</button>{/each}</div>{:else}<h2>{f.nome}</h2>{/if}
    {#if !leitura}<Abas nome="Ver" opcoes={[{ v: 'medir', t: 'Preencher' }, { v: 'tempo', t: 'No tempo' }]} valor={ver} onmuda={(v) => (ver = v)} />{/if}
  </div>
  {#key qual}
    {#if ver === 'medir'}
      <div class={{ dois: comCorpo }}>
        <div bind:this={campos} onfocusin={(e) => (foco = celula(e))} onfocusout={() => (foco = null)}><Preenche ficha={f} {paciente} {atendimento} comTexto onvivo={comCorpo ? (valores, antes) => (vivo = { valores, antes }) : undefined} onpronto={(_, t) => { onpronto(); if (t) ontexto(t); ver = 'tempo'; }} /></div>
        {#if comCorpo && vivo}<div class="corpo">{#await import('../nutricao/corpo/DaConsulta.svelte') then { default: DaConsulta }}<DaConsulta {paciente} {...vivo} {foco} onfoca={(k) => campos?.querySelector<HTMLElement>(`[data-cel="${k}"]`)?.focus()} />{/await}</div>{/if}
      </div>
    {:else}<NoTempo ficha={f} {paciente} onmudou={onpronto} />{/if}
  {/key}
{:else}<p class="apoio">Esta ficha não está ligada na clínica.</p>{/if}

<style>
  .alto {
    margin-bottom: 14px;
  }
  .dois {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(340px, 440px);
    gap: 28px;
    align-items: start;
  }
  .corpo {
    position: sticky;
    top: 72px;
  }
  @media (max-width: 1100px) {
    .dois {
      grid-template-columns: minmax(0, 1fr);
    }
    .corpo {
      position: static;
    }
  }
</style>
