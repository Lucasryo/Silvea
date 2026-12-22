<script lang="ts">
  import { corDaForca, nomeDaMarca, textoDaForca } from '../corpo/dados';
  import { recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import type { Atendimento, PassoDaLinha } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { conteudo, PARTES } from './evolucao';
  import { atendimento } from './linha';

  /** As consultas de antes, uma por vez, para ler e puxar só a parte que serve. */
  interface Props { passos: PassoDaLinha[]; de: Origem; leitura: boolean; onfecha: () => void; onpuxa: (k: (typeof PARTES)[number]['k'], t: string) => void; onmarcas: (a: Atendimento) => void }
  const { passos, de, leitura, onfecha, onpuxa, onmarcas }: Props = $props();
  let i = $state(0);
  let a = $state.raw<Atendimento | null>(null);
  let erro = $state('');
  let foi = $state<string[]>([]);
  $effect(() => {
    const id = passos[i]!.id;
    a = null;
    foi = [];
    erro = '';
    atendimento(id).then((x) => id === passos[i]?.id && (a = x), (e) => (erro = recado(e)));
  });
  const c = $derived(a && conteudo(a.texto));
</script>

<Pop titulo={alta(diaLongo(partes(passos[i]!.quando, sessao.fuso).dia))} sub="{passos[i]!.profissional ?? ''}, às {horaDe(passos[i]!.quando, sessao.fuso)}" {de} largura={460} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if passos.length > 1}
        <div class="linha larga"><button class="bt" disabled={i === passos.length - 1} onclick={() => i++}><Icone nome="esq" t={18} />Antes</button><span class="miudo">{i + 1} de {passos.length}</span><button class="bt" disabled={i === 0} onclick={() => i--}>Depois<Icone nome="dir" t={18} /></button></div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{:else if !a || !c}<p class="apoio" role="status">Buscando a consulta</p>
      {:else}
        {#if a.marcas.length}
          <div class="marcas sobe">
            {#each a.marcas as m (m.id)}<span class="etiqueta" style:border-left="3px solid {corDaForca(m.forca)}"><b style:color={textoDaForca(m.forca)}>{m.forca}</b>{nomeDaMarca(m)}</span>{/each}
            {#if !leitura}<button class="bt link" disabled={foi.includes('corpo')} onclick={() => { onmarcas(a!); foi.push('corpo'); }}>{foi.includes('corpo') ? 'No corpo' : 'Pôr no corpo'}</button>{/if}
          </div>
        {/if}
        {#each PARTES.filter((p) => c[p.k]) as p, n (p.k)}
          <section class="sobe" style:--i={n + 1}>
            <div class="linha larga"><h3>{p.nome}</h3>{#if !leitura}<button class="bt link" disabled={foi.includes(p.k)} onclick={() => { onpuxa(p.k, c[p.k]); foi.push(p.k); }}>{foi.includes(p.k) ? 'Copiado' : 'Copiar'}</button>{/if}</div>
            <p>{c[p.k]}</p>
          </section>
        {:else}<p class="apoio">Esta consulta não tem texto.</p>{/each}
      {/if}
    </div>
  {/snippet}
</Pop>

<style>
  .marcas {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .etiqueta {
    border-radius: var(--r-p);
  }
  section {
    padding: 4px 8px 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  section p {
    white-space: pre-line;
    padding-right: 8px;
  }
</style>
