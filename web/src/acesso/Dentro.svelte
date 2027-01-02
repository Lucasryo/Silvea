<script lang="ts">
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Item from '../config/Item.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import type { TelaAberta } from './tipos';

  /** Onde a própria pessoa está dentro. Ficou aberto em outro lugar, fecha daqui, sem pedir a ninguém. */
  let l = $state.raw<TelaAberta[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  const busca = (): Promise<void> => le<{ telas: TelaAberta[] }>('/eu/aparelhos').then((r) => { l = r.telas.sort((a, b) => Number(b.esta) - Number(a.esta) || (a.visto_em < b.visto_em ? 1 : -1)); erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => void busca());
  const outras = $derived((l ?? []).filter((x) => !x.esta).length);
  const ha = (q: string): number => Math.floor((sessao.agora - Date.parse(q)) / 60_000);
  const dia = (q: string): string => `${diaFalado(partes(q, sessao.fuso).dia, sessao.hoje)}, ${horaDe(q, sessao.fuso)}`;
  const usou = (q: string): string => (ha(q) < 6 ? 'Usado agora' : ha(q) < 60 ? `Usado há ${ha(q)} min` : `Usado ${dia(q)}`);
  async function fecha(id?: Id): Promise<void> {
    indo = true;
    try {
      const n = (await pede<{ encerradas: number }>('POST', '/eu/aparelhos/encerrar', id ? { id } : {})).encerradas;
      avisos.mostra(n ? (id ? 'Fechado naquele aparelho.' : `${plural(n, 'aparelho fechado', 'aparelhos fechados')}. Você segue só aqui.`) : 'Já tinha saído.');
      await busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
    indo = false;
  }
</script>

{#if l}
  <Grupo titulo="Onde você está dentro" sub={outras ? 'Não reconhece um deles? Feche e troque a senha' : 'Só neste aparelho'}>
    {#each l as x (x.id)}
      <Item nome={x.aparelho.nome} diz="{x.esta ? 'É este aqui' : usou(x.visto_em)}. Aberto desde {dia(x.desde)}.">{#if !x.esta}<button class="bt" disabled={indo} aria-label="Fechar em {x.aparelho.nome}, aberto desde {dia(x.desde)}" onclick={() => fecha(x.id)}>Fechar</button>{/if}</Item>
    {/each}
    {#if outras > 1}<Item nome="Fechar em todos, menos neste" onabre={() => void fecha()} desligado={indo} />{/if}
  </Grupo>
{:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
