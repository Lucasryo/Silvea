<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Fita from '../pacotes/Fita.svelte';
  import PopPacote from '../pacotes/PopPacote.svelte';
  import PopVender from '../pacotes/PopVender.svelte';
  import { deFora, resumo, situacao, vivo, type Lista } from '../pacotes/regra';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { Catalogo } from '../salas/catalogo.svelte';

  /** O pacote como dívida dos dois lados: o que a clínica ainda deve em sessão, e o que a pessoa ainda deve em dinheiro. */
  const f = new Fonte(() => le<Lista>('/pacotes-vendidos'));
  const c = new Catalogo();
  onMount(() => {
    void f.busca();
    const para = [vigia(['pacote_vendido', 'caixa', 'compromisso'], f.busca), sessao.pode('VerAgenda') ? c.liga() : () => {}];
    return () => para.forEach((x) => x());
  });
  const vende = sessao.pode('VenderPacote');
  let aba = $state<'andando' | 'olhar' | 'fim'>('andando');
  let acha = $state('');
  const d = $derived(f.dado);
  const andam = $derived(d?.itens.filter(vivo) ?? []);
  const olhar = $derived(d?.itens.filter((p) => situacao(p).pesa) ?? []);
  const fim = $derived(d?.itens.filter((p) => !vivo(p)) ?? []);
  const vistos = $derived((aba === 'andando' ? andam : aba === 'olhar' ? olhar : fim).filter((p) => semAcento(`${p.paciente} ${p.nome}`).includes(semAcento(acha.trim()))));
  let pop = $state.raw<{ q: 'vender'; de: Origem } | { q: 'abre'; id: Id; nome: string; de: Origem } | null>(null);
  // Quem veio de um aviso ou da ficha já abre no pacote.
  $effect(() => {
    const id = rota.pedacos[1];
    const p = d?.itens.find((x) => x.id === id);
    if (p && !pop) pop = { q: 'abre', id: p.id, nome: p.paciente, de: { x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 } };
  });
  function fecha(): void {
    pop = null;
    if (rota.pedacos[1]) rota.vai('/pacotes', true);
  }
  const tipos = $derived(c.em('tipos').map((t) => ({ id: t.id, nome: t.nome, preco: t.preco })));
</script>

<h1 class="so-leitor">Pacotes</h1>
<Faixa>
  <Abas naFaixa nome="Quais pacotes" opcoes={[{ v: 'andando', t: 'Andando' }, { v: 'olhar', t: olhar.length ? `Pedem olhar, ${olhar.length}` : 'Pedem olhar' }, { v: 'fim', t: 'Terminados' }]} valor={aba} onmuda={(v) => (aba = v)} />
  <span class="cresce"></span>
  <Acha nome="Procurar pacote" dica="Nome ou pacote" bind:valor={acha} />
  {#if vende}<button class="bt tinta" onclick={(e) => (pop = { q: 'vender', de: origemDe(e) })}>Vender pacote</button>{/if}
</Faixa>

<div class="pagina">
  {#if d}
    {#if d.soma && d.itens.length}
      <section class="bandeja" aria-labelledby="t-soma">
        <header><h2 id="t-soma" class="cresce">{d.soma.sessoes ? `A clínica ainda deve ${plural(d.soma.sessoes, 'sessão', 'sessões')}` : 'Nenhuma sessão devida'}</h2><span class="legenda"><span><i class="feita"></i>Feita</span><span><i class="paga"></i>Paga, por fazer</span><span><i class="deve"></i>Feita, por pagar</span></span></header>
        <div class="miolo numeros">
          <p><span>Já pago, ainda não atendido</span><Valor v={d.soma.a_atender} /><small>É dinheiro que ainda não é todo da clínica</small></p>
          <p><span>Já atendido, ainda não pago</span><Valor v={d.soma.passou} /></p>
          <p><span>Parcelas a receber</span><Valor v={d.soma.a_receber} /></p>
        </div>
      </section>
    {/if}
    {#if vistos.length}
      <ul>
        {#each vistos as p, i (p.id)}
          {const x = $derived(situacao(p))}
          <li class="sobe" style:--i={i}><button onclick={(e) => (pop = { q: 'abre', id: p.id, nome: p.paciente, de: origemDe(e) })}>
            <span class="quem"><b>{p.paciente}</b><small>{p.nome}</small></span>
            <span class="meio"><Fita {p} /><small>{resumo(p)}</small></span>
            <span class={['diz', { pesa: x.pesa }]}>{x.t}</span>
          </button></li>
        {/each}
      </ul>
    {:else if acha}<div class="nada"><p>Nada com esse nome.</p><button class="bt" onclick={() => (acha = '')}>Limpar</button></div>
    {:else if aba === 'andando'}<Vazio titulo="Nenhum pacote andando" texto="Venda um conjunto de sessões por um preço só. Cada atendimento encerrado gasta uma, e aqui aparece o que ainda se deve a cada {pal.um}.">{#if vende}<button class="bt tinta" onclick={(e) => (pop = { q: 'vender', de: origemDe(e) })}>Vender o primeiro</button>{/if}</Vazio>
    {:else}<p class="apoio nada">{aba === 'olhar' ? 'Nenhum pacote pede olhar agora.' : 'Nenhum pacote terminou nos últimos três meses.'}</p>{/if}
    {#if deFora(d)}<p class="apoio">{deFora(d)}</p>{/if}
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={1} alto={110} /><Osso n={6} alto={64} />{/if}
</div>

{#if pop?.q === 'vender'}<PopVender {tipos} de={pop.de} onfecha={fecha} onvendeu={(p) => { aba = 'andando'; void f.busca(); const { de } = pop!; setTimeout(() => (pop ??= { q: 'abre', id: p.id, nome: p.paciente, de }), 350); }} />
{:else if pop}{#key pop.id}<PopPacote id={pop.id} nome={pop.nome} de={pop.de} onfecha={fecha} onmudou={f.busca} />{/key}{/if}

<style>
  .pagina {
    display: grid;
    gap: 16px;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
  }
  .bandeja > header {
    flex-wrap: wrap;
  }
  .bandeja > header h2 {
    flex-basis: 170px;
  }
  .legenda {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 14px;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .legenda span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .legenda i {
    width: 14px;
    height: 10px;
    border-radius: 3px;
  }
  .feita {
    background: var(--tinta-2);
  }
  .paga {
    background: var(--cor);
  }
  .deve {
    background: repeating-linear-gradient(135deg, var(--critico) 0 2px, var(--critico-suave) 2px 5px);
  }
  .numeros {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
    gap: 12px 20px;
    padding: 14px 16px;
  }
  .numeros span:first-child {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  small {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  ul {
    margin: 0;
    padding: 0;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    list-style: none;
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 320px) minmax(0, 220px);
    align-items: center;
    gap: 8px 24px;
    width: 100%;
    min-height: 64px;
    padding: 10px 16px;
    border: 0;
    background: var(--papel);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  li button:hover {
    background: var(--nevoa);
  }
  .quem b {
    font-weight: 600;
  }
  .meio {
    display: grid;
    gap: 5px;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .diz.pesa {
    color: var(--atencao);
    font-weight: 550;
  }
  .nada {
    display: grid;
    justify-items: start;
    gap: 10px;
    padding: 18px 2px;
  }
  @media (max-width: 900px) {
    li button {
      grid-template-columns: minmax(0, 1fr);
      padding: 12px 14px;
    }
  }
</style>
