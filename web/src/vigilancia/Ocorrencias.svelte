<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaFalado, horaDe, partes, somaDias } from '../nucleo/tempo';
  import type { Id, Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { grau, type Ocorrencia, type Ocorrencias } from './dados';
  import type { Dados } from './dados.svelte';
  import PopOcorrencia from './PopOcorrencia.svelte';

  /** O que saiu do esperado. Só some quando alguém fez, respondeu por isso e outra olhada confirmou. */
  const { d }: { d: Dados } = $props();
  let quais = $state<'abertas' | 'fechadas'>('abertas');
  let v = $state.raw<Ocorrencias | null>(null);
  let erro = $state('');
  let mais = $state(false);
  let pop = $state.raw<{ o: Ocorrencia | null; de: Origem } | null>(null);
  let vez = 0;
  async function busca(continua = false): Promise<void> {
    const n = ++vez;
    mais = continua;
    try {
      const r = await le<Ocorrencias>(`/ocorrencias?situacao=${quais}${continua && v?.cursor ? `&cursor=${v.cursor}` : ''}`);
      if (n !== vez) return;
      v = continua && v ? { ...r, itens: [...v.itens, ...r.itens] } : r;
      erro = '';
      const q: Id | null = rota.parametros.get('abre');
      if (q) {
        rota.vai('/vigilancia/ocorrencias', true);
        const o = v.itens.find((x) => x.id === q);
        if (o) pop = { o, de: origemDe(null) };
      }
    } catch (e) {
      if (n === vez) erro = recado(e);
    } finally {
      if (n === vez) mais = false;
    }
  }
  $effect(() => {
    void [d.vez, quais];
    untrack(() => void busca());
  });
  onMount(() => {
    if (!rota.parametros.get('nova')) return;
    rota.vai('/vigilancia/ocorrencias', true);
    pop = { o: null, de: origemDe(null) };
  });
  const dia = (q: Instante): string => {
    const x = partes(q, sessao.fuso).dia;
    return x === sessao.hoje || x === somaDias(sessao.hoje, -1) ? alta(diaFalado(x, sessao.hoje)) : diaCurto(x);
  };
  /** O que abriu a ocorrência fica escrito; embaixo, como o aparelho está agora. */
  const agora = (o: Ocorrencia): string => {
    if (o.corrigida) return `A leitura foi corrigida para ${grau(o.corrigida.atual)} °C`;
    if (!o.ultima || o.conferida) return '';
    return `Última leitura: ${grau(o.ultima.atual)} °C, ${diaFalado(o.ultima.dia, sessao.hoje)} às ${horaDe(o.ultima.quando, sessao.fuso)}${o.ultima.fora ? ', ainda fora da faixa' : ', de volta à faixa'}`;
  };
  const passo = (o: Ocorrencia): { t: string; tom: string } => (o.conferida ? { t: 'Conferida', tom: 'feito' } : o.atrasada ? { t: 'Prazo passou', tom: 'critico' } : !o.acao ? { t: 'Falta a ação', tom: 'atencao' } : !o.responsavel ? { t: 'Falta o responsável', tom: 'atencao' } : { t: 'Falta conferir', tom: '' });
</script>

<div class="linha alto">
  <Segmento nome="Quais" valor={quais} opcoes={[{ v: 'abertas', t: 'Abertas' }, { v: 'fechadas', t: 'Conferidas' }]} onmuda={(x) => { quais = x; v = null; }} />
  <span class="cresce"></span>
  <button class="bt tinta" onclick={(e) => (pop = { o: null, de: origemDe(e) })}>Abrir ocorrência</button>
</div>
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
{#if v?.itens.length}
  <Tabela nome="Ocorrências" vez={v.itens}>
    {#snippet alto()}<th>O que aconteceu</th><th>Quando</th><th class="larga">Responsável</th><th class="larga">Prazo</th><th>Situação</th>{/snippet}
    {#snippet linhas()}
      {#each v!.itens as o (o.id)}
        {const p = $derived(passo(o))}
        <tr data-id={o.id} class="toca" onclick={naLinha((e) => (pop = { o, de: origemDe(e.target as Element) }))}>
          <td class="um"><button class="nome" onclick={(e) => (pop = { o, de: origemDe(e) })}>{o.o_que}</button>{#if agora(o)}<small class="agora">{agora(o)}</small>{/if}</td>
          <td class="tres apagado">{dia(o.aberta_em)}</td>
          <td class="larga apagado">{o.responsavel?.nome ?? ''}</td>
          <td class="larga apagado">{o.prazo ? diaCurto(o.prazo) : ''}</td>
          <td class="quatro"><span class={['etiqueta', p.tom]}>{p.t}</span></td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
  {#if v.cursor}<button class="bt mais" disabled={mais} onclick={() => busca(true)}>Ver mais</button>{/if}
{:else if v}<p class="apoio nada">{quais === 'abertas' ? 'Nenhuma ocorrência aberta. Temperatura fora da faixa e lote reprovado abrem uma sozinhos; o resto, quem viu abre.' : 'Nenhuma ocorrência conferida ainda.'}</p>
{:else if !erro}<Osso />{/if}

{#if pop && v}{#key pop}<PopOcorrencia o={pop.o} equipe={v.equipe} de={pop.de} onmudou={() => void d.busca()} onfecha={() => (pop = null)} />{/key}{/if}

<style>
  .alto {
    margin-bottom: 14px;
  }
  .agora {
    display: block;
    color: var(--tinta-2);
    white-space: normal;
  }
  .nada {
    max-width: 520px;
    padding: 18px 0;
  }
  .mais {
    margin-top: 12px;
  }
</style>
