<script lang="ts">
  import type { Snippet } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import { semAcento } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Catalogo } from './catalogo.svelte';
  import { arrasta } from './arrasta';
  import Campo from './Campo.svelte';
  import type { Coisa, Motivo, Qual } from './catalogo';

  /** Uma lista de nomes: escreve no lugar, puxa pelo número para mudar a ordem e tira de uso sem apagar. */
  interface Props { c: Catalogo; q: Exclude<Qual, 'tipos'>; uso?: Motivo['uso'] | undefined; titulo: string; sub?: string; um: string; dica: string; sugere?: string[]; vazio: string; minimo?: number; porque?: string; extra?: Snippet<[Coisa]> }
  const { c, q, uso, titulo, sub = '', um, dica, sugere = [], vazio, minimo = 0, porque = '', extra }: Props = $props();
  const dentro = $derived(c.em(q, uso));
  const fora = $derived(c.fora(q, uso));
  const livres = $derived(sugere.filter((s) => ![...dentro, ...fora].some((x) => semAcento(x.nome) === semAcento(s))));
  let novo = $state('');
  let indo = $state(false);
  async function cria(nome: string): Promise<void> {
    if (nome.trim().length < 2 || indo) return;
    indo = true;
    // O que já existiu volta, em vez de nascer repetido.
    const velho = fora.find((x) => semAcento(x.nome) === semAcento(nome.trim()));
    const foi = velho ? await c.muda(q, velho, { ativo: true }, `${velho.nome} voltou.`) : await c.cria(q, nome, (uso ? { uso } : {}) as never, `${nome.trim()} entrou na lista.`);
    if (foi && nome === novo) novo = '';
    indo = false;
  }
  const renomeia = (x: Coisa, t: string): string | void => {
    if (t.length < 2) return 'Escreva um nome com pelo menos duas letras.';
    void c.muda(q, x, { nome: t }, `Agora se chama ${t}.`);
  };
</script>

<Grupo {titulo} {sub}>
  <ul {@attach arrasta((id, para) => c.move(q, id, para, uso))}>
    {#each dentro as x, i (x.id)}
      <li data-id={x.id} class={{ indo: c.indo.has(x.id) }}>
        <button type="button" class="punho" data-punho aria-label="{x.nome}, {i + 1}º de {dentro.length}. Arraste, ou use as setas, para mudar a ordem">{i + 1}</button>
        <span class="nome"><Campo valor={x.nome} nome="Nome de {x.nome}" onmuda={(t) => renomeia(x, t)} /></span>
        {@render extra?.(x)}
        <button type="button" class="bt solto so" aria-label="Tirar {x.nome} de uso" disabled={dentro.length <= minimo} title={dentro.length <= minimo ? porque : undefined} onclick={() => c.muda(q, x, { ativo: false } as never, `${x.nome} saiu de uso.`)}><Icone nome="x" t={16} /></button>
      </li>
    {:else}<li class="nada">{vazio}</li>{/each}
  </ul>
  <form onsubmit={(e) => { e.preventDefault(); void cria(novo); }}>
    <input class="entrada" maxlength="80" aria-label={um} placeholder={dica} autocomplete="off" bind:value={novo} />
    <button class="bt" disabled={indo || novo.trim().length < 2}><Icone nome="mais" t={16} />Incluir</button>
  </form>
  {#if livres.length}<div class="sugere" role="group" aria-label="Sugestões">{#each livres as s (s)}<button type="button" class="bt solto" onclick={() => cria(s)}><Icone nome="mais" t={14} />{s}</button>{/each}</div>{/if}
  {#if fora.length}
    <details><summary>{fora.length === 1 ? '1 fora de uso' : `${fora.length} fora de uso`}</summary>
      <ul>{#each fora as x (x.id)}<li><span class="nome velho">{x.nome}</span><button type="button" class="bt solto" onclick={() => c.muda(q, x, { ativo: true } as never, `${x.nome} voltou.`)}>Voltar a usar</button></li>{/each}</ul>
    </details>
  {/if}
</Grupo>

<style>
  li {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 48px;
    padding: 5px 8px 5px 6px;
    border-bottom: 1px solid var(--linha);
    transition: opacity 160ms;
  }
  .indo {
    opacity: 0.7;
  }
  .nome {
    flex: 1 1 140px;
    min-width: 0;
  }
  .velho {
    padding-left: 10px;
    color: var(--tinta-2);
  }
  .nada {
    padding: 14px;
    color: var(--tinta-2);
  }
  .so {
    color: var(--tinta-3);
  }
  .so:hover {
    color: var(--tinta);
  }
  .so:disabled {
    opacity: 0.35;
  }
  form {
    display: flex;
    gap: 8px;
    padding: 9px 10px;
  }
  form .entrada {
    min-height: var(--alvo);
  }
  form .bt {
    flex: none;
  }
  .sugere {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 4px;
    padding: 0 8px 8px;
  }
  .sugere .bt {
    padding-inline: 9px;
    color: var(--link);
  }
  details {
    border-top: 1px solid var(--linha);
  }
  summary {
    display: flex;
    align-items: center;
    min-height: var(--alvo-g);
    padding: 0 14px;
    color: var(--tinta-2);
    font-size: 13px;
    cursor: pointer;
  }
  details li {
    border-top: 1px solid var(--linha);
    border-bottom: 0;
  }
</style>
