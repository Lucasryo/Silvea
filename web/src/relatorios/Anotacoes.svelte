<script lang="ts">
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Anotacao } from './tipos';
  /** O que aconteceu no dia e nenhum número conta. */
  const { dia, itens, onmudou }: { dia: Dia; itens: Anotacao[]; onmudou: (v: Anotacao[]) => void } = $props();
  let texto = $state('');
  let indo = $state(false);
  let erro = $state('');
  // O mesmo pedido repetido depois de uma queda leva o mesmo id e não duplica.
  let id = uuid7();
  async function anota(): Promise<void> {
    if (texto.trim().length < 3 || indo) return;
    indo = true;
    erro = '';
    try {
      onmudou(await pede<Anotacao[]>('POST', '/rdo/anotacoes', { id, dia, texto }, { repete: true }));
      texto = '';
      id = uuid7();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  async function muda(a: Anotacao, tirada: boolean): Promise<void> {
    try {
      onmudou(await pede<Anotacao[]>('PATCH', `/rdo/anotacoes/${a.id}`, { tirada }, { repete: true }));
      if (tirada) avisos.mostra('Anotação tirada da folha', () => void muda(a, false));
    } catch (e) {
      avisos.ruim(recado(e), () => void muda(a, tirada));
    }
  }
</script>

<h3>Ocorrências</h3>
{#if itens.length}
  <ul>{#each itens as a, i (a.id)}<li class="sobe" style:--i={i}><span class="cresce"><span>{a.texto}</span><small>{a.de}, {horaDe(a.criado_em, sessao.fuso)}</small></span>{#if a.minha || sessao.pode('VerIndicadores')}<button class="bt solto so sem-papel" aria-label="Tirar: {a.texto}" onclick={() => muda(a, true)}><Icone nome="x" t={16} /></button>{/if}</li>{/each}</ul>
{:else}<p class="nenhuma">Nenhuma anotada.</p>{/if}
<form class="linha sem-papel" onsubmit={(e) => { e.preventDefault(); void anota(); }}>
  <label class="so-leitor" for="anota">Anotação do dia</label>
  <input id="anota" class="entrada" maxlength="1000" placeholder="O que os números não contam: faltou luz das 14 às 15" bind:value={texto} />
  <button class="bt" disabled={texto.trim().length < 3 || indo}>Anotar</button>
</form>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}

<style>
  ul {
    display: grid;
    gap: 6px;
    margin: 4px 0;
  }
  .nenhuma {
    color: var(--tinta-2);
  }
  li {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }
  li .bt {
    margin: -10px -10px -10px 0;
  }
  li span span {
    margin-right: 8px;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  form {
    margin-top: 8px;
  }
  .erro {
    margin-top: 8px;
  }
  @media print {
    ul {
      gap: 2pt;
      margin: 0;
    }
    small {
      font-size: 0.9em;
    }
  }
</style>
