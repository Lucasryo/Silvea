<script lang="ts">
  import { fichasDaClinica } from '../areas/ficha/lista';
  import { resumo } from '../areas/ficha/regra';
  import type { Avaliacao, Ficha } from '../areas/tipos';
  import { le } from '../nucleo/api';
  import type { Mudou } from '../nucleo/aovivo';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { alta, horaDe, partes } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** O que a enfermagem mediu hoje, antes de a pessoa entrar. Sem medida de hoje, não ocupa lugar. */
  const { paciente, onabre }: { paciente: Id; onabre: (de: Origem) => void } = $props();
  let x = $state.raw<{ f: Ficha; a: Avaliacao } | null>(null);
  let vez = 0;
  /** Só a última pergunta responde: a de outra pessoa, ou a de antes da medida nova, não passa por cima. */
  async function busca(): Promise<void> {
    const v = ++vez;
    const f = (await fichasDaClinica()).find((q) => q.id === 'sinais');
    if (!f) return;
    const a = (await le<{ itens: Avaliacao[] }>(`/pacientes/${paciente}/avaliacoes?ficha=sinais`)).itens[0];
    if (v !== vez) return;
    x = a && partes(a.quando, sessao.fuso).dia === sessao.hoje ? { f, a } : null;
  }
  $effect(() => {
    void paciente;
    x = null;
    busca().catch(() => {});
    return aoVivo.ouve('mudou', (d) => { const m = d as Mudou; if (m.tipo === 'avaliacao' && m.id === paciente) busca().catch(() => {}); });
  });
  const diz = $derived.by(() => {
    if (!x) return '';
    const { maxima, minima, ...v } = x.a.valores;
    const r = resumo(x.f, v, x.a).replace(`${x.f.nome}: `, '').replace(/\.$/, '');
    return alta([maxima && minima ? `pressão ${String(maxima)} por ${String(minima)}` : maxima ? `pressão máxima ${String(maxima)}` : '', r].filter(Boolean).join('; '));
  });
</script>

{#if x}<button class="cel sobe" title={diz} onclick={(e) => onabre(origemDe(e))}><span class="cresce"><b class="corta">{diz}</b><small class="corta">Sinais das {horaDe(x.a.quando, sessao.fuso)}, por {x.a.por}</small></span></button>{/if}
