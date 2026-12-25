<script lang="ts">
  import { onMount } from 'svelte';
  import { pal } from '../areas/palavras.svelte';
  import { AJUSTES } from '../config/ajustes';
  import PopAjuste from '../config/PopAjuste.svelte';
  import { vigia } from '../dinheiro/fonte.svelte';
  import type { Ajuste, Regra, Regras } from '../gestao/tipos';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Escreve from './Escreve.svelte';
  import FeitosPop from './Feitos.svelte';
  import Oficina from './Oficina.svelte';
  import { ehRotina, NIVEIS, relogio, type Catalogo, type Feitos, type Lido, type Rotina } from './regra';

  /** As rotinas da clínica: escrever, provar no passado, ligar, frear e ver o que foi feito. */
  interface Props { v: Regras; cat: Catalogo; onmudou: () => Promise<void>; onregra: (r: Lido, de: Origem) => void }
  const { v, cat, onmudou, onregra }: Props = $props();
  const minhas = $derived(v.itens.filter(ehRotina));
  const faltam = $derived(cat.prontas.filter((g) => !minhas.some((r) => r.quando === g.id)));
  type Aberta = { q: 'oficina'; quando: string; id?: string; lido?: { texto: string; r: Lido }; de: Origem | undefined } | { q: 'feitos'; so?: string; de: Origem | undefined } | { q: 'freio'; a: Ajuste; de: Origem };
  let pop = $state.raw<Aberta | null>(null);
  let feitos = $state.raw<Feitos | null>(null);
  let ajustes = $state.raw<Ajuste[]>([]);
  let indo = $state(false);
  const buscaFeitos = (): void => void le<Feitos>('/regras/feitos?dias=7').then((r) => (feitos = r), () => {});
  const buscaAjustes = (): Promise<void> => le<{ itens: Ajuste[] }>('/ajustes').then((r) => void (ajustes = r.itens), () => {});
  onMount(() => {
    buscaFeitos();
    void buscaAjustes();
    // Quem chega do Hoje já cai na rotina que parou, ou no que foi feito.
    const abre = rota.parametros.get('abre');
    const r = minhas.find((x) => x.id === abre);
    if (r) pop = { q: 'oficina', quando: r.quando, id: r.id, de: undefined };
    else if (rota.parametros.has('feitos')) pop = { q: 'feitos', de: undefined };
    return vigia(['mensagem', 'tarefa', 'regra'], buscaFeitos);
  });
  const da = (r: Rotina): Feitos['itens'][number] | undefined => feitos?.itens.find((x) => x.regra_id === r.id);
  const g = (id: string): Catalogo['prontas'][number] | undefined => cat.prontas.find((x) => x.id === id);
  const nivel = (r: Rotina): string => NIVEIS.find((n) => n.v === r.nivel)!.t;
  const conta = (chave: string): Ajuste | undefined => ajustes.find((a) => a.chave === chave);
  const freios = $derived([
    { chave: 'horario_mensagens', t: `Das ${relogio(cat.freios.de)} às ${relogio(cat.freios.ate)}` },
    { chave: 'mensagens_semana', t: `Até ${cat.freios.semana} por pessoa na semana` },
    { chave: 'mensagens_dia', t: `Até ${cat.freios.dia} por dia` },
  ]);
  async function guarda(a: Ajuste, valor: string | number): Promise<void> {
    await pede('PUT', `/ajustes/${a.chave}`, { valor, versao: a.versao });
    await Promise.all([buscaAjustes(), onmudou()]);
  }
  async function para(volta = false): Promise<void> {
    const a = conta('rotinas');
    if (!a) return;
    indo = true;
    const valor = cat.paradas ? 'andando' : 'paradas';
    try {
      await guarda(a, valor);
      buscaFeitos();
      if (!volta) avisos.mostra(valor === 'paradas' ? 'Tudo parado. O que não saiu voltou a esperar você.' : 'As rotinas voltaram a andar.', () => void para(true));
    } catch (e) {
      avisos.ruim(recado(e));
      await buscaAjustes();
    }
    indo = false;
  }
  async function pronta(r: Regra): Promise<void> {
    await onmudou();
    buscaFeitos();
    if (pop?.q === 'oficina') pop = { q: 'oficina', quando: r.quando, id: r.id, de: pop.de };
  }
  const aberta = $derived(pop?.q === 'oficina' && pop.id ? (minhas.find((r) => r.id === (pop as { id?: string }).id) ?? null) : null);
</script>

