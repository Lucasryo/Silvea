<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import type { Id } from '../../nucleo/tipos';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Lista from '../mapas/Lista.svelte';
  import PopNoMapa from '../mapas/PopNoMapa.svelte';
  import { abertosEm, type Achado } from '../mapas/regra';
  import Casa3D from './Casa3D.svelte';
  import { COMODOS, comodoDe, emTexto, tiposDe, type ComodoId } from './regra';

  /** A casa da pessoa, cômodo por cômodo: o risco, o que se combinou e o que já mudou. */
  interface Props { paciente: Id; nome: string; atendimento: Id; leitura: boolean; ontexto: (t: string) => (() => void) | undefined; onmudou: () => void }
  const { paciente, nome, atendimento, leitura, ontexto, onmudou }: Props = $props();
  const quem = $derived(nome.split(' ')[0]!);
  const edita = $derived(!leitura && sessao.pode('EditarProntuario'));
  let l = $state.raw<Achado[] | null>(null);
  let erro = $state('');
  let vez = $state<ComodoId | null>(null);
  let pop = $state.raw<{ a: Achado | null; lugar: ComodoId; tipo: string | null; de: Origem } | null>(null);
  const busca = (): Promise<void> => le<{ itens: Achado[] }>(`/pacientes/${paciente}/mapas/casa`).then((r) => { l = r.itens; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  function poe(): void {
    const volta = ontexto(texto);
    if (volta) avisos.mostra('Entrou na evolução.', volta);
  }
  onMount(() => {
    void busca();
    return vigia(['mapa'], () => void busca());
  });
  const itens = $derived(l ?? []);
  const texto = $derived(emTexto(itens));
  const comodos = $derived(COMODOS.filter((c) => itens.some((a) => a.lugar === c.v)));
  const c = $derived(vez ? comodoDe(vez) : null);
  const falta = $derived(c ? c.riscos.filter((r) => r.v === 'outro' || !abertosEm(itens, c.v).some((a) => a.tipo === r.v)) : []);
  const abre = (a: Achado, el: Element): void => void (pop = { a, lugar: a.lugar as ComodoId, tipo: null, de: origemDe(el) });
  function pronto(a: Achado): void {
    l = [...itens.filter((x) => x.id !== a.id), a];
    vez = a.lugar as ComodoId;
    onmudou();
  }
</script>

{#if erro && !l}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !l}<Osso n={6} alto={60} />
{:else}
  <div class="tudo"><div class="duas">
    <div class="desenho">
      <Casa3D {itens} {vez} onvez={(x) => (vez = x)} />
      <p class="miudo">Uma casa de exemplo, para conversar sobre a de {quem}. Arraste para girar, toque num cômodo para chegar perto.</p>
    </div>
    <div class="lado">
      {#key vez}<div class="surge pilha">
        {#if c}
          <Lista itens={itens.filter((a) => a.lugar === c.v)} tipos={c.riscos} titulo={c.t} passou="Resolvido" vazio="Nada marcado {c.em}." onabre={abre} />
          {#if edita && falta.length}<section><h3>O que você achou {c.em}?</h3><div class="chips">{#each falta as r (r.v)}<button class="pilula" onclick={(e) => (pop = { a: null, lugar: c.v, tipo: r.v, de: origemDe(e) })}>{r.t}</button>{/each}</div></section>{/if}
        {:else}
          <header class="linha larga"><h2>{comodos.length ? `A casa de ${quem}` : `Por onde ${quem} anda em casa?`}</h2>{#if texto && !leitura}<button class="bt solto" onclick={poe}>Pôr na evolução</button>{/if}</header>
          {#each comodos as x (x.v)}<Lista itens={itens.filter((a) => a.lugar === x.v)} tipos={tiposDe(x.v)} titulo={x.t} passou="Resolvido" vazio="" onabre={abre} />
          {:else}<p class="apoio">{edita ? 'Toque num cômodo e marque o risco que você viu, ou que a pessoa contou. O que se combina já vem escrito, para você ajustar.' : 'Ninguém marcou nada na casa.'}</p>{/each}
        {/if}
      </div>{/key}
      <p class="miudo">Riscos e ajustes a partir da <a href="https://www.msdmanuals.com/professional/multimedia/table/home-assessment-checklist-for-hazards-that-increase-risk-of-falling" target="_blank" rel="noreferrer">lista do Manual MSD</a>. Quem decide o que serve para esta casa é você.</p>
    </div>
  </div></div>
{/if}
{#if pop}{#key pop}<PopNoMapa mapa="casa" {paciente} {atendimento} a={pop.a} tipo={pop.tipo} lugar={pop.lugar} onde={comodoDe(pop.lugar).t} tipos={tiposDe(pop.lugar)} passou="Resolvido" combina="O que combinamos" {edita} de={pop.de} onfecha={() => (pop = null)} onpronto={pronto} />{/key}{/if}

<style>
  .tudo {
    container: comodos / inline-size;
  }
  .duas {
    display: grid;
    gap: 22px;
  }
  .desenho,
  .lado {
    min-width: 0;
  }
  .desenho .miudo {
    margin-top: 8px;
  }
  .lado {
    display: grid;
    align-content: start;
    gap: 18px;
  }
  @container comodos (min-width: 860px) {
    .duas {
      grid-template-columns: minmax(0, 1.5fr) minmax(320px, 1fr);
      gap: 32px;
    }
    .desenho {
      position: sticky;
      top: 12px;
      align-self: start;
    }
  }
  h2 {
    font-size: 15px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
  }
  header .bt {
    margin-right: -10px;
    color: var(--link);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
