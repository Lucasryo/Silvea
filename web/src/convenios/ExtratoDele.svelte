<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural, semAcento } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import PopLinha from './PopLinha.svelte';
  import { combinado, comoEsta, naParte, type Parte, PARTES, resumo } from './regra';
  import type { LinhaDele, Numeros } from './tipos';

  /** O extrato: o dinheiro do período numa faixa só. Tocar num pedaço dela mostra as linhas que o formam. */
  interface Props { n: Numeros; l: LinhaDele[]; quando: string; nome: string }
  const { n, l, quando, nome }: Props = $props();
  let parte = $state<Parte | null>(null);
  let busca = $state('');
  let quantos = $state(40);
  let pop = $state.raw<{ l: LinhaDele; de: Origem } | null>(null);
  const tem = $derived(PARTES.filter((p) => n[p.v] > 0));
  // Trocou de período e o pedaço escolhido não existe mais: volta a mostrar tudo.
  const vez = $derived(parte && n[parte] > 0 ? parte : null);
  const v = $derived.by(() => {
    const p = semAcento(busca).split(/\s+/);
    return l.filter((x) => naParte(x, vez) && p.every((y) => semAcento(`${x.paciente.nome} ${x.servico} ${x.profissional} ${x.senha ?? ''} ${x.protocolo ?? ''}`).includes(y)));
  });
  const ritmo = $derived([
    n.ticket_medio !== null && `Cada visita rende em média ${reais(n.ticket_medio)}`,
    n.dias_ate_pagar !== null && `pagam ${plural(Math.round(n.dias_ate_pagar), 'dia', 'dias')} depois da entrega${n.dias_do_atendimento !== null ? `, ${Math.round(n.dias_do_atendimento)} depois do atendimento` : ''}`,
  ].filter(Boolean).join('; '));
</script>

<section class="alto">
  <h2>{resumo(n, quando)}</h2>
  {#if tem.length}
    {#key `${n.de}${n.ate}`}<div class="faixa-dele" role="group" aria-label="Partes do extrato">
      {#each tem as p, i (p.v)}<button class={p.v} style:flex-grow={Math.max(n[p.v], n.faturado * 0.02)} style:--i={i} aria-pressed={vez === p.v} onclick={() => { parte = vez === p.v ? null : p.v; quantos = 40; }}><span>{p.t}</span><b>{reais(n[p.v])}</b></button>{/each}
    </div>{/key}
  {/if}
  {#if ritmo}<p class="apoio">{ritmo}.</p>{/if}
</section>

{#if l.length}
  <div class="topo"><h3>{vez ? { recebido: 'O que entrou', em_aberto: 'O que falta vir', negado: 'O que negaram' }[vez] : 'Linha por linha'}<span>{v.length}</span></h3>{#if l.length > 8}<Acha nome="Procurar no extrato" dica="Nome, serviço ou senha" bind:valor={busca} />{/if}</div>
  {#if v.length}
    <Tabela nome="Extrato de {nome}" vez={v}>
      {#snippet alto()}<th>Atendimento</th><th class="larga">Dia</th><th class="larga">Com quem</th><th>Situação</th><th class="num">Valor</th>{/snippet}
      {#snippet linhas()}
        {#each v.slice(0, quantos) as x (x.id)}
          {const d = $derived(comoEsta(x, sessao.hoje))}
          <tr data-id={x.id} class="toca" onclick={naLinha((e) => (pop = { l: x, de: origemDe(e.target as Element) }))}>
            <td class="um"><button class="nome" onclick={(e) => (pop = { l: x, de: origemDe(e) })}>{x.paciente.nome}<span>{x.servico}</span></button></td>
            <td class="larga apagado">{diaCurto(x.dia)}</td>
            <td class="larga apagado">{x.profissional}</td>
            <td class={['tres', d.tom || 'apagado']}><span class="so-estreita">{diaCurto(x.dia)}.{' '}</span>{d.t}</td>
            <td class="dois num">{combinado(x.valor)}</td>
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    {#if v.length > quantos}<button class="bt mais" onclick={() => (quantos += 40)}>Mostrar mais {Math.min(40, v.length - quantos)}</button>{/if}
  {:else}<p class="apoio">Nada com esse nome.</p>{/if}
{/if}
{#if pop}<PopLinha l={pop.l} de={pop.de} onfecha={() => (pop = null)} />{/if}

<style>
  .alto {
    display: grid;
    gap: 14px;
  }
  .alto h2 {
    max-width: 60ch;
    font-size: clamp(20px, 2.4vw, 26px);
    font-weight: 650;
    letter-spacing: -0.025em;
    line-height: 1.22;
    text-wrap: balance;
  }
  .faixa-dele {
    display: flex;
    gap: 3px;
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .faixa-dele button {
    position: relative;
    display: grid;
    gap: 2px;
    flex-basis: 0;
    min-width: 108px;
    min-height: 68px;
    align-content: center;
    padding: 10px 14px;
    text-align: left;
    animation: cresce 520ms var(--curva) backwards;
    animation-delay: calc(var(--i) * 70ms);
    transform-origin: 0 50%;
    transition: opacity 180ms;
  }
  .faixa-dele span {
    font-size: 12.5px;
  }
  .faixa-dele b {
    font-size: 15px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .recebido {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  .em_aberto {
    background: repeating-linear-gradient(-55deg, var(--bandeja) 0 7px, var(--linha) 7px 8px);
  }
  .negado {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .faixa-dele:has([aria-pressed='true']) button[aria-pressed='false'] {
    opacity: 0.62;
  }
  .faixa-dele button:hover {
    opacity: 1 !important;
  }
  .faixa-dele button:focus-visible {
    outline-offset: -3px;
  }
  @keyframes cresce {
    from {
      opacity: 0;
      transform: scaleX(0.2);
    }
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-height: var(--alvo);
    margin-top: 8px;
  }
  h3 span {
    margin-left: 8px;
    color: var(--tinta-2);
    font-weight: 450;
  }
  .atencao {
    color: var(--atencao);
    font-weight: 550;
  }
  .critico {
    color: var(--critico);
    font-weight: 550;
  }
  .so-estreita {
    display: none;
  }
  .mais {
    justify-self: start;
  }
  @media (max-width: 1180px) {
    td.tres {
      white-space: normal;
    }
    .so-estreita {
      display: inline;
    }
  }
  @media (max-width: 480px) {
    .faixa-dele {
      flex-direction: column;
    }
    .faixa-dele button {
      display: flex;
      align-items: center;
      justify-content: space-between;
      flex: none;
      min-height: var(--alvo-g);
    }
  }
</style>
