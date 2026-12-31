<script lang="ts">
  import { onMount } from 'svelte';
  import { pede } from '../nucleo/api';
  import { Fonte } from '../nucleo/fonte.svelte';
  import Espera from '../pecas/novas/Espera.svelte';
  import { posso } from './posso.svelte';
  import { confere, oQueVale, emOrdem, resume, type Venda } from './venda';

  /** Está tudo pronto para vender? Uma linha por coisa, com o botão que resolve. O que impede a compra vem primeiro. */
  const f = new Fonte<Venda>(() => '/plataforma/venda');
  let conferindo = $state(false);
  /** Pergunta ao Stripe se a chave ainda serve, sem mudar nem cobrar nada lá. Só o dono pode, e os outros veem a última resposta. */
  async function olha(): Promise<void> {
    await f.olha();
    if (!posso('equipe') || !f.v?.cobranca?.ligada) return;
    conferindo = true;
    await pede('POST', '/plataforma/provedores/cobranca/provar', {}, { repete: false }).catch(() => {});
    await f.olha();
    conferindo = false;
  }
  onMount(() => void olha());
  const linhas = $derived(f.v ? emOrdem(confere(f.v, oQueVale(f.v))) : []);
  const r = $derived(resume(linhas));
  const DIZ = { para: 'Impede a compra', olha: 'Falta', certo: 'Certo' };
</script>

<div class="pagina-p">
  <Espera {f} n={8} />
  {#if f.v}
    <div class="alto"><div class="cresce" role="status"><h2>{r.t}</h2><p>{r.s}</p></div><button class="bt" disabled={conferindo} onclick={olha}>{conferindo ? 'Conferindo' : 'Conferir de novo'}</button></div>
    <ul>{#each linhas as l (l.id)}<li class={l.tom}><span class={['etiqueta', { critico: l.tom === 'para', atencao: l.tom === 'olha', feito: l.tom === 'certo' }]}>{DIZ[l.tom]}</span><span class="cresce"><b>{l.t}</b><small>{l.s}</small></span>{#if l.ir && (l.ir.h !== 'provedores' || posso('equipe'))}<a class={['bt', { solto: l.tom === 'certo' }]} href="#{l.ir.h}">{l.ir.t}</a>{/if}</li>{/each}</ul>
  {/if}
</div>

<style>
  .pagina-p {
    max-width: 960px;
  }
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 24px;
    margin-bottom: 20px;
  }
  .alto .cresce {
    min-width: 240px;
  }
  h2 {
    font-size: clamp(22px, 2.6vw, 30px);
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  .alto p {
    margin-top: 6px;
    color: var(--tinta-2);
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  li {
    display: grid;
    grid-template-columns: 128px minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px 16px;
    min-height: 60px;
    padding: 10px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li .etiqueta {
    justify-self: start;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    max-width: 68ch;
    color: var(--tinta-2);
    font-size: 13.5px;
    line-height: 1.45;
  }
  @media (max-width: 760px) {
    li {
      grid-template-columns: minmax(0, 1fr);
      padding: 14px 16px;
    }
    li .bt {
      justify-self: start;
    }
    li .solto {
      display: none;
    }
  }
</style>
