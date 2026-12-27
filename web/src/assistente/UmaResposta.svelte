<script lang="ts">
  import Frase from './Frase.svelte';
  import { casa } from '../menu/frase';
  import Icone from '../pecas/Icone.svelte';
  import { conversa, type Conteudo, type Fala } from './conversa.svelte';

  /** A resposta de uma pergunta, com a lista curta e o caminho para a tela que mostra tudo. */
  const { f, c }: { f: Fala; c: Extract<Conteudo, { t: 'resposta' }> } = $props();
  /** A de agora. A guardada pode ter menos: o que é da ficha não fica na conversa. */
  const d = $derived(f.resposta ?? c);
  let inteira = $state(false);
  const resto = $derived(f.resposta?.resto);
  const linhas = $derived(inteira && resto ? [...d.linhas, ...resto] : d.linhas);
  const vivas = $derived(f.resposta && linhas as typeof f.resposta.linhas);
  const abre = $derived(f.resposta?.abre);
  const manda = (quem = c.quem): void => void conversa.manda(quem && !c.pergunta.includes(quem.nome) ? comQuem(c.pergunta, quem) : c.pergunta, { apontados: quem ? [quem] : [] });
  /** O nome curto da pergunta vira a pessoa certa. */
  function comQuem(t: string, q: { nome: string }): string {
    const p = t.split(/(\s+|[?.,!])/);
    const i = p.findIndex((x) => x.length > 2 && casa(q.nome, x));
    if (i < 0) return t;
    let j = i;
    while (p[j + 2] && /^\s+$/.test(p[j + 1]!) && casa(q.nome, p[j + 2]!)) j += 2;
    return [...p.slice(0, i), q.nome, ...p.slice(j + 1)].join('');
  }
</script>

<section class="resposta" aria-label="Resposta">
  <p class="frase">{#if f.resposta?.cuidado}<span class="olho"><Icone nome="alerta" /></span>{/if}<Frase t={d.frase} viva={f.fresca} /></p>
  {#if d.sub}<p class={['apoio', { sobe: f.fresca }]} style:--i={3}>{d.sub}</p>{/if}
  {#if d.linhas.length}
    <ul>
      {#each linhas as l, i (i)}
        {const q = $derived(vivas?.[i]?.quem)}
        {const vai = $derived(q ? () => manda(q) : vivas?.[i]?.vai)}
        <li class={{ sobe: f.fresca }} style:--i={Math.min(i, 9) + 3}>
          <svelte:element this={vai ? 'button' : 'div'} class="linha-r" role={vai ? undefined : 'presentation'} onclick={vai}><b class="corta">{l.nome}</b><span class="miudo cresce corta">{l.sub}</span>{#if l.valor}<span class="valor-r">{l.valor}</span>{/if}</svelte:element>
        </li>
      {/each}
    </ul>
  {/if}
  {#if resto && !inteira}<button class={['bt', { sobe: f.fresca }]} style:--i={8} onclick={() => (inteira = true)}>Ver mais {d.mais}</button>{/if}
  {#if abre}<button class={['bt', { sobe: f.fresca }]} style:--i={8} onclick={abre}>{d.mais && !resto ? `Ver mais ${d.mais} em ${d.fonte}` : `Abrir ${d.fonte}`}</button>
  {:else if !f.resposta}<button class="bt" disabled={conversa.indo} onclick={() => manda()}>Perguntar de novo</button>{/if}
</section>

<style>
  .resposta {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: start;
    gap: 6px;
  }
  .frase {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.01em;
    line-height: 1.35;
    text-wrap: balance;
  }
  .olho {
    display: inline-grid;
    margin-right: 7px;
    color: var(--critico);
    vertical-align: -2px;
  }
  ul {
    width: 100%;
    max-width: 560px;
    margin: 4px 0 6px;
    border-block: 1px solid var(--linha);
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .linha-r {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: max(40px, var(--alvo));
    padding: 4px 6px;
    text-align: left;
  }
  button.linha-r:hover {
    background: var(--nevoa);
  }
  b {
    flex: 0 1 auto;
    font-weight: 600;
  }
  .valor-r {
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  /* No celular a linha quebra: resposta cortada não responde. */
  @media (max-width: 640px) {
    .linha-r .miudo {
      overflow: visible;
      white-space: normal;
    }
  }
</style>
