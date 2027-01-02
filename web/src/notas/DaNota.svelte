<script lang="ts">
  import { vigia } from '../dinheiro/fonte.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Pago } from '../recibos/tipos';
  import { estadoDe, nomeDa } from './regra';
  import type { Nota } from './tipos';

  /** A nota deste pagamento: a que existe, com a situação, ou o botão que faz. */
  const { p }: { p: Pago } = $props();
  const faz = sessao.pode('EditarFinanceiro') && sessao.tem('nota_fiscal');
  let n = $state.raw<Nota | null>(null);
  let veio = $state(false);
  let indo = $state(false);
  let erro = $state('');
  /** O dinheiro não entrou na empresa que emite: não há nota a fazer. */
  let semNota = $state(false);
  let pop = $state.raw<{ q: 'nota'; n: Nota; de: Origem } | { q: 'nova'; de: Origem } | null>(null);
  async function busca(): Promise<void> {
    try {
      n = (await le<Lista<Nota>>(`/notas?lancamento_id=${p.id}`)).itens.find((x) => x.situacao !== 'cancelada' && x.situacao !== 'substituida') ?? null;
      veio = true;
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void p.id;
    void busca();
    return vigia(['nota'], busca);
  });
  async function cria(de: Origem): Promise<void> {
    indo = true;
    erro = '';
    try {
      n = await pede<Nota>('POST', '/notas', { id: uuid7(), lancamentos: [p.id] }, { repete: true });
      pop = { q: 'nota', n, de };
    } catch (e) {
      if (ehErro(e, 'falta_cpf', 'falta_tomador')) pop = { q: 'nova', de };
      else if (ehErro(e, 'entrou_no_cpf', 'entrou_em_outro_cnpj')) { semNota = true; erro = recado(e); }
      else erro = recado(e);
    }
    indo = false;
  }
</script>

{#if veio && n}
  {const x = $derived(n)}
  <button class="tem" onclick={(e) => (pop = { q: 'nota', n: x, de: origemDe(e) })}><span class="cresce">{nomeDa(x)}</span><span class={['etiqueta', estadoDe(x).tom]}>{estadoDe(x).t}</span></button>
{:else if veio && faz && !semNota}<button class="bt todo" disabled={indo} onclick={(e) => cria(origemDe(e))}>Fazer a nota fiscal</button>{/if}
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pop}{#key pop}
  <!-- svelte-ignore state_referenced_locally -->
  {const x = pop}
  {#if x.q === 'nota'}{#await import('./PopNota.svelte') then { default: PopNota }}<PopNota n={x.n} de={x.de} onfecha={() => (pop = null)} onmudou={busca} />{/await}
  {:else}{#await import('./PopNova.svelte') then { default: PopNova }}<PopNova ids={[p.id]} valor={p.valor} nome={p.paciente?.nome ?? ''} de={x.de} onfecha={() => pop === x && (pop = null)} onfez={(y) => { n = y; pop = { q: 'nota', n: y, de: x.de }; }} />{/await}{/if}
{/key}{/if}

<style>
  .tem {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 50px;
    padding: 7px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    font-weight: 600;
  }
  .tem:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
  }
</style>
