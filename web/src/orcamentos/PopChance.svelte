<script lang="ts">
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { faixa } from './regra';
  const { o, de, onfecha, onresposta }: { o: OrcamentoCurto; de: Origem; onfecha: () => void; onresposta: () => void } = $props();
  const f = $derived(faixa(o.chance ?? 0));
</script>

<Pop titulo="{o.chance}% de chance" sub="{f.t}: {primeiro(o.paciente.nome)}, {reais(o.a_pagar)}." {de} largura={360} {onfecha}>
  {#snippet children(fecha)}
    <div class="linha termo">
      <span class="vidro {f.tom}" aria-hidden="true"><i style:transform="translateY({100 - (o.chance ?? 0)}%)"></i></span>
      <ul class="cresce">
        {#each o.chance_motivos ?? [] as s, i (i)}<li class="sobe" style:--i={i + 2}><b class={{ mais: s.sinal === '+' }} aria-hidden="true">{s.sinal === '+' ? '+' : '\u2212'}</b><span class="so-leitor">{s.sinal === '+' ? 'A favor: ' : 'Contra: '}</span>{s.texto}</li>
        {:else}<li>Ainda não há sinais. A conta parte do meio.</li>{/each}
      </ul>
    </div>
    <p class="miudo">É estimativa por regras, não promessa. Muda sozinha quando a pessoa abre, responde ou marca.</p>
    <button class="bt tinta todo" data-foco onclick={() => { fecha(); onresposta(); }}>Registrar resposta</button>
  {/snippet}
</Pop>

<style>
  .termo {
    align-items: stretch;
    gap: 20px;
    margin: 8px 0 14px;
  }
  .vidro {
    width: 40px;
    min-height: 150px;
    border-radius: var(--r);
    background: var(--linha);
    overflow: hidden;
  }
  i {
    display: block;
    height: 100%;
    border-radius: var(--r) var(--r) 0 0;
    background: var(--cor);
    animation: enche 900ms var(--curva) 120ms backwards;
  }
  .baixa i {
    background: var(--ambar);
  }
  .meia i {
    background: color-mix(in srgb, var(--cor) 48%, var(--papel));
  }
  @keyframes enche {
    from {
      transform: translateY(100%);
    }
  }
  ul {
    display: grid;
    align-content: center;
    gap: 12px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  b {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 50%;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .mais {
    background: var(--feito-suave);
    color: var(--feito);
  }
  .miudo {
    margin-bottom: 14px;
  }
</style>
