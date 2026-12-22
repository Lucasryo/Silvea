<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaFalado, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Instante } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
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
  <section class={['cartao sobe', { ligada: f.ligado }]} style:--i={3}>
    <div class="topo">
      <svg viewBox="0 0 88 48" aria-hidden="true"><g class="um"><circle cx="14" cy="24" r="9" /><path d="M23 24h24m-8 0v8" /></g><g class="dois"><circle cx="52" cy="24" r="9" /><path d="M61 24h22m-7 0v8" /></g></svg>
      <div class="cresce"><h2>{f.ligado ? 'Duas chaves na sua porta' : 'Uma segunda chave na porta'}</h2>
        <p>{f.ligado ? `A senha e o celular, desde ${dia(f.desde!)}.` : 'Se alguém descobrir a sua senha, ainda falta o seu celular. Leva um minuto.'}{#if f.exigido} A clínica pede isso para o seu cargo.{/if}</p></div>
      {#if !f.ligado}<button class="bt tinta" onclick={(e) => (pop = { q: 'ligar', de: origemDe(e) })}>Ligar</button>{/if}
    </div>
    {#if f.ligado}
      <div class={['reserva', { pouca: f.reservas < 4 }]}>
        <span class="bolas" aria-hidden="true">{#each { length: 10 } as _, i (i)}<i class={{ tem: i < f.reservas }}></i>{/each}</span>
        <span class="cresce"><b>{f.reservas ? plural(f.reservas, 'código de reserva sobrando', 'códigos de reserva sobrando') : 'Nenhum código de reserva sobrando'}</b><small>{f.reservas < 4 ? 'Faça novos enquanto está com o celular.' : 'Para o dia em que o celular não estiver com você.'}</small></span>
        <button class="bt" onclick={(e) => (pop = { q: 'reservas', de: origemDe(e) })}>Fazer novos</button>
      </div>
      {#if f.aparelhos.length}
        <h3>Não pedem o código</h3>
        <ul>{#each f.aparelhos as a (a.id)}<li><Icone nome={/iphone|android|celular/i.test(a.nome) ? 'celular' : 'tela'} t={18} /><span class="cresce">{a.nome}<small>Usado {dia(a.visto_em)}. Volta a pedir {dia(a.expira_em)}.</small></span><button class="bt solto" onclick={() => esquece(a.id)}>Esquecer</button></li>{/each}</ul>
        {#if f.aparelhos.length > 1}<button class="bt link" onclick={() => esquece()}>Esquecer todos</button>{/if}
      {/if}
      {#if !f.exigido}<button class="bt solto fim" onclick={(e) => (pop = { q: 'desligar', de: origemDe(e) })}>Desligar a segunda chave</button>{/if}
    {/if}
  </section>
{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}
{#if pop}{#await import('./PopFator.svelte') then { default: PopFator }}<PopFator que={pop.q} de={pop.de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}

<style>
  section {
    margin-top: 14px;
    padding: 20px;
  }
  .topo {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px 18px;
  }
  .topo .cresce {
    min-width: 220px;
  }
  p,
  small {
    color: var(--tinta-2);
  }
  svg[viewBox='0 0 88 48'] {
    width: 88px;
    fill: none;
    stroke: var(--cor);
    stroke-width: 4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .dois {
    stroke: var(--linha-forte);
    stroke-dasharray: 3 7;
    transform: translate(-1px, 0);
    transition: transform 520ms var(--curva);
  }
  .ligada .dois {
    stroke: var(--ambar);
    stroke-dasharray: none;
    transform: translate(-22px, 0);
  }
  .reserva {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
    margin-top: 18px;
    padding: 14px 16px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .reserva .cresce {
    min-width: 200px;
  }
  .pouca {
    background: var(--atencao-suave);
  }
  .bolas {
    display: grid;
    grid-template-columns: repeat(5, 8px);
    gap: 5px;
  }
  .bolas i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1.5px solid var(--tinta-3);
  }
  .bolas .tem {
    border-color: var(--cor);
    background: var(--cor);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
  }
  h3 {
    margin: 20px 0 4px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 46px;
    border-bottom: 1px solid var(--linha);
  }
  .fim {
    margin: 12px 0 -8px -18px;
    color: var(--tinta-2);
  }
</style>
