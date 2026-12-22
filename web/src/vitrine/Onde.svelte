<script lang="ts">
  import { onMount } from 'svelte';
  import type Corpo from '../corpo/Corpo.svelte';
  import type { Exame } from '../nucleo/tipos';
  import { dia } from './dia.svelte';

  /** O corpo pesa mais que a página inteira. Ele só vem quando a pessoa chega perto; com economia de dados, só se pedir. */
  let Peca = $state.raw<typeof Corpo | null>(null);
  let falhou = $state(false);
  let espera = $state((navigator as { connection?: { saveData?: boolean } }).connection?.saveData ?? false);
  let exame = $state.raw<Exame>({});
  function busca(): void {
    espera = falhou = false;
    import('../corpo/Corpo.svelte').then((m) => (Peca = m.default), () => (falhou = true));
  }
  onMount(() => void (espera || busca()));
  const doTexto = $derived(!dia.marcas.length && /joelho direito/i.test(dia.texto));
  function marca(): void {
    const m = { id: crypto.randomUUID(), regiao: 'joelho', lado: 'direito', tipo: 'Pontada', forca: 6, desde: null, nota: null };
    dia.faz('corpo', 'Joelho, lado direito, marcado no corpo', () => (dia.marcas = [m, ...dia.marcas]), () => (dia.marcas = dia.marcas.filter((x) => x.id !== m.id)));
  }
</script>

<div class="caixa">
  {#if doTexto}<p class="veio sobe"><span>Da consulta: <b>dor no joelho direito</b></span><button class="bt" onclick={marca}>Marcar no corpo</button></p>{/if}
  {#if Peca}<Peca marcas={dia.marcas} {exame} onmarcas={(m) => { const antes = dia.marcas; dia.faz('corpo', m.length < antes.length ? 'Marca tirada do corpo' : m.length > antes.length ? 'Lugar marcado no corpo' : 'Marca do corpo mudada', () => (dia.marcas = m), () => (dia.marcas = antes)); }} onexame={(x) => (exame = x)} />
  {:else}<div class="vem">{#if espera || falhou}<p class="apoio">{falhou ? 'O corpo não veio. Confira a internet.' : 'O corpo em 3D pesa perto de 300 KB.'}</p><button class="bt" onclick={busca}>{falhou ? 'Tentar de novo' : 'Mostrar o corpo'}</button>{:else}<p class="apoio">Montando o corpo</p>{/if}</div>{/if}
</div>

<style>
  .caixa {
    padding: 16px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    box-shadow: var(--sombra);
  }
  .veio {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 14px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .vem {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    min-height: 620px;
  }
  @media (max-width: 760px) {
    .caixa {
      padding: 14px 12px;
    }
  }
</style>
