<script lang="ts">
  import { slide } from 'svelte/transition';
  import { prefersReducedMotion } from 'svelte/motion';
  import type { LinhaRepasse } from '../dinheiro/tipos';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaCurto } from '../nucleo/tempo';
  import Icone from '../pecas/Icone.svelte';
  import { mesFalado } from '../dinheiro/mes';
  import { quanto, type Qual } from './conta';
  /** Cada atendimento com a sua conta em palavras, para conferir com a calculadora. A conta vem do servidor. */
  const { linhas, qual }: { linhas: LinhaRepasse[]; qual: Qual } = $props();
  /** O que ainda não entrou também aparece no que a pessoa tem a receber, depois do que já vale. */
  const v = $derived(qual === 'a_receber' ? linhas.toSorted((a, b) => Number(!quanto(a, qual)) - Number(!quanto(b, qual))) : linhas.filter((l) => qual === 'produzido' || quanto(l, qual) !== 0));
  const soma = $derived(v.reduce((s, l) => s + quanto(l, qual), 0));
  const tira = $derived(qual === 'nao_entrou' || qual === 'descontos');
  let aberta = $state<string | null>(null);
  let quantas = $state(30);
  const como = (l: LinhaRepasse): string => (l.situacao === 'glosa' ? 'convênio negou' : l.conta_em ? `conta em ${mesFalado(l.conta_em, sessao.hoje)}` : l.entrou ? 'entrou' : 'ainda não entrou');
</script>

<ul>
  {#each v.slice(0, quantas) as l, i (l.id)}
    <li class="sobe" style:--i={Math.min(i, 10)}>
      <button aria-expanded={aberta === l.id} onclick={() => (aberta = aberta === l.id ? null : l.id)}>
        <span class="dia">{diaCurto(l.dia)}</span>
        <span class="cresce"><b class="corta">{l.paciente.nome}</b><small class="corta">{l.procedimento.nome}{l.convenio ? `, ${l.convenio.nome}` : ', particular'}</small></span>
        <span class="fim"><b>{tira ? comSinal(-quanto(l, qual)) : reais(quanto(l, qual))}</b><small class={{ falta: !l.entrou }}>{como(l)}</small></span>
        <span class={['vira', { aberta: aberta === l.id }]}><Icone nome="baixo" /></span>
      </button>
      {#if aberta === l.id}
        <div class="conta" transition:slide={{ duration: prefersReducedMotion.current ? 0 : 220 }}>
          <p><b>{l.conta}.</b></p>
          <dl>
            <div><dt>Valor do atendimento</dt><dd>{reais(l.valor)}</dd></div>
            {#if l.taxa}<div><dt>Taxa do cartão</dt><dd>{comSinal(-l.taxa)}</dd></div>{/if}
            {#if l.desconto}<div><dt>{alta(l.desconto_nome ?? 'desconto')}</dt><dd>{comSinal(-l.desconto)}</dd></div>{/if}
            {#if l.retido}<div><dt>Repasse que espera</dt><dd>{reais(l.retido)}</dd></div>{:else}<div><dt>Repasse</dt><dd>{reais(l.repasse)}</dd></div>{/if}
          </dl>
          {#if l.regra}<p class="apoio">Regra: {l.regra.nome}, desde {diaCheio(l.regra.de)}.</p>{/if}
          {#if l.explicacao}<p class="apoio">{l.explicacao}</p>{/if}
        </div>
      {/if}
    </li>
  {:else}<li class="apoio">Nenhum atendimento aqui.</li>{/each}
</ul>
{#if v.length > quantas}<button class="bt todo" onclick={() => (quantas += 50)}>Mostrar mais {Math.min(50, v.length - quantas)} de {v.length - quantas}</button>{/if}
{#if v.length > 1}<p class="soma linha larga"><span>Soma de {v.length} atendimentos</span><b>{tira ? comSinal(-soma) : reais(soma)}</b></p>{/if}

<style>
  ul {
    margin-inline: -10px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li.apoio {
    padding: 10px;
  }
  button:not(.bt) {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 9px 10px;
    border-radius: var(--r);
  }
  button:not(.bt):hover {
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small,
  .dia {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .fim {
    text-align: right;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .falta {
    color: var(--atencao);
  }
  .vira {
    color: var(--tinta-3);
    transition: transform 220ms var(--curva);
  }
  .aberta {
    transform: rotate(180deg);
  }
  .conta {
    margin: 0 10px 12px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 13.5px;
  }
  dl {
    display: grid;
    gap: 6px;
    margin: 10px 0;
  }
  dl div {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  dt {
    color: var(--tinta-2);
  }
  .soma {
    padding-top: 14px;
    border-top: 1.5px solid var(--tinta);
  }
</style>
