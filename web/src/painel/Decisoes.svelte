<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { Decisao, Tarefa } from '../gestao/tipos';
  import { conclui } from '../interno/tarefas';
  import { le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, partes } from '../nucleo/tempo';
  import type { Compromisso, Lista } from '../nucleo/tipos';
  import { fichas } from '../pecas/fichas.svelte';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { CARA, horario, leva } from './estado.svelte';

  /** O que espera por quem abriu. Uma por vez fica viva, com o porquê e a ação ali mesmo. */
  interface Props { v: Decisao[]; onhorario: (c: Compromisso, de: Origem) => void; onreceber: (d: Decisao, de: Origem) => void; onmensagens: (de: Origem) => void; onmudou: () => void; vivo?: boolean }
  const { v, onhorario, onreceber, onmensagens, onmudou, vivo = true }: Props = $props();
  /** Para quem atende, a ação cheia da tela é a pessoa da vez. */
  const tinta = $derived(vivo ? 'bt tinta' : 'bt');
  let escolhida = $state('');
  let indo = $state('');
  let tudo = $state(false);
  let volta = $state<{ id: string; de: Origem } | null>(null);
  const viva = $derived(v.some((d) => d.id === escolhida) ? escolhida : (v[0]?.id ?? ''));
  const CABEM = 6;
  const vistas = $derived(tudo || v.length <= CABEM + 1 ? v : v.slice(0, CABEM));
  // Ligar é o primeiro passo destas: o telefone já vem na mão.
  $effect(() => {
    const d = v.find((x) => x.id === viva);
    const c = d && horario(d);
    if (c && (d.tipo === 'confirmar' || d.tipo === 'nao_chegou')) fichas.busca(c.paciente.id);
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

<section class="cartao" aria-labelledby="t-dec">
  <h2 id="t-dec">{v.length ? 'Espera por você' : 'Nada espera por você'}{#if v.length}<span>{v.length}</span>{/if}</h2>
  {#if !v.length}
    <div class="calma"><Gota t={34} /><p><b>Tudo em dia.</b> <span class="apoio">Quando algo precisar de você, aparece aqui com o motivo.</span></p></div>
  {/if}
  <ul>
    {#each vistas as d, i (d.id)}
      {const cara = $derived(CARA[d.tipo] ?? { icone: 'sino', tom: 'cor' })}
      {const c = $derived(horario(d))}
      {const fone = $derived(c && fichas.de(c.paciente.id)?.telefone)}
      <li class={['sobe', { viva: d.id === viva, luz: vivo }]} style:--i={i}>
        <button class="topo" aria-expanded={d.id === viva} onclick={() => (escolhida = d.id)}>
          <i class={cara.tom}><Icone nome={cara.icone} t={18} /></i>
          <span class="cresce"><b>{d.titulo}</b></span>
          {#if d.hora && d.id !== viva}<small>{hora(partes(d.hora, sessao.fuso).min)}</small>{/if}
        </button>
        <div class="corpo" inert={d.id !== viva}>
          <div>
            <p class="apoio">{d.texto}</p>
            <div class="acoes linha quebra">
              {#if (d.tipo === 'confirmar' || d.tipo === 'nao_chegou') && c && sessao.pode('MovimentarFila')}
                {#if fone}<a class="bt" href="tel:{fone.replace(/\D/g, '')}"><Icone nome="telefone" t={18} />{fone}</a>{/if}
                {#if d.tipo === 'confirmar'}<button class={tinta} disabled={indo === d.id} onclick={() => situacao(d, 'confirmado')}>Confirmou</button>
                {:else}<button class={tinta} disabled={indo === d.id} onclick={() => situacao(d, 'chegou')}>Chegou</button><button class="bt" disabled={indo === d.id} onclick={() => situacao(d, 'faltou')}>Faltou</button>{/if}
                <button class="bt solto" onclick={(e) => onhorario(c, origemDe(e))}>{d.tipo === 'confirmar' ? 'Não vem ou quer mudar' : 'Outra coisa'}</button>
              {:else if d.tipo === 'tarefa' && d.acao.id}
                <button class={tinta} disabled={indo === d.id} onclick={() => feita(d)}><Icone nome="certo" t={18} />Feita</button><button class="bt solto" onclick={() => leva(d)}>Ver a tarefa</button>
              {:else if d.tipo === 'passagem' && d.acao.id}<button class={tinta} onclick={(e) => onreceber(d, origemDe(e))}>Ler e receber</button>
              {:else if d.tipo === 'devolver' && d.acao.id}<button class={tinta} onclick={(e) => (volta = { id: d.acao.id!, de: origemDe(e) })}>{d.acao.texto}</button>
              {:else if d.tipo === 'mensagem'}<button class={tinta} onclick={(e) => onmensagens(origemDe(e))}>{d.acao.texto}</button>
              {:else if c}<button class={tinta} onclick={(e) => onhorario(c, origemDe(e))}>{d.acao.texto}</button>
              {:else}<button class={tinta} onclick={() => leva(d)}>{d.acao.texto}</button>{/if}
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
  li:not(.viva) .topo:hover {
    background: var(--nevoa);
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
    color: var(--tinta-3);
  }
  i.atencao {
    color: var(--atencao);
  }
  i.critico {
    color: var(--critico);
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
    padding: 0 16px 0 46px;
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
</style>
