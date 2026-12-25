<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { duracao } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Puxador from '../pecas/novas/Puxador.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { fica, piso, type Conta, type Servico } from './regra';

  /** O preço e o tempo de um serviço, lado a lado com o que ele custa. Só simula: o preço se muda na lista de serviços. */
  const { s, k, de, onfecha }: { s: Servico; k: Conta; de: Origem; onfecha: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let preco = $state(s.preco ?? 0);
  // svelte-ignore state_referenced_locally
  let minutos = $state(s.minutos);
  const p = $derived(piso(k, minutos));
  const sobra = $derived(fica(k, preco, minutos) ?? 0);
  const sala = $derived(k.minutos ? Math.round((k.casa * minutos) / k.minutos) : 0);
  const vai = $derived(Math.round((preco * k.vai) / 10_000));
  // svelte-ignore state_referenced_locally
  const teto = Math.max(10_000, Math.ceil((Math.max(s.preco ?? 0, piso(k, s.minutos) ?? 0) * 2) / 1000) * 1000);
  const mexeu = $derived(preco !== s.preco || minutos !== s.minutos);
  const parte = (v: number): string => `${Math.max(0, Math.min(100, (v * 100) / Math.max(1, preco)))}%`;
</script>

<Pop titulo={s.nome} sub={sobra < 0 ? `Perde ${reais(-sobra)} a cada vez` : `Sobram ${reais(sobra)} a cada vez`} {de} largura={420} {onfecha}>
  {#snippet children()}
    <div class="pilha">
      <div class="barra" role="img" aria-label="De {reais(preco)}: {reais(sala)} pagam a sala, {reais(vai)} vão junto, {sobra < 0 ? `faltam ${reais(-sobra)}` : `sobram ${reais(sobra)}`}"><i class="sala" style:width={parte(sala)}></i><i class="vai" style:width={parte(vai)}></i><i class="sobra" style:width={parte(sobra)}></i></div>
      <dl>
        <div><dt><i class="sala"></i>{duracao(minutos)} de sala</dt><dd>{reais(sala)}</dd></div>
        <div><dt><i class="vai"></i>Taxa, material, repasse e imposto</dt><dd>{reais(vai)}</dd></div>
        <div class={{ ruim: sobra < 0 }}><dt><i class={sobra < 0 ? 'furo' : 'sobra'}></i>{sobra < 0 ? 'Falta' : 'Sobra'}</dt><dd>{reais(Math.abs(sobra))}</dd></div>
      </dl>
      <Puxador rotulo="Preço" diz={reais(preco)} min={0} max={teto} passo={500} foco bind:v={preco} />
      <Puxador rotulo="Tempo" diz={duracao(minutos)} min={5} max={Math.max(120, s.minutos * 2)} passo={5} bind:v={minutos} />
      {#if p !== null}<p class="apoio">Em {duracao(minutos)}, abaixo de <b>{reais(p)}</b> a clínica paga para atender.</p>{/if}
      <div class="linha"><button class="bt" disabled={!mexeu} onclick={() => ([preco, minutos] = [s.preco ?? 0, s.minutos])}>Voltar como está</button><button class="bt" onclick={() => rota.vai('/servicos')}>Mudar o preço na lista</button></div>
    </div>
  {/snippet}
</Pop>

<style>
  .barra {
    display: flex;
    gap: 2px;
    height: 14px;
    overflow: hidden;
    border-radius: 7px;
    background: var(--linha);
  }
  .barra i {
    transition: width 220ms var(--curva);
  }
  .sala {
    background: var(--tinta-2);
  }
  .vai {
    background: var(--linha-forte);
  }
  .sobra {
    background: var(--cor);
  }
  .furo {
    background: var(--critico);
  }
  dl {
    margin: 0;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 5px 0;
  }
  dt {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
  }
  dt i {
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  dd {
    margin: 0;
    font-weight: 550;
    font-variant-numeric: tabular-nums;
  }
  .ruim,
  .ruim dt {
    color: var(--critico);
  }
</style>
