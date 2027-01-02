<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { ItemInfusao } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import { origemDe } from '../pecas/lugar';
  import Bolsa from './Bolsa.svelte';
  import { cheia, corDa, faltaNoItem, gotas, mlh, preparo, TROCA, VIAS, viasDe } from './conta';
  import Numero from './Numero.svelte';
  import { seReescreve } from '../receita/avisa';

  interface Props {
    i: ItemInfusao;
    n: number;
    total: number;
    hora: { de: number; ate: number } | null;
    aberto: boolean;
    avisos: { id: string; texto: string; trava: boolean; tipo?: string }[];
    primeira: boolean;
    onabre: () => void;
    onmuda: (p: Partial<ItemInfusao>) => void;
    onanda: (p: -1 | 1) => void;
    ontira: () => void;
    ontroca: (de: Origem) => void;
  }
  const { i, n, total, hora, aberto, avisos, primeira, onabre, onmuda, onanda, ontira, ontroca }: Props = $props();
  const falta = $derived(faltaNoItem(i));
  const g = $derived(gotas(i));
  const h = (q: number): string => horaDe(q, sessao.fuso);
  const nivel = $derived(i.via === 'ev' ? cheia(i.volume_ml) : 0);
  const DILUENTES = ['SF 0,9%', 'SG 5%', 'Ringer lactato'];
</script>

