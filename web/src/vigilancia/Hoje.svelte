<script lang="ts">
  import { liga } from '../nucleo/rota.svelte';
  import { horaDe } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { type Aparelho, type DoTurno, grau, type ItemHoje, TURNO, TURNOS, ultimaDe } from './dados';
  import type { Dados } from './dados.svelte';
  import Regua from './Regua.svelte';

  /** O que falta agora, com o porquê. Some da lista quando é feito, e nunca com um "já vi". */
  interface Props { d: Dados; onler: (id: Id | undefined, de: Origem) => void; onvai: (parte: 'temperatura' | 'ocorrencias' | 'esterilizacao' | 'roteiros' | 'validades', busca?: string) => void }
  const { d, onler, onvai }: Props = $props();
  const turno = $derived(d.aparelhos?.turno ?? 'manha');
  const le = $derived((d.aparelhos?.itens ?? []).filter((a) => a.ativo && (a.turnos.length || a.hoje.length)));
  const pede = $derived(le.flatMap((a) => a.hoje.filter((h) => h.falta || (h.leitura !== null && a.turnos.includes(h.turno)))));
  const feitas = $derived(pede.filter((h) => h.leitura).length);
  const faltam = $derived(d.ronda().length);
  const resto = $derived((d.hoje?.itens ?? []).filter((i) => i.tipo !== 'leitura' && i.tipo !== 'extremos'));
  const agora = $derived(resto.filter((i) => i.urgencia !== 'logo'));
  const logo = $derived(resto.filter((i) => i.urgencia === 'logo'));
  const COMECA = { manha: '', tarde: '12h', noite: '18h' };
  const proximo = $derived(TURNOS.find((t) => TURNOS.indexOf(t) > TURNOS.indexOf(turno) && le.some((a) => a.hoje.some((h) => h.turno === t))));
  const titulo = $derived(faltam ? `${faltam === 1 ? 'Falta 1 leitura' : `Faltam ${faltam} leituras`} da ${TURNO[turno]}` : proximo ? `Leitura da ${TURNO[turno]} feita. A da ${TURNO[proximo]} é a partir das ${COMECA[proximo]}` : pede.length > feitas ? `O dia fechou com ${pede.length - feitas} ${pede.length - feitas === 1 ? 'leitura a menos' : 'leituras a menos'}` : pede.length ? 'As leituras de hoje estão feitas' : 'Hoje não há leitura a fazer');
  const falta = (a: Aparelho): boolean => a.hoje.some((h) => h.turno === turno && h.falta);
  const celula = (a: Aparelho, h: DoTurno): string => (h.leitura ? `${grau(h.leitura.atual)} °C` : h.falta ? (h.turno === turno ? 'falta' : 'sem leitura') : a.turnos.includes(h.turno) ? `às ${COMECA[h.turno]}` : '');
  const ABRE: Record<ItemHoje['tipo'], { t: string; vai: (i: ItemHoje) => void }> = {
    leitura: { t: '', vai: () => {} }, extremos: { t: '', vai: () => {} },
    ocorrencia: { t: 'Abrir', vai: (i) => onvai('ocorrencias', `?abre=${i.id}`) }, lote: { t: 'Abrir', vai: (i) => onvai('esterilizacao', `?lote=${i.id}`) },
    papel: { t: 'Renovar', vai: (i) => onvai('validades', `?papel=${i.id}`) }, aparelho: { t: 'Ver', vai: (i) => onvai('temperatura', `?aparelho=${i.id}`) },
    roteiro: { t: 'Responder', vai: (i) => onvai('roteiros', `?responde=${i.id}`) }, pacotes: { t: 'Ver', vai: () => onvai('esterilizacao') },
  };
</script>