<div class="rotinas">
  <Escreve onleu={(texto, r, de) => (r.tipo === 'regra' ? onregra(r, de) : (pop = { q: 'oficina', quando: r.quando!, id: minhas.find((x) => x.quando === r.quando && (x.profissional_id ?? null) === (r.profissional_id ?? null))?.id, lido: { texto, r }, de }))} />

  {#if feitos?.frase}
    <button class="fez carta cartao" onclick={(e) => (pop = { q: 'feitos', de: origemDe(e) })}><span class="cresce"><b>O que a Silvea fez</b><small>Nos últimos 7 dias: {feitos.frase}</small></span><span class="abre">Ver tudo</span></button>
  {/if}

  {#if minhas.length}
    <section aria-labelledby="t-ligadas">
      <header class="linha larga quebra"><h2 id="t-ligadas">{cat.paradas ? 'Tudo parado' : 'Suas rotinas'}</h2><button class={['bt', { tinta: cat.paradas, critico: !cat.paradas }]} disabled={indo || !conta('rotinas')} onclick={() => para()}>{cat.paradas ? 'Soltar as rotinas' : 'Parar tudo'}</button></header>
      <div class="grade">
        {#each minhas as r, i (r.id)}
          {const f = $derived(da(r))}
          <button class={['carta cartao rotina sobe', { off: !r.ligada || cat.paradas }]} style:--i={i} onclick={(e) => (pop = { q: 'oficina', quando: r.quando, id: r.id, de: origemDe(e) })}>
            <span class="linha"><b class="cresce">{g(r.quando)?.nome ?? 'Rotina'}</b>{#if r.parou}<span class="etiqueta atencao">Parou sozinha</span>{:else if !r.ligada}<span class="etiqueta">Desligada</span>{:else}<span class="etiqueta cor">{nivel(r)}</span>{/if}</span>
            <span class="diz">{r.parou?.porque ?? r.frase}</span>
            <small>{f?.frase || 'Ainda não precisou agir.'}</small>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  <section class="freios" aria-label="Freios">
    <h2>Freios de todas</h2>
    <div class="linha quebra">{#each freios as x (x.chave)}<button class="bt" disabled={!conta(x.chave)} onclick={(e) => (pop = { q: 'freio', a: conta(x.chave)!, de: origemDe(e) })}>{x.t}</button>{/each}</div>
    <p class="miudo">A conta soma tudo o que a pessoa recebeu, de qualquer rotina ou de alguém da equipe. Se uma rotina sair do normal dela, para sozinha e avisa você.</p>
  </section>

  {#if faltam.length}
    <section aria-labelledby="t-prontas">
      <h2 id="t-prontas">Prontas para ligar</h2>
      <p class="apoio">Antes de ligar, você vê o que cada uma teria feito com os seus {pal.uns}.</p>
      <div class="grade">
        {#each faltam as x, i (x.id)}
          <button class="carta cartao rotina sobe" style:--i={i} onclick={(e) => (pop = { q: 'oficina', quando: x.id, de: origemDe(e) })}><b>{x.nome}</b><span class="diz">{x.serve}</span><small class="ver">Ver no passado</small></button>
        {/each}
      </div>
    </section>
  {/if}
</div>

{#if pop?.q === 'oficina'}
  {const x = $derived(pop)}
  <Pop titulo={g(x.quando)?.nome ?? 'Rotina'} sub={g(x.quando)?.serve ?? ''} de={x.de} tipo="gaveta" largura={1080} onfecha={() => (pop = null)}>
    {#snippet children()}{#key `${x.quando} ${aberta?.id} ${aberta?.versao}`}<Oficina quando={x.quando} {cat} rotina={aberta} lido={x.lido ?? null} onpronto={(r) => void pronta(r)} onvelha={() => void onmudou()} />{/key}{/snippet}
  </Pop>
{:else if pop?.q === 'feitos'}<FeitosPop de={pop.de} onfecha={() => (pop = null)} onmudou={buscaFeitos} />
{:else if pop?.q === 'freio'}
  {const a = $derived(pop.a)}
  <PopAjuste {a} titulo={AJUSTES[a.chave]?.nome ?? a.nome} diz={AJUSTES[a.chave]?.valor ?? String} de={pop.de} onfecha={() => (pop = null)} onguarda={(n) => guarda(a, n)} />
{/if}

<style>
  .rotinas {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 28px;
  }
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
  }
  .grade {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 290px), 1fr));
    gap: 12px;
  }
  .rotina {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    padding: 14px 16px;
    text-align: left;
  }
  b {
    font-weight: 600;
  }
  .diz {
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.5;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .rotina small {
    margin-top: auto;
    padding-top: 6px;
    color: var(--tinta);
    font-weight: 550;
  }
  .off {
    background: var(--nevoa);
  }
  .off b {
    color: var(--tinta-2);
  }
  .ver,
  .abre {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 5px;
    font-weight: 550;
  }
  .fez {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
    text-align: left;
  }
  .fez small {
    margin-top: 2px;
    font-size: 13px;
  }
  .abre {
    flex: none;
    font-size: 13px;
  }
  .freios {
    padding-block: 18px;
    border-block: 1px solid var(--linha);
  }
</style>
