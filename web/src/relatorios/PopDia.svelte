<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, diaLongo, horaDe, partes } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { DE_ONDE, fezO, mostra } from './leitura';
  import type { NumeroDoDia, Rdo } from './tipos';
  /** De onde veio um número do dia. Se ele mudou depois de fechado, quem mexeu e por quê vêm primeiro. */
  const { r, n, de, onfecha }: { r: Rdo; n: NumeroDoDia; de: Origem; onfecha: () => void } = $props();
  const m = $derived(r.mudou.find((x) => x.chave === n.chave));
  const quando = (q: string): string => `${alta(diaFalado(partes(q, sessao.fuso).dia, sessao.hoje))}, ${horaDe(q, sessao.fuso)}`;
</script>

<Pop titulo="{n.nome}: {mostra(n.tipo, n.dia) || 'sem dado'}" sub={n.diz} largura={400} {de} {onfecha}>
  {#snippet children()}
    {#if m}
      <div class="era"><b>Era {mostra(m.tipo, m.era) || 'vazio'} quando o dia fechou</b>
        {#each r.por_quem.slice(0, 6) as h, i (h.quando + (h.alvo_id ?? ''))}
          <div class="linha sobe" style:--i={i}><Rosto nome={h.quem ?? 'Sistema'} t={34} /><span class="cresce"><b>{h.quem ?? 'O sistema'} {fezO(h.acao, h.alvo)}</b><small>{quando(h.quando)}{h.motivo ? `. Motivo: ${h.motivo}` : ''}</small></span></div>
        {:else}<p class="apoio">Ninguém mexeu em nada deste dia. O que mudou foi um cadastro que entra na conta.</p>{/each}
      </div>
    {/if}
    <dl>
      <div><dt>{alta(diaLongo(r.dia))}</dt><dd>{mostra(n.tipo, n.dia) || 'sem dado'}</dd></div>
      <div><dt>Do dia 1 até aqui</dt><dd>{mostra(n.tipo, n.acumulado) || 'sem dado'}</dd></div>
    </dl>
    {#if DE_ONDE[n.chave]}<button class="bt todo" onclick={() => rota.vai(`/relatorios/${DE_ONDE[n.chave]}?de=${r.dia}&ate=${r.dia}`)}>Ver o que soma isto</button>{/if}
  {/snippet}
</Pop>

<style>
  .era {
    display: grid;
    gap: 12px;
    margin-bottom: 16px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--sobre-suave, #6b4a1a);
  }
  dl {
    display: grid;
    gap: 8px;
    margin-bottom: 18px;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    font-weight: 600;
  }
</style>
