<script lang="ts">
  import type { Repasse, Repasses, SemRegra } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { CABEM, contou, linha, resto, resumo } from './fora';
  /** O que pede atenção no mês: linha sem regra, dinheiro que não entrou e atendimento feito que ficou fora da conta. */
  const { d, podeRegra, onregra, onver, onmudou }: { d: Repasses; podeRegra: boolean; onregra: (r: Repasse, s: SemRegra, de: Origem) => void; onver: (r: Repasse, de: Origem) => void; onmudou: () => void } = $props();
  const edita = sessao.pode('EditarFinanceiro');
  const sem = $derived(d.fechado ? [] : d.itens.flatMap((r) => r.sem_regra.map((s) => ({ s, r }))));
  const espera = $derived(d.fechado ? [] : d.itens.filter((r) => r.nao_entrou > 0));
  const fora = $derived(d.fora_da_conta);
  let todos = $state(false);
  const mostra = $derived((fora?.itens ?? []).slice(0, todos ? undefined : CABEM));
  const junto = $derived(resumo(fora));
  const falta = $derived(resto(fora, mostra.length));
  let indo = $state('');
  let erro = $state('');
  /** Sem `id`, todos os que o mês mostra. */
  async function conta(id = ''): Promise<void> {
    indo = id || 'todos';
    erro = '';
    try {
      const r = await pede<{ quantos: number }>('POST', '/repasses/contar', { mes: d.mes, ...(id && { visitas: [id] }) });
      avisos.mostra(contou(r.quantos));
      onmudou();
    } catch (e) {
      erro = recado(e);
    } finally {
      indo = '';
    }
  }
</script>

{#if sem.length || espera.length || mostra.length}
  <section class="bandeja" aria-labelledby="t-antes">
    <header><h2 id="t-antes">{sem.length ? 'Antes de fechar' : mostra.length ? 'Para conferir' : 'Não segura o fechamento'}</h2></header>
    <ul class="miolo">
      {#each sem as x (x.s.id)}<li><span class="cresce"><b>{x.s.procedimento ?? 'Atendimento'} de {x.s.paciente ?? 'paciente'} está sem regra</b><small>{reais(x.s.valor)}, em {diaCurto(x.s.dia)}. Sem regra, {x.r.profissional.curto} recebe zero por ele.</small></span>{#if edita}<button class="bt" disabled={!podeRegra} onclick={(e) => onregra(x.r, x.s, origemDe(e))}>Criar regra</button>{/if}</li>{/each}
      {#if junto}<li><span class="cresce"><b>{junto.t}</b><small>{junto.diz}</small></span>{#if edita}<button class="bt tinta" disabled={Boolean(indo)} onclick={() => conta()}>{junto.botao}</button>{/if}</li>{/if}
      {#each mostra as x (x.id)}
        {const l = $derived(linha(x))}
        <li><span class="cresce"><b>{l.t}</b><small>{l.diz}</small></span>{#if x.porque === 'convenio'}<a class="bt" href="/convenios" aria-label="Abrir Convênios para {x.servico} de {x.paciente}" {@attach liga}>Abrir Convênios</a>{:else if edita}<button class="bt" disabled={Boolean(indo)} aria-label="Contar {x.servico} de {x.paciente}" onclick={() => conta(x.id)}>Contar</button>{/if}</li>
      {/each}
      {#if falta}<li>{#if !todos && (fora?.itens.length ?? 0) > CABEM}<button class="bt" onclick={() => (todos = true)}>Mostrar mais</button>{:else}<small>E mais {falta}. Aparecem aqui conforme os de cima entram.</small>{/if}</li>{/if}
      {#if erro}<li><p class="erro" role="alert">{erro}</p></li>{/if}
      {#each espera as r (r.profissional.id)}<li><span class="cresce"><b>{r.profissional.curto}: {reais(r.nao_entrou)} ainda não {r.nao_entrou === 100 ? 'entrou' : 'entraram'}</b><small>{r.retido ? `Seguram ${reais(r.retido)} de repasse. Contam no mês em que o dinheiro chegar.` : r.sem_regra.length ? 'Ainda sem regra de repasse.' : 'O repasse é fixo e não espera por eles.'}</small></span><button class="bt" onclick={(e) => onver(r, origemDe(e))}>Ver quais</button></li>{/each}
    </ul>
  </section>
{/if}

<style>
  h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .miolo {
    padding: 0;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 12px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 560px) {
    li {
      flex-wrap: wrap;
    }
    li .cresce {
      flex-basis: 70%;
    }
    li .bt {
      margin-left: 29px;
    }
  }
</style>
