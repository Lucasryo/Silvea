const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];

/** O passador de profissões: as setas andam um punhado de cartões, o mouse puxa, e a linha mostra onde se está. */
export function ligaPassa(quieto: boolean): void {
  for (const passa of todos<HTMLElement>('[data-passa]')) {
    const fila = passa.querySelector<HTMLElement>('.fila')!;
    const linha = passa.querySelector<HTMLElement>('.andou')!;
    const setas = todos<HTMLButtonElement>('.setas button', passa);
    const cartoes = todos<HTMLElement>('li', fila);
    const passo = (): number => cartoes[1]!.offsetLeft - cartoes[0]!.offsetLeft;
    const teto = (): number => fila.scrollWidth - fila.clientWidth;
    const vai = (para: number): void => fila.scrollTo({ left: para, behavior: quieto ? 'auto' : 'smooth' });
    const mede = (): void => {
      const parte = Math.min(1, fila.clientWidth / fila.scrollWidth);
      const foi = teto() > 0 ? Math.min(1, Math.max(0, fila.scrollLeft / teto())) : 0;
      linha.style.setProperty('--parte', `${parte * 100}%`);
      linha.style.setProperty('--foi', `${foi * (100 / parte - 100)}%`);
      setas[0]!.disabled = foi < 0.01;
      setas[1]!.disabled = foi > 0.99;
    };
    setas[0]!.parentElement!.hidden = false;
    for (const s of setas) {
      s.addEventListener('click', () => {
        const n = Math.max(1, Math.floor((fila.clientWidth - cartoes[0]!.offsetLeft) / passo()) - 1);
        vai((Math.round(fila.scrollLeft / passo()) + n * Number(s.dataset['lado'])) * passo());
      });
    }
    fila.addEventListener('scroll', () => requestAnimationFrame(mede), { passive: true });
    new ResizeObserver(mede).observe(fila);

    // Dedo já rola sozinho. Com o mouse, puxar é o que a mão espera, e soltar não pode abrir o cartão.
    let de = 0;
    let ini = 0;
    let puxou = false;
    const puxa = (ev: PointerEvent): void => {
      const d = ev.clientX - de;
      if (!puxou && Math.abs(d) < 6) return;
      puxou = true;
      fila.classList.add('puxando');
      fila.scrollLeft = ini - d;
    };
    const solta = (ev: PointerEvent): void => {
      removeEventListener('pointermove', puxa);
      removeEventListener('pointerup', solta);
      removeEventListener('pointercancel', solta);
      if (!puxou) return;
      const lado = Math.sign(de - ev.clientX);
      const n = fila.scrollLeft / passo();
      vai((Math.abs(ev.clientX - de) < passo() / 3 ? Math.round(n + lado * 0.3) : Math.round(n)) * passo());
      // O ímã só volta quando a fila para: antes disso ele cortaria o caminho.
      setTimeout(() => fila.classList.remove('puxando'), quieto ? 0 : 480);
    };
    fila.addEventListener('pointerdown', (ev) => {
      if (ev.pointerType !== 'mouse' || ev.button) return;
      de = ev.clientX;
      ini = fila.scrollLeft;
      puxou = false;
      addEventListener('pointermove', puxa);
      addEventListener('pointerup', solta);
      addEventListener('pointercancel', solta);
    });
    fila.addEventListener('click', (ev) => { if (puxou) ev.preventDefault(); }, true);
    fila.addEventListener('dragstart', (ev) => ev.preventDefault());
  }
}
