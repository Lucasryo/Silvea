<script lang="ts">
  import Icone from '../../pecas/Icone.svelte';
  import { lista } from '../../nucleo/texto';
  import { escreve } from '../numero';
  import { cabe, completo, estranhos, foraDoPossivel, FREQUENCIA, MEDIDAS, valorDe, type Faixas, type Medida, type Medidas } from './regra';

  /**
   * Os números do monitor, com o menor número de toques: o que não cabe mais algarismo passa a vez sozinho, e cada um traz o
   * de antes para comparar. Serve para dedo de luva e para teclado: algarismos, Enter segue, Ctrl Enter anota.
   */
  interface Props { ultimas: Partial<Record<Medida, { v: number; em: number }>>; agora: number; sem: number | null; faixas?: Faixas | null | undefined; onanota: (m: Medidas, conferido: boolean) => void }
  const { ultimas, agora, sem, faixas, onanota }: Props = $props();
  let vez = $state<Medida>('fc');
  let d = $state<Partial<Record<Medida, string>>>({});
  let erro = $state('');
  /** O número estranho que ainda espera um segundo olhar. Tocou de novo sem mudar, vale. */
  let duvida = $state('');
  $effect(() => { void JSON.stringify(d); duvida = ''; });
  let caixa: HTMLDivElement;
  const tem = $derived(MEDIDAS.some((m) => d[m.k]));
  const ordem = MEDIDAS.map((m) => m.k);
  const vai = (k: Medida, foca = true): void => {
    vez = k;
    if (foca && caixa.contains(document.activeElement) && document.activeElement?.hasAttribute('data-k')) caixa.querySelector<HTMLElement>(`[data-k=${k}]`)?.focus();
  };
  const segue = (): void => vai(ordem[Math.min(ordem.length - 1, ordem.indexOf(vez) + 1)]!);
  function algarismo(n: string): void {
    erro = '';
    const novo = (d[vez] ?? '') + n;
    if (!cabe(vez, novo)) return;
    d[vez] = novo.replace(/^0+(?=\d)/, '');
    if (completo(vez, novo)) segue();
  }
  function apaga(): void {
    if (d[vez]) d[vez] = d[vez]!.slice(0, -1);
    else vai(ordem[Math.max(0, ordem.indexOf(vez) - 1)]!);
  }
  function igual(): void {
    const u = ultimas[vez];
    if (!u) return;
    d[vez] = MEDIDAS.find((m) => m.k === vez)!.casas ? String(Math.round(u.v * 10)) : String(u.v);
    segue();
  }
  function anota(): void {
    const m: Medidas = {};
    for (const x of MEDIDAS) {
      const v = valorDe(x.k, d[x.k] ?? '');
      if (v === null) continue;
      if (foraDoPossivel(x.k, v)) return void ((erro = `Confira ${x.nome.toLowerCase()}: ${escreve(v, 1)} não é possível.`), vai(x.k));
      m[x.k] = v;
    }
    if (!Object.keys(m).length) return void (erro = 'Escreva pelo menos um número.');
    const l = estranhos(m, faixas);
    const nunca = l.find((x) => !x.existe);
    if (nunca) return void ((erro = `Confira: ${nunca.diz} não existe nesta espécie.`), vai(nunca.k));
    if (l.length && !duvida) return void ((duvida = `Confira no monitor: ${lista(l.map((x) => x.diz))}.`), vai(l[0]!.k));
    onanota(m, l.length > 0);
    d = {};
    vai('fc');
  }
  function tecla(e: KeyboardEvent): void {
    if (e.altKey || e.metaKey || (e.ctrlKey && e.key !== 'Enter')) return;
    if (/^\d$/.test(e.key)) algarismo(e.key);
    else if (e.key === 'Backspace') apaga();
    else if (e.key === '=') igual();
    else if (e.key === 'ArrowRight') segue();
    else if (e.key === 'ArrowLeft') vai(ordem[Math.max(0, ordem.indexOf(vez) - 1)]!);
    else if (e.key === 'Enter' && (e.ctrlKey || (vez === ordem.at(-1) && tem))) anota();
    else if (e.key === 'Enter' && (e.target as HTMLElement).hasAttribute('data-k')) segue();
    else return;
    e.preventDefault();
  }
  const ha = (em: number): string => { const m = Math.floor((agora - em) / 60_000); return m < 1 ? 'agora' : `há ${m} min`; };
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="teclado" bind:this={caixa} onkeydown={tecla}>
  <header><h3>Medidas</h3>{#if sem !== null}{#if sem > FREQUENCIA}<span class="etiqueta cor surge" role="status">{sem} min sem medida</span>{:else if ultimas.fc || ultimas.spo2 || ultimas.fr}<span class="miudo">{sem < 1 ? 'agora' : `a última há ${sem} min`}</span>{/if}{/if}</header>
  <div class="campos" role="group" aria-label="Medidas">
    {#each MEDIDAS as m (m.k)}{const v = $derived(valorDe(m.k, d[m.k] ?? ''))}{const u = $derived(ultimas[m.k])}
      <button type="button" data-k={m.k} class={{ vez: vez === m.k, tem: v !== null }} aria-pressed={vez === m.k} aria-label="{m.nome}{v !== null ? `, ${escreve(v, 1)} ${m.un}` : ', em branco'}{u ? `. A última foi ${escreve(u.v, 1)}, ${ha(u.em)}` : ''}" onclick={() => (vez = m.k)}>
        <span>{m.curto ?? m.nome}</span><b>{v !== null ? escreve(v, 1) : u ? escreve(u.v, 1) : ''}</b><small>{v !== null && u ? `era ${escreve(u.v, 1)}` : u ? ha(u.em) : m.un}</small>
      </button>
    {/each}
  </div>
  <div class="teclas" role="group" aria-label="Algarismos">
    {#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as n (n)}<button type="button" tabindex="-1" onclick={() => algarismo(n)}>{n}</button>{/each}
    <button type="button" tabindex="-1" class="p" disabled={!ultimas[vez]} onclick={igual}>Igual</button><button type="button" tabindex="-1" onclick={() => algarismo('0')}>0</button><button type="button" tabindex="-1" aria-label="Apagar" onclick={apaga}><Icone nome="esq" /></button>
  </div>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if duvida}<p class="duvida surge" role="alert">{duvida}</p>{/if}
  <div class="linha"><button type="button" class="bt grande" disabled={vez === ordem.at(-1)} onclick={segue}>Pular</button><button type="button" class="bt tinta grande cresce" disabled={!tem} onclick={anota}>{duvida ? 'Está certo, anotar' : 'Anotar'}</button></div>
</div>

<style>
  .duvida {
    padding: 8px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    font-weight: 600;
  }
  .teclado {
    display: grid;
    gap: 10px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 24px;
  }
  .campos,
  .teclas {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .campos button {
    display: grid;
    align-content: start;
    min-height: 74px;
    padding: 7px 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    text-align: left;
    transition: border-color 160ms, background-color 160ms;
  }
  .campos span {
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* O de antes fica apagado: só o que se escreveu agora é tinta. */
  .campos b {
    min-height: 28px;
    color: var(--tinta-3);
    font-size: 21px;
    font-weight: 500;
    letter-spacing: -0.02em;
    line-height: 28px;
  }
  .campos .tem b {
    color: var(--tinta);
    font-weight: 600;
  }
  .campos small {
    color: var(--tinta-3);
    font-size: 12px;
  }
  .campos .vez {
    border-color: var(--cor);
    background: var(--suave);
    box-shadow: 0 0 0 1px var(--cor);
  }
  .teclas button {
    display: grid;
    place-items: center;
    min-height: 52px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--nevoa);
    font-size: 19px;
    font-weight: 550;
    touch-action: manipulation;
    transition: background-color 120ms, transform 160ms var(--curva);
  }
  .teclas button:hover:not(:disabled) {
    background: var(--linha);
  }
  .teclas button:active:not(:disabled) {
    background: var(--suave);
    transform: scale(0.97);
  }
  .teclas .p {
    font-size: 14px;
  }
  .teclas button:disabled {
    color: var(--tinta-3);
  }
  .grande {
    min-height: 52px;
    font-size: 15px;
  }
</style>
