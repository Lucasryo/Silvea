<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { untrack } from 'svelte';
  import type { Canal, Mensagem } from '../gestao/tipos';
  import Conversa from '../interno/Conversa.svelte';
  import Contexto from '../interno/Contexto.svelte';
  import Mensagens from '../interno/Mensagens.svelte';
  import Mural from '../interno/Mural.svelte';
  import Passagens from '../interno/Passagens.svelte';
  import PopCanal from '../interno/PopCanal.svelte';
  import Tarefas from '../interno/Tarefas.svelte';
  import { le } from '../nucleo/api';
  import { conversas } from '../nucleo/conversas.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { decideIa, pedemIa } from '../ligacoes/decide.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  type Aba = 'conversas' | 'tarefas' | 'mensagens' | 'passagem' | 'mural' | 'respostas' | 'ia';
  let aMandar = $state<number | undefined>();
  // O número aparece antes de abrir a aba. Dentro dela, quem conta é a própria lista.
  if (sessao.pode('GerenciarCampanhas') && rota.pedacos[1] !== 'mensagens')
    void Promise.all([le<Lista<Mensagem>>('/mensagens'), le<Lista<Mensagem>>('/mensagens?situacao=aprovada')]).then(([a, b]) => (aMandar ??= a.itens.length + b.itens.length), () => {});
  const ABAS = $derived<{ v: Aba; t: string; n?: number | undefined }[]>([
    { v: 'conversas', t: 'Conversas', n: conversas.novos || undefined }, { v: 'tarefas', t: 'Tarefas' },
    ...(sessao.pode('GerenciarCampanhas') ? [{ v: 'mensagens' as const, t: 'A mandar', n: aMandar || undefined }] : []),
    { v: 'passagem', t: 'Passagem' }, { v: 'mural', t: 'Mural' },
    ...(sessao.tem('api') && sessao.pode('EditarAgenda') ? [{ v: 'respostas' as const, t: 'Respostas' }] : []),
    ...(decideIa() ? [{ v: 'ia' as const, t: 'Pedidos da IA', n: pedemIa.n || undefined }] : []),
  ]);
  const aba = $derived(ABAS.find((a) => a.v === rota.pedacos[1])?.v ?? 'conversas');
  let largo = $state(innerWidth > 900);
  if (!conversas.canais) void conversas.busca();
  const pedido = $derived(rota.parametros.get('c'));
  // No computador a primeira conversa já vem aberta. No celular, primeiro a lista.
  const canal = $derived(conversas.canais?.find((c) => c.id === pedido) ?? (largo || pedidos.recado ? [...(conversas.canais ?? [])].sort((a, b) => Number(b.novos > 0) - Number(a.novos > 0))[0] : undefined));
  let fixo = $state<Id>('');
  $effect(() => {
    // Ler zera os novos e mudaria a ordem: a conversa que abriu fica até a pessoa trocar.
    if (canal && !pedido && !fixo) untrack(() => (fixo = canal.id));
  });
  const aberta = $derived(pedido ? canal : (conversas.canais?.find((c) => c.id === fixo) ?? canal));
  const vai = (id: Id): void => rota.vai(`/interno?c=${id}`);
  /** De quem a conversa fala, do mais recente para o mais antigo. */
  let citados = $state.raw<{ id: Id; nome: string }[]>([]);
  let quem = $state<Id>('');
  const deQuem = $derived(sessao.pode('VerFichaPaciente') ? (citados.find((x) => x.id === quem) ?? citados[0]) : undefined);
  let fala = $state<Conversa>();
  let sobre = $state.raw<Origem | null>(null);
  let novo = $state<Origem | null>(null);
  $effect(() => {
    void aba;
    untrack(() => (novo = null));
  });
  let pop = $state.raw<{ canal: Canal | null; de: Origem } | null>(null);
  const quando = (q: string): string => (partes(q, sessao.fuso).dia === sessao.hoje ? horaDe(q, sessao.fuso) : diaCurto(partes(q, sessao.fuso).dia));
  const autor = (c: Canal): string => (c.ultimo!.de === sessao.eu?.usuario.id ? 'Você: ' : c.direta ? '' : `${primeiro(c.pessoas.find((p) => p.id === c.ultimo!.de)?.nome ?? '')}: `);
</script>

