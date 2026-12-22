<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import Tabela from '../pecas/novas/Tabela.svelte';

  /** Quanto entra por mês e quem está perto de não caber no plano. */
  const { planos, casas }: { planos: Plano[]; casas: ClinicaDaPlataforma[] } = $props();
  const paga = (c: ClinicaDaPlataforma): boolean => c.situacao === 'ativa' || c.situacao === 'atencao';
  const doPlano = $derived(planos.map((p) => { const suas = casas.filter((c) => c.plano.id === p.id && c.situacao !== 'encerrada'); return { p, suas, pagam: suas.filter(paga).length, vem: suas.filter((c) => c.situacao === 'implantacao').length }; }));
  const mes = $derived(doPlano.reduce((t, l) => t + l.pagam * l.p.preco, 0));
  const vem = $derived(doPlano.reduce((t, l) => t + l.vem * l.p.preco, 0));
  const cheias = $derived(casas.map((c) => ({ c, ate: planos.find((p) => p.id === c.plano.id)?.usuarios_ate ?? 0 })).filter((x) => x.ate && x.c.usuarios >= x.ate * 0.8 && x.c.situacao !== 'encerrada' && x.c.situacao !== 'suspensa').sort((a, b) => b.c.usuarios / b.ate - a.c.usuarios / a.ate));
  /** O primeiro plano acima em que a clínica fica folgada. */
  const sobe = (c: ClinicaDaPlataforma): string => planos.find((p) => p.usuarios_ate === null || (p.id !== c.plano.id && p.usuarios_ate > c.usuarios * 1.25))?.nome ?? '';
</script>

<div class="pagina-p pilha">
  <Tabela nome="Planos">
    {#snippet alto()}<th>Plano</th><th class="num">Por mês</th><th>Pessoas</th><th>Clínicas</th><th class="num">Entra por mês</th>{/snippet}
    {#snippet linhas()}{#each doPlano as l (l.p.id)}<tr><td class="um"><b>{l.p.nome}</b></td><td class="num dois">{reais(l.p.preco)}</td><td class="larga">{l.p.usuarios_ate === null ? 'Sem limite' : `Até ${l.p.usuarios_ate}`}</td><td class="tres">{plural(l.suas.length, 'clínica', 'clínicas')}{l.vem ? `, ${l.vem} chegando` : ''}</td><td class="num quatro">{reais(l.pagam * l.p.preco)}</td></tr>{/each}
      <tr class="dia"><td class="um">Soma dos planos de quem já está ativo</td><td class="larga"></td><td class="larga"></td><td class="larga"></td><td class="num dois">{reais(mes)}</td></tr>{/snippet}
  </Tabela>
  <p class="miudo">{vem ? `Mais ${reais(vem)} por mês quando quem está chegando ficar ativo. ` : ''}É a conta dos planos, não o que já foi pago.</p>
  {#if cheias.length}
    <h2>Perto do limite de pessoas</h2>
    <Tabela nome="Perto do limite de pessoas">
      {#snippet alto()}<th>Clínica</th><th>Pessoas</th><th>Plano de agora</th><th>Onde cabe com folga</th>{/snippet}
      {#snippet linhas()}{#each cheias as { c, ate } (c.id)}<tr><td class="um"><b>{c.nome}</b></td><td class="dois">{c.usuarios} de {ate}</td><td class="tres">{c.plano.nome}</td><td class="quatro">{sobe(c)}</td></tr>{/each}{/snippet}
    </Tabela>
  {/if}
</div>

<style>
  b {
    font-weight: 600;
  }
  h2 {
    margin-top: 14px;
    font-size: 15px;
  }
</style>
