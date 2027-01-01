<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import Marcados from '../agenda/Marcados.svelte';
  import { ehErro, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { sugere } from './abre';

  /** Fechar um dia. Com gente marcada, a tela conta antes de seguir. */
  const { tem, de, onfecha, onpronto }: { tem: Dia[]; de: Origem; onfecha: () => void; onpronto: (f: { dia: Dia; nome: string }) => void } = $props();
  let dia = $state('');
  let nome = $state('');
  let erro = $state('');
  let gente = $state('');
  let quantos = $state(0);
  let indo = $state(false);
  async function fechaDia(fecha: () => void, manter = false): Promise<void> {
    if (indo) return;
    if (!dia) return void (erro = 'Escolha o dia.');
    indo = true;
    erro = '';
    const f = { dia, nome: nome.trim() || 'Fechado' };
    try {
      await pede('PUT', `/feriados/${dia}`, { nome: f.nome, ...(manter && { manter }) });
      fecha();
      onpronto(f);
    } catch (e) {
      if (ehErro(e, 'tem_compromisso')) {
        gente = recado(e);
        void agenda.recarrega();
      }
      else erro = recado(e);
    }
    indo = false;
  }
</script>

<Pop capa="fecha" titulo="Fechar um dia" {de} largura={400} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); void fechaDia(fecha); }}>
      <div class="linha quebra">{#each sugere(sessao.hoje, tem) as f (f.dia)}<button type="button" class="pilula" aria-pressed={dia === f.dia} onclick={() => { dia = f.dia; nome = f.nome; gente = ''; }}>{f.nome}{#if f.facultativo}<small>facultativo</small>{/if}</button>{/each}</div>
      <label class="campo"><span>Dia</span><input class="entrada" type="date" min={sessao.hoje} data-foco bind:value={dia} oninput={() => (gente = '')} /></label>
      <label class="campo"><span>Motivo</span><input class="entrada" maxlength="80" bind:value={nome} placeholder="Reforma, treinamento" /></label>
      {#if dia}<p class="miudo">{alta(diaFalado(dia, sessao.hoje))}, o dia inteiro.</p>{/if}
      {#if dia}<Marcados {dia} onconta={(n) => (quantos = n)} />{/if}
      {#if gente || quantos}{#if gente && !quantos}<p class="gente surge" role="alert">{gente}</p>{/if}{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button type="button" class="bt critico todo" disabled={indo} onclick={() => fechaDia(fecha, true)}>Fechar mesmo assim</button>
      {:else}{#if erro}<p class="erro" role="alert">{erro}</p>{/if}<button class="bt tinta todo" disabled={indo}>Fechar este dia</button>{/if}
    </form>
  {/snippet}
</Pop>

<style>
  .pilula small {
    margin-left: 6px;
    color: var(--tinta-3);
    font-weight: 400;
  }
  .gente {
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
</style>