{#snippet pessoa(fecha: () => void)}
  {#if deQuem}
    {#if citados.length > 1}<div class="citados" role="radiogroup" aria-label="De quem a conversa fala">{#each citados.slice(0, 6) as p (p.id)}<button class="pilula" role="radio" aria-checked={p.id === deQuem.id} onclick={() => (quem = p.id)}>{primeiro(p.nome)}</button>{/each}</div>{/if}
    {#key deQuem.id}<Contexto id={deQuem.id} nome={deQuem.nome} onresponde={() => { const p = deQuem; fecha(); fala?.cita(p); }} />{/key}
  {/if}
{/snippet}

<svelte:window onresize={() => (largo = innerWidth > 900)} />
<h1 class="so-leitor">Recados</h1>
<div class={['tela', aba, { dentro: aba === 'conversas' && aberta && (largo || pedido) }]}>
  <Faixa>
    <Abas naFaixa nome="Parte" opcoes={ABAS} valor={aba} onmuda={(v) => rota.vai(v === 'conversas' ? '/interno' : `/interno/${v}`)} />
    <span class="cresce"></span>
    {#if aba === 'conversas'}<button class="bt" onclick={(e) => (pop = { canal: null, de: origemDe(e) })}>Nova conversa</button>
    {:else if aba === 'tarefas' && conversas.gente.length}<button class="bt" onclick={(e) => (novo = origemDe(e))}>Pedir a alguém</button>
    {:else if aba === 'mural' && sessao.pode('GerenciarEquipe')}<button class="bt tinta" onclick={(e) => (novo = origemDe(e))}>Pôr no mural</button>{/if}
  </Faixa>
  {#if aba === 'conversas'}
    <div class="tres">
      <aside aria-label="Conversas">
        <ul>
          {#each conversas.canais ?? [] as c, i (c.id)}
            <li class="sobe" style:--i={Math.min(i, 8)}>
              <button class={{ vez: c.id === aberta?.id, novo: c.novos && c.id !== conversas.aberta }} aria-current={c.id === aberta?.id ? 'true' : undefined} onclick={() => vai(c.id)}>
                {#if c.direta}<Rosto nome={conversas.nome(c)} t={36} />{:else}<Rosto nome={conversas.nome(c)} t={36} />{/if}
                <span class="cresce"><span class="linha larga"><b class="corta">{conversas.nome(c)}</b>{#if c.ultimo}<small>{quando(c.ultimo.enviado_em)}</small>{/if}</span><span class="linha larga"><small class="corta">{c.ultimo ? `${autor(c)}${c.ultimo.texto}` : 'Sem recados ainda'}</small>{#if c.novos && c.id !== conversas.aberta}<i>{c.novos > 99 ? '99+' : c.novos}</i>{/if}</span></span>
              </button>
            </li>
          {/each}
        </ul>
      </aside>
      <div class="meio">
        {#if aberta}{#key aberta.id}<Conversa bind:this={fala} canal={aberta} onvolta={() => rota.vai('/interno')} oncitados={(v) => (citados = v)} onquem={(x) => (quem = x)} onequipe={!aberta.direta && sessao.pode('GerenciarEquipe') ? (de) => (pop = { canal: aberta, de }) : undefined} deQuem={deQuem?.nome} onsobre={(de) => (sobre = de)} />{/key}
        {:else if conversas.canais}<Vazio titulo="Nenhuma conversa ainda" texto="Comece falando com alguém da equipe."><button class="bt tinta" onclick={(e) => (pop = { canal: null, de: origemDe(e) })}>Falar com alguém</button></Vazio>{/if}
      </div>
      <aside class="voce">{@render pessoa(() => {})}<Tarefas curta /></aside>
    </div>
  {:else}
    <div class="pagina">{#if aba === 'tarefas'}<Tarefas bind:nova={novo} />{:else if aba === 'mensagens'}<Mensagens onconta={(n) => (aMandar = n)} />{:else if aba === 'respostas'}{#await import('../ligacoes/Respostas.svelte') then { default: Respostas }}<Respostas />{/await}{:else if aba === 'ia'}{#await import('../ligacoes/PedidosDaIa.svelte') then { default: PedidosDaIa }}<PedidosDaIa inteira />{/await}{:else if aba === 'passagem'}<Passagens />{:else}<Mural bind:novo />{/if}</div>
  {/if}
</div>
{#if pop}<PopCanal canal={pop.canal} de={pop.de} onfecha={() => (pop = null)} onabre={vai} />{/if}
{#if sobre && deQuem}<Pop titulo="Sobre o {pal.um}" tipo="gaveta" de={sobre} largura={380} onfecha={() => (sobre = null)}>{#snippet children(fecha)}{@render pessoa(fecha)}{/snippet}</Pop>{/if}

<style>
  .tela {
    display: flex;
    flex-direction: column;
    --topo: 60px;
  }
  .conversas {
    height: calc(100dvh - var(--topo));
  }
  .conversas > :global(.faixa) {
    flex: none;
  }
  .tres {
    display: grid;
    grid-template-columns: 288px minmax(0, 1fr) 316px;
    flex: 1;
    min-height: 0;
  }
  aside {
    min-height: 0;
    padding: 8px;
    overflow: auto;
    scrollbar-width: thin;
  }
  .meio {
    min-height: 0;
    min-width: 0;
    border-inline: 1px solid var(--linha);
  }
  .voce {
    display: grid;
    align-content: start;
    gap: 18px;
    padding: 16px 18px;
  }
  .citados {
    display: flex;
    gap: 6px;
    margin-bottom: 12px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .citados .pilula {
    flex: none;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    min-height: 56px;
    padding: 8px 10px;
    border-radius: var(--r);
    text-align: left;
  }
  li button:hover {
    background: var(--nevoa);
  }
  li button.vez {
    background: var(--suave);
  }
  li .cresce {
    min-width: 0;
  }
  .grupo {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    flex: none;
    border-radius: var(--r);
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .novo small {
    color: var(--tinta);
  }
  i {
    min-width: 20px;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 11.5px;
    font-weight: 600;
    font-style: normal;
    line-height: 20px;
    text-align: center;
  }
  @media (max-width: 1240px) {
    .tres {
      grid-template-columns: 260px minmax(0, 1fr);
    }
    .voce {
      display: none;
    }
  }
  @media (max-width: 900px) {
    .conversas {
      height: calc(100dvh - 116px - env(safe-area-inset-bottom));
    }
    .tres {
      display: block;
      overflow: auto;
    }
    .dentro > :global(.faixa),
    .dentro aside,
    .tela:not(.dentro) .meio {
      display: none;
    }
    .dentro .tres {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      overflow: hidden;
    }
    .meio {
      border: 0;
    }
  }
</style>
