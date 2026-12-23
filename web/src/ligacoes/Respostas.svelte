<script lang="ts">
  import { untrack } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Id, Instante, Lista } from '../nucleo/tipos';
  import { telefone } from '../pacientes/diz';
  import Osso from '../pecas/novas/Osso.svelte';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { quandoFoi } from './tipos';

  /** O que as pessoas responderam no WhatsApp. "Confirmo" e "não vou" viram uma pergunta: a agenda só muda se alguém disser que sim. */
  interface Resposta { id: Id; quando: Instante; telefone: string; texto: string; pacientes: { id: Id; nome: string }[]; sugere: 'confirmar' | 'desmarcar' | null; sugestao: 'aberta' | 'aceita' | 'recusada' | null; horario: { id: Id; comeca_em: Instante; situacao: string } | null; lida: boolean; versao: number }
  let l = $state.raw<Resposta[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state<Id | null>(null);
  const quando = $derived(quandoFoi(sessao.fuso, sessao.hoje));
  async function busca(mais = false): Promise<void> {
    try {
      const r = await le<Lista<Resposta>>(`/ligacoes/entrada${mais && cursor ? `?cursor=${cursor}` : ''}`);
      l = mais ? [...(l ?? []), ...r.itens] : r.itens;
      cursor = r.cursor ?? null;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  deTempos(() => untrack(() => (l && l.length > 50 ? undefined : busca())), 30_000);
  async function faz(r: Resposta, rota: string, disse = ''): Promise<void> {
    indo = r.id;
    try {
      const x = await pede<Resposta>('POST', rota, undefined, { repete: false });
      l = l!.map((y) => (y.id === x.id ? x : y));
      if (disse) avisos.mostra(disse);
    } catch (e) {
      avisos.ruim(recado(e));
      void busca();
    }
    indo = null;
  }
  const quem = (r: Resposta): string => (r.pacientes.length ? lista(r.pacientes.map((p) => p.nome)).replace(' e ', ' ou ') : telefone(r.telefone.replace(/^55(?=\d{10,11}$)/, '')));
</script>

{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
{#if !l}{#if !erro}<Osso n={5} />{/if}
{:else if !l.length}<Vazio titulo="Nenhuma resposta ainda" texto="Quando alguém responder pelo WhatsApp da clínica, aparece aqui, ao lado do horário da pessoa." />
{:else}<ul>{#each l as r, i (r.id)}<li class={['sobe', { nova: !r.lida }]} style:--i={i}>
  <div class="linha"><b class="cresce">{#if r.pacientes.length === 1}<a href="/pacientes/{r.pacientes[0]!.id}" {@attach liga}>{quem(r)}</a>{:else}{quem(r)}{/if}</b><time>{alta(quando(r.quando))}</time></div>
  <p>{r.texto}</p>
  {#if r.sugestao === 'aberta' && r.horario}<div class="pergunta"><span class="cresce">{r.sugere === 'confirmar' ? 'Confirmar' : 'Desmarcar'} o horário de {quando(r.horario.comeca_em)}?</span><button class="bt tinta" disabled={indo === r.id} onclick={() => faz(r, `/ligacoes/sugestoes/${r.id}/aceitar`, r.sugere === 'confirmar' ? 'Horário confirmado.' : 'Horário desmarcado.')}>{r.sugere === 'confirmar' ? 'Confirmar' : 'Desmarcar'}</button><button class="bt" disabled={indo === r.id} onclick={() => faz(r, `/ligacoes/sugestoes/${r.id}/recusar`)}>Não</button></div>
  {:else if r.sugestao}<small>{r.sugestao === 'recusada' ? 'A agenda ficou como estava.' : r.sugere === 'confirmar' ? 'O horário foi confirmado.' : 'O horário foi desmarcado.'}</small>
  {:else if !r.lida}<button class="bt solto lida" disabled={indo === r.id} onclick={() => faz(r, `/ligacoes/entrada/${r.id}/lida`)}>Marcar como lida</button>{/if}</li>{/each}</ul>
  {#if cursor}<button class="bt todo" onclick={() => busca(true)}>Ver as de antes</button>{/if}{/if}

<style>
  li {
    padding: 14px 0;
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 500;
  }
  .nova b {
    font-weight: 700;
  }
  a {
    color: inherit;
  }
  time,
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  p {
    margin-top: 2px;
    max-width: 70ch;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
  small {
    display: block;
    margin-top: 4px;
  }
  .pergunta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 10px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .lida {
    margin: 2px 0 -6px -10px;
  }
</style>
