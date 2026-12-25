<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { deQuem, GENTE, lado, pergunta, vezes, type LinhaCurta, type Pergunta } from './regra';

  /**
   * Uma dúvida por vez, com um gesto só: S confirma, N diz o que é, os números escolhem, a seta deixa para depois.
   * A resposta vale para todas as linhas iguais, de agora e as próximas, até a pessoa dizer que são coisas diferentes.
   */
  export type Resposta = { grupo: string; categoria: string } | { ids: Id[]; categoria: string } | { ids: Id[]; lancamento_id: Id };
  const { p, faltam, onresponde, onpula }: { p: Pergunta; faltam: number; onresponde: (r: Resposta) => void; onpula: () => void } = $props();
  let escolhe = $state(false);
  /** Uma a uma: a pessoa disse que são coisas diferentes. */
  let uma = $state<number | null>(null);
  /** As linhas de quando ela disse: a lista de fora encolhe a cada resposta, e esta não pode pular ninguém. */
  let fila = $state.raw<LinhaCurta[]>([]);
  const linha = $derived(uma === null ? null : (fila[uma] ?? null));
  const temSim = $derived(uma === null && p.tipo !== 'aberta' && p.opcoes.length < 2);
  const aberto = $derived(escolhe || !temSim);
  const contas = $derived(uma === null && p.tipo === 'conta' && p.opcoes.length > 1 && !escolhe);
  const todas = $derived(lado(p.entrou));
  let tudo = $state(false);
  const vistas = $derived(tudo ? todas : todas.slice(0, 9));

  function diz(categoria: string): void {
    if (linha) {
      onresponde({ ids: [linha.id], categoria });
      uma = uma! + 1 < fila.length ? uma! + 1 : null;
    } else if (p.tipo === 'conta') onresponde({ ids: [p.chave], categoria });
    else onresponde({ grupo: p.chave, categoria });
  }
  function sim(): void {
    if (p.tipo === 'conta') onresponde({ ids: [p.chave], lancamento_id: p.opcoes[0]!.id });
    else diz(p.categoria!);
  }
  function tecla(e: KeyboardEvent): void {
    const a = e.target as HTMLElement;
    if (e.metaKey || e.ctrlKey || e.altKey || e.defaultPrevented || document.querySelector('dialog[open]') || a.matches('input, textarea, select, [contenteditable]')) return;
    const k = e.key.toLowerCase();
    const n = Number(k);
    const faz =
      k === 's' && temSim && !aberto ? sim
      : k === 'n' && temSim ? () => (escolhe = !escolhe)
      : k === 'n' && contas ? () => (escolhe = true)
      : n && contas && p.opcoes[n - 1] ? () => onresponde({ ids: [p.chave], lancamento_id: p.opcoes[n - 1]!.id })
      : n && aberto && !contas && vistas[n - 1] ? () => diz(vistas[n - 1]!.v)
      : (e.key === 'ArrowRight' && !a.closest('[role=radiogroup], [role=tablist]')) ? onpula
      : null;
    if (!faz) return;
    e.preventDefault();
    faz();
  }
</script>

<svelte:window onkeydown={tecla} />

