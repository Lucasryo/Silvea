<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado, somaMes } from '../dinheiro/mes';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { semRepasse } from '../repasses/sozinho';
  import { acertos, emUmaLinha, type Pasta } from './regra';
  import PopPasta from './PopPasta.svelte';

  /** O último mês fechado, já com os números dele: é o que o contador pede. */
  const mes = somaMes(mesDe(sessao.hoje), -1);
  const f = new Fonte(() => le<Pasta>(`/contador?mes=${mes}`));
  let so = $state(false);
  onMount(() => {
    void semRepasse().then((x) => (so = x));
    void f.busca();
    return vigia(['caixa', 'recibo', 'nota', 'repasse'], () => void f.busca());
  });
  const n = $derived(f.dado ? acertos(f.dado, so).length : 0);
  let abre = $state.raw<Origem | null>(null);
</script>

<button class="cartao carta" onclick={(e) => (abre = origemDe(e))}>
  <span class="pasta" aria-hidden="true"><i></i><i></i><i></i><b></b></span>
  <span class="cresce fala">
    <strong>Pasta do contador de {mesFalado(mes, sessao.hoje)}</strong>
    <small>{f.dado ? emUmaLinha(f.dado, sessao.hoje) : f.erro || 'Somando o mês'}</small>
  </span>
  {#if f.dado && (n || f.dado.entrou || f.dado.saiu)}<span class={['etiqueta', n ? 'atencao' : 'feito']}><Icone nome={n ? 'alerta' : 'certo'} t={13} />{n ? `${plural(n, 'coisa', 'coisas')} a acertar` : 'Pronta para mandar'}</span>{/if}
  <span class="vai"><Icone nome="dir" t={16} /></span>
</button>
{#if abre}<PopPasta {mes} pronta={f.dado} de={abre} onfecha={() => (abre = null)} />{/if}

<style>
  .cartao {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 68px;
    margin-bottom: 16px;
    padding: 10px 14px;
  }
  .fala {
    display: grid;
    min-width: 0;
  }
  strong {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .vai {
    color: var(--tinta-3);
  }
  /* A pasta de verdade: aba atrás, três folhas, frente. No toque as folhas sobem. */
  .pasta {
    position: relative;
    flex: none;
    width: 50px;
    height: 40px;
  }
  .pasta::before,
  .pasta b {
    content: '';
    position: absolute;
    inset: 7px 0 0;
    border-radius: 3px 6px 6px;
    background: color-mix(in srgb, var(--cor) 34%, #fff);
  }
  .pasta::after {
    content: '';
    position: absolute;
    left: 0;
    top: 3px;
    width: 20px;
    height: 6px;
    border-radius: 4px 5px 0 0;
    background: color-mix(in srgb, var(--cor) 34%, #fff);
  }
  .pasta b {
    inset: 15px 0 0;
    border-radius: 4px 4px 6px 6px;
    background: var(--cor);
    transform-origin: bottom;
    transition: transform 260ms var(--curva);
  }
  .pasta i {
    position: absolute;
    z-index: 0;
    left: 6px;
    right: 6px;
    top: 9px;
    height: 24px;
    border: 1px solid var(--linha-forte);
    border-radius: 3px;
    background: #fff;
    transition: transform 320ms var(--curva);
  }
  .pasta i:nth-child(2) {
    left: 9px;
    right: 4px;
    transform: translateY(1px);
  }
  .pasta i:nth-child(3) {
    left: 5px;
    right: 9px;
    transform: translateY(2px);
  }
  .cartao:hover .pasta b,
  .cartao:focus-visible .pasta b {
    transform: perspective(90px) rotateX(-22deg);
  }
  .cartao:hover .pasta i:nth-child(1) {
    transform: translateY(-9px) rotate(-3deg);
  }
  .cartao:hover .pasta i:nth-child(2) {
    transform: translateY(-6px) rotate(3deg);
  }
  .cartao:hover .pasta i:nth-child(3) {
    transform: translateY(-3px);
  }
  @media (max-width: 560px) {
    .cartao {
      flex-wrap: wrap;
      row-gap: 8px;
    }
    .fala {
      flex: 1 1 calc(100% - 100px);
      order: 1;
    }
    .pasta {
      order: 0;
    }
    .vai {
      order: 2;
    }
    .etiqueta {
      order: 3;
      margin-left: 64px;
    }
  }
</style>
