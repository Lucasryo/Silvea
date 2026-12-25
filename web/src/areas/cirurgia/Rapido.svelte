<script lang="ts">
  import { escreve } from '../numero';
  import type { Anotado } from './caderno.svelte';
  import { EVENTOS, type Cirurgia, type Ponto, repetir } from './regra';

  /**
   * Remédio e evento num toque. O remédio com dose só repete o que este animal já recebeu nesta cirurgia; o nome que a clínica
   * mais usa vem pronto, e a dose é sempre de quem dá.
   */
  interface Props { c: Cirurgia; linha: Ponto[]; usados: { remedios: string[]; eventos: string[] }; onanota: (p: Anotado) => void }
  const { c, linha, usados, onanota: manda }: Props = $props();
  /** Dedo que treme toca duas vezes: o mesmo toque em seguida não vira segunda dose. */
  let foi = { q: '', em: 0 };
  function onanota(p: Anotado): void {
    const q = JSON.stringify(p), em = performance.now();
    if (q === foi.q && em - foi.em < 1500) return;
    foi = { q, em };
    manda(p);
  }
  const id = $props.id();
  let remedio = $state<string | null>(null);
  let dose = $state('');
  let un = $state('ml');
  let evento = $state<string | null>(null);
  let campo = $state<HTMLInputElement>();
  const deNovo = $derived(repetir(linha));
  const nomes = $derived(usados.remedios.filter((r) => !deNovo.some((x) => x.remedio.toLowerCase() === r.toLowerCase())).slice(0, 8));
  const eventos = $derived([...new Set([...usados.eventos, ...EVENTOS])].slice(0, 8));
  const UNIDADES = ['ml', 'mg', 'mcg', 'ml/h', '%', 'L/min'];
  function escolhe(r: string): void {
    remedio = r;
    dose = '';
    queueMicrotask(() => campo?.focus());
  }
  function da(e: SubmitEvent): void {
    e.preventDefault();
    const r = remedio!.trim(), q = dose.trim();
    if (r.length < 2) return;
    onanota({ tipo: 'remedio', remedio: r, dose: q ? (/^[\d.,]+$/.test(q) ? `${q.replace('.', ',')} ${un}` : q) : null });
    remedio = null;
  }
  function houve(e: SubmitEvent): void {
    e.preventDefault();
    if (!evento!.trim()) return;
    onanota({ tipo: 'evento', nota: evento!.trim() });
    evento = null;
  }
</script>

<section>
  <h3>Remédio</h3>
  {#if remedio === null}
    <div class="toques">
      {#each deNovo as r (r.remedio + r.dose)}<button class="toque de-novo" onclick={() => onanota({ tipo: 'remedio', remedio: r.remedio, dose: r.dose })}><b>{r.remedio}</b><small>{r.dose} de novo</small></button>{/each}
      {#each nomes as r (r)}<button class="toque" onclick={() => escolhe(r)}>{r}</button>{/each}
      <button class="toque outro" onclick={() => escolhe('')}>{deNovo.length || nomes.length ? 'Outro' : 'Anotar um remédio'}</button>
    </div>
  {:else}
    <form class="pilha surge" onsubmit={da}>
      <label class="campo"><span>Remédio</span><!-- svelte-ignore a11y_autofocus --><input class="entrada g" list="{id}-r" bind:value={remedio} autofocus={!remedio} autocomplete="off" maxlength="120" /><datalist id="{id}-r">{#each usados.remedios as r (r)}<option value={r}></option>{/each}</datalist></label>
      <div class="campo"><label for="{id}-d">Dose{c.paciente.peso ? `, para ${escreve(c.paciente.peso.kg)} kg` : ''}</label><input id="{id}-d" bind:this={campo} class="entrada g" inputmode="decimal" bind:value={dose} autocomplete="off" maxlength="80" />
        <div class="uns" role="radiogroup" aria-label="Unidade">{#each UNIDADES as u (u)}<button type="button" class="pilula" role="radio" aria-checked={un === u} onclick={() => (un = u)}>{u}</button>{/each}</div></div>
      <div class="linha"><button type="button" class="bt g" onclick={() => (remedio = null)}>Voltar</button><button class="bt tinta g cresce" disabled={remedio.trim().length < 2}>Dado agora</button></div>
    </form>
  {/if}
</section>
<section>
  <h3>O que aconteceu</h3>
  {#if evento === null}
    <div class="toques">{#each eventos as e (e)}<button class="toque" onclick={() => onanota({ tipo: 'evento', nota: e })}>{e}</button>{/each}<button class="toque outro" onclick={() => (evento = '')}>Escrever</button></div>
  {:else}
    <form class="pilha surge" onsubmit={houve}><!-- svelte-ignore a11y_autofocus --><textarea class="entrada" rows="2" autofocus bind:value={evento} maxlength="1000" aria-label="O que aconteceu"></textarea><div class="linha"><button type="button" class="bt g" onclick={() => (evento = null)}>Voltar</button><button class="bt tinta g cresce" disabled={!evento.trim()}>Anotar agora</button></div></form>
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: 10px;
  }
  .toques {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .toque {
    display: grid;
    align-content: center;
    min-height: 48px;
    padding: 5px 13px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    font-weight: 500;
    touch-action: manipulation;
    transition: background-color 120ms, transform 160ms var(--curva);
  }
  .toque:hover {
    background: var(--nevoa);
  }
  .toque:active {
    background: var(--suave);
    transform: scale(0.98);
  }
  .toque b {
    font-weight: 600;
    line-height: 1.25;
  }
  .toque small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .outro {
    border-style: dashed;
    color: var(--tinta-2);
  }
  .g {
    min-height: 48px;
  }
  .uns {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 2px;
  }
  .campo label {
    font-size: 13px;
    font-weight: 550;
  }
</style>