<article aria-live="polite">
  <p class="quem">{linha ? linha.quem : deQuem(p)}</p>
  <p class="valor">{p.entrou ? '' : '\u2212 '}{reais(linha ? Math.abs(linha.valor) : p.soma)}</p>
  <p class="apoio">{linha ? `${uma! + 1} de ${fila.length}, ${diaFalado(linha.dia, sessao.hoje)}` : vezes(p)}{!linha && p.porque && p.chave !== GENTE ? `. ${p.porque}` : ''}</p>
  {#if p.quantas > 1 && !linha}
    <ul>{#each p.linhas.slice(0, 3) as l (l.id)}<li><span>{alta(diaCurto(l.dia))}</span><span class="cresce">{l.quem}</span><span>{reais(Math.abs(l.valor))}</span></li>{/each}{#if p.quantas > 3}<li class="miudo">e mais {p.quantas - 3}</li>{/if}</ul>
  {:else}<p class="cru">{(linha ?? p.linhas[0]!).texto}</p>{/if}

  <h3>{linha ? 'O que é esta?' : escolhe && p.tipo !== 'aberta' ? 'Então, o que é?' : pergunta(p)}</h3>
  {#if contas}
    <div class="contas">{#each p.opcoes as o, i (o.id)}<button class="bt" onclick={() => onresponde({ ids: [p.chave], lancamento_id: o.id })}><kbd>{i + 1}</kbd><span class="cresce">{o.nome ?? o.descricao}<small>{o.nome ? `${o.descricao}, ` : ''}{diaFalado(o.vence_em, sessao.hoje)}</small></span></button>{/each}<button class="bt solto" onclick={() => (escolhe = true)}><kbd>N</kbd>Nenhuma destas</button></div>
  {:else if !aberto}
    <div class="simnao"><button class="bt tinta" onclick={sim}><kbd>S</kbd>Sim</button><button class="bt" onclick={() => (escolhe = true)}><kbd>N</kbd>Não</button></div>
  {:else}
    <div class="todas surge">{#each vistas as c, i (c.v)}<button class="bt" onclick={() => diz(c.v)}>{#if i < 9}<kbd>{i + 1}</kbd>{/if}{c.t}</button>{/each}{#if todas.length > vistas.length}<button class="bt solto" onclick={() => (tudo = true)}>Mais</button>{/if}</div>
  {/if}
  <p class="miudo">{linha ? 'Vale só para esta linha.' : p.tipo === 'conta' ? 'A conta só recebe a baixa quando você fechar.' : p.chave === GENTE ? 'Vale para todas, e para quem aparecer depois.' : p.quantas > 1 ? `Vale para as ${p.quantas}, e para as próximas de ${p.quem}.` : `Vale também para as próximas de ${p.quem}.`}</p>
  {#if (p.quantas > 1 && !linha) || faltam > 1}<footer>
    {#if p.quantas > 1 && !linha}<button class="bt link" onclick={() => { fila = p.linhas; uma = 0; }}>São coisas diferentes</button>{/if}
    <span class="cresce"></span>
    {#if faltam > 1}<button class="bt solto" onclick={onpula}>Deixar para depois</button>{/if}
  </footer>{/if}
</article>

<style>
  article {
    display: grid;
    gap: 4px;
    padding: 18px 18px 10px;
    animation: vem 300ms var(--curva) backwards;
  }
  .quem {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.012em;
    overflow-wrap: anywhere;
  }
  .valor {
    font-size: 28px;
    font-weight: 600;
    letter-spacing: -0.03em;
    line-height: 1.15;
  }
  h3 {
    margin: 14px 0 6px;
    font-size: 17px;
    letter-spacing: -0.015em;
  }
  ul {
    display: grid;
    gap: 2px;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
  }
  li {
    display: flex;
    gap: 10px;
  }
  li .cresce {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cru {
    margin-top: 6px;
    color: var(--tinta-3);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
  .simnao {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .simnao .bt {
    min-height: 48px;
    font-size: 15px;
  }
  .todas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .todas .bt {
    padding-inline: 10px;
  }
  .contas {
    display: grid;
    gap: 6px;
  }
  .contas .bt {
    justify-content: flex-start;
    height: auto;
    padding-block: 8px;
    text-align: left;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 450;
  }
  kbd {
    display: inline-grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    margin-right: 6px;
    border: 1px solid color-mix(in srgb, currentcolor 28%, transparent);
    border-radius: 5px;
    font: 600 11px Inter, sans-serif;
  }
  /* Quem usa o dedo não tem teclado: a letra só atrapalha. */
  @media (hover: none) {
    kbd {
      display: none;
    }
  }
  .miudo {
    margin-top: 6px;
  }
  footer {
    display: flex;
    align-items: center;
    min-height: 40px;
    margin: 4px -10px 0;
  }
  @keyframes vem {
    from {
      opacity: 0;
      transform: translateX(28px) scale(0.985);
    }
  }
</style>
