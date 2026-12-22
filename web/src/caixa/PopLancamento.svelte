<script lang="ts">
  import type { Lancamento } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, horaDe } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { formaDe, nomeCategoria } from './rio';
  /** De onde veio este valor, e o que dá para fazer com ele. */
  const { l, de, onfecha, onvai }: { l: Lancamento; de: Origem; onfecha: () => void; onvai: (q: 'confirmar' | 'cancelar', l: Lancamento, de: Origem) => void } = $props();
  const entra = $derived(l.tipo === 'entrada');
  const pode = $derived(sessao.pode('EditarFinanceiro') && l.situacao !== 'cancelado');
  const fatos = $derived(
    ([
      ['Situação', l.situacao === 'confirmado' ? (entra ? 'Entrou' : 'Saiu') : l.situacao === 'cancelado' ? 'Cancelado' : l.atrasado ? 'Atrasado' : 'Previsto'],
      ['Paciente', l.paciente?.nome],
      ['Convênio', l.convenio?.nome],
      ['Tipo', nomeCategoria(l.categoria)],
      ['Forma', l.forma && formaDe(l.forma)],
      ['Parcela', l.parcelas && l.parcelas > 1 ? `${l.parcela} de ${l.parcelas}` : null],
      ['Vence em', diaCheio(l.vence_em)],
      ['Confirmado', l.confirmado_em && `${diaCheio(l.dia)}, ${horaDe(l.confirmado_em, sessao.fuso)}`],
      ['Taxa', l.taxa ? `${reais(l.taxa)}, ficam ${reais(l.valor - l.taxa)}` : null],
      ['Motivo', l.cancelado_motivo],
    ] as [string, string | null | undefined][]).filter((f): f is [string, string] => Boolean(f[1])),
  );
</script>

<Pop titulo="{entra ? '' : '\u2212 '}{reais(l.valor)}" sub={l.descricao} {de} largura={380} {onfecha}>
  {#snippet children()}
    <dl>{#each fatos as [k, v], i (k)}<div class="sobe" style:--i={i}><dt>{k}</dt><dd>{alta(v)}</dd></div>{/each}</dl>
    {#if l.orcamento_id && sessao.pode('VenderPacote')}<button class="bt link" onclick={() => rota.vai('/orcamentos')}>Nasceu de um orçamento. Ver o quadro</button>{/if}
    {#if pode}
      <div class="linha">
        <button class="bt cresce" onclick={(e) => onvai('cancelar', l, origemDe(e))}>Cancelar lançamento</button>
        {#if l.situacao === 'previsto'}<button class="bt tinta cresce" data-foco onclick={(e) => onvai('confirmar', l, origemDe(e))}>{entra ? 'Entrou' : 'Saiu'}</button>{/if}
      </div>
    {/if}
  {/snippet}
</Pop>

<style>
  dl {
    display: grid;
    gap: 9px;
    margin: 6px 0 16px;
  }
  dl > div {
    display: flex;
    justify-content: space-between;
    gap: 16px;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    font-weight: 500;
    text-align: right;
  }
  .link {
    margin: -6px 0 10px -10px;
    text-align: left;
  }
</style>
