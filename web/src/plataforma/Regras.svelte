<script lang="ts">
  import { ehErro, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { limiteDe, quando, type Regra } from './console';

  /** O que dispara um alerta, escrito como frase. O número é o próprio controle. */
  const { regras, manda, onmudou }: { regras: Regra[]; manda: boolean; onmudou: () => Promise<void> } = $props();
  let pop = $state.raw<{ id: string; de: Origem } | null>(null);
  let limite = $state(0);
  let falha = $state('');
  let indo = $state(false);
  const r = $derived(regras.find((x) => x.id === pop?.id));
  const calada = (x: Regra): boolean => !!x.silencio_ate && Date.parse(x.silencio_ate) > Date.now();
  async function muda(x: Regra, m: { ligada?: boolean; limite?: number; silencio_min?: number }, disse: string, fecha?: () => void): Promise<void> {
    indo = true;
    falha = '';
    try {
      await pede('PATCH', `/plataforma/regras/${x.id}`, { versao: x.versao, ...m }, { repete: false });
      await onmudou();
      fecha?.();
      avisos.mostra(disse);
    } catch (e) {
      falha = recado(e);
      if (ehErro(e, 'versao_antiga')) await onmudou();
    }
    indo = false;
  }
  function abre(x: Regra, e: Event): void {
    limite = x.limite ?? 0;
    falha = '';
    pop = { id: x.id, de: origemDe(e) };
  }
  const SILENCIOS = [{ m: 60, t: '1 hora' }, { m: 480, t: '8 horas' }, { m: 1440, t: '1 dia' }, { m: 10_080, t: '7 dias' }];
</script>

<p class="apoio">O sistema confere todas a cada minuto. Uma regra calada não manda aviso, mas o que ela acha continua escrito nos incidentes.</p>
{#each ['mal', 'olhar'] as n (n)}
  <section><h3>{n === 'mal' ? 'Pede alguém na hora' : 'Pede um olhar no dia'}</h3><ul>{#each regras.filter((x) => x.nivel === n) as x (x.id)}
    <li class={{ fora: !x.ligada }}><button disabled={!manda} onclick={(e) => abre(x, e)}><span class="cresce"><b>{x.nome}</b><small>{#if x.limite !== null}<strong>{limiteDe(x.limite, x.unidade)}</strong>{' '}{/if}{x.conta}</small></span><span class="estado">{!x.ligada ? 'Desligada' : calada(x) ? `Calada até ${quando(x.silencio_ate!).toLowerCase()}` : x.limite !== x.padrao ? `Mudada, era ${x.padrao}` : ''}</span></button></li>{/each}</ul></section>
{/each}
{#if pop && r}<Pop titulo={r.nome} sub={r.limite === null ? r.conta : ''} de={pop.de} largura={360} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="pilha">
  {#if r.limite !== null}<form class="pilha" novalidate onsubmit={(e) => { e.preventDefault(); if (!Number.isInteger(limite) || limite < 1 || limite > 1_000_000) return void (falha = 'Escreva um número inteiro, de 1 em diante. Para não avisar mais, desligue a regra.'); void muda(r!, { limite }, 'Limite mudado. Vale no próximo minuto.', fecha); }}><label class="campo"><span>Dispara com</span><span class="linha"><input class="entrada numero" type="number" required min="1" max="1000000" data-foco bind:value={limite} oninput={() => (falha = '')} />{r.unidade} {r.conta}</span></label>
    <div class="linha quebra"><button class="bt tinta" disabled={indo || limite === r.limite}>Guardar</button>{#if r.limite !== r.padrao}<button type="button" class="bt solto" disabled={indo} onclick={() => muda(r!, { limite: -1 }, 'Voltou ao padrão.', fecha)}>Voltar para {r.padrao}</button>{/if}</div></form>{/if}
  <div class="calar"><p class="rotulo">{calada(r) ? 'O aviso está calado' : 'Calar o aviso por'}</p><div class="linha quebra">{#if calada(r)}<button class="bt" disabled={indo} onclick={() => muda(r!, { silencio_min: 0 }, 'Volta a avisar.', fecha)}>Voltar a avisar</button>{:else}{#each SILENCIOS as s (s.m)}<button class="pilula" disabled={indo} onclick={() => muda(r!, { silencio_min: s.m }, `Calada por ${s.t}.`, fecha)}>{s.t}</button>{/each}{/if}</div></div>
  <button class="bt solto todo" disabled={indo} onclick={() => muda(r!, { ligada: !r!.ligada }, r!.ligada ? 'Regra desligada. Ninguém é avisado disto.' : 'Regra ligada.', fecha)}>{r.ligada ? 'Desligar esta regra' : 'Ligar esta regra'}</button>
  {#if falha}<p class="erro" role="alert">{falha}</p>{/if}
</div>{/snippet}</Pop>{/if}

<style>
  section {
    margin-top: 20px;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
    font-weight: 600;
  }
  ul {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    min-height: 54px;
    padding: 8px 16px;
  }
  li button:hover:not(:disabled) {
    background: var(--nevoa);
  }
  b,
  small {
    display: block;
  }
  b,
  strong {
    font-weight: 600;
  }
  small,
  .estado {
    color: var(--tinta-2);
    font-size: 13px;
  }
  small strong {
    color: var(--tinta);
  }
  .fora b {
    color: var(--tinta-3);
    font-weight: 500;
  }
  .estado {
    flex: none;
    max-width: 40%;
    text-align: right;
  }
  .numero {
    width: 104px;
  }
  .calar {
    display: grid;
    gap: 8px;
    padding-top: 14px;
    border-top: 1px solid var(--linha);
  }
</style>
