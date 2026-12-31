<script lang="ts">
  import type { Snippet } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  /**
   * Lista de trabalho. As células dizem o papel delas, e no celular a linha vira duas:
   * `marca` caixinha, `um` o nome, `dois` o valor, `tres` o apoio, `quatro` o estado, `acao` o botão.
   * Sem papel, a célula some no celular. `larga` some já no tablet.
   * Linha com `data-id` anda até o lugar novo quando `vez` muda, e a que chega acende.
   */
  const { nome, vez, alto, linhas }: { nome: string; vez?: unknown; alto: Snippet; linhas: Snippet } = $props();
  let corpo = $state<HTMLElement>();
  const trs = (): HTMLElement[] => [...(corpo?.querySelectorAll<HTMLElement>(':scope > tr[data-id]') ?? [])];
  let antes = new Map<string, number>();
  $effect.pre(() => {
    void vez;
    antes = new Map(trs().map((t) => [t.dataset.id!, t.offsetTop]));
  });
  $effect(() => {
    void vez;
    if (!antes.size || prefersReducedMotion.current) return;
    const v = trs();
    if (v.length > 120) return;
    const novas = v.filter((t) => !antes.has(t.dataset.id!));
    for (const t of v) {
      const y = antes.get(t.dataset.id!);
      if (y !== undefined && y !== t.offsetTop) t.animate([{ transform: `translateY(${Math.max(-400, Math.min(400, y - t.offsetTop))}px)` }, { transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.22,1,.36,1)' });
    }
    // Trocar de filtro traz muitas: aí elas só aparecem. Uma ou outra é novidade, e acende.
    for (const t of novas) t.animate(novas.length > 3 ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: 0, background: 'var(--suave)' }, { opacity: 1, background: 'var(--suave)', offset: 0.2 }, { background: 'var(--papel)' }], { duration: novas.length > 3 ? 220 : 1400, easing: 'ease-out' });
  });
</script>

<table class="tabela novas"><caption class="so-leitor">{nome}</caption><thead><tr>{@render alto()}</tr></thead><tbody bind:this={corpo}>{@render linhas()}</tbody></table>

<style>
  .novas {
    table-layout: auto;
  }
  .novas :global(td) {
    white-space: nowrap;
  }
  .novas :global(th svg) {
    display: inline-block;
    margin-right: 6px;
    color: var(--tinta-3);
    vertical-align: -2px;
  }
  .novas :global(.marca) {
    width: 44px;
    padding: 0 0 0 6px;
  }
  .novas :global(td.um) {
    width: 100%;
    max-width: 0;
  }
  .novas :global(.acao) {
    padding-inline: 4px 8px;
    text-align: right;
  }
  .novas :global(tbody tr.toca) {
    cursor: pointer;
  }
  .novas :global(tr:hover .etiqueta:not(.feito, .atencao, .critico, .cor)) {
    background: var(--linha);
  }
  .novas :global(tbody tr.sim) {
    background: var(--suave);
  }
  .novas :global(td .nome) {
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    border-radius: 6px;
    font-weight: 600;
  }
  .novas :global(td .nome span) {
    margin-left: 8px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .novas :global(td.apagado) {
    color: var(--tinta-2);
  }
  .novas :global(td.num) {
    font-weight: 600;
  }
  /* Linha que só separa: o dia ou o grupo. */
  .novas :global(tr.dia td) {
    height: 34px;
    background: var(--nevoa);
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 600;
  }
  .novas :global(tr.dia span) {
    margin-left: 8px;
    font-weight: 400;
  }
  /* O nome é o que a pessoa procura: quem encolhe é a coluna do lado, nunca ele até virar três letras. */
  @media (min-width: 761px) {
    .novas :global(td.um) {
      min-width: 150px;
    }
    .novas :global(td:where(:is(.tres, .larga):not([colspan], :has(button, a, input, select, svg)))) {
      max-width: 260px;
      overflow: hidden;
      text-overflow: ellipsis;
    }
  }
  @media (max-width: 1180px) {
    .novas :global(.larga) {
      display: none;
    }
  }
  @media (max-width: 760px) {
    .novas {
      display: block;
    }
    .novas :global(thead) {
      display: none;
    }
    .novas :global(tbody) {
      display: block;
    }
    .novas :global(tbody tr) {
      display: grid;
      grid-template-columns: auto minmax(0, 1fr) auto;
      align-items: center;
      gap: 1px 10px;
      padding: 9px 12px 9px 0;
      border-bottom: 1px solid var(--linha);
    }
    .novas :global(tbody tr:last-child) {
      border-bottom: 0;
    }
    .novas :global(td) {
      display: none;
      height: auto;
      padding: 0;
      border: 0;
    }
    .novas :global(td.marca) {
      display: block;
      grid-area: 1 / 1 / 3 / 2;
    }
    .novas :global(td.um) {
      display: block;
      grid-area: 1 / 2;
      width: auto;
      max-width: none;
    }
    .novas :global(td.dois) {
      display: block;
      grid-area: 1 / 3;
      text-align: right;
    }
    .novas :global(td.tres) {
      display: block;
      grid-area: 2 / 2;
      overflow: hidden;
      text-overflow: ellipsis;
      font-size: 13px;
    }
    .novas :global(td.quatro) {
      display: block;
      grid-area: 2 / 3;
      text-align: right;
    }
    .novas :global(td.acao) {
      padding: 0;
    }
    .novas :global(td.inteira) {
      display: block;
      grid-column: 1 / -1;
      padding-left: 12px;
    }
    .novas :global(tbody tr.dia) {
      display: block;
      padding: 0;
    }
    .novas :global(tr.dia td.inteira) {
      padding: 7px 14px;
    }
    /* O apoio alinha com o nome, não com o rosto. */
    .novas :global(td.um:has(.rosto) ~ td.tres) {
      margin-left: 43px;
    }
    .novas :global(td .nome span) {
      display: block;
      margin: 0;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .novas :global(tr:not(:has(td.marca)) td.um),
    .novas :global(tr:not(:has(td.marca)) td.tres) {
      margin-left: 2px;
    }
  }
</style>
