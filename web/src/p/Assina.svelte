<script lang="ts">
  import { nomeInteiro, Traco } from './respostas';
  import type { Assinatura } from './tipos';

  /** Com o dedo ou escrevendo o nome. É registro interno da clínica, e a tela diz só isso. */
  const { nome = '', onmuda }: { nome?: string; onmuda: (a: Assinatura | null) => void } = $props();
  let dedo = $state(true);
  // svelte-ignore state_referenced_locally
  let escrito = $state(nome);
  let d = $state('');
  let traco = new Traco();
  let riscando = false;
  let caixa = $state<SVGSVGElement>();
  const diz = (): void => onmuda(!nomeInteiro(escrito) || (dedo && !traco.vale) ? null : { nome: escrito.trim(), ...(dedo && { traco: traco.d }) });
  function ponto(e: PointerEvent): [number, number] {
    const r = caixa!.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * 320, ((e.clientY - r.top) / r.height) * 120];
  }
  function limpa(): void {
    traco = new Traco();
    d = '';
    diz();
  }
</script>

<div class="assina">
  <label class="campo"><span>Seu nome completo</span><input class="entrada" autocomplete="name" maxlength="160" bind:value={escrito} oninput={diz} /></label>
  {#if dedo}
    <div class={['caixa', { tem: d }]}>
      <svg bind:this={caixa} viewBox="0 0 320 120" role="img" aria-label={d ? 'Sua assinatura' : 'Espaço para assinar com o dedo'}
        onpointerdown={(e) => { e.preventDefault(); caixa!.setPointerCapture(e.pointerId); riscando = true; traco.comeca(...ponto(e)); }}
        onpointermove={(e) => { if (!riscando) return; for (const x of e.getCoalescedEvents?.() ?? [e]) traco.anda(...ponto(x)); d = traco.d; }}
        onpointerup={() => { riscando = false; diz(); }} onpointercancel={() => { riscando = false; diz(); }}><path {d} /></svg>
      {#if !d}<span>Assine com o dedo aqui</span>{/if}
    </div>
  {:else}<p class="apoio">Seu nome escrito vale como assinatura na clínica.</p>{/if}
  <div class="linha larga"><button type="button" class="bt link" onclick={() => { dedo = !dedo; diz(); }}>{dedo ? 'Prefiro só escrever o nome' : 'Prefiro assinar com o dedo'}</button>{#if d && dedo}<button type="button" class="bt link" onclick={limpa}>Limpar</button>{/if}</div>
</div>

<style>
  .assina {
    display: grid;
    gap: 14px;
  }
  .caixa {
    position: relative;
    border: 1.5px dashed #9aa39e;
    border-radius: var(--r-g);
    background: #fff;
  }
  .tem {
    border: 1.5px solid var(--link);
  }
  svg {
    width: 100%;
    height: auto;
    aspect-ratio: 320 / 120;
    touch-action: none;
    cursor: crosshair;
  }
  path {
    fill: none;
    stroke: var(--tinta);
    stroke-width: 2.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .caixa span {
    position: absolute;
    inset: auto 0 18px;
    text-align: center;
    color: var(--tinta-2);
    pointer-events: none;
  }
  .linha {
    flex-wrap: wrap;
    margin: -6px -10px 0;
  }
</style>
