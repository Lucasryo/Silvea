<script lang="ts">
  import { onMount } from 'svelte';
  import type { Plano } from '../gestao/tipos';
  import { LIMITES, parte, so, type IdLimite } from '../ligacoes/limites';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { ondeCabe } from './dados';
  import type { Perto } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';

  /** Quem está chegando no fim do plano, que é conversa e não bloqueio, e o que cabe em cada plano. */
  const { aba, planos, onplano, onclinica }: { aba: 'perto' | 'planos'; planos: Plano[]; onplano: (p: Plano) => void; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<{ itens: Perto[] }>(() => '/plataforma/limites/perto');
  onMount(() => void f.olha());
  /** Uma linha por clínica, a mais apertada primeiro. */
  const casas = $derived([...Map.groupBy(f.v?.itens ?? [], (x) => x.clinica.id).values()].map((l) => l.sort((a, b) => b.usado / b.teto - a.usado / a.teto)).sort((a, b) => b[0]!.usado / b[0]!.teto - a[0]!.usado / a[0]!.teto));
  const passaram = $derived(casas.filter((l) => l[0]!.usado >= l[0]!.teto).length);
  /** Só para gente: o resto se resolve combinando outro número com a clínica. */
  const sobe = (l: Perto[]): string => { const g = l.find((x) => x.id === 'pessoas'); const p = g && ondeCabe(planos, g.usado); return p && p.nome !== g.plano ? ` Cabe com folga no ${p.nome}.` : ''; };
  const nome = (id: IdLimite): string => LIMITES[id]?.t ?? id;
</script>

<Faixa><Abas nome="Limites" opcoes={[{ v: 'perto', t: 'Perto do fim', ...(casas.length ? { n: casas.length } : {}) }, { v: 'planos', t: 'Por plano' }]} valor={aba} onmuda={(x) => (location.hash = x === 'planos' ? 'limites/planos' : 'limites')} naFaixa /></Faixa>
<div class="pagina-p">
  {#if aba === 'planos'}{#await import('./LimitesDosPlanos.svelte') then { default: LimitesDosPlanos }}<LimitesDosPlanos {planos} {onplano} />{/await}
  {:else}
    <Espera {f} n={5} />
    {#if f.v && !casas.length}<Vazio titulo="Todas com folga" texto="Quando uma clínica passar de 80% de um limite, ela aparece aqui para vocês conversarem antes de faltar." />
    {:else if f.v}
      <p class="frase">{plural(casas.length, 'clínica está', 'clínicas estão')} perto do fim do plano{passaram ? `, e ${plural(passaram, 'já chegou', 'já chegaram')}` : ''}. <span class="apoio">Nenhuma parou de atender: limite não alcança consulta, receita nem caixa.</span></p>
      <ul>{#each casas as l, i (l[0]!.clinica.id)}<li class="sobe" style:--i={i}>
        <span class="quem"><b>{l[0]!.clinica.nome}</b>{#if l[0]!.plano}<small>Plano {l[0]!.plano}.{sobe(l)}</small>{/if}</span>
        <div class="contas">{#each l as x (x.id)}<div class="conta"><span>{nome(x.id)}</span><span class={['num', { cheio: x.usado >= x.teto }]}><b>{so(x.id, x.usado)}</b> de {so(x.id, x.teto)}</span><i class={{ cheio: x.usado >= x.teto }}><u style:--p={parte(x.usado, x.teto)}></u></i></div>{/each}</div>
        <button class="bt" onclick={() => onclinica(l[0]!.clinica.id)}>Ver na ficha</button>
      </li>{/each}</ul>
    {/if}
  {/if}
</div>

<style>
  .frase {
    max-width: 72ch;
    margin-bottom: 18px;
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }
  .frase span {
    font-weight: 400;
    letter-spacing: 0;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  li {
    display: grid;
    grid-template-columns: minmax(150px, 1fr) minmax(0, 2.4fr) auto;
    align-items: center;
    gap: 24px;
    padding: 14px 16px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .quem b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .contas {
    display: grid;
    gap: 12px;
  }
  .conta {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 5px 12px;
  }
  .num b {
    font-weight: 600;
  }
  .num.cheio {
    color: var(--atencao);
  }
  i {
    grid-column: 1 / 3;
    height: 6px;
    border-radius: 3px;
    background: var(--linha);
    overflow: hidden;
  }
  u {
    display: block;
    height: 100%;
    background: var(--cor);
    transform: scaleX(var(--p));
    transform-origin: 0;
  }
  i.cheio u {
    background: var(--atencao);
  }
  @media (max-width: 760px) {
    li {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 12px;
    }
    .contas {
      grid-area: 2 / 1 / 3 / 3;
    }
  }
</style>
