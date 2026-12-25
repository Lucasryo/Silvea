<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import type { Fonte } from '../dinheiro/fonte.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { motivo, prazoDa } from './regra';
  import type { Glosa } from './tipos';

  /** O que os convênios negaram, por dias que faltam e, no mesmo dia, pelo valor. */
  interface Props { f: Fonte<Glosa[]>; todas: boolean; ontodas: (t: boolean) => void; de?: Id | null; nome?: string; onmudou: () => void }
  const { f, todas, ontodas, de = null, nome = '', onmudou }: Props = $props();
  let pop = $state.raw<{ g: Glosa; de: Origem } | null>(null);
  let corpo = $state<HTMLElement>();
  const v = $derived((f.dado ?? []).filter((g) => !de || g.convenio.id === de));
  const abertas = $derived(v.filter((g) => g.situacao === 'aberta'));
  const soma = (x: Glosa[]): number => x.reduce((s, g) => s + g.valor, 0);
  const voltou = $derived(v.reduce((s, g) => s + g.recuperado, 0));
  const ACAO: Record<Glosa['situacao'], string> = { aberta: 'Contestar', recorrida: 'Anotar resposta', recuperada: '', perdida: '' };
  function tecla(e: KeyboardEvent): void {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    const b = [...(corpo?.querySelectorAll<HTMLElement>('.nome') ?? [])];
    const i = b.indexOf(document.activeElement as HTMLElement);
    if (!b.length || (e.target as Element).closest('[role=radiogroup]')) return;
    e.preventDefault();
    b[Math.max(0, Math.min(b.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]?.focus();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fila" bind:this={corpo} onkeydown={tecla}>
  <header><h2>{nome ? `${nome}, negado` : 'Negado pelos convênios'}<span>{abertas.length ? `${reais(soma(abertas))} para contestar` : 'Nada para contestar'}{todas && voltou ? `. Já voltaram ${reais(voltou)}` : ''}</span></h2>
    <Chips nome="O que mostrar" mostra={false} opcoes={[{ v: 'abertas', t: 'Em andamento' }, { v: 'todas', t: 'Com as resolvidas' }]} valor={todas ? 'todas' : 'abertas'} onmuda={(x) => ontodas(x === 'todas')} /></header>
  {#if f.dado}
    {#if v.length}
      <Tabela nome="Negado pelos convênios" vez={v}>
        {#snippet alto()}<th>Atendimento</th>{#if !de}<th class="larga">Convênio</th>{/if}<th class="larga">Motivo</th><th>Prazo</th><th class="num">Valor</th><th class="acao"><span class="so-leitor">Ação</span></th>{/snippet}
        {#snippet linhas()}
          {#each v as g (g.id)}
            {const d = $derived(prazoDa(g))}
            <tr data-id={g.id} class="toca" onclick={naLinha((e) => (pop = { g, de: origemDe(e.target as Element) }))}>
              <td class="um"><button class="nome" onclick={(e) => (pop = { g, de: origemDe(e) })}>{g.paciente.nome}<span>{g.servico}</span></button></td>
              {#if !de}<td class="larga apagado">{g.convenio.nome}</td>{/if}
              <td class="larga apagado">{motivo(g.motivo)}{#if g.vezes > 1}<em title="Quantas vezes em um ano, com este convênio">{plural(g.vezes, 'vez', 'vezes')}</em>{/if}</td>
              <td class={['tres', d.tom || 'apagado']}><span class="so-estreita">{motivo(g.motivo)}{g.vezes > 1 ? `, ${plural(g.vezes, 'vez', 'vezes')}` : ''}.{' '}</span>{d.t}</td>
              <td class="dois num">{reais(g.valor)}</td>
              <td class="acao">{#if ACAO[g.situacao]}<button class="bt" aria-label="{ACAO[g.situacao]}: {g.paciente.nome}" onclick={(e) => (pop = { g, de: origemDe(e) })}>{ACAO[g.situacao]}</button>{/if}</td>
            </tr>
          {/each}
        {/snippet}
      </Tabela>
    {:else}<p class="nada">{todas ? 'Nada foi negado neste período.' : 'Nada esperando por você aqui. O que um convênio negar entra nesta fila com o prazo para contestar.'}</p>{/if}
  {:else if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
  {:else}<Osso n={4} />{/if}
</div>

{#if pop}{const p = $derived(pop)}{#await import('./PopGlosa.svelte') then { default: PopGlosa }}{#key p.g.id}<PopGlosa g={f.dado?.find((x) => x.id === p.g.id) ?? p.g} de={p.de} onfecha={() => (pop = null)} {onmudou} />{/key}{/await}{/if}

<style>
  .fila {
    display: grid;
    gap: 12px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
  }
  h2 span {
    margin-left: 10px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 450;
  }
  em {
    margin-left: 8px;
    padding: 1px 7px;
    border-radius: 99px;
    background: var(--bandeja);
    font-size: 12px;
    font-style: normal;
  }
  .atencao {
    color: var(--atencao);
    font-weight: 550;
  }
  .critico {
    color: var(--critico);
    font-weight: 550;
  }
  .so-estreita {
    display: none;
  }
  .acao .bt {
    min-width: 128px;
  }
  .nada {
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  @media (max-width: 1180px) {
    /* O prazo é o que importa: quebra a linha, e nunca vira reticências. */
    td.tres {
      white-space: normal;
    }
    .so-estreita {
      display: inline;
    }
  }
  @media (max-width: 760px) {
    h2 span {
      display: block;
      margin: 0;
    }
  }
</style>
