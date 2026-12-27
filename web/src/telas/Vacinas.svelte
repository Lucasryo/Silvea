<script lang="ts">
  import { vigia } from '../dinheiro/fonte.svelte';
  import { telefone } from '../pacientes/diz';
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { faltaOuFaz } from '../areas/tempo';
  import type { PrevencaoVencendo, Vencendo } from '../areas/tipos';
  import { daPrevencao, daVacina, junta, type AChamar, type Fio } from '../areas/vacinas/regra';
  import PopVacinas from '../areas/vacinas/PopVacinas.svelte';
  import { zap } from '../comercial/regra';
  import { le, recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, somaDias } from '../nucleo/tempo';
  import Mensagem from '../orcamentos/Mensagem.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Quem chamar para a próxima dose. A mensagem já vem pronta, e quem manda é a pessoa. */
  let dias = $state(30);
  /** Em clínica de animal, vacina e prevenção na mesma lista: é um telefonema só. */
  const previne = pal.bicho && sessao.tem('veterinaria');
  let fios = $state.raw<Fio[] | null>(null);
  let erro = $state('');
  let falados = $state<string[]>([]);
  let pop = $state.raw<{ q: 'chama' | 'carteira'; v: AChamar; de: Origem } | null>(null);
  let n = 0;
  const l = $derived(junta(...(fios ?? [])));
  const uma = async (q: number, cursor?: string): Promise<Fio> => {
    const fim = `vencendo?ate=${somaDias(sessao.hoje, dias)}${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`;
    if (q) return le<{ itens: PrevencaoVencendo[]; cursor: string | null }>(`/prevencoes/${fim}`).then((r) => ({ itens: r.itens.map(daPrevencao), cursor: r.cursor }));
    return le<{ itens: Vencendo[]; cursor: string | null }>(`/vacinas/${fim}`).then((r) => ({ itens: r.itens.map(daVacina), cursor: r.cursor }));
  };
  async function busca(mais = false): Promise<void> {
    const vez = ++n;
    try {
      const q = l.falta;
      const r = mais && fios && q !== null ? await uma(q, fios[q]!.cursor!).then((p) => fios!.map((f, i) => (i === q ? { itens: [...f.itens, ...p.itens], cursor: p.cursor } : f))) : await Promise.all(previne ? [uma(0), uma(1)] : [uma(0)]);
      if (vez !== n) return;
      fios = r;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['vacina', 'prevencao'], () => void busca());
  });
  /** Quem não lê prontuário chama a pessoa pelo dia, sem saber de quê. */
  const comNome = $derived(l.itens.some((v) => v.o_que));
  const veCarteira = $derived(sessao.pode('VerProntuario'));
  const passou = $derived(l.itens.filter((v) => v.proxima_em < sessao.hoje).length);
  const fone = (v: AChamar): string | null => v.telefone ?? v.tutor?.telefone ?? null;
</script>

