<script lang="ts">
  import { le } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Compromisso, Id, Instante } from '../nucleo/tipos';
  import { agenda } from './estado.svelte';
  import { quemSao } from './quem.svelte';

  /**
   * Com quem se está falando, em duas linhas e antes de marcar. Só fatos, para oferecer ajuda: nada aqui barra ninguém.
   * Quem já tem horário pode trazer o que tem para cá, em vez de ficar com dois. Sem `para`, ninguém disse ainda com quem
   * nem a que horas: a tela conta que a pessoa já vem, e não oferece levar para um lugar que ela não mostra.
   */
  interface Props { id: Id; para: { inicio: Instante; profissional_id: Id; sala_id: Id | null } | null; onfoi: () => void }
  const { id, para, onfoi }: Props = $props();
  $effect(() => void quemSao.busca(id));
  const q = $derived(quemSao.de(id));
  const proximo = $derived(q?.proximos[0]);
  let indo = $state(false);

  async function traz(): Promise<void> {
    if (!proximo || !para) return;
    indo = true;
    try {
      agenda.aplica(await le<Compromisso>(`/agenda/compromissos/${proximo.id}`));
      if (await agenda.move(proximo.id, para)) {
        void quemSao.busca(id, true);
        onfoi();
      }
    } catch {
      avisos.ruim('Não deu para abrir o outro horário.');
    }
    indo = false;
  }
</script>

{#if q && (proximo || q.ultima_visita || q.faltas_ano)}
  <div class="quem sobe">
    {#if proximo}
      <p><b>Já vem {diaFalado(partes(proximo.inicio, sessao.fuso).dia, sessao.hoje)} às {horaDe(proximo.inicio, sessao.fuso)}</b>{agenda.prof(proximo.profissional_id) ? `, com ${agenda.prof(proximo.profissional_id)!.curto}` : ''}{q.proximos.length > 1 ? `, e tem mais ${q.proximos.length - 1} ${q.proximos.length === 2 ? 'horário' : 'horários'} depois` : ''}.</p>
      {#if para && proximo.inicio !== para.inicio && !proximo.serie_id}<button type="button" class="bt" disabled={indo} onclick={traz}>Trazer esse para cá</button>{/if}
    {/if}
    {#if q.ultima_visita || q.faltas_ano}
      <p class="miudo">{[q.ultima_visita && `Última visita em ${diaCheio(q.ultima_visita)}${agenda.prof(q.ultima_com) ? `, com ${agenda.prof(q.ultima_com)!.curto}` : ''}`, q.faltas_ano && alta(`${q.faltas_ano === 1 ? 'não pôde vir uma vez' : `não pôde vir ${q.faltas_ano} vezes`} no último ano. Uma ligação na véspera ajuda`)].filter(Boolean).join('. ')}.</p>
    {/if}
  </div>
{/if}

<style>
  .quem {
    display: grid;
    gap: 6px;
    justify-items: start;
    padding-left: 11px;
    border-left: 2px solid var(--linha-forte);
    font-size: 13px;
  }
  b {
    font-weight: 600;
  }
</style>
