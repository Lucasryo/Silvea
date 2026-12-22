/**
 * A gota no toque: onde o dedo encosta num botão nasce uma gota da cor da Silvea, que se abre e some.
 * Um só ouvinte para o sistema inteiro. Quem pediu menos movimento não vê nada.
 */
export function gotaNoToque(): void {
  const calmo = matchMedia('(prefers-reduced-motion: reduce)');
  addEventListener(
    'pointerdown',
    (e) => {
      const b = (e.target as Element | null)?.closest?.<HTMLElement>('.bt, .pilula');
      if (!b || e.button || calmo.matches || (b as HTMLButtonElement).disabled) return;
      const r = b.getBoundingClientRect();
      const x = e.clientX - r.x;
      const y = e.clientY - r.y;
      const caixa = document.createElement('span');
      caixa.className = 'gota-toque';
      caixa.ariaHidden = 'true';
      const gota = document.createElement('span');
      const t = 2 * Math.hypot(Math.max(x, r.width - x), Math.max(y, r.height - y));
      gota.style.cssText = `width:${t}px;height:${t}px;left:${x - t / 2}px;top:${y - t / 2}px`;
      caixa.append(gota);
      b.append(caixa);
      gota.animate(
        [
          { transform: 'scale(0.04)', opacity: 0.95 },
          { transform: 'scale(1)', opacity: 0 },
        ],
        { duration: 520, easing: 'cubic-bezier(0.22, 1, 0.36, 1)', fill: 'forwards' },
      ).finished.finally(() => caixa.remove());
    },
    { passive: true },
  );
}