<h1 class="so-leitor">Vacinas</h1>
<div class="pagina pilha">
  <div class="linha larga quebra">
    <div class="linha" role="group" aria-label="Até quando">{#each [7, 30, 90] as d (d)}<button class="pilula" aria-pressed={dias === d} onclick={() => { dias = d; void busca(); }}>{d} dias</button>{/each}</div>
    {#if l.itens.length}<p class="apoio" role="status">{l.itens.length}{l.falta !== null ? ' ou mais' : ''} para chamar{passou ? `, ${passou} já ${passou === 1 ? 'passou' : 'passaram'} da data` : ''}</p>{/if}
  </div>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>
  {:else if !fios}<Osso n={8} alto={44} />
  {:else if !l.itens.length}<div class="vazia"><h2>Ninguém para chamar {dias === 7 ? 'esta semana' : `em ${dias} dias`}</h2><p class="apoio">Quando você registra {previne ? 'uma vacina ou um vermífugo' : 'uma dose'} e escreve a data da próxima, o {pal.um} aparece aqui antes de vencer.</p></div>
  {:else}
    <Tabela nome={previne ? 'Vacina e prevenção que vencem' : 'Quem está para tomar dose'}>
      {#snippet alto()}<th>{pal.Um}</th>{#if comNome}<th>{previne ? 'O que vence' : 'Vacina'}</th>{/if}<th>{previne ? 'Quando' : 'Próxima dose'}</th><th class="larga">Telefone</th><th></th>{/snippet}
      {#snippet linhas()}{#each l.itens as v (v.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <tr data-id={v.id} class={{ abre: veCarteira }} onclick={(e) => { if (veCarteira && !(e.target as Element).closest('a, button')) pop = { q: 'carteira', v, de: origemDe(e) }; }}><td class="um"><b><Pessoa id={v.paciente.id} nome={v.paciente.nome} /></b>{#if v.tutor}<small>de {v.tutor.nome}</small>{/if}</td>
          {#if comNome}<td class="tres">{v.o_que ?? ''}</td>{/if}
          <td class="quatro"><span class={{ atrasou: v.proxima_em < sessao.hoje }}>{v.proxima_em < sessao.hoje ? `passou ${faltaOuFaz(v.proxima_em, sessao.hoje)}` : faltaOuFaz(v.proxima_em, sessao.hoje)}</span> <small>{diaCheio(v.proxima_em)}</small></td>
          <td class="larga">{fone(v) ? telefone(fone(v)!) : 'sem telefone'}</td>
          <td class="acao dois">{#if veCarteira}<button class="bt solto fora" onclick={(e) => (pop = { q: 'carteira', v, de: origemDe(e) })}>Carteira</button>{/if}<button class="bt" onclick={(e) => (pop = { q: 'chama', v, de: origemDe(e) })}>{falados.includes(v.id) ? 'Chamado' : 'Chamar'}</button></td></tr>{/each}{/snippet}
    </Tabela>
    {#if l.falta !== null}<button class="bt" onclick={() => busca(true)}>Mostrar mais</button>{/if}
  {/if}
</div>

{#if pop?.q === 'carteira'}<PopVacinas paciente={pop.v.paciente.id} nome={pop.v.paciente.nome} de={pop.de} onfecha={() => (pop = null)} onmudou={() => busca()} />
{:else if pop?.q === 'chama'}{const v = $derived(pop.v)}{const f = $derived(fone(v))}
  <Pop capa="aviso" titulo="Chamar {v.tutor?.nome ?? v.paciente.nome}" sub="{alta([v.o_que ?? 'próxima dose', pal.bicho && `para ${v.paciente.nome}`, diaCheio(v.proxima_em)].filter(Boolean).join(', '))}." de={pop.de} largura={400} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<Mensagem texto={v.mensagem} oncopia={() => (falados = [...falados, v.id])} />
      <div class="linha quebra pes">{#if f}<a class="bt" href={zap(f.replace(/\D/g, ''), v.mensagem)} target="_blank" rel="noreferrer" onclick={() => (falados = [...falados, v.id])}>Abrir no WhatsApp</a><a class="bt" href="tel:{f}">Ligar</a>{/if}{#if sessao.pode('EditarAgenda')}<button class="bt" onclick={() => { pedidos.marcar = { paciente: v.paciente }; rota.vai('/agenda'); fecha(); }}>Marcar</button>{/if}{#if veCarteira}<button class="bt solto dentro" onclick={() => (pop = { q: 'carteira', v, de: pop!.de })}>Ver a carteira</button>{/if}</div>{/snippet}</Pop>{/if}

<style>
  .um small {
    display: block;
    margin: 0;
    white-space: normal;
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
  .abre {
    cursor: pointer;
  }
  .dentro {
    display: none;
  }
  @media (max-width: 760px) {
    .dentro {
      display: inline-flex;
    }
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
