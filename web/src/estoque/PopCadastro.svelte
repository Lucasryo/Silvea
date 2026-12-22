<script lang="ts">
  import type { ItemEstoque } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';

  const { item = null, de, onfecha, onmudou }: { item?: ItemEstoque | null; de: Origem; onfecha: () => void; onmudou: (i: ItemEstoque, novo: boolean) => void } = $props();
  const JEITOS = [['caixa', 'caixas'], ['pacote', 'pacotes'], ['frasco', 'frascos'], ['unidade', 'unidades'], ['rolo', 'rolos'], ['ampola', 'ampolas']] as const;
  // svelte-ignore state_referenced_locally
  let f = $state({ nome: item?.nome ?? '', unidade: item?.unidade ?? 'caixa', unidades: item?.unidades ?? 'caixas', passo: item?.passo ?? 1, entrega_dias: item?.entrega_dias ?? 7 });
  let erro = $state('');
  let indo = $state(false);
  const id = uuid7();
  async function guarda(corpo: object, fecha: () => void): Promise<void> {
    if (f.nome.trim().length < 2) return void (erro = 'Escreva o nome do item.');
    indo = true;
    erro = '';
    try {
      const n = item ? await pede<ItemEstoque>('PATCH', `/estoque/itens/${item.id}`, { versao: item.versao, ...corpo }) : await pede<ItemEstoque>('POST', '/estoque/itens', { id, ...corpo }, { repete: true });
      const era = item;
      fecha();
      onmudou(n, !era);
      if (era && !n.ativo) avisos.mostra(`${n.nome} saiu da lista.`, () => void pede<ItemEstoque>('PATCH', `/estoque/itens/${n.id}`, { versao: n.versao, ativo: true }).then((x) => onmudou(x, false), (e: unknown) => avisos.ruim(recado(e))));
      else avisos.mostra(era ? `${n.nome} guardado.` : `${n.nome} está na lista. Agora dê a primeira entrada.`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop titulo={item ? 'Ajustar o item' : 'Item novo'} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void guarda({ ...f, nome: f.nome.trim() }, fecha); }}>
      <label class="campo"><span>Nome</span><input class="entrada" maxlength="80" data-foco bind:value={f.nome} placeholder="Luva M" /></label>
      <div class="campo"><span>Conta em</span><div class="linha quebra" role="radiogroup" aria-label="Conta em">{#each JEITOS as [u, us] (u)}<button type="button" class="pilula" role="radio" aria-checked={f.unidade === u} onclick={() => { f.unidade = u; f.unidades = us; }}>{us}</button>{/each}</div></div>
      <div class="par">
        <label class="campo"><span>O fornecedor vende de</span><input class="entrada" type="number" min="1" max="100000" bind:value={f.passo} /><small>em {f.passo} {f.unidades}</small></label>
        <label class="campo"><span>Dias para chegar</span><input class="entrada" type="number" min="0" max="180" bind:value={f.entrega_dias} /><small>depois do pedido</small></label>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <button class="bt tinta todo" disabled={indo}>{item ? 'Guardar' : 'Criar o item'}</button>
      {#if item}<button type="button" class="bt solto todo" disabled={indo} onclick={() => guarda({ ativo: false }, fecha)}>Não usamos mais este item</button>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  .par {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
</style>
