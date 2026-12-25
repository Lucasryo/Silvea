<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { pincel } from './pinta';
  import { Quadros } from './quadros';
  import { escura, estica, janelaDe, mapa, naoAbre, RETO, tipoDe } from './regra';
  import type { Dados, Formato } from './tipos';

  /**
   * A imagem pequena. Quase sempre ela já veio com a lista, colhida pelo servidor enquanto o arquivo passava. O que veio
   * apertado do aparelho é aberto aqui, só quando aparece na tela.
   */
  const { i, modalidade = null }: { i: { id: string; formato: Formato; quadros: number; dados: Dados } | null; modalidade?: string | null } = $props();
  let c = $state<HTMLCanvasElement>();
  let nada = $state(false);
  let q: Quadros | undefined;
  // A lista só traz a miniatura: com ela na mão, não há o que conferir.
  const abre = $derived(i && !i.dados.pdf && i.formato !== 'pdf' && (i.dados.mini || !naoAbre(i)));
  // A lista volta inteira a cada mudança. Só outra imagem se desenha de novo.
  const qual = $derived(i?.id);
  $effect(() => {
    const t = c, x = qual ? untrack(() => i) : null;
    if (!t || !x) return;
    nada = false;
    const m = x.dados.mini;
    if (m) {
      const b = Uint8Array.from(atob(m.b), (l) => l.charCodeAt(0));
      [t.width, t.height] = [m.w, m.h];
      const s = new ImageData(m.w, m.h), p = new Uint32Array(s.data.buffer);
      for (let k = 0; k < b.length; k++) p[k] = 0xff000000 | (b[k]! * 0x010101);
      t.getContext('2d')!.putImageData(s, 0, 0);
      return;
    }
    const o = new IntersectionObserver(([e]) => {
      if (!e!.isIntersecting) return;
      o.disconnect();
      untrack(() => void daRede(t, x));
    });
    o.observe(t);
    return () => o.disconnect();
  });
  async function daRede(t: HTMLCanvasElement, x: NonNullable<typeof i>): Promise<void> {
    const meu = (q = new Quadros({ ...x, numero: null, tamanho: 0, nome: null }));
    try {
      const f = await meu.quadro(0), k = Math.min(1, 224 / Math.max(f.w, f.h * estica(x.dados)));
      [t.width, t.height] = [Math.max(1, Math.round(f.w * k)), Math.max(1, Math.round(f.h * k * estica(x.dados)))];
      const p = pincel(t, true), j = f.tipo === 'cor' ? { c: 127.5, l: 255 } : janelaDe(x.dados, null);
      const m = mapa(RETO, f.w, f.h, estica(x.dados), { w: t.width, h: t.height }).map((n) => (n * (t.clientWidth || 1)) / t.width);
      p.poe(f, x.dados);
      p.desenha({ mapa: m as ReturnType<typeof mapa>, ...j, avesso: f.tipo !== 'cor' && escura(x.dados), liso: true });
    } catch {
      // Quem saiu da tela no meio não falhou.
      if (q === meu) nada = true;
    }
    meu.larga();
  }
  onDestroy(() => {
    q?.larga();
    q = undefined;
  });
</script>

<span class="mini">
  {#if abre && !nada}{#key i?.id}<canvas bind:this={c} aria-hidden="true"></canvas>{/key}
  {:else}<span class="nome">{i?.formato === 'pdf' || i?.dados.pdf ? 'PDF' : tipoDe(modalidade)}</span>{/if}
</span>

<style>
  .mini {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #0c0c0d;
  }
  canvas {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .nome {
    padding: 6px;
    color: #cfcfcb;
    font-size: 12.5px;
    font-weight: 550;
    text-align: center;
  }
</style>
