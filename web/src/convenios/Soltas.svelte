<script lang="ts">
  import Chips from '../dinheiro/Chips.svelte';
  import type { Convenio } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id, Procedimento } from '../nucleo/tipos';
  import { pergunta } from './regra';
  import type { Quando, Solta } from './tipos';

  /** O que acabou e ninguém cobrou, uma pergunta por vez. A resposta fica aprendida: a próxima visita já nasce certa. */
  interface Props { soltas: Solta[]; convenios: Convenio[]; servicos: Procedimento[]; mes: Quando; onmudou: () => void }
  const { soltas, convenios, servicos, mes, onmudou }: Props = $props();
  let pulou = $state<string[]>([]);
  const chave = (s: Solta): string => `${s.texto}|${s.convenio_id}|${s.tipo_id}`;
  const fila = $derived([...soltas].sort((a, b) => Number(pulou.includes(chave(a))) - Number(pulou.includes(chave(b)))));
  const s = $derived(fila[0]);
  let quem = $state<Id | null>(null);
  let qual = $state<Id | ''>('');
  let indo = $state(false);
  let erro = $state('');
  $effect(() => {
    quem = s?.convenio_id ?? (convenios.length === 1 ? convenios[0]!.id : null);
    qual = s?.procedimento_id ?? '';
    erro = '';
  });
  async function responde(nao: boolean): Promise<void> {
    if (!s || indo || (!nao && !(quem && qual))) return;
    indo = true;
    erro = '';
    const de = s;
    try {
      const r = await pede<{ quantos: number }>('POST', '/convenios/cobrar', nao ? { tipo_id: de.tipo_id, nao_cobra: true } : { texto: de.texto, tipo_id: de.tipo_id, convenio_id: quem, procedimento_id: qual, ...(mes && { mes }) });
      avisos.mostra(nao ? `${de.tipo} não vai mais para convênio nenhum` : `${plural(r.quantos, 'visita entrou', 'visitas entraram')} em Feito. As próximas entram sozinhas`);
      onmudou();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = false;
    }
  }
</script>

{#if s}
  {#key chave(s)}
    <section class="solta sobe" aria-label="Visitas que ninguém cobrou">
      <header><p>{pergunta(s)}</p>{#if soltas.length > 1}<span class="miudo">1 de {soltas.length}</span>{/if}</header>
      <div class="pede">
        {#if !s.convenio_id && convenios.length}<Chips nome="Quem paga?" opcoes={convenios.map((c) => ({ v: c.id, t: c.nome }))} valor={quem} onmuda={(v) => (quem = v)} /><a class="bt solto" href="/servicos/convenios" {@attach liga}>Outro convênio</a>{/if}
        <label class="campo qual"><span>Por qual serviço?</span><select class="entrada" bind:value={qual}><option value="" disabled>Escolha</option>{#each servicos as p (p.id)}<option value={p.id}>{p.nome}</option>{/each}</select></label>
        <div class="linha botoes">
          <button class="bt tinta" disabled={!quem || !qual || indo} onclick={() => responde(false)}>Levar para a conta</button>
          <button class="bt" disabled={indo} onclick={() => responde(true)}>Convênio não paga {s.tipo.toLowerCase()}</button>
          {#if soltas.length > 1}<button class="bt solto" onclick={() => (pulou = [...pulou.filter((x) => x !== chave(s)), chave(s)])}>Depois</button>{/if}
        </div>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    </section>
  {/key}
{/if}

<style>
  .solta {
    display: grid;
    gap: 14px;
    padding: 16px 20px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  header p {
    flex: 1;
    font-weight: 600;
    text-wrap: pretty;
  }
  .pede {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 14px 20px;
  }
  .qual {
    flex: 0 1 240px;
  }
  .qual .entrada {
    height: var(--alvo);
    min-height: 0;
    padding-block: 0;
  }
  .botoes {
    flex-wrap: wrap;
  }
  @media (max-width: 760px) {
    .solta {
      padding: 14px;
    }
    .qual {
      flex: 1 1 100%;
    }
    .botoes .bt {
      flex: 1 1 auto;
    }
  }
</style>
