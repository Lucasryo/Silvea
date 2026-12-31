<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { busca, ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import type { Id, Lista } from '../nucleo/tipos';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Conversa from './Conversa.svelte';
  import { ha } from './console';
  import ContextoDoChamado from './ContextoDoChamado.svelte';
  import { filaDe, PRIORIDADES, prazo, type Chamado } from './empresa';
  import type { Eu } from './papel';

  /**
   * A mesa de quem atende as clínicas: a fila, a conversa e o contexto, sem trocar de tela. J e K andam na fila,
   * R escreve, N anota só para a equipe. Na tela estreita, um de cada vez.
   */
  interface Props { qual: string | null; casas: ClinicaDaPlataforma[]; eu: Eu; onclinica: (id: Id) => void; onmudou: () => void }
  const { qual, casas, eu, onclinica, onmudou }: Props = $props();
  interface Somas { novo: number; andando: number; espera_clinica: number; atrasados: number }
  type Ver = 'nos' | 'meus' | 'espera' | 'fim';
  let v = $state.raw<Chamado[] | null>(null);
  let somas = $state.raw<Somas | null>(null);
  let cursor = $state<string | null>(null);
  let c = $state.raw<Chamado | null>(null);
  let erro = $state('');
  let ver = $state<Ver>('nos');
  let acha = $state('');
  let conversa = $state<ReturnType<typeof Conversa>>();
  let n = 0;
  async function olha(mais = false): Promise<void> {
    const vez = ++n;
    try {
      const r = await le<Lista<Chamado> & { somas?: Somas }>(`/plataforma/chamados${busca({ situacao: ver === 'fim' ? 'resolvido' : ver === 'espera' ? 'espera_clinica' : 'abertos', quem: ver === 'meus' ? eu.id : '', busca: acha.trim(), cursor: mais ? (cursor ?? '') : '' })}`);
      if (vez !== n) return;
      v = mais ? [...(v ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      somas = r.somas ?? null;
      erro = '';
    } catch (e) {
      if (vez === n) erro = recado(e);
    }
  }
  $effect(() => {
    void [ver, acha];
    const t = setTimeout(() => untrack(() => void olha()), acha ? 250 : 0);
    return () => clearTimeout(t);
  });
  async function abre(id: string | null): Promise<void> {
    if (!id) return void (c = null);
    if (c?.id !== id) c = v?.find((x) => x.id === id) ?? null;
    try {
      const x = await le<Chamado>(`/plataforma/chamados/${id}`);
      if (qual === id) c = x;
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    void qual;
    untrack(() => void abre(qual));
  });
  const fila = $derived(filaDe((v ?? []).filter((x) => (ver === 'fim' ? x.situacao === 'resolvido' : ver === 'espera' ? x.situacao === 'espera_clinica' : x.situacao !== 'resolvido' && (ver === 'meus' ? x.dono?.id === eu.id : x.situacao !== 'espera_clinica')))));
  const vai = (id: string | null): void => void (location.hash = id ? `chamados/${id}` : 'chamados');
  function guarda(x: Chamado): void {
    c = { ...x, mensagens: x.mensagens ?? c?.mensagens ?? [] };
    v = (v ?? []).map((y) => (y.id === x.id ? { ...y, ...x } : y));
    onmudou();
  }
  type Mexe = Partial<Pick<Chamado, 'situacao' | 'prioridade'>> & { dono?: Id | null };
  async function muda(m: Mexe, disse: string, volta?: Mexe): Promise<void> {
    if (!c) return;
    try {
      const x = await pede<Chamado>('PATCH', `/plataforma/chamados/${c.id}`, { versao: c.versao, ...m }, { repete: false });
      guarda(x);
      avisos.mostra(disse, volta ? () => void muda(volta, 'Voltou como estava.') : undefined);
    } catch (e) {
      avisos.ruim(recado(e));
      if (ehErro(e, 'versao_antiga')) await abre(c.id);
    }
  }
  async function manda(texto: string, interna: boolean): Promise<boolean> {
    if (!c) return false;
    try {
      await pede('POST', `/plataforma/chamados/${c.id}/mensagens`, { id: uuid7(), texto, interna }, { repete: true });
      await abre(c.id);
      void olha();
      onmudou();
      return true;
    } catch (e) {
      avisos.ruim(recado(e));
      return false;
    }
  }
  deTempos(() => untrack(() => void (v && olha(), qual && abre(qual))), 30_000);
  onMount(() => {
    const k = (e: KeyboardEvent): void => {
      const a = e.target as HTMLElement;
      if (e.ctrlKey || e.metaKey || e.altKey || a.matches('input, textarea, select') || document.querySelector('[role="dialog"]')) return;
      const i = fila.findIndex((x) => x.id === qual);
      const t = e.key.toLowerCase();
      if (t === 'j' || t === 'k') {
        const x = fila[i < 0 ? 0 : Math.max(0, Math.min(fila.length - 1, i + (t === 'j' ? 1 : -1)))];
        if (x) vai(x.id);
      } else if ((t === 'r' || t === 'n') && c) conversa?.escreve(t === 'n');
      else return;
      e.preventDefault();
    };
    addEventListener('keydown', k);
    return () => removeEventListener('keydown', k);
  });
  /** Tela larga nunca fica com dois terços vazios: abre o primeiro da fila. */
  $effect(() => {
    if (!qual && fila[0] && innerWidth > 900) location.replace(`#chamados/${fila[0].id}`);
  });
  $effect(() => {
    if (qual) void tick().then(() => document.querySelector('.fila [aria-current]')?.scrollIntoView({ block: 'nearest' }));
  });
</script>

<div class={['mesa', { aberta: !!qual }]}>
  <section class="fila" aria-label="Fila de chamados">
    <Faixa><Abas nome="Chamados" opcoes={[{ v: 'nos', t: 'Nossa vez', ...(somas && somas.novo + somas.andando > 0 && { n: somas.novo + somas.andando }) }, { v: 'meus', t: 'Meus' }, { v: 'espera', t: 'Vez deles' }, { v: 'fim', t: 'Resolvidos' }]} valor={ver} onmuda={(x) => (ver = x)} naFaixa /></Faixa>
    <div class="acha"><Acha nome="Procurar chamado" dica="Assunto ou clínica" bind:valor={acha} /></div>
    <div class="rolo">
      {#if erro}<p class="erro borda" role="alert">{erro} <button class="bt link" onclick={() => olha()}>Tentar de novo</button></p>{/if}
      {#if !v && !erro}<div class="borda"><Osso n={6} /></div>{/if}
      <ul>{#each fila as x (x.id)}{const p = $derived(prazo(x))}<li><a href="#chamados/{x.id}" aria-current={x.id === qual || undefined} class={{ parou: x.prioridade === 'parou' && x.situacao !== 'resolvido' }}><span class="linha"><b class="cresce corta">{x.assunto}</b><time>{ha(x.criado_em)}</time></span><span class="linha"><span class="cresce corta">{x.clinica.nome}, {x.quem}</span></span>{#if p || x.prioridade !== 'normal'}<span class="linha sinais">{#if x.prioridade !== 'normal'}<span class={x.prioridade}>{PRIORIDADES[x.prioridade]}</span>{/if}{#if p}<span class={{ mal: p.mal }}>{p.t}</span>{/if}</span>{/if}</a></li>{/each}</ul>
      {#if v && !fila.length}<div class="borda vazio"><b>{acha ? 'Nada com essas palavras' : ver === 'fim' ? 'Nenhum resolvido ainda' : ver === 'espera' ? 'Nenhuma clínica devendo resposta' : ver === 'meus' ? 'Nada com você' : 'Fila limpa'}</b><p class="apoio">{ver === 'nos' ? 'O que uma clínica escrever em Pedir ajuda chega aqui na hora.' : 'Quando houver, aparece aqui.'}</p></div>{/if}
      {#if cursor}<button class="bt solto todo" onclick={() => olha(true)}>Mostrar mais</button>{/if}
    </div>
    <p class="teclas"><kbd>J</kbd> e <kbd>K</kbd> andam, <kbd>R</kbd> responde, <kbd>N</kbd> anota</p>
  </section>
  {#if c && qual}{#key c.id}<Conversa bind:this={conversa} {c} {eu} onvolta={() => vai(null)} onmuda={muda} onmanda={manda} /><ContextoDoChamado {c} casa={casas.find((x) => x.id === c!.clinica.id)} {onclinica} onmuda={muda} />{/key}
  {:else}<section class="nada">{#if v?.length}<p>Escolha um chamado na fila.</p>{/if}</section>{/if}
</div>

<style>
  .mesa {
    display: grid;
    grid-template-columns: 368px minmax(0, 1fr) 280px;
    height: 100%;
    min-height: 0;
  }
  .fila {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--linha);
  }
  .acha {
    padding: 10px 14px;
    border-bottom: 1px solid var(--linha);
  }
  .acha > :global(*) {
    width: 100%;
    max-width: none;
  }
  .rolo {
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .borda {
    padding: 16px;
  }
  .vazio b {
    font-weight: 600;
  }
  li a {
    display: grid;
    gap: 2px;
    padding: 11px 14px 12px;
    border-bottom: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
    transition: background-color 100ms;
  }
  li a:hover {
    background: var(--nevoa);
  }
  li a:focus-visible {
    outline-offset: -2px;
  }
  li [aria-current] {
    background: var(--suave);
    box-shadow: inset 3px 0 var(--cor);
  }
  li b {
    color: var(--tinta);
    font-size: 14px;
    font-weight: 600;
  }
  .sinais {
    gap: 12px;
  }
  .alta {
    color: var(--atencao);
    font-weight: 600;
  }
  span.parou,
  .mal {
    color: var(--critico);
    font-weight: 600;
  }
  .teclas {
    padding: 9px 14px;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  kbd {
    font: inherit;
    font-weight: 600;
    color: var(--tinta);
  }
  .nada {
    grid-column: 2 / 4;
    display: grid;
    place-items: center;
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  @media (pointer: coarse), (max-width: 760px) {
    .teclas {
      display: none;
    }
  }
  /* Quatro abas numa coluna estreita: a que não cabe se alcança rolando, e nenhuma cobre o que está ao lado. */
  .fila :global([role='tablist']) {
    flex: 1 1 0;
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  @media (max-width: 1380px) {
    .mesa {
      grid-template-columns: minmax(280px, 34%) minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
    }
    .fila {
      grid-row: 1 / 3;
    }
    .nada {
      grid-area: 1 / 2 / 3 / 3;
    }
  }
  @media (max-width: 760px) {
    .mesa {
      display: block;
      height: auto;
    }
    .aberta .fila,
    .nada {
      display: none;
    }
    .fila {
      border: 0;
    }
  }
</style>
