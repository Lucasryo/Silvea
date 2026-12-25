<script module lang="ts">
  import type { TipoGasto } from './empresa';
  export interface Escrito { nome: string; valor: number; tipo: TipoGasto; todo_mes: boolean; desde_sempre: boolean }
</script>

<script lang="ts">
  import { recado } from '../nucleo/api';
  import { leReais, noCampo } from '../nucleo/dinheiro';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { GASTOS, type Gasto } from './empresa';

  interface Props { g: Gasto | null; mes: string; esteMes: string; de?: Origem | undefined; onfecha: () => void; onguarda: (x: Escrito) => Promise<void>; ontira: () => void }
  const { g, mes, esteMes, de, onfecha, onguarda, ontira }: Props = $props();
  // svelte-ignore state_referenced_locally
  let [nome, valor, tipo, vez] = $state([g?.nome ?? '', noCampo(g?.valor ?? null), (g?.tipo ?? 'ferramenta') as TipoGasto, (g ? (g.todo_mes ? 'todo' : 'um') : 'todo') as 'todo' | 'um']);
  let erro = $state('');
  let indo = $state(false);
  const v = $derived(leReais(valor));
  /** O que se repete e já contou em mês passado: valor novo vale daqui para a frente, a não ser que estivesse errado. */
  const antigo = $derived(!!g?.todo_mes && g.mes.slice(0, 7) < esteMes);
  let errado = $state(false);
  async function manda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (!v) return void (erro = 'Escreva o valor só com números.');
    indo = true;
    erro = '';
    try {
      await onguarda({ nome: nome.trim(), valor: v, tipo, todo_mes: vez === 'todo', desde_sempre: antigo && errado });
      fecha();
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
</script>

<Pop capa="soma" titulo={g ? g.nome : 'Lançar gasto'} tipo={de ? 'lado' : 'centro'} {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => manda(e, fecha)}>
      <label class="campo"><span>O que é</span><input class="entrada" required minlength="2" maxlength="80" placeholder="Servidor do banco" data-foco bind:value={nome} /></label>
      <label class="campo"><span>Quanto</span><input class="entrada" required inputmode="decimal" bind:value={valor} /></label>
      <div class="campo"><span>Tipo</span><div class="linha quebra tipos" role="group" aria-label="Tipo">{#each Object.entries(GASTOS) as [k, t] (k)}<button type="button" class="pilula" aria-pressed={tipo === k} onclick={() => (tipo = k as TipoGasto)}>{t}</button>{/each}</div></div>
      {#if !g}<div class="campo"><span>Quando</span><Segmento nome="Quando" cheio opcoes={[{ v: 'todo', t: 'Todo mês' }, { v: 'um', t: `Só em ${mes.toLowerCase()}` }]} valor={vez} onmuda={(x) => (vez = x)} /></div>{:else if antigo}<label class="linha caixa"><input type="checkbox" bind:checked={errado} /><span>O valor estava errado desde o começo<small>Sem marcar, o novo vale deste mês em diante, e o que passou fica como foi.</small></span></label>{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo || nome.trim().length < 2}>{g ? 'Guardar' : 'Lançar'}</button>
      {#if g}<button type="button" class="bt critico todo" onclick={() => { fecha(); ontira(); }}>{antigo ? 'Parar de contar este gasto' : 'Tirar este gasto'}</button>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  .tipos {
    gap: 6px;
  }
  .caixa {
    align-items: flex-start;
    cursor: pointer;
  }
  .caixa input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
