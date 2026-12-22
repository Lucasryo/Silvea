<script lang="ts">
  import { onMount } from 'svelte';
  import { busca, le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../nucleo/tempo';
  import type { Id, Lista, PassoDaLinha } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** As receitas de uma pessoa: escrever outra, continuar um rascunho ou abrir uma antiga. */
  const { p, de, onfecha, onescreve }: { p: { id: Id; nome: string }; de: Origem; onfecha: () => void; onescreve: (p: { id: Id; nome: string }) => void } = $props();
  let v = $state.raw<PassoDaLinha[] | null>(null);
  let mais = $state<string | null>(null);
  let erro = $state('');
  const DIZ: Record<string, { t: string; tom: string }> = { rascunho: { t: 'Rascunho', tom: 'atencao' }, assinada: { t: 'Assinada', tom: 'feito' }, cancelada: { t: 'Cancelada', tom: 'critico' } };
  async function traz(cursor: string | null = null): Promise<void> {
    erro = '';
    try {
      const l = await le<Lista<PassoDaLinha>>(`/pacientes/${p.id}/linha${busca({ cursor })}`);
      v = [...(cursor ? v! : []), ...l.itens.filter((x) => x.tipo === 'receita')];
      mais = l.cursor ?? null;
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void traz());
</script>

<Pop titulo={p.nome} sub="Receitas" tipo="gaveta" {de} largura={420} {onfecha}>
  {#snippet children(fecha)}
    {#if v?.length}
      <ul>
        {#each v as x, i (x.id)}
          {const s = $derived(DIZ[x.situacao] ?? { t: x.situacao, tom: '' })}
          <li class="sobe" style:--i={Math.min(i, 8)}><button onclick={() => { fecha(); rota.vai(`/receita/${x.id}`); }}><span class="cresce"><b>{x.resumo || 'Sem remédio ainda'}</b><small>{diaCheio(partes(x.quando, sessao.fuso).dia)}{x.profissional ? `, ${x.profissional}` : ''}</small></span><span class={['etiqueta', s.tom]}>{s.t}</span><Icone nome="dir" t={14} /></button></li>
        {/each}
      </ul>
    {:else if v}<p class="apoio">{mais ? 'Nenhuma receita nas visitas mais recentes.' : 'Nenhuma receita ainda.'}</p>
    {:else if !erro}<Osso n={3} alto={54} />{/if}
    {#if mais}<button class="bt solto" onclick={() => traz(mais)}>Ver mais antigas</button>{/if}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => traz()}>Tentar de novo</button></p>{/if}
  {/snippet}
  {#snippet pe(fecha)}<button class="bt tinta todo" data-foco onclick={() => { fecha(); onescreve(p); }}><Icone nome="receita" t={17} />Escrever receita</button>{/snippet}
</Pop>

<style>
  ul {
    margin: -6px -8px 8px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 56px;
    padding: 8px;
    border-radius: var(--r);
    text-align: left;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button:hover {
    background: var(--nevoa);
  }
  li :global(svg) {
    flex: none;
    color: var(--tinta-3);
  }
  .etiqueta {
    flex: none;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
    line-height: 1.3;
  }
  small {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
