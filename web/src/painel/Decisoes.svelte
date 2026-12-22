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
  let escolhida = $state('');
  let indo = $state('');
  let tudo = $state(false);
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

<section aria-labelledby="t-dec">
  <h2 id="t-dec">{v.length ? 'Espera por você' : 'Nada espera por você'}</h2>
  {#if !v.length}
    <div class="cartao calma sobe"><Gota t={34} /><p><b>Tudo em dia.</b> <span class="apoio">Quando algo precisar de você, aparece aqui com o motivo.</span></p></div>
  {/if}
  <ul>
    {#each vistas as d, i (d.id)}
      {const cara = $derived(CARA[d.tipo] ?? { icone: 'sino', tom: 'cor' })}
      {const c = $derived(horario(d))}
      {const fone = $derived(c && fichas.de(c.paciente.id)?.telefone)}
      <li class={['cartao sobe', { viva: d.id === viva, luz: vivo }]} style:--i={i}>
        <button class="topo" aria-expanded={d.id === viva} onclick={() => (escolhida = d.id)}>
          <i class={cara.tom}><Icone nome={cara.icone} /></i>
          <span class="cresce"><b>{d.titulo}</b></span>
          {#if d.hora && d.id !== viva}<small>{hora(partes(d.hora, sessao.fuso).min)}</small>{/if}
        </button>
        <div class="corpo" inert={d.id !== viva}>
          <div>
            <p class="apoio">{d.texto}</p>
            <div class="acoes linha quebra">
              {#if (d.tipo === 'confirmar' || d.tipo === 'nao_chegou') && c && sessao.pode('MovimentarFila')}
                {#if fone}<a class="bt" href="tel:{fone.replace(/\D/g, '')}"><Icone nome="telefone" t={18} />{fone}</a>{/if}
                {#if d.tipo === 'confirmar'}<button class="bt tinta" disabled={indo === d.id} onclick={() => situacao(d, 'confirmado')}>Confirmou</button>
                {:else}<button class="bt tinta" disabled={indo === d.id} onclick={() => situacao(d, 'chegou')}>Chegou</button><button class="bt" disabled={indo === d.id} onclick={() => situacao(d, 'faltou')}>Faltou</button>{/if}
                <button class="bt solto" onclick={(e) => onhorario(c, origemDe(e))}>{d.tipo === 'confirmar' ? 'Não vem ou quer mudar' : 'Outra coisa'}</button>
              {:else if d.tipo === 'tarefa' && d.acao.id}
                <button class="bt tinta" disabled={indo === d.id} onclick={() => feita(d)}><Icone nome="certo" t={18} />Feita</button><button class="bt solto" onclick={() => leva(d)}>Ver a tarefa</button>
              {:else if d.tipo === 'passagem' && d.acao.id}<button class="bt tinta" onclick={(e) => onreceber(d, origemDe(e))}>Ler e receber</button>
              {:else if d.tipo === 'mensagem'}<button class="bt tinta" onclick={(e) => onmensagens(origemDe(e))}>{d.acao.texto}</button>
              {:else if c}<button class="bt tinta" onclick={(e) => onhorario(c, origemDe(e))}>{d.acao.texto}</button>
              {:else}<button class="bt tinta" onclick={() => leva(d)}>{d.acao.texto}</button>{/if}
            </div>
          </div>
        </div>
      </li>
    {/each}
  </ul>
  {#if vistas.length < v.length}<button class="bt solto todo" onclick={() => (tudo = true)}>Mais {v.length - vistas.length}</button>{/if}
</section>

<style>
  h2 {
    margin-bottom: 12px;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    min-width: 0;
    transition: box-shadow 320ms var(--curva), border-color 320ms;
  }
  li.viva.luz {
    border-color: transparent;
    box-shadow: 0 0 0 1.5px var(--ambar), var(--sombra);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 58px;
    padding: 8px 18px 8px 10px;
    border-radius: 18px;
    text-align: left;
  }
  li:not(.viva) .topo:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  .viva b {
    font-size: 17px;
    letter-spacing: -0.015em;
  }
  small {
    color: var(--tinta-2);
    font-size: 13.5px;
  }
  i {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 13px;
    background: var(--suave);
    color: var(--link);
  }
  i.atencao {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  i.critico {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .corpo {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition: grid-template-rows 320ms var(--curva), opacity 200ms;
  }
  .viva .corpo {
    grid-template-rows: 1fr;
    opacity: 1;
  }
  .corpo > div {
    min-height: 0;
    overflow: hidden;
    margin-top: -6px;
    padding: 0 18px 0 64px;
  }
  .viva .corpo > div {
    overflow: visible;
    padding-bottom: 16px;
  }
  .acoes {
    margin-top: 14px;
  }
  .calma {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 20px;
  }
  .calma p {
    font-size: 16px;
  }
  @media (max-width: 760px) {
    .corpo > div {
      padding: 0 14px;
    }
    .acoes .bt {
      flex: 1 1 auto;
    }
  }
</style>
