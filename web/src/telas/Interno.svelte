<script lang="ts">
  import { untrack } from 'svelte';
  import type { Canal } from '../gestao/tipos';
  import Conversa from '../interno/Conversa.svelte';
  import Mural from '../interno/Mural.svelte';
  import Passagens from '../interno/Passagens.svelte';
  import PopCanal from '../interno/PopCanal.svelte';
  import Tarefas from '../interno/Tarefas.svelte';
  import { conversas } from '../nucleo/conversas.svelte';
  import { pedidos } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Rosto from '../pecas/Rosto.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  type Aba = 'conversas' | 'tarefas' | 'passagem' | 'mural';
  const ABAS: { v: Aba; t: string }[] = [{ v: 'conversas', t: 'Conversas' }, { v: 'tarefas', t: 'Tarefas' }, { v: 'passagem', t: 'Passagem' }, { v: 'mural', t: 'Mural' }];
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
  let pop = $state.raw<{ canal: Canal | null; de: Origem } | null>(null);
  const quando = (q: string): string => (partes(q, sessao.fuso).dia === sessao.hoje ? horaDe(q, sessao.fuso) : diaCurto(partes(q, sessao.fuso).dia));
  const autor = (c: Canal): string => (c.ultimo!.de === sessao.eu?.usuario.id ? 'Você: ' : c.direta ? '' : `${primeiro(c.pessoas.find((p) => p.id === c.ultimo!.de)?.nome ?? '')}: `);
</script>

<svelte:window onresize={() => (largo = innerWidth > 900)} />
<div class={['tela', aba, { dentro: aba === 'conversas' && aberta && (largo || pedido) }]}>
  <header class="topo"><h1 class="so-leitor">Recados</h1><div class="rolagem"><Segmento nome="Parte" opcoes={ABAS} valor={aba} onmuda={(v) => rota.vai(v === 'conversas' ? '/interno' : `/interno/${v}`)} /></div></header>
  {#if aba === 'conversas'}
    <div class="tres">
      <aside aria-label="Conversas">
        <ul>
          {#each conversas.canais ?? [] as c, i (c.id)}
            <li class="sobe" style:--i={Math.min(i, 8)}>
              <button class={{ vez: c.id === aberta?.id }} aria-current={c.id === aberta?.id ? 'true' : undefined} onclick={() => vai(c.id)}>
                {#if c.direta}<Rosto nome={conversas.nome(c)} t={42} />{:else}<span class="grupo"><Icone nome="gente" /></span>{/if}
                <span class="cresce"><span class="linha larga"><b class="corta">{conversas.nome(c)}</b>{#if c.ultimo}<small>{quando(c.ultimo.enviado_em)}</small>{/if}</span><span class="linha larga"><small class="corta">{c.ultimo ? `${autor(c)}${c.ultimo.texto}` : 'Sem recados ainda'}</small>{#if c.novos && c.id !== conversas.aberta}<i>{c.novos > 99 ? '99+' : c.novos}</i>{/if}</span></span>
              </button>
            </li>
          {/each}
        </ul>
        <button class="bt solto" onclick={(e) => (pop = { canal: null, de: origemDe(e) })}><Icone nome="mais" t={18} />Nova conversa</button>
        {#if aberta && !aberta.direta && sessao.pode('GerenciarEquipe')}<button class="bt solto" onclick={(e) => (pop = { canal: aberta, de: origemDe(e) })}><Icone nome="gente" t={18} />Quem está em {aberta.nome}</button>{/if}
      </aside>
      <div class="meio">
        {#if aberta}{#key aberta.id}<Conversa canal={aberta} onvolta={() => rota.vai('/interno')} />{/key}
        {:else if conversas.canais}<Vazio titulo="Nenhuma conversa ainda" texto="Comece falando com alguém da equipe."><button class="bt tinta" onclick={(e) => (pop = { canal: null, de: origemDe(e) })}>Falar com alguém</button></Vazio>{/if}
      </div>
      <aside class="voce"><Tarefas curta /></aside>
    </div>
  {:else}
    <div class="corpo">{#if aba === 'tarefas'}<Tarefas />{:else if aba === 'passagem'}<Passagens />{:else}<Mural />{/if}</div>
  {/if}
</div>
{#if pop}<PopCanal canal={pop.canal} de={pop.de} onfecha={() => (pop = null)} onabre={vai} />{/if}

<style>
  .tela {
    display: flex;
    flex-direction: column;
    min-height: 100dvh;
  }
  .conversas {
    height: 100dvh;
  }
  .topo {
    padding: 20px 28px 14px;
  }
  .rolagem {
    overflow-x: auto;
    scrollbar-width: none;
    margin: 0 -28px;
    padding: 2px 28px;
  }
  .corpo {
    padding: 8px 28px 60px;
    max-width: 1080px;
  }
  .mural .corpo {
    max-width: none;
  }
  .tarefas .corpo {
    max-width: 820px;
  }
  .tres {
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr) 300px;
    flex: 1;
    min-height: 0;
    border-top: 1px solid var(--linha);
  }
  aside {
    min-height: 0;
    padding: 12px 10px;
    overflow: auto;
    scrollbar-width: thin;
  }
  .meio {
    min-height: 0;
    min-width: 0;
    border-inline: 1px solid var(--linha);
  }
  .voce {
    padding: 14px 20px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 54px;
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
    width: 42px;
    height: var(--alvo);
    flex: none;
    border-radius: var(--r);
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .vez .grupo {
    background: #fff;
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  i {
    display: grid;
    place-items: center;
    min-width: 21px;
    height: 21px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--ambar);
    font-size: 11.5px;
    font-weight: 600;
    font-style: normal;
  }
  @media (max-width: 1240px) {
    .tres {
      grid-template-columns: 280px minmax(0, 1fr);
    }
    .voce {
      display: none;
    }
  }
  @media (max-width: 900px) {
    .conversas {
      height: calc(100dvh - 66px - env(safe-area-inset-bottom));
    }
    .topo {
      padding: 14px 16px 10px;
    }
    .rolagem {
      margin: 0 -16px;
      padding: 2px 16px;
    }
    .corpo {
      padding: 6px 16px 40px;
    }
    .tres {
      display: block;
    }
    .dentro .topo,
    .dentro aside,
    .tela:not(.dentro) .meio {
      display: none;
    }
    .dentro .tres {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      border: 0;
    }
    .meio {
      border: 0;
    }
  }
</style>
