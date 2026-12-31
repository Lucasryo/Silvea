<script lang="ts">
  import type { Snippet } from 'svelte';
  import { flip } from 'svelte/animate';
  import { prefersReducedMotion } from 'svelte/motion';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import Chave from '../modulos/Chave.svelte';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { avisosDoSite, CABEM, cartaoDe, doSite } from './noSite';
  import { posso } from './posso.svelte';
  import type { Recurso } from './recursos';

  /** Os cartões do site como estão no ar, e ao lado quem aparece, em que ordem e com qual em destaque. Tocou, o site já mudou. */
  interface Props { planos: Plano[]; casas: ClinicaDaPlataforma[]; onplano: (p: Plano) => void; onplanos: (l: Plano[]) => void; /** Quem está no plano e quanto entra. */ conta: (p: Plano) => { t: string; s: string }; children?: Snippet }
  const { planos, casas, onplano, onplanos, conta, children }: Props = $props();
  const manda = $derived(posso('cobranca'));
  const la = $derived(doSite(planos));
  const fora = $derived(planos.filter((p) => !p.no_site));
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  const aberto = $derived(planos.find((p) => p.id === pop?.id));
  let indo = $state(false);
  let recursos = $state.raw<Recurso[]>([]);
  void le<{ itens: Recurso[] }>('/plataforma/recursos').then((r) => (recursos = r.itens), () => undefined);
  const falta = $derived(avisosDoSite(planos, recursos.filter((r) => r.alcance === 'nenhuma'), (m) => recursos.find((r) => r.id === m)?.nome ?? m));

  async function poe(ids: string[], destaque: string | null, diz: string, volta = true): Promise<void> {
    const antes = { ids: la.map((p) => p.id), destaque: la.find((p) => p.destaque)?.id ?? null };
    indo = true;
    try {
      const r = await pede<{ itens: Plano[] }>('PUT', '/plataforma/site/planos', { planos: ids.map((id) => ({ id, versao: planos.find((p) => p.id === id)!.versao })), destaque: destaque !== null && ids.includes(destaque) ? destaque : null }, { repete: false });
      onplanos(r.itens);
      avisos.mostra(diz, volta ? () => void poe(antes.ids, antes.destaque, 'O site voltou a como estava.', false) : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await le<{ itens: Plano[] }>('/plataforma/planos').then((r) => onplanos(r.itens), () => undefined);
    }
    indo = false;
  }
  const destaque = $derived(la.find((p) => p.destaque)?.id ?? null);
  function anda(p: Plano, i: number, d: number): void {
    const ids = la.map((x) => x.id);
    ids.splice(i, 1);
    ids.splice(i + d, 0, p.id);
    void poe(ids, destaque, `${p.nome} é o ${i + d + 1}º no site.`);
  }
  const diz = (p: Plano): string => `${p.preco > 0 ? `${reais(p.preco)} por mês` : 'Sem preço'}, ${p.usuarios_ate === null ? 'pessoas sem limite' : p.usuarios_ate === 1 ? '1 pessoa' : `até ${p.usuarios_ate} pessoas`}${p.usuarios_ate !== null && p.pessoa_a_mais !== null ? `, e ${reais(p.pessoa_a_mais)} cada uma a mais` : ''}. ${p.fora.length ? `Leva todos os recursos menos ${p.fora.length}.` : 'Leva todos os recursos.'}`;
</script>

{#if falta.length}<ul class="falta">{#each falta as f (f.t)}<li><span class="cresce">{f.t}</span>{#if f.h}<a class="bt" href="#{f.h}">Acertar</a>{/if}</li>{/each}</ul>{/if}
<ul class="lista" aria-label="Planos no site" aria-busy={indo}>
  {#each [...la, ...fora] as p, i (p.id)}
    <li class={{ fora: !p.no_site }} animate:flip={{ duration: prefersReducedMotion.current ? 0 : 280 }}>
      {#if manda && p.no_site && la.length > 1}<span class="setas"><button class="bt so solto" aria-label="Pôr {p.nome} antes" disabled={indo || i === 0} onclick={() => anda(p, i, -1)}><Icone nome="cima" /></button><button class="bt so solto" aria-label="Pôr {p.nome} depois" disabled={indo || i === la.length - 1} onclick={() => anda(p, i, 1)}><Icone nome="baixo" /></button></span>{/if}
      <span class="cresce"><b>{p.nome}</b><small>{diz(p)}</small></span>
      {const dela = $derived(conta(p))}<span class="conta"><b>{dela.t}</b><small>{dela.s}</small></span>
      {#if p.no_site}{#if manda}<button class="pilula" aria-pressed={p.destaque} disabled={indo} onclick={() => void poe(la.map((x) => x.id), p.destaque ? null : p.id, p.destaque ? 'Nenhum plano em destaque.' : `${p.nome} em destaque no site.`)}>Destaque</button>{:else if p.destaque}<span class="etiqueta">Destaque</span>{/if}{/if}
      <button class="bt" aria-label="{manda ? 'Mudar' : 'Ver'} o plano {p.nome}" onclick={(e) => (pop = { id: p.id, de: origemDe(e) })}>{manda ? 'Mudar' : 'Ver'}</button>
      {#if manda}<Chave nome="{p.nome} no site" on={p.no_site} espera={indo} onmuda={() => {
        if (indo) return;
        if (p.no_site && la.length === 1) return void avisos.ruim('O site precisa de pelo menos um plano.');
        if (!p.no_site && la.length >= CABEM) return void avisos.ruim(`No site cabem ${CABEM} planos. Tire um antes.`);
        void (p.no_site ? poe(la.filter((x) => x.id !== p.id).map((x) => x.id), destaque, `${p.nome} saiu do site. Quem está nele continua.`) : poe([...la.map((x) => x.id), p.id], destaque, `${p.nome} já está no site.`));
      }} />{:else}<span class="etiqueta">{p.no_site ? 'No site' : 'Fora do site'}</span>{/if}
    </li>
  {/each}
</ul>
<p class="apoio">O que está ligado aparece no site, na abertura e em Meu plano, nesta ordem. Desligar é parar de vender: a clínica que está no plano continua nele.</p>
{@render children?.()}
<h2>Como está no site</h2>
{#await import('./CartaoDoSite.svelte') then { default: CartaoDoSite }}<CartaoDoSite planos={la.map(cartaoDe)} />{/await}
{#if pop && aberto}{#await import('./PopPlano.svelte') then { default: PopPlano }}{#key pop!.id}<PopPlano p={aberto!} {planos} suas={casas.filter((c) => c.plano.id === aberto!.id && c.situacao !== 'encerrada')} de={pop!.de} onfecha={() => (pop = null)} {onplano} />{/key}{/await}{/if}

<style>
  .falta,
  .lista {
    margin-bottom: 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .falta {
    border-color: transparent;
    background: var(--atencao-suave);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    min-height: 60px;
    padding: 8px 14px;
  }
  .falta li {
    min-height: 52px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .lista .cresce {
    min-width: 170px;
  }
  .conta {
    min-width: 130px;
    text-align: right;
  }
  .setas {
    display: flex;
    margin-left: -8px;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 760px) {
    /* A chave fica no fim da primeira linha, e os botões descem juntos. */
    .lista .cresce {
      min-width: 140px;
    }
    .lista li > :global(button[role='switch']) {
      order: 1;
    }
    .lista li > :is(.pilula, .bt, .etiqueta) {
      order: 2;
    }
    .conta {
      order: 3;
      min-width: 0;
      margin-left: auto;
    }
  }
  .fora b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  h2 {
    margin: 24px 0 10px;
    font-size: 15px;
    font-weight: 600;
  }
</style>
