<script lang="ts">
  import { cabeNivel, NIVEIS, type Nivel, type Pronta } from './regra';
  /** Três paradas: até onde a Silvea vai sem ninguém. A gota anda até a escolhida. */
  const { valor, g, whatsapp, onmuda }: { valor: Nivel; g: Pronta; whatsapp: boolean; onmuda: (n: Nivel) => void } = $props();
  // Tarefa da equipe não espera sim de ninguém: ou só mostra, ou faz.
  const paradas = $derived(NIVEIS.filter((n) => !g.de_casa || n.v !== 'prepara'));
  const i = $derived(Math.max(0, paradas.findIndex((x) => x.v === valor)));
  const diz = $derived(valor === 'sozinha' ? (g.de_casa ? 'A tarefa aparece para a pessoa certa, sem ninguém pedir.' : whatsapp ? NIVEIS[2]!.diz : 'Sem a conta de WhatsApp da clínica ligada, a mensagem fica pronta para um toque.') : NIVEIS.find((n) => n.v === valor)!.diz);
  function anda(e: KeyboardEvent & { currentTarget: HTMLElement }): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    const n = paradas[i + d];
    if (!d) return;
    e.preventDefault();
    if (n && cabeNivel(n.v, g.teto)) {
      onmuda(n.v);
      e.currentTarget.querySelectorAll('button')[i + d]?.focus();
    }
  }
</script>

<div class="niveis">
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class="trilho" role="radiogroup" aria-label="Até onde vai sozinha" onkeydown={anda} style:--i={i} style:--n={paradas.length}>
    <i aria-hidden="true"></i>
    {#each paradas as n (n.v)}<button role="radio" aria-checked={n.v === paradas[i]!.v} tabindex={n.v === paradas[i]!.v ? 0 : -1} disabled={!cabeNivel(n.v, g.teto)} onclick={() => onmuda(n.v)}>{n.t}</button>{/each}
  </div>
  <p class="apoio">{diz}{g.porque_teto ? ` ${g.porque_teto}` : ''}</p>
</div>

<style>
  .niveis {
    display: grid;
    gap: 8px;
  }
  .trilho {
    position: relative;
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    padding: 3px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  i {
    position: absolute;
    inset: 3px auto 3px 3px;
    width: calc((100% - 6px) / var(--n));
    border-radius: var(--r-p);
    background: var(--cor);
    translate: calc(var(--i) * 100%) 0;
    transition: translate 280ms var(--curva);
  }
  button {
    position: relative;
    min-height: var(--alvo);
    padding: 4px 6px;
    border-radius: var(--r-p);
    font-weight: 550;
    text-align: center;
  }
  button[aria-checked='true'] {
    color: var(--sobre-cor);
  }
  button:disabled {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
</style>
