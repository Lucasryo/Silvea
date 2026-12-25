<script lang="ts">
  import { busca as q, recado } from '../nucleo/api';
  import { envia } from '../nucleo/envio';
  import { uuid7 } from '../nucleo/id';
  import type { Id } from '../nucleo/tipos';
  import { naFala } from '../areas/palavras.svelte';
  import { PLANILHAS, type Importacao, type TipoPlanilha } from './regra';

  /** Uma linha por tipo de planilha: solte o arquivo em cima dela ou escolha. Nada entra antes de conferir. */
  const { tipos = PLANILHAS.map((c) => c.v), onpronto }: { tipos?: TipoPlanilha[]; onpronto: (id: Id) => void | Promise<void> } = $props();
  let erro = $state('');
  let sobre = $state<TipoPlanilha | ''>('');
  let indo = $state.raw<{ tipo: TipoPlanilha; andou: number } | null>(null);
  let campo = $state<HTMLInputElement>();
  let qual: TipoPlanilha = 'pacientes';
  const arrasta = matchMedia('(hover: hover)').matches;
  async function manda(tipo: TipoPlanilha, f: File | undefined): Promise<void> {
    sobre = '';
    if (!f || indo) return;
    erro = '';
    if (f.size > 10 * 1024 * 1024) return void (erro = 'A planilha passa de 10 MB. Divida em duas.');
    if (/\.(xls|ods|numbers)$/i.test(f.name)) return void (erro = 'Salve como .xlsx ou .csv e envie de novo.');
    indo = { tipo, andou: 0 };
    try {
      const n = await envia<Importacao>(`/importacoes/enviar${q({ tipo, nome: f.name, id: uuid7() })}`, f, (andou) => (indo = { tipo, andou }));
      await onpronto(n.id);
    } catch (e) {
      erro = recado(e);
    }
    indo = null;
  }
</script>

{#each PLANILHAS.filter((c) => tipos.includes(c.v)) as c (c.v)}
  <div class={['solta', { sobre: sobre === c.v }]} role="group" aria-label={naFala(c.t)} ondragover={(e) => { e.preventDefault(); sobre = c.v; }} ondragleave={() => (sobre = '')} ondrop={(e) => { e.preventDefault(); void manda(c.v, e.dataTransfer?.files[0]); }}>
    {#if indo?.tipo === c.v}<i class="nivel" style:transform="scaleX({indo.andou})"></i>{/if}
    <span class="cresce"><b>{naFala(c.t)}</b><small>{naFala(c.d)}</small></span>
    {#if sobre === c.v}<span class="aqui">Solte aqui</span>{/if}
    <button class="bt" disabled={Boolean(indo)} onclick={() => { qual = c.v; campo?.click(); }}>{indo?.tipo === c.v ? 'Lendo a planilha' : 'Escolher planilha'}</button>
  </div>
{/each}
<p class="miudo">{arrasta ? 'Dá para soltar o arquivo em cima da linha. ' : ''}Planilha .xlsx ou .csv, até 10 MB.</p>
{#if erro}<p class="erro" role="alert">{erro}</p>{/if}
<input bind:this={campo} type="file" hidden accept=".csv,.xlsx,.txt,.tsv" onchange={() => { const f = campo!.files?.[0]; campo!.value = ''; void manda(qual, f); }} />

<style>
  .solta {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    min-height: 62px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--linha);
    transition: background-color 160ms;
  }
  .solta > :global(*) {
    position: relative;
  }
  .solta .cresce {
    min-width: 180px;
  }
  .sobre {
    background: var(--suave);
    box-shadow: inset 0 0 0 2px var(--cor);
    border-radius: var(--r);
  }
  .solta .nivel {
    position: absolute;
    inset: 0;
    background: var(--suave);
    transform-origin: 0 0;
    transition: transform 260ms var(--curva);
  }
  .aqui {
    color: var(--link);
    font-weight: 600;
  }
  b {
    display: block;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  p {
    padding: 10px 14px;
  }
</style>
