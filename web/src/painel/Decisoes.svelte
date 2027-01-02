<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { Decisao, Tarefa } from '../gestao/tipos';
  import { conclui } from '../interno/tarefas';
  import { le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, partes, somaDias } from '../nucleo/tempo';
  import type { Compromisso, Lista } from '../nucleo/tipos';
  import { disca, telefone } from '../pacientes/diz';
  import { fichas } from '../pecas/fichas.svelte';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { CARA, horario, leva } from './estado.svelte';

  /** O que espera por quem abriu. Uma por vez fica viva, com o porquê e a ação ali mesmo. */
  interface Props { v: Decisao[]; onhorario: (c: Compromisso, de: Origem) => void; onreceber: (d: Decisao, de: Origem) => void; onmensagens: (de: Origem) => void; onmudou: () => void; vivo?: boolean; /** O que espera já está em outro cartão desta tela: aqui não se diz que está tudo em dia. */ outras?: boolean }
  const { v, onhorario, onreceber, onmensagens, onmudou, vivo = true, outras = false }: Props = $props();
  /** Para quem atende, a ação cheia da tela é a pessoa da vez. */
  const tinta = $derived(vivo ? 'bt tinta' : 'bt');
  /** Com mouse a lista fica em uma linha cada, e a ação aparece ao passar por cima. No dedo a primeira já vem aberta. */
  const mouse = matchMedia('(hover: hover)').matches;
  let escolhida = $state<string | null>(null);
  let indo = $state('');
  let tudo = $state(false);
  let volta = $state<{ id: string; de: Origem } | null>(null);
  const viva = $derived(escolhida === '' || v.some((d) => d.id === escolhida) ? escolhida : mouse ? '' : (v[0]?.id ?? ''));
  const CABEM = 6;
  const vistas = $derived(tudo || v.length <= CABEM + 1 ? v : v.slice(0, CABEM));
  // Ligar é o primeiro passo destas: o telefone já vem na mão.
  $effect(() => {
    const d = v.find((x) => x.id === viva);
    const c = d && horario(d);
    if (c && (d.tipo === 'confirmar' || d.tipo === 'nao_chegou' || d.tipo === 'fechado')) fichas.busca(c.paciente.id);
  });

  async function situacao(d: Decisao, para: 'confirmado' | 'chegou' | 'faltou'): Promise<void> {
    indo = d.id;
    if (await agenda.passa(d.acao.id!, para)) onmudou();
    indo = '';
  }
  async function feita(d: Decisao): Promise<void> {
    indo = d.id;
    try {
      const t = (await le<Lista<Tarefa>>('/tarefas')).itens.find((x) => x.id === d.acao.id);
      if (t) await conclui(t, onmudou);
      else onmudou();
    } catch {
      avisos.ruim('Não deu para marcar agora.');
    }
    indo = '';
  }
</script>

