<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Espera from '../pecas/novas/Espera.svelte';
  import BannerEmMiniatura from './BannerEmMiniatura.svelte';
  import { LUGAR, noAr, type Banner, type Banners, type Cupons } from './cupons';
  import { noSite } from './noSite';
  import PopBanner from './PopBanner.svelte';

  /** O que o site anuncia: uma faixa no alto e uma janela de entrada. Quem visita vê em até um minuto. */
  const { planos, dono }: { planos: Plano[]; dono: boolean } = $props();
  const f = new Fonte<Banners>(() => '/plataforma/banners');
  const cupons = new Fonte<Cupons>(() => '/plataforma/cupons');
  void f.olha();
  void cupons.olha();
  let pop = $state.raw<{ lugar: Banner['lugar']; de: Origem } | null>(null);
  const aberto = $derived(f.v?.itens.find((b) => b.lugar === pop?.lugar));
  const semPreco = $derived(planos.filter((p) => noSite(p.id) && p.preco <= 0));
  const cupomDe = (b: Banner): Cupons['itens'][number] | undefined => cupons.v?.itens.find((c) => c.id === b.cupom_id);
</script>

<div class="pagina-p">
  <Espera {f} n={4} />
  {#if f.v}
    {#if semPreco.length || !f.v.aberta}
      <ul class="falta">
        {#if semPreco.length}<li><span class="cresce">{semPreco.length === 1 ? `O plano ${semPreco[0]!.nome} está sem preço` : 'Há planos sem preço'}, e o site não mostra quanto custa.</span><a class="bt" href="#planos">Pôr o preço</a></li>{/if}
        {#if !f.v.aberta}<li><span class="cresce">{f.v.porta === 'aberta' ? 'A porta está aberta, mas a cobrança está desligada ou as vagas de hoje acabaram: o site pede o contato em vez de vender.' : 'A porta não está aberta: o botão do site ainda não vende sozinho.'}</span><a class="bt" href={f.v.porta === 'aberta' ? '#provedores' : '#abertura'}>{f.v.porta === 'aberta' ? 'Ver a cobrança' : 'Ver a porta'}</a></li>{/if}
      </ul>
    {/if}
    <div class="dupla">
      {#each f.v.itens as b, i (b.lugar)}{const e = $derived(noAr(b))}
        <section class="sobe" style:--i={i} aria-labelledby={b.lugar}>
          <BannerEmMiniatura {b} cupom={cupomDe(b)} />
          <div class="linha larga"><h2 id={b.lugar}>{LUGAR[b.lugar].t}</h2><span class={['etiqueta', e.tom]}>{e.t}</span></div>
          <p class="apoio">{LUGAR[b.lugar].faz}</p>
          {#if dono}<button class={['bt', { tinta: !b.ligado }]} onclick={(ev) => (pop = { lugar: b.lugar, de: origemDe(ev) })}>{b.ligado ? 'Mudar' : 'Escrever e ligar'}</button>{/if}
        </section>
      {/each}
    </div>
    {#if !dono}<p class="apoio">Só quem é dono muda o que o site anuncia.</p>{/if}
    {#if pop && aberto}<PopBanner b={aberto} cupons={cupons.v?.itens ?? []} de={pop.de} onfecha={() => (pop = null)} onvelho={f.olha} onmudou={(n) => (f.v = { ...f.v!, itens: f.v!.itens.map((x) => (x.lugar === n.lugar ? n : x)) })} />{/if}
  {/if}
</div>

<style>
  .falta {
    margin-bottom: 22px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .falta li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    padding: 10px 14px;
  }
  .falta .cresce {
    min-width: 220px;
  }
  .falta li + li {
    border-top: 1px solid var(--linha);
  }
  .dupla {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 340px), 1fr));
    gap: 28px;
    max-width: 1040px;
  }
  section {
    display: grid;
    align-content: start;
    justify-items: start;
    gap: 8px;
  }
  .linha {
    width: 100%;
    margin-top: 6px;
  }
  h2 {
    font-size: 15px;
    font-weight: 600;
  }
</style>
