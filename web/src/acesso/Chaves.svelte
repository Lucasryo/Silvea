<script lang="ts">
  import { onMount } from 'svelte';
  import Item from '../config/Item.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Instante } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { MeuFator } from './tipos';

  /** As chaves da porta de quem está aqui: a do celular, as de reserva e os aparelhos que já não perguntam. */
  let f = $state.raw<MeuFator | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ q: 'ligar' | 'reservas' | 'desligar'; de: Origem } | null>(null);
  const busca = (): Promise<void> => le<MeuFator>('/eu/fator').then((r) => { f = r; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const dia = (q: Instante): string => diaFalado(partes(q, sessao.fuso).dia, sessao.hoje);
  async function esquece(id?: string): Promise<void> {
    try {
      await pede('POST', '/eu/aparelhos/esquecer', id ? { id } : {});
      avisos.mostra('Da próxima vez, o código é pedido de novo.');
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#if f && (f.disponivel || f.ligado)}
  <Item id="fator" nome="Segunda chave no celular" diz="{f.ligado ? `Ligada desde ${dia(f.desde!)}: a senha e um código do celular.` : 'Se alguém descobrir a sua senha, ainda falta o seu celular. Leva um minuto.'}{f.exigido ? ' A clínica pede isso para o seu cargo.' : ''}">
    {#if !f.ligado}<button class="bt tinta" onclick={(e) => (pop = { q: 'ligar', de: origemDe(e) })}>Ligar</button>{:else if !f.exigido}<button class="bt" onclick={(e) => (pop = { q: 'desligar', de: origemDe(e) })}>Desligar</button>{:else}<span class="etiqueta feito">Ligada</span>{/if}
  </Item>
  {#if f.ligado}
    <Item nome={f.reservas ? plural(f.reservas, 'código de reserva sobrando', 'códigos de reserva sobrando') : 'Nenhum código de reserva sobrando'} diz={f.reservas < 4 ? 'Faça novos enquanto está com o celular.' : 'Para o dia em que o celular não estiver com você.'} tom={f.reservas < 4 ? 'atencao' : ''}><button class="bt" onclick={(e) => (pop = { q: 'reservas', de: origemDe(e) })}>Fazer novos</button></Item>
    {#each f.aparelhos as a (a.id)}<Item nome="{a.nome} não pede o código" diz="Usado {dia(a.visto_em)}. Volta a pedir {dia(a.expira_em)}."><button class="bt" onclick={() => esquece(a.id)}>Pedir de novo</button></Item>{/each}
    {#if f.aparelhos.length > 1}<Item nome="Pedir o código em todos os aparelhos" onabre={() => void esquece()} />{/if}
  {/if}
{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pop}{#await import('./PopFator.svelte') then { default: PopFator }}<PopFator que={pop.q} de={pop.de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}
