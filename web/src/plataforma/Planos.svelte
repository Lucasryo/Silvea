<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Quem from '../pecas/novas/Quem.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import { cabem, paga, precoReal } from './dados';
  import { le } from '../nucleo/api';
  import { difere, dizDifere } from './noSite';
  import { posso } from './posso.svelte';

  /** O que cada plano custa, leva e traz por mês, e quem está perto de não caber. */
  interface Props { planos: Plano[]; casas: ClinicaDaPlataforma[]; onplano: (p: Plano) => void; criar: Origem | null; onfechou: () => void }
  const { planos, casas, onplano, criar, onfechou }: Props = $props();
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  const soma = (v: ClinicaDaPlataforma[]): number => v.reduce((t, c) => t + precoReal(c, planos), 0);
  const doPlano = $derived(planos.map((p) => { const suas = casas.filter((c) => c.plano.id === p.id && c.situacao !== 'encerrada'); return { p, suas, entra: soma(suas.filter(paga)), vem: suas.filter((c) => c.situacao === 'implantacao') }; }));
  const mes = $derived(doPlano.reduce((t, l) => t + l.entra, 0));
  const vem = $derived(doPlano.reduce((t, l) => t + soma(l.vem), 0));
  const cheias = $derived(casas.map((c) => ({ c, ate: cabem(c, planos.find((p) => p.id === c.plano.id)?.usuarios_ate) ?? 0 })).filter((x) => x.ate > 1 && x.c.usuarios >= x.ate * 0.8 && x.c.situacao !== 'encerrada' && x.c.situacao !== 'suspensa').sort((a, b) => b.c.usuarios / b.ate - a.c.usuarios / a.ate));
  /** O primeiro plano acima em que a clínica fica folgada. */
  const sobe = (c: ClinicaDaPlataforma): string => planos.find((p) => p.usuarios_ate === null || (p.id !== c.plano.id && p.usuarios_ate + c.a_mais > c.usuarios * 1.25))?.nome ?? '';
  const aberto = $derived(planos.find((p) => p.id === pop?.id));
  const foge = $derived(planos.some((p) => difere(p)));
  /** O nome de cada recurso só desce quando há diferença para contar. */
  let nomes = $state.raw<Map<string, string> | null>(null);
  $effect(() => {
    if (foge && !nomes) void le<{ itens: { id: string; nome: string }[] }>('/plataforma/recursos').then((r) => (nomes = new Map(r.itens.map((x) => [x.id, x.nome]))), () => (nomes = new Map()));
  });
</script>

<div class="pagina-p pilha">
  <Tabela nome="Planos">
    {#snippet alto()}<th>Plano</th><th class="num">Por mês</th><th>Pessoas</th><th>Recursos</th><th>Clínicas</th><th class="num">Entra por mês</th>{/snippet}
    {#snippet linhas()}{#each doPlano as l (l.p.id)}<tr class="toca" data-id={l.p.id} onclick={naLinha((e) => (pop = { id: l.p.id, de: origemDe(e) }))}><td class="um"><Quem nome={l.p.nome} onabre={(e) => (pop = { id: l.p.id, de: origemDe(e) })} /></td><td class="num larga">{reais(l.p.preco)}</td><td class="larga">{l.p.usuarios_ate === null ? 'Sem limite' : `Até ${l.p.usuarios_ate}`}{#if l.p.pessoa_a_mais !== null && l.p.usuarios_ate !== null}<small>{reais(l.p.pessoa_a_mais)} cada uma a mais</small>{/if}</td><td class="larga">{l.p.fora.length ? `Todos menos ${l.p.fora.length}` : 'Todos'}</td><td class="tres">{plural(l.suas.length, 'clínica', 'clínicas')}{l.vem.length ? `, ${l.vem.length} chegando` : ''}</td><td class="num dois">{reais(l.entra)}</td></tr>{#if nomes && difere(l.p)}<tr class="foge"><td class="inteira" colspan="6"><div class="linha"><p class="cresce" role="status"><b>Diferente do site.</b> {dizDifere(l.p, (m) => nomes!.get(m) ?? m)}</p><button class="bt" aria-label="{posso('cobranca') ? 'Acertar' : 'Ver'} o plano {l.p.nome}" onclick={(e) => (pop = { id: l.p.id, de: origemDe(e) })}>{posso('cobranca') ? 'Acertar' : 'Ver'}</button></div></td></tr>{/if}{/each}{/snippet}
  </Tabela>
  <p><b>{reais(mes)} por mês</b> <span class="apoio">de quem já está ativo, com os valores combinados. {vem ? `Mais ${reais(vem)} por mês quando quem está chegando ficar ativo. ` : ''}É o contratado, não o que já foi pago.</span></p>
  {#if cheias.length}
    <h2>Perto do limite de pessoas</h2>
    <Tabela nome="Perto do limite de pessoas">
      {#snippet alto()}<th>Clínica</th><th>Pessoas</th><th>Plano de agora</th><th>Onde cabe com folga</th>{/snippet}
      {#snippet linhas()}{#each cheias as { c, ate } (c.id)}<tr><td class="um"><b>{c.nome}</b></td><td class="dois">{c.usuarios} de {ate}</td><td class="tres">{c.plano.nome}</td><td class="quatro">{sobe(c)}</td></tr>{/each}{/snippet}
    </Tabela>
  {/if}
</div>
{#if criar || (pop && aberto)}{#await import('./PopPlano.svelte') then { default: PopPlano }}{#key criar ? '' : pop!.id}<PopPlano p={criar ? null : aberto!} {planos} suas={criar ? [] : casas.filter((c) => c.plano.id === aberto!.id && c.situacao !== 'encerrada')} de={criar ?? pop!.de} onfecha={() => { pop = null; onfechou(); }} {onplano} />{/key}{/await}{/if}

<style>
  /* Mora colada na linha do plano de que fala. */
  .foge,
  .foge:hover {
    background: var(--atencao-suave);
  }
  .foge td {
    padding-block: 8px;
    white-space: normal;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  h2 {
    margin-top: 14px;
    font-size: 15px;
  }
</style>
