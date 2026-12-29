<script lang="ts">
  import { recado } from '../../nucleo/api';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import type { Contas } from './estado.svelte';
  import Numeros from './Numeros.svelte';
  import PopConta from './PopConta.svelte';
  import Regua from './Regua.svelte';
  import { mesa, oQueFalta } from './regra';

  /** A mesa: os números em cima, uma vez só, e embaixo todas as contas que eles fazem. Trocou um, todas andam. */
  interface Props { contas: Contas; atendimento: string; leitura: boolean; ontexto: (frase: string) => (() => void) | undefined; onmudou: () => void }
  const { contas, atendimento, leitura, ontexto, onmudou }: Props = $props();
  const l = $derived(contas.lista);
  const servem = $derived(l?.filter((c) => !c.nao_vale) ?? []);
  const nao = $derived(l?.filter((c) => c.nao_vale) ?? []);
  let aberta = $state.raw<{ id: string; de: Origem } | null>(null);
  const trocou = $derived(Object.keys(contas.trocas).length > 0);
</script>

{#if l}
  <div class="tudo">
    {#if servem.length}
      <section aria-label="Os números">
        <header class="linha larga quebra"><div><h2>Com estes números</h2><p class="apoio">Vieram da ficha e do que você escreveu. Toque para trocar, e as contas andam.</p></div>{#if trocou}<button class="bt solto sobe" onclick={() => { contas.trocas = {}; void contas.le().catch(() => {}); }}>Voltar aos da ficha</button>{/if}</header>
        <Numeros l={mesa(servem)} {contas} />
      </section>
      <section class="cartoes" aria-label="As contas">
        {#each servem as c, i (c.id)}
          <button class={['cartao carta sobe', { espera: !c.resultado }]} style:--i={i} onclick={(e) => (aberta = { id: c.id, de: origemDe(e) })}>
            <span class="nome">{c.nome}</span>
            {#if c.resultado}<span class={['v', { longo: c.resultado.texto.length > 9 }]}><b>{c.resultado.texto}</b> <small>{c.resultado.unidade}</small></span>{:else}<span class="falta">{oQueFalta(c)}</span>{/if}
            {#if c.regua && c.resultado}<Regua r={c.regua} valor={c.resultado.valor} pequena /><small class="sob">{c.regua.em === null ? '' : `${c.regua.itens[c.regua.em]!.nome}, ${c.regua.itens[c.regua.em]!.diz}`}</small>
            {:else if c.mais[0]}<small class="sob">{c.mais[0].nome}: {c.mais[0].texto}</small>{:else}<small class="sob">{c.metodo}</small>{/if}
            {#if c.avisos.length || c.usou.some((x) => x.velho)}<small class="olha">{c.avisos.length ? 'Tem um aviso' : 'Usa número antigo'}</small>{/if}
          </button>
        {/each}
      </section>
    {/if}
    {#if nao.length}<ul class="nao" aria-label="Não valem aqui">{#each nao as c (c.id)}<li><b>{c.nome}</b> {c.nao_vale}</li>{/each}</ul>{/if}
    <p class="miudo">Informa a faixa que a fonte publica. Quem lê e decide é você.</p>
  </div>
{:else if contas.erro}<p class="apoio">{recado(contas.erro)}</p><button class="bt" onclick={() => void contas.le().catch(() => {})}>Tentar de novo</button>
{:else}<Osso n={4} alto={64} />{/if}

{#if aberta}<PopConta id={aberta.id} de={aberta.de} {contas} {atendimento} {leitura} {ontexto} onguardou={onmudou} onfecha={() => (aberta = null)} />{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }
  header {
    margin-bottom: 12px;
  }
  .cartoes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 232px), 1fr));
    gap: 12px;
  }
  .carta {
    display: grid;
    align-content: start;
    gap: 3px;
    min-width: 0;
    padding: 14px 16px 15px;
    text-align: left;
  }
  .nome {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .v b {
    font-size: 26px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .v.longo b {
    font-size: 19px;
    line-height: 34px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .sob {
    margin-top: 4px;
  }
  .espera {
    border-style: dashed;
    border-color: var(--linha-forte);
  }
  .falta {
    font-weight: 600;
  }
  .olha {
    color: var(--atencao);
    font-weight: 550;
  }
  .nao {
    display: grid;
    gap: 4px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nao b {
    color: var(--tinta);
    font-weight: 550;
  }
</style>
