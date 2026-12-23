<script lang="ts">
  import { vigia } from '../dinheiro/fonte.svelte';
  import { telefone } from '../pacientes/diz';
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { faltaOuFaz } from '../areas/tempo';
  import type { Vencendo } from '../areas/tipos';
  import PopVacinas from '../areas/vacinas/PopVacinas.svelte';
  import { zap } from '../comercial/regra';
  import { le, recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, somaDias } from '../nucleo/tempo';
  import Mensagem from '../orcamentos/Mensagem.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Quem chamar para a próxima dose. A mensagem já vem pronta, e quem manda é a pessoa. */
  let dias = $state(30);
  let l = $state.raw<Vencendo[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let falados = $state<string[]>([]);
  let pop = $state.raw<{ q: 'chama' | 'carteira'; v: Vencendo; de: Origem } | null>(null);
  let n = 0;
  async function busca(mais = false): Promise<void> {
    const vez = ++n;
    try {
      const r = await le<{ itens: Vencendo[]; cursor: string | null }>(`/vacinas/vencendo?ate=${somaDias(sessao.hoje, dias)}${mais && cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`);
      if (vez !== n) return;
      l = mais ? [...(l ?? []), ...r.itens] : r.itens;
      cursor = r.cursor;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['vacina'], () => void busca());
  });
  const passou = $derived((l ?? []).filter((v) => v.proxima_em < sessao.hoje).length);
  const fone = (v: Vencendo): string | null => v.telefone ?? v.tutor?.telefone ?? null;
</script>

<h1 class="so-leitor">Vacinas</h1>
<div class="pagina pilha">
  <div class="linha larga quebra">
    <div class="linha" role="group" aria-label="Até quando">{#each [7, 30, 90] as d (d)}<button class="pilula" aria-pressed={dias === d} onclick={() => { dias = d; void busca(); }}>{d} dias</button>{/each}</div>
    {#if l?.length}<p class="apoio" role="status">{l.length}{cursor ? ' ou mais' : ''} para chamar{passou ? `, ${passou} já ${passou === 1 ? 'passou' : 'passaram'} da data` : ''}</p>{/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>
  {:else if !l}<Osso n={8} alto={44} />
  {:else if !l.length}<div class="vazia"><h2>Ninguém para chamar {dias === 7 ? 'esta semana' : `em ${dias} dias`}</h2><p class="apoio">Quando você registra uma dose e escreve a data da próxima, o {pal.um} aparece aqui antes de vencer.</p></div>
  {:else}
    <Tabela nome="Quem está para tomar dose">
      {#snippet alto()}<th>{pal.Um}</th><th>Vacina</th><th>Próxima dose</th><th class="larga">Telefone</th><th></th>{/snippet}
      {#snippet linhas()}{#each l ?? [] as v (v.id)}
        <tr data-id={v.id}><td class="um"><b><Pessoa id={v.paciente.id} nome={v.paciente.nome} /></b>{#if v.tutor}<small>de {v.tutor.nome}</small>{/if}</td>
          <td class="tres">{v.vacina}{v.dose ? `, ${v.dose.toLowerCase()}` : ''}</td>
          <td class="quatro"><span class={{ atrasou: v.proxima_em < sessao.hoje }}>{v.proxima_em < sessao.hoje ? `passou ${faltaOuFaz(v.proxima_em, sessao.hoje)}` : faltaOuFaz(v.proxima_em, sessao.hoje)}</span> <small>{diaCheio(v.proxima_em)}</small></td>
          <td class="larga">{fone(v) ? telefone(fone(v)!) : 'sem telefone'}</td>
          <td class="acao dois"><button class="bt solto fora" onclick={(e) => (pop = { q: 'carteira', v, de: origemDe(e) })}>Carteira</button><button class="bt" onclick={(e) => (pop = { q: 'chama', v, de: origemDe(e) })}>{falados.includes(v.id) ? 'Chamado' : 'Chamar'}</button></td></tr>{/each}{/snippet}
    </Tabela>
    {#if cursor}<button class="bt" onclick={() => busca(true)}>Mostrar mais</button>{/if}
  {/if}
</div>

{#if pop?.q === 'carteira'}<PopVacinas paciente={pop.v.paciente.id} nome={pop.v.paciente.nome} de={pop.de} onfecha={() => (pop = null)} onmudou={() => busca()} />
{:else if pop?.q === 'chama'}{const v = $derived(pop.v)}{const f = $derived(fone(v))}
  <Pop titulo="Chamar {v.tutor?.nome ?? v.paciente.nome}" sub="{v.vacina}{v.dose ? `, ${v.dose}` : ''}, {pal.bicho ? `para ${v.paciente.nome}, ` : ''}{diaCheio(v.proxima_em)}." de={pop.de} largura={400} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<Mensagem texto={v.mensagem} oncopia={() => (falados = [...falados, v.id])} />
      <div class="linha quebra pes">{#if f}<a class="bt" href={zap(f.replace(/\D/g, ''), v.mensagem)} target="_blank" rel="noreferrer" onclick={() => (falados = [...falados, v.id])}>Abrir no WhatsApp</a><a class="bt" href="tel:{f}">Ligar</a>{/if}{#if sessao.pode('EditarAgenda')}<button class="bt" onclick={() => { pedidos.marcar = { paciente: v.paciente }; rota.vai('/agenda'); fecha(); }}>Marcar</button>{/if}</div>{/snippet}</Pop>{/if}

<style>
  .um small {
    display: block;
    margin: 0;
  }
  small {
    margin-left: 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .atrasou {
    color: var(--atencao);
    font-weight: 600;
  }
  .acao {
    text-align: right;
  }
  @media (max-width: 760px) {
    .fora {
      display: none;
    }
  }
  .pes {
    margin-top: 10px;
  }
  .vazia {
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
</style>
