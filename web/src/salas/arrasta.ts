import { tick } from 'svelte';
import { prefersReducedMotion } from 'svelte/motion';
/**
 * Muda a ordem puxando pelo `[data-punho]` da linha `[data-id]`: mouse, dedo ou setas do teclado.
 * As outras linhas abrem lugar enquanto a mão anda, e Esc solta onde estava.
 */
export const arrasta = (onmove: (id: string, para: number) => unknown) => (no: HTMLElement): (() => void) => {
  const linhas = (): HTMLElement[] => [...no.querySelectorAll<HTMLElement>('[data-id]')].filter((l) => l.querySelector('[data-punho]'));
  let vez: { l: HTMLElement; v: HTMLElement[]; de: number; para: number; y: number; h: number; meios: number[]; moveu: boolean } | null = null;
  const limpa = (): void => {
    if (!vez) return;
    for (const l of vez.v) l.style.transform = l.style.transition = '';
    vez.l.classList.remove('leva');
    vez = null;
  };
  function pega(e: PointerEvent): void {
    const p = (e.target as Element).closest<HTMLElement>('[data-punho]');
    if (!p || e.button) return;
    const l = p.closest<HTMLElement>('[data-id]')!;
    const v = linhas();
    const de = v.indexOf(l);
    const caixas = v.map((x) => x.getBoundingClientRect());
    vez = { l, v, de, para: de, y: e.clientY, h: caixas[de]!.height, meios: caixas.map((c) => c.top + c.height / 2), moveu: false };
    p.setPointerCapture(e.pointerId);
  }
  function anda(e: PointerEvent): void {
    if (!vez) return;
    const d = e.clientY - vez.y;
    if (!vez.moveu && Math.abs(d) < 5) return;
    vez.moveu = true;
    vez.l.classList.add('leva');
    const { de, meios, h, v, l } = vez;
    const meu = meios[de]! + d;
    const para = (vez.para = meios.filter((m, i) => i !== de && m < meu).length);
    l.style.transform = `translateY(${d}px)`;
    v.forEach((x, i) => {
      if (x === l) return;
      x.style.transition = prefersReducedMotion.current ? '' : 'transform 200ms cubic-bezier(.22,1,.36,1)';
      x.style.transform = i > de && i <= para ? `translateY(${-h}px)` : i < de && i >= para ? `translateY(${h}px)` : '';
    });
  }
  function solta(): void {
    if (!vez) return;
    const { l, de, para, moveu } = vez;
    limpa();
    if (moveu && de !== para) onmove(l.dataset.id!, para);
  }
  function tecla(e: KeyboardEvent): void {
    if (e.key === 'Escape' && vez?.moveu) {
      e.stopPropagation();
      return limpa();
    }
    const p = (e.target as Element).closest<HTMLElement>('[data-punho]');
    const d = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (!p || !d) return;
    e.preventDefault();
    const l = p.closest<HTMLElement>('[data-id]')!;
    const v = linhas();
    const para = v.indexOf(l) + d;
    if (para < 0 || para >= v.length) return;
    onmove(l.dataset.id!, para);
    // A linha muda de lugar na página e o navegador larga o foco: ele volta para o mesmo punho.
    void tick().then(() => no.querySelector<HTMLElement>(`[data-id="${l.dataset.id}"] [data-punho]`)?.focus());
  }
  const o = { pointerdown: pega, pointermove: anda, pointerup: solta, pointercancel: limpa, keydown: tecla };
  for (const [k, f] of Object.entries(o)) no.addEventListener(k, f as EventListener);
  return () => {
    for (const [k, f] of Object.entries(o)) no.removeEventListener(k, f as EventListener);
  };
};