<li class={['item sobe', { aberto }]} style:--i={n}>
  <button class="topo" aria-expanded={aberto} onclick={onabre}>
    <span class="n">{n + 1}</span><Bolsa {nivel} cor={corDa(i.medicamento)} w={28} />
    <span class="cresce"><b>{i.medicamento}{i.dose ? ` ${i.dose}` : ''}</b><small class="corta">{preparo(i)}</small></span>
    {#if avisos.length}<span class={['etiqueta', avisos.some((a) => a.trava) ? 'critico' : 'atencao']}><Icone nome="alerta" />{avisos.some((a) => a.trava && a.tipo === 'alergia') ? 'Alergia' : avisos.some((a) => a.trava) ? 'Confira' : 'Aviso'}</span>
    {:else if falta}<span class="etiqueta atencao">Falta {falta}</span>{/if}
    <span class="tempo">{#if i.via === 'ev' && i.minutos}<b>{i.minutos} min</b>{/if}{#if g}<small>{g} gotas/min</small>{/if}</span>
    <b class="hora">{i.se_necessario ? 'Se precisar' : hora ? h(hora.de) : ''}</b><Icone nome={aberto ? 'cima' : 'baixo'} />
  </button>
  {#if aberto}
    <div class="dentro surge">
      {#each avisos as a (a.id)}<div class={['aviso linha quebra', { trava: a.trava }]}><Icone nome="alerta" /><span class="cresce">{a.texto}</span>{#if a.trava && !seReescreve(a)}<button class="bt" onclick={(e) => ontroca(origemDe(e))}>Trocar</button>{/if}</div>{/each}
      <div class="grade">
        <label class="campo"><span>Dose, com a unidade</span><input id="dose-{i.id}" class="entrada" autocomplete="off" maxlength="60" placeholder="Ex.: 100 mg" value={i.dose} oninput={(e) => onmuda({ dose: e.currentTarget.value })} /></label>
        <div class="campo"><span id="via-{i.id}">Por onde</span><div class="vias" role="radiogroup" aria-labelledby="via-{i.id}">{#each viasDe(i.via) as v (v)}<button role="radio" aria-checked={i.via === v} onclick={() => onmuda({ via: v })}>{VIAS[v]}</button>{/each}</div></div>
      </div>
      {#if i.via === 'ev'}
        <div class="grade tres">
          <label class="campo"><span>Diluente</span><input class="entrada" autocomplete="off" maxlength="120" list="dil-{i.id}" placeholder="Ex.: SF 0,9%" value={i.diluente} oninput={(e) => onmuda({ diluente: e.currentTarget.value })} /><datalist id="dil-{i.id}">{#each DILUENTES as x (x)}<option value={x}></option>{/each}</datalist></label>
          <Numero nome="Volume, em mL" id="vol-{i.id}" valor={i.volume_ml} passo={50} max={5000} onmuda={(volume_ml) => onmuda({ volume_ml })} />
          <Numero nome="Tempo, em minutos" id="min-{i.id}" valor={i.minutos} passo={5} max={1440} onmuda={(minutos) => onmuda({ minutos })} />
        </div>
        <div class="conta linha quebra">
          <Bolsa {nivel} cor={corDa(i.medicamento)} w={40} corre={Boolean(g)} />
          <p class="cresce" aria-live="polite">{#if g}<strong>{g}</strong> gotas por minuto <b>{String(mlh(i)).replace('.', ',')} mL/h</b><small>Conta com 20 gotas por mL, o equipo comum.</small>{:else}<small>Escreva volume e tempo para ver o gotejamento.</small>{/if}</p>
          {#if hora}<p class="quando"><b>{h(hora.de)}</b><small>até {h(hora.ate)}</small></p>{/if}
        </div>
      {/if}
      <div class="linha quebra">
        <button class="bt" aria-pressed={i.se_necessario} onclick={() => onmuda({ se_necessario: !i.se_necessario })}>{#if i.se_necessario}<Icone nome="certo" />{/if}Só se precisar</button>
        {#if !primeira && !i.se_necessario}<div class="espera"><Numero nome="Espera antes, em minutos" id="esp-{i.id}" valor={i.espera_min ?? TROCA} passo={5} max={1440} onmuda={(v) => onmuda({ espera_min: v ?? 0 })} /></div>{/if}
        <label class="campo cresce obs"><span>{i.via === 'outra' ? 'Observação, com por onde' : 'Observação'}</span><input id="obs-{i.id}" class="entrada" maxlength="500" autocomplete="off" value={i.observacao} oninput={(e) => onmuda({ observacao: e.currentTarget.value })} /></label>
      </div>
      <div class="linha quebra acoes">
        <button class="bt solto" disabled={n === 0} onclick={() => onanda(-1)}><Icone nome="cima" />Antes</button><button class="bt solto" disabled={n === total - 1} onclick={() => onanda(1)}><Icone nome="baixo" />Depois</button>
        <button class="bt solto" onclick={(e) => ontroca(origemDe(e))}>Trocar</button><button class="bt solto" onclick={ontira}>Tirar</button>
      </div>
    </div>
  {/if}
</li>

<style>
  .item {
    border-bottom: 1px solid var(--linha);
    transition: border-color 220ms, box-shadow 220ms;
  }
  .aberto {
    margin: 6px -16px;
    padding: 0 16px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 58px;
  }
  .n {
    width: 14px;
    color: var(--tinta-2);
    font-weight: 600;
  }
  b,
  strong {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .tempo {
    text-align: right;
  }
  .hora {
    min-width: 58px;
    font-size: 15px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .dentro {
    display: grid;
    gap: 16px;
    padding: 4px 0 14px;
  }
  .grade {
    display: grid;
    grid-template-columns: minmax(150px, 0.6fr) minmax(0, 1fr);
    gap: 12px;
  }
  .tres {
    grid-template-columns: minmax(0, 1fr) 176px 176px;
  }
  .vias {
    display: flex;
    gap: 2px;
    padding: 2px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .vias button {
    flex: 1;
    min-height: var(--alvo);
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
    color: var(--tinta-2);
  }
  .vias [aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .conta {
    gap: 18px;
    padding: 12px 18px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .conta strong {
    font-size: 26px;
    letter-spacing: -0.03em;
    font-variant-numeric: tabular-nums;
  }
  .conta p b {
    margin-left: 10px;
  }
  .quando {
    text-align: center;
  }
  .quando b {
    margin: 0 !important;
    font-size: 16px;
  }
  .aviso {
    padding: 10px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 500;
  }
  .trava {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .aviso .bt {
    color: var(--tinta);
  }
  [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .dentro > .linha {
    align-items: flex-end;
  }
  .dentro > .aviso,
  .dentro > .conta {
    align-items: center;
  }
  .espera {
    width: 200px;
  }
  .obs {
    min-width: 200px;
  }
  .acoes {
    gap: 2px;
    margin-left: -14px;
  }
  .acoes .bt {
    padding-inline: 13px;
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .grade,
    .tres {
      grid-template-columns: minmax(0, 1fr);
    }
    .topo {
      gap: 10px;
    }
    .tempo {
      display: none;
    }
    .aberto {
      margin-inline: -8px;
      padding-inline: 12px;
    }
  }
</style>
