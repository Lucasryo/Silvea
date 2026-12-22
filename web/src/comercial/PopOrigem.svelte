<script lang="ts">
  import CampoReais from '../dinheiro/CampoReais.svelte';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { MESES } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Centavos } from '../nucleo/tipos';
  import type { Origem as Ponto } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { DaOrigem } from './tipos';

  /** A conta de uma origem: quanto custou cada pessoa que veio, e o que ela trouxe. */
  const { o, de, onfecha, onmudou }: { o: DaOrigem; de: Ponto; onfecha: () => void; onmudou: () => void } = $props();
  let valor = $state<Centavos | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const mes = $derived(sessao.hoje.slice(0, 7));
  const maior = $derived(Math.max(1, o.gasto ?? 0, o.recebido ?? 0));
  async function guarda(e: SubmitEvent, fecha: () => void): Promise<void> {
    e.preventDefault();
    if (valor === null || indo) return;
    indo = true;
    try {
      const grava = (versao?: number): Promise<{ versao: number }> => pede('PUT', `/origens/${o.origem_id}/gastos/${mes}`, { valor, ...(versao && { versao }) });
      const atual = await pede<{ versao: number } | null>('GET', `/origens/${o.origem_id}/gastos/${mes}`);
      await grava(atual?.versao);
      fecha();
      onmudou();
      avisos.mostra(`Gasto de ${MESES[Number(mes.slice(5)) - 1]} guardado`);
    } catch (x) {
      erro = recado(x);
    } finally {
      indo = false;
    }
  }
</script>

<Pop titulo={o.nome ?? 'Não disse como chegou'} sub="{plural(o.contatos, 'pessoa falou', 'pessoas falaram')}, {o.marcaram} marcaram, {o.vieram} vieram{o.desistiram ? ` e ${o.desistiram} desistiram` : ''}." {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="pilha">
      {#if o.custo_por_pessoa !== null}<p class="custo">{reais(o.custo_por_pessoa)}<small>para trazer cada pessoa que veio</small></p>{/if}
      {#if o.gasto !== null && (o.gasto || o.recebido)}
        <div class="par"><span class="linha larga">Gasto<b>{reais(o.gasto)}</b></span><Tubo p={o.gasto / maior} cor="var(--ambar)" alto={10} /></div>
        {#if o.recebido !== null}<div class="par"><span class="linha larga">Já entrou dessas pessoas<b>{reais(o.recebido)}</b></span><Tubo p={o.recebido / maior} alto={10} /></div>{/if}
      {/if}
      {#if o.origem_id && sessao.pode('VerIndicadores')}
        <form class="pilha" onsubmit={(e) => guarda(e, fecha)}>
          <CampoReais rotulo="Gasto de {MESES[Number(mes.slice(5)) - 1]}" {valor} onmuda={(v) => (valor = v)} apoio="Só para esta conta. Não lança nada no caixa." />
          {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
          <button class="bt tinta todo" disabled={valor === null || indo}>Guardar</button>
        </form>
      {:else if !o.origem_id}<p class="apoio">Pergunte "como você soube da gente?" e escolha a origem nos dados do contato.</p>{/if}
    </div>
  {/snippet}
</Pop>

<style>
  .custo {
    font-size: 23px;
    font-weight: 600;
    letter-spacing: -0.03em;
  }
  small {
    display: block;
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
    color: var(--tinta-2);
  }
  .par {
    display: grid;
    gap: 6px;
    font-size: 13px;
  }
  b {
    font-weight: 600;
  }
</style>