{#snippet linha(i: ItemHoje, k: number)}
  <li class="sobe" style:--i={k}>
    <span class="cresce"><b>{i.titulo}</b><small class={i.urgencia}>{i.porque}</small></span>
    <button class="bt" aria-label="{ABRE[i.tipo].t}: {i.titulo}" onclick={() => ABRE[i.tipo].vai(i)}>{ABRE[i.tipo].t}</button>
  </li>
{/snippet}

{#if !d.hoje || !d.aparelhos}{#if !d.erro}<Osso n={5} alto={76} />{/if}
{:else if !d.aparelhos.itens.length && !resto.length}
  <Vazio titulo="Comece pela geladeira" texto={sessao.pode('ConfigurarModulos') ? 'Cadastre cada aparelho uma vez. Depois a tela diz o que ler em cada turno, e a pasta do fiscal se monta sozinha.' : 'A gerência cadastra os aparelhos. Depois a tela diz o que ler em cada turno.'}>
    {#if sessao.pode('ConfigurarModulos')}<a class="bt tinta" href="/vigilancia/temperatura?novo=1" {@attach liga}>Cadastrar aparelho</a>{/if}
  </Vazio>
{:else}
  <div class={['duas', { so: !le.length || !resto.length }]}>
    {#if le.length}
      <section aria-labelledby="vig-ler">
        <header><div class="cresce"><h2 id="vig-ler">{titulo}</h2><p class="apoio">{pede.length ? `${feitas} de ${plural(pede.length, 'leitura feita', 'leituras feitas')} hoje, até agora` : 'A clínica não abre ou nenhum aparelho pede leitura hoje.'}</p></div>
          {#if faltam > 1}<button class="bt tinta" onclick={(e) => onler(undefined, origemDe(e))}>Ler os {faltam}</button>{/if}</header>
        {#if pede.length}<div class="barra" aria-hidden="true"><i style:width="{(feitas / pede.length) * 100}%"></i></div>{/if}
        <ul class="visores">
          {#each le as a, k (a.id)}
            {const u = $derived(ultimaDe(a))}
            <li class="sobe" style:--i={k}>
              <button class="visor" onclick={(e) => onler(a.id, origemDe(e))} aria-label="{falta(a) ? 'Ler agora' : 'Ler de novo'}: {a.nome}">
                <span class="nome"><b>{a.nome}</b>{#if a.onde}<small>{a.onde}</small>{/if}</span>
                <span class="escala">{#if a.faixa}<Regua faixa={a.faixa} valor={u?.atual ?? null} minima={u?.minima ?? null} maxima={u?.maxima ?? null} />{:else}<small>Sem faixa definida</small>{/if}</span>
                <span class="turnos">{#each a.hoje as h (h.turno)}<span class={{ falta: h.falta, agora: h.falta && h.turno === turno, fora: h.leitura?.fora }}><small>{TURNO[h.turno]}</small><b>{celula(a, h)}</b>{#if h.leitura}<small>{h.leitura.fora ? 'fora da faixa' : horaDe(h.leitura.quando, sessao.fuso)}</small>{/if}</span>{/each}</span>
                <span class={['bt', { tinta: falta(a) && faltam === 1, solto: !falta(a) }]}>{falta(a) ? 'Ler agora' : 'Ler de novo'}</span>
              </button>
              {#if d.hoje.itens.some((i) => i.tipo === 'extremos' && i.id === a.id)}<p class="resta">Faltam a máxima e a mínima de hoje. A RDC 197/2017 pede as duas todo dia.</p>{/if}
            </li>
          {/each}
        </ul>
        {#if pede.some((h) => h.falta && h.turno !== turno)}<p class="apoio perdidas">O turno que passou sem leitura fica assim: a de agora não cobre, e a falta aparece na pasta do fiscal.</p>{/if}
      </section>
    {/if}
    {#if resto.length}
      <section aria-labelledby="vig-resto">
        <header><h2 id="vig-resto">{agora.length ? `Também ${agora.length === 1 ? 'pede' : 'pedem'} alguém` : 'Nos próximos dias'}</h2></header>
        <ul class="resto">{#each agora as i, k (`${i.tipo}${i.id}${i.porque}`)}{@render linha(i, k)}{/each}</ul>
        {#if logo.length}{#if agora.length}<h3>Nos próximos dias</h3>{/if}<ul class="resto">{#each logo as i, k (`${i.tipo}${i.id}${i.porque}`)}{@render linha(i, agora.length + k)}{/each}</ul>{/if}
      </section>
    {:else if le.length}<p class="apoio">Nenhuma ocorrência, validade ou lote pede alguém hoje.</p>{/if}
  </div>
{/if}

<style>
  .duas {
    display: grid;
    grid-template-columns: minmax(0, 1.7fr) minmax(280px, 1fr);
    gap: 28px;
    align-items: start;
  }
  .so {
    grid-template-columns: minmax(0, 860px);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    min-height: 44px;
  }
  h2 {
    font-size: 17px;
  }
  h3 {
    margin: 20px 0 0;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .barra {
    height: 4px;
    margin-top: 8px;
    border-radius: 2px;
    background: var(--linha);
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    background: var(--cor);
    transition: width 600ms var(--curva);
  }
  .visores li {
    border-bottom: 1px solid var(--linha);
  }
  .visor {
    display: grid;
    grid-template-columns: minmax(130px, 1fr) minmax(110px, 0.9fr) auto auto;
    align-items: center;
    gap: 20px;
    width: 100%;
    min-height: 82px;
    padding: 12px 8px;
    border-radius: var(--r);
    transition: background-color 140ms;
  }
  .visor:hover {
    background: var(--nevoa);
  }
  .nome b {
    display: block;
    font-size: 15px;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .turnos {
    display: flex;
    gap: 6px;
  }
  .turnos > span {
    display: grid;
    align-content: start;
    width: 94px;
    min-height: 58px;
    padding: 5px 8px;
    border-radius: var(--r-p);
    line-height: 1.3;
  }
  .turnos b {
    font-size: 14px;
    font-weight: 600;
  }
  .falta b {
    color: var(--atencao);
  }
  .agora {
    background: var(--suave);
  }
  .fora b,
  .fora small:last-child {
    color: var(--critico);
  }
  .visor > .bt {
    min-width: 108px;
    min-height: var(--alvo-g);
  }
  .resta {
    padding: 0 8px 12px;
    color: var(--atencao);
    font-size: 13px;
  }
  .perdidas {
    padding: 12px 8px 0;
  }
  .resto li {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 62px;
    padding: 9px 0;
    border-bottom: 1px solid var(--linha);
  }
  .resto b {
    display: -webkit-box;
    font-weight: 600;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
  }
  .resto small {
    display: block;
  }
  .resto .atrasado {
    color: var(--critico);
  }
  .resto .agora {
    background: none;
    color: var(--atencao);
  }
  @media (max-width: 1180px) {
    .duas {
      grid-template-columns: minmax(0, 860px);
    }
  }
  @media (max-width: 760px) {
    .visor {
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 10px 12px;
      padding-inline: 0;
    }
    .visor > .bt {
      grid-area: 1 / 2;
      min-height: 48px;
    }
    .escala,
    .turnos {
      grid-column: 1 / -1;
    }
    .turnos > span {
      flex: 1;
      width: auto;
    }
    .resta,
    .perdidas {
      padding-inline: 0;
    }
    header > .bt {
      width: 100%;
      min-height: 52px;
      font-size: 16px;
    }
  }
</style>
