<script lang="ts">
  import { posso } from './posso.svelte';
  import Chave from '../modulos/Chave.svelte';
  import { alta, diaFalado, partes, somaDias } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { FUSO } from './dados';
  import { porque, vira, type Dada, type NaClinica, type Regra } from './recursos';

  /** Um recurso numa clínica: a chave dá e tira, e o prazo diz até quando. Serve na ficha da clínica e na do recurso. */
  interface Props { nome: string; de: string; n: NaClinica; regra: Regra; parado?: boolean; onmuda: (d: Dada) => void }
  const { nome, de, n, regra, parado = false, onmuda }: Props = $props();
  const hoje = partes(Date.now(), FUSO).dia;
  const em14 = somaDias(hoje, 14);
  let prazo = $state.raw<Origem | null>(null);
  let pega = $state<string | null>(null);
  const abre = (e: Event): void => {
    pega = n.ate ?? em14;
    prazo = origemDe(e);
  };
</script>

<div class={['um', { pede: n.pediu }]}>
  <span class="cresce"><b class="corta">{nome}</b><small class={{ fora: n.fora }}>{n.pediu ? `${primeiro(n.pediu.quem)} pediu, ${diaFalado(partes(n.pediu.em, FUSO).dia, hoje)}` : porque(n)}</small></span>
  {#if !posso('clientes', 'operacao')}{#if n.pediu}<span class="etiqueta cor">Esperando</span>{/if}
  {:else if n.pediu && n.fora !== 'parado'}<button class="bt" disabled={parado} onclick={() => onmuda({ estado: 'plano' })}>Agora não</button><button class="bt tinta" disabled={parado} onclick={() => onmuda({ estado: 'ligado', ate: em14 })}>Liberar 14 dias</button>
  {:else}
    {#if n.fora !== 'parado' && (n.fora || n.excecao === 'ligado')}<button class="bt solto" disabled={parado} aria-label="Prazo de {nome} em {de}" onclick={abre}>{n.ate ? 'Mudar o prazo' : n.fora ? 'Emprestar' : 'Pôr prazo'}</button>{/if}
    <Chave nome="{nome} em {de}" on={!n.fora} espera={parado || n.fora === 'parado'} onmuda={() => n.fora === 'parado' || onmuda(vira(n, regra))} />
  {/if}
</div>
{#if prazo}<Pop titulo="Até quando" sub="{nome} em {de}. Passou do dia, volta a valer o plano, sem ninguém fazer nada." de={prazo} largura={340} onfecha={() => (prazo = null)}>
    {#snippet children(fecha)}
      <div class="pilha">
        <div class="linha quebra">{#each [7, 14, 30] as d (d)}<button class="pilula" aria-pressed={pega === somaDias(hoje, d)} onclick={() => (pega = somaDias(hoje, d))}>{d} dias</button>{/each}</div>
        <Data nome="Último dia" valor={pega} min={hoje} onmuda={(d) => (pega = d)} />
        <button class="bt tinta todo" data-foco disabled={!pega} onclick={() => { const ate = pega; fecha(); onmuda({ estado: 'ligado', ate }); }}>Emprestar até {pega ? alta(diaFalado(pega, hoje)).toLowerCase() : 'escolher'}</button>
        <button class="bt solto todo" onclick={() => { fecha(); onmuda({ estado: 'ligado' }); }}>Dar sem prazo</button>
      </div>
    {/snippet}
  </Pop>{/if}

<style>
  .um {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 52px;
    padding: 6px 8px 6px 14px;
  }
  .pede {
    background: var(--suave);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 550;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .fora {
    color: var(--tinta-3);
  }
  @media (max-width: 760px) {
    .pede {
      flex-wrap: wrap;
    }
    .pede .cresce {
      flex-basis: 100%;
    }
  }
</style>