{#snippet principal(d: Decisao, c: Compromisso | undefined, classe: string)}
  {#if d.tipo === 'confirmar' && c && sessao.pode('MovimentarFila')}<button class={classe} disabled={indo === d.id} onclick={() => situacao(d, 'confirmado')}>Confirmou</button>
  {:else if d.tipo === 'nao_chegou' && c && sessao.pode('MovimentarFila')}<button class={classe} disabled={indo === d.id} onclick={() => situacao(d, 'chegou')}>Chegou</button>
  {:else if d.tipo === 'tarefa' && d.acao.id}<button class={classe} disabled={indo === d.id} onclick={() => feita(d)}>Feita</button>
  {:else if d.tipo === 'passagem' && d.acao.id}<button class={classe} onclick={(e) => onreceber(d, origemDe(e))}>Ler e receber</button>
  {:else if d.tipo === 'devolver' && d.acao.id}<button class={classe} onclick={(e) => (volta = { id: d.acao.id!, de: origemDe(e) })}>{d.acao.texto}</button>
  {:else if d.tipo === 'mensagem'}<button class={classe} onclick={(e) => onmensagens(origemDe(e))}>{d.acao.texto}</button>
  {:else if c}<button class={classe} onclick={(e) => onhorario(c, origemDe(e))}>{d.acao.texto}</button>
  {:else}<button class={classe} onclick={() => leva(d)}>{d.acao.texto}</button>{/if}
{/snippet}

<section class="cartao" aria-labelledby="t-dec">
  <h2 id="t-dec">{v.length ? 'Espera por você' : outras ? 'Nada mais espera por você' : 'Nada espera por você'}{#if v.length}<span>{v.length}</span>{/if}</h2>
  {#if !v.length}
    <div class="calma"><Gota t={34} /><p>{#if outras}O que falta está nos outros cartões desta tela.{:else}<b>Tudo em dia.</b> <span class="apoio">Quando algo precisar de você, aparece aqui com o motivo.</span>{/if}</p></div>
  {/if}
  <ul>
    {#each vistas as d, i (d.id)}
      {const cara = $derived(CARA[d.tipo] ?? { tom: 'cor' })}
      {const c = $derived(horario(d))}
      {const fone = $derived(c && fichas.de(c.paciente.id)?.telefone)}
      <li class={['sobe', { viva: d.id === viva, luz: vivo }]} style:--i={i}>
        <button class="topo" aria-expanded={d.id === viva} onclick={() => (escolhida = d.id === viva ? '' : d.id)}>
          <i class={cara.tom}></i>
          <span class="cresce"><b>{d.titulo}</b></span>
          {#if d.hora && d.id !== viva}{const q = $derived(partes(d.hora, sessao.fuso))}<small>{q.dia !== sessao.hoje ? `${q.dia === somaDias(sessao.hoje, -1) ? 'ontem' : `${q.dia.slice(8)}/${q.dia.slice(5, 7)}`}, ` : ''}{hora(q.min)}</small>{/if}
          <span class="seta"><Icone nome="baixo" /></span>
        </button>
        {#if mouse && d.id !== viva}<span class="rapida" title={d.texto}>{@render principal(d, c, 'bt')}</span>{/if}
        <div class="corpo" inert={d.id !== viva}>
          <div>
            <p class="apoio">{d.texto}</p>
            <div class="acoes linha quebra">
              {const daFila = $derived((d.tipo === 'confirmar' || d.tipo === 'nao_chegou') && sessao.pode('MovimentarFila'))}
              {#if (daFila || d.tipo === 'fechado') && c && fone}<a class="bt" href="tel:{disca(fone)}">{telefone(fone)}</a>{/if}
              {@render principal(d, c, tinta)}
              {#if daFila && c}
                {#if d.tipo === 'nao_chegou'}<button class="bt" disabled={indo === d.id} onclick={() => situacao(d, 'faltou')}>Faltou</button>{/if}
                <button class="bt solto" onclick={(e) => onhorario(c, origemDe(e))}>{d.tipo === 'confirmar' ? 'Não vem ou quer mudar' : 'Outra coisa'}</button>
              {:else if d.tipo === 'tarefa' && d.acao.id}<button class="bt solto" onclick={() => leva(d)}>Ver a tarefa</button>{/if}
            </div>
          </div>
        </div>
      </li>
    {/each}
  </ul>
  {#if vistas.length < v.length}<button class="bt solto todo" onclick={() => (tudo = true)}>Mais {v.length - vistas.length}</button>{/if}
</section>
{#each volta ? [volta] : [] as x (x.id)}{#await import('../pix/PopDevolver.svelte') then { default: PopDevolver }}<PopDevolver id={x.id} de={x.de} onfecha={() => (volta = null)} {onmudou} />{/await}{/each}

<style>
  section {
    overflow: hidden;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 13px 16px;
    border-bottom: 1px solid var(--linha);
    font-size: 14px;
  }
  h2 span {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 12px;
    line-height: 20px;
    text-align: center;
  }
  li {
    position: relative;
    min-width: 0;
    transition: background-color 200ms;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  .viva {
    background: var(--nevoa);
  }
  /* Uma por vez fica viva: o fio de âmbar diz qual. */
  .viva.luz::before {
    content: '';
    position: absolute;
    left: 0;
    top: 12px;
    bottom: 12px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 46px;
    padding: 6px 16px;
    text-align: left;
  }
  li:not(.viva):hover {
    background: var(--nevoa);
  }
  /* A ação da linha entra no lugar da hora: em repouso, só o que se lê. */
  .rapida {
    position: absolute;
    right: 44px;
    top: 6px;
    opacity: 0;
    translate: 6px 0;
    transition: opacity 140ms, translate 220ms var(--curva);
  }
  li:hover .rapida,
  .rapida:focus-within {
    opacity: 1;
    translate: 0 0;
  }
  /* Diz que a linha abre. Com o mouse em cima, a ação da linha entra no lugar da hora, e a seta fica. */
  .seta {
    display: flex;
    flex: none;
    color: var(--tinta-3);
    transition: rotate 220ms var(--curva);
  }
  .viva .seta {
    rotate: 180deg;
  }
  .topo small {
    transition: opacity 140ms;
  }
  li:hover:has(.rapida) small,
  li:has(.rapida:focus-within) small {
    opacity: 0;
  }
  b {
    font-weight: 550;
  }
  .viva b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--linha-forte);
  }
  i.atencao {
    background: var(--atencao);
  }
  i.critico {
    background: var(--critico);
  }
  .corpo {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition: grid-template-rows 280ms var(--curva), opacity 200ms;
  }
  .viva .corpo {
    grid-template-rows: 1fr;
    opacity: 1;
  }
  .corpo > div {
    min-height: 0;
    overflow: hidden;
    margin-top: -6px;
    padding: 0 16px 0 34px;
  }
  .viva .corpo > div {
    overflow: visible;
    padding-bottom: 14px;
  }
  .acoes {
    margin-top: 10px;
    gap: 8px;
  }
  .calma {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 18px 16px;
  }
  @media (max-width: 760px) {
    .corpo > div {
      padding: 0 16px;
    }
    .acoes .bt {
      flex: 1 1 auto;
    }
  }
  /* No celular estreito, a hora desce e a frase fica com a linha inteira. */
  @media (max-width: 360px) {
    .topo {
      flex-wrap: wrap;
      row-gap: 0;
    }
    .topo .cresce {
      flex-basis: calc(100% - 60px);
    }
    .topo small {
      order: 1;
      margin-left: 18px;
    }
  }
</style>
