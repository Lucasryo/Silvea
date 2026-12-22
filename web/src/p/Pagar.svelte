<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { diaCheio } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import type { Orcamento } from './tipos';

  /** A próxima parcela. No celular o caminho é copiar e colar no banco; o QR fica para quem abre no computador. */
  const { a, clinica }: { a: NonNullable<Orcamento['a_pagar']>; clinica: string } = $props();
  let copiou = $state(false);
  let erro = $state('');
  let campo = $state<HTMLInputElement>();
  async function copia(): Promise<void> {
    try {
      await navigator.clipboard.writeText(a.pix!.codigo);
      copiou = true;
      navigator.vibrate?.(30);
    } catch {
      campo?.select();
      erro = 'Segure o dedo no código e escolha copiar.';
    }
  }
</script>

<section class="pagar sobe" aria-labelledby="t-pg">
  <p id="t-pg" class="apoio">{a.parcela && (a.parcelas ?? 1) > 1 ? `Parcela ${a.parcela} de ${a.parcelas}` : 'A pagar'}, até {diaCheio(a.vence_em)}</p>
  <p class="valor">{reais(a.valor)}</p>
  {#if a.pix}
    <button class="bt tinta todo" onclick={copia}><Icone nome={copiou ? 'certo' : 'copia'} />{copiou ? 'Copiado' : 'Copiar o Pix'}</button>
    <p class="apoio" role="status">{copiou ? `Agora abra o seu banco, escolha Pix copia e cola e confira o nome: ${a.pix.nome}.` : `Vai direto para ${a.pix.nome}, sem taxa.`}</p>
    {#if erro}<p class="dica" role="alert">{erro}</p><input bind:this={campo} class="entrada" aria-label="Código do Pix" readonly value={a.pix.codigo} onfocus={(e) => e.currentTarget.select()} />{/if}
    <details><summary>Pagar com outro celular<Icone nome="baixo" t={18} /></summary><svg viewBox="-2 -2 {a.pix.qr.lado + 4} {a.pix.qr.lado + 4}" role="img" aria-label="QR do Pix de {reais(a.valor)}" shape-rendering="crispEdges"><path d={a.pix.qr.traco} /></svg></details>
    <p class="miudo">Depois de pagar, a {clinica} confere e esta parcela sai daqui.</p>
  {:else}<p class="apoio">A {clinica} combina com você como pagar.</p>{/if}
</section>

<style>
  .pagar {
    display: grid;
    gap: 10px;
    margin: 0 -8px;
    padding: 18px 20px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  .valor {
    font-size: 2.2em;
    font-weight: 650;
    letter-spacing: -0.03em;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }
  .dica {
    font-weight: 600;
  }
  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 44px;
    cursor: pointer;
  }
  summary :global(svg) {
    width: 18px;
    margin: 0;
    transition: transform 220ms var(--curva);
  }
  summary::-webkit-details-marker {
    display: none;
  }
  [open] > summary :global(svg) {
    transform: rotate(180deg);
  }
  svg {
    display: block;
    width: min(100%, 240px);
    margin: 4px auto 8px;
  }
</style>
