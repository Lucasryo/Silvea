<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { TipoAnexo } from './exames';

  /**
   * A ficha inteira recebe arquivo. Arrastou por cima, ela se abre em cartões: soltar num deles já diz o que é.
   * No celular e no teclado, o caminho é o botão.
   */
  const { id, nome, onpronto }: { id: Id; nome: string; onpronto: () => void } = $props();
  let perto = $state(false);
  let sobre = $state<TipoAnexo | ''>('');
  let pop = $state.raw<{ arquivos: File[]; tipo?: TipoAnexo | undefined; de: Origem } | null>(null);
  let campo: HTMLInputElement;
  let t: ReturnType<typeof setTimeout> | undefined;
  let botao = $state.raw<Origem | null>(null);
  const LUGARES: { v: TipoAnexo; t: string; i: NomeIcone }[] = [
    { v: 'exame', t: 'Exame', i: 'gotas' },
    { v: 'laudo', t: 'Laudo', i: 'documento' },
    { v: 'foto', t: 'Foto', i: 'olho' },
    { v: 'documento', t: 'Documento', i: 'carteira' },
  ];
  const lugares = $derived(LUGARES.filter((l) => l.v !== 'documento' || sessao.pode('EditarPaciente')));
  const temArquivo = (e: DragEvent): boolean => Boolean(e.dataTransfer?.types.includes('Files'));
  function passa(e: DragEvent): void {
    if (!temArquivo(e) || document.querySelector('dialog[open]')) return;
    e.preventDefault();
    perto = true;
    // O navegador não avisa quando o arquivo sai da janela: sem notícia, some.
    clearTimeout(t);
    t = setTimeout(() => (perto = false), 700);
  }
  function solta(e: DragEvent): void {
    if (!perto) return;
    e.preventDefault();
    perto = false;
    const f = [...(e.dataTransfer?.files ?? [])];
    if (f.length) pop = { arquivos: f, tipo: sobre || undefined, de: { x: e.clientX, y: e.clientY, w: 0, h: 0 } };
    sobre = '';
  }
  function escolheu(): void {
    const f = [...(campo.files ?? [])];
    campo.value = '';
    if (f.length) pop = { arquivos: f, de: botao! };
  }
</script>

<svelte:window ondragover={passa} ondrop={solta} />
<button class="bt" onclick={(e) => { botao = origemDe(e); campo.click(); }}><Icone nome="mais" t={18} />Arquivo</button>
<input bind:this={campo} type="file" hidden multiple accept=".pdf,.jpg,.jpeg,.png,.webp,application/pdf,image/*" onchange={escolheu} />
{#if perto}
  <div class="veu" aria-hidden="true">
    <h2>Solte em {primeiro(nome)}</h2>
    <div class="lugares">{#each lugares as l, i (l.v)}<div class={['sobe', { sobre: sobre === l.v }]} style:--i={i} role="presentation" ondragenter={() => (sobre = l.v)} ondragleave={(e) => !e.currentTarget.contains(e.relatedTarget as Node | null) && sobre === l.v && (sobre = '')}><Icone nome={l.i} t={34} />{l.t}</div>{/each}</div>
    <p>Ou em qualquer lugar, e eu leio pelo nome do arquivo.</p>
  </div>
{/if}
{#if pop}{#await import('./PopEnviar.svelte') then { default: PopEnviar }}<PopEnviar {id} {nome} {...pop!} onfecha={() => (pop = null)} {onpronto} />{/await}{/if}

<style>
  .veu {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 26px;
    background: color-mix(in srgb, var(--folha, Canvas) 94%, transparent);
    animation: surge 180ms ease-out;
  }
  h2 {
    font-size: 23px;
  }
  .lugares {
    display: flex;
    gap: 16px;
  }
  .lugares div {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 14px;
    width: 172px;
    height: 210px;
    border: 2px dashed var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--folha, Canvas);
    font-size: 15px;
    font-weight: 600;
    transition: transform 220ms var(--curva), background-color 180ms;
  }
  .lugares div > :global(*) {
    pointer-events: none;
  }
  .lugares .sobre {
    transform: translateY(-10px) scale(1.04);
    border: 2px solid var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  p {
    color: var(--tinta-2);
  }
</style>
