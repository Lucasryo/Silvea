<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, untrack } from 'svelte';
  import { recado } from '../nucleo/api';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id, Marca } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { leVideo, video } from './equipe.svelte';
  import Flutua from './Flutua.svelte';
  import Painel from './Painel.svelte';
  import type { VideoDaConsulta } from './tipos';

  /** O vídeo dentro da consulta: o convite antes, a conversa durante, e o que ficou no prontuário depois. */
  interface Props { atendimento: Id; compromisso: Id | null; paciente: Id; nome: string; aberta: boolean; /** Pediram o vídeo num horário que era na clínica. */ quer: boolean; onmarca: (m: Marca[]) => void; ontem: (sim: boolean) => void }
  const { atendimento, compromisso, paciente, nome, aberta, quer, onmarca, ontem }: Props = $props();
  let d = $state.raw<VideoDaConsulta | null>(null);
  let erro = $state('');
  let porque = $state('');
  let escreve = $state(false);
  let pop = $state.raw<{ q: 'termo' | 'link'; i: number; de: Origem } | null>(null);
  const quem = $derived(d?.tutor ?? nome);
  const curto = $derived(primeiro(quem));
  const aqui = $derived(video.da(atendimento));
  /** Para quem tem o módulo, o convite só aparece quando o horário é por vídeo. Nos outros, fica uma linha quieta. */
  const convida = $derived(Boolean(aberta && d?.cabe && d.minha && !aqui));
  const espera = $derived(d?.sala?.paciente_aqui);
  /** Já conversaram, e o vídeo foi encerrado: abrir de novo é exceção, não o próximo passo. */
  const ja = $derived(Boolean(d && !d.sala && d.conversas.length));
  let pedidas = 0;
  let lida = 0;
  /** A resposta de um pedido antigo não passa por cima da nova. */
  async function busca(): Promise<void> {
    const n = ++pedidas;
    const vale = (): boolean => n > lida && Boolean((lida = n));
    try {
      const x = await leVideo(atendimento);
      if (vale()) [d, erro] = [x, ''];
    } catch (e) {
      if (vale()) erro = recado(e);
    }
  }
  /**
   * Na clínica e sem sala, nada muda sem aviso: a sala que abre e o horário que passa a ser por vídeo chegam na hora.
   * O relógio fica para o que não avisa: quem some da sala, a hora de abrir, a leitura que falhou e o fio que caiu.
   */
  const relogio = $derived(!d || Boolean(erro) || d.por_video || d.sala || quer || !sessao.ligado);
  onMount(() => {
    void busca();
    const t = setInterval(() => relogio && aberta && !aqui && !document.hidden && void busca(), 20_000);
    const logo = (): void => void (!aqui && busca());
    const soltas = [
      aoVivo.ouve('mudou', (x) => (x as { tipo: string }).tipo === 'video' && logo()),
      aoVivo.ouve('compromisso', (x) => (x as { id: Id }).id === compromisso && logo()),
      aoVivo.ouve('recarregue', logo),
    ];
    return () => {
      clearInterval(t);
      for (const s of soltas) s();
    };
  });
  $effect(() => {
    void aqui;
    void aberta;
    void quer;
    untrack(() => d && void busca());
  });
  $effect(() => ontem(aqui || Boolean(d && (d.conversas.length || (convida && (d.por_video || d.sala || quer))))));
  $effect(() => {
    if (aqui && video.apontadas.length) {
      const l = video.apontadas;
      untrack(() => { video.apontadas = []; onmarca(l); });
    }
  });
  async function abre(motivo?: string): Promise<void> {
    if (await video.abre({ id: atendimento, paciente, nome: quem, area: d?.area ?? '' }, motivo)) {
      pedidos.video = Flutua;
      escreve = false;
    }
  }
  const h = (q: string): string => horaDe(q, sessao.fuso);
  const MOTIVOS = ['Já atendi este animal pessoalmente, antes de usar a Silvea.', 'Situação de desastre, sem como chegar até o animal.'];
</script>

