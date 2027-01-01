<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { corDaForca, nomeDaMarca, textoDaForca } from '../corpo/dados';
  import { pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import type { PassoDaLinha, Atendimento } from '../nucleo/tipos';
  import { dizAjuda } from '../ia/ajuda';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { blocos, type ChaveParte } from './evolucao';
  import { leAnterior, type Trazido } from './linha';

  /** As consultas de antes, uma por vez, para ler e puxar só a parte que serve. */
  interface Props { nome: string; passos: PassoDaLinha[]; de: Origem; leitura: boolean; onfecha: () => void; onpuxa: (k: ChaveParte, t: string) => void; onmarcas: (a: Atendimento) => void }
  const { nome, passos, de, leitura, onfecha, onpuxa, onmarcas }: Props = $props();
  let i = $state(0);
  let a = $state.raw<(Atendimento & { trazido?: Trazido }) | null>(null);
  let erro = $state('');
  let foi = $state<string[]>([]);
  $effect(() => {
    const p = passos[i]!;
    const id = p.id;
    a = null;
    foi = [];
    erro = '';
    leAnterior(p).then((x) => id === passos[i]?.id && (a = x), (e) => (erro = recado(e)));
  });
  const c = $derived(a && blocos(a.texto));
  const daqui = $derived(passos[i]!.tipo !== 'trazido');
  /** Ninguém corrige o que veio de fora: só se marca que alguém leu e confere. */
  async function confere(t: Trazido): Promise<void> {
    const conferido = !t.conferido_em;
    try {
      await pede('POST', `/trazidos/${t.id}/conferir`, { conferido }, { repete: true });
      if (a?.id === t.id) a = { ...a, trazido: { ...t, conferido_em: conferido ? new Date().toISOString() : null, conferido_por: null } };
    } catch (e) {
      erro = recado(e);
    }
  }
</script>

<Pop titulo={nome} sub={`${alta(diaLongo(partes(passos[i]!.quando, sessao.fuso).dia))}. ${daqui ? `${passos[i]!.profissional ?? ''}, às ${horaDe(passos[i]!.quando, sessao.fuso)}` : [passos[i]!.titulo, passos[i]!.profissional].filter(Boolean).join(', ')}`} {de} largura={460} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      {#if passos.length > 1}
        <div class="linha larga"><button class="bt" disabled={i === passos.length - 1} onclick={() => i++}><Icone nome="esq" />Antes</button><span class="miudo">{i + 1} de {passos.length}</span><button class="bt" disabled={i === 0} onclick={() => i--}>Depois</button></div>
      {/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{:else if !a || !c}<p class="apoio" role="status">Buscando a {pal.ato}</p>
      {:else}
        {#if a.trazido}{const t = $derived(a.trazido)}<div class="veio sobe"><span class="cresce"><b>{t.fonte === 'Sistema antigo' ? 'Veio do sistema antigo' : `Veio de ${t.fonte}`}</b><small>{t.quando_texto ? `Lá estava com a data ${t.quando_texto}.` : 'Lá não tinha data.'} {t.conferido_em ? `Conferido${t.conferido_por ? ` por ${t.conferido_por}` : ''}.` : 'Não foi escrito nem assinado aqui.'}</small></span>{#if sessao.pode('EditarProntuario')}<button class="bt" aria-pressed={Boolean(t.conferido_em)} onclick={() => confere(t)}>{t.conferido_em ? 'Conferido' : 'Marcar como conferido'}</button>{/if}</div>{/if}
        {#if a.marcas.length}
          <div class="marcas sobe">
            {#each a.marcas as m (m.id)}<span class="etiqueta" style:border-left="3px solid {corDaForca(m.forca)}">{#if m.forca !== null}<b style:color={textoDaForca(m.forca)}>{m.forca}</b>{nomeDaMarca(m)}{:else}{nomeDaMarca(m)}, {m.tipo?.toLowerCase()}{/if}</span>{/each}
            {#if !leitura}<button class="bt link" disabled={foi.includes('corpo')} onclick={() => { onmarcas(a!); foi.push('corpo'); }}>{foi.includes('corpo') ? 'No corpo' : 'Pôr no corpo'}</button>{/if}
          </div>
        {/if}
        {#each c as p, n (p.k)}
          <section class="sobe" style:--i={n + 1}>
            <div class="linha larga"><h3>{p.nome || 'Evolução'}</h3>{#if !leitura}<button class="bt link" disabled={foi.includes(p.k)} onclick={() => { onpuxa(p.k, p.t); foi.push(p.k); }}>{foi.includes(p.k) ? 'Copiado' : 'Copiar'}</button>{/if}</div>
            <p>{p.t}</p>
          </section>
        {:else}<p class="apoio">Esta {pal.ato} não tem texto.</p>{/each}
        {#if a.ajuda_ia.length}<p class="miudo sobe">{dizAjuda(a, a.profissional.nome, pal.dono)}</p>{/if}
        {#each a.adendos ?? [] as d (d.id)}
          <section class="adendo sobe">
            <h3>Complemento (adendo) de {diaCheio(partes(d.criado_em, sessao.fuso).dia)}, {horaDe(d.criado_em, sessao.fuso)}</h3>
            <p>{d.texto}</p>
            <small>{typeof d.autor === 'string' ? d.autor : (d.autor?.nome ?? '')}</small>
          </section>
        {/each}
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
  .veio {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 10px 12px 10px 16px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r);
  }
  .veio .cresce {
    min-width: 180px;
  }
  .veio b {
    font-weight: 600;
  }
  .veio small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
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