{#if aqui}<Painel {d} />
{:else if convida && d}
  <section class={['convite', { vivo: espera }]} aria-label="Vídeo">
    {#if d.janela === 'cedo'}<p><b>{d.por_video ? 'Este horário é por vídeo.' : 'Conversar por vídeo.'}</b> A sala abre às {h(d.abre_em!)}.</p>
    {:else if d.janela === 'aberta'}
      {#if espera}<p class="linha" role="status"><Gota t={22} /><b>{curto} já está na sala.</b></p>
      {:else if !ja && (d.por_video || d.sala)}<p><b>{d.sala?.comecou_em ? `${curto} saiu da sala.` : `${curto} ainda não entrou.`}</b> <span class="apoio">Pode abrir: quem chega depois encontra você.</span></p>{/if}
      {#if d.falta_presencial && !d.sala}
        {#if escreve}
          <div class="pilha sobe">
            <p class="apoio">O conselho pede uma consulta presencial antes do vídeo, e não há nenhuma aqui. Diga por que segue. Fica no prontuário, com o seu nome.</p>
            <div class="motivos">{#each MOTIVOS as m (m)}<button class="bt" aria-pressed={porque === m} onclick={() => (porque = m)}>{m}</button>{/each}</div>
            <input class="entrada" aria-label="Outro motivo" placeholder="Ou escreva o motivo" maxlength="300" bind:value={porque} />
            <button class="bt tinta" disabled={porque.trim().length < 10 || video.abrindo} onclick={() => abre(porque)}>Abrir o vídeo</button>
          </div>
        {:else}<p class="apoio">Este animal ainda não teve consulta presencial aqui.</p><button class="bt" onclick={() => (escreve = true)}>Abrir mesmo assim</button>{/if}
      {:else}
        <div class="linha quebra"><button class={['bt', { tinta: espera || (d.por_video && !ja) }]} disabled={video.abrindo} onclick={() => abre()}>{video.abrindo ? 'Abrindo' : d.sala?.comecou_em ? 'Voltar ao vídeo' : ja ? 'Abrir de novo' : 'Abrir o vídeo'}</button>
          {#if !espera && !ja && compromisso && sessao.pode('EditarAgenda')}<button class="bt solto" onclick={(e) => (pop = { q: 'link', i: 0, de: origemDe(e) })}>Link do {pal.dono}</button>{/if}</div>
      {/if}
    {:else}<p class="apoio">Este horário já passou. Para falar por vídeo, marque outro.</p>{/if}
    {#if video.erro}<p class="erro" role="alert">{video.erro}</p>{/if}
  </section>
{/if}
{#if d && !aqui}{#each d.conversas as c, i (c.id)}{#if c.encerrado_em}
  <p class="houve"><span class="cresce"><b>Por vídeo, das {h(c.comecou_em!)} às {h(c.encerrado_em)}.</b> {c.lugar ? `Disse que estava em ${c.lugar}. ` : ''}Aceitou às {h(c.aceito_em!)}.</span><button class="bt solto" onclick={(e) => (pop = { q: 'termo', i, de: origemDe(e) })}>O que leu</button></p>
{/if}{/each}{/if}
{#if erro && aberta}<p class="erro" role="alert">{erro}</p>{/if}

{#if pop?.q === 'link' && compromisso}
  {const de = $derived(pop.de)}{#await import('../pecas/PopLink.svelte') then { default: PopLink }}<PopLink assunto="chegada" id={compromisso} {paciente} {nome} {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'termo' && d}
  {const c = $derived(d.conversas[pop.i]!)}
  <Pop titulo="O que {curto} leu e aceitou" sub="{diaCheio(partes(c.aceito_em!, sessao.fuso).dia)}, às {h(c.aceito_em!)}." de={pop.de} largura={440} onfecha={() => (pop = null)}>
    {#snippet children()}<div class="pilha">
      {#each (c.termo ?? '').split('\n\n') as x (x)}<div><b>{x.split('\n')[0]}</b><p class="apoio">{x.split('\n').slice(1).join(' ')}</p></div>{/each}
      {#if c.excecao}<div><b>Sem consulta presencial antes</b><p class="apoio">{c.excecao}</p></div>{/if}
      <p class="miudo codigo">Selo do texto: {c.termo_resumo}</p>
    </div>{/snippet}
  </Pop>
{/if}

<style>
  .convite {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    transition: background-color 280ms;
  }
  .vivo {
    background: var(--suave);
    border-color: transparent;
  }
  b {
    font-weight: 600;
  }
  .motivos {
    display: grid;
    gap: 6px;
  }
  .motivos .bt {
    justify-content: flex-start;
    text-align: left;
    line-height: 1.4;
  }
  .motivos .bt[aria-pressed='true'] {
    border-color: var(--tinta);
    background: var(--suave);
  }
  .houve {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 2px 0;
    font-size: 13px;
    line-height: 1.5;
  }
  .houve .bt {
    white-space: nowrap;
  }
  .codigo {
    overflow-wrap: anywhere;
  }
</style>
