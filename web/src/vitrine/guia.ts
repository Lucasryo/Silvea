const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];

/** Só as páginas de guia chamam isto. Sem o código, o índice é uma lista de links e as profissões abrem com um toque. */
export function ligaGuia(): void {
  // "Ver todos os guias" chega já com a profissão aberta.
  const abreArea = (): void => {
    const area = document.querySelector<HTMLDetailsElement>(`.por-area details[id="${CSS.escape(location.hash.slice(1))}"]`);
    if (!area) return;
    area.open = true;
    area.scrollIntoView();
  };
  abreArea();
  addEventListener('hashchange', abreArea);

  // Nesta página: a gota desce com a leitura e para na parte que está na tela.
  for (const indice of todos<HTMLElement>('.meio-guia nav ol')) {
    const links = todos<HTMLAnchorElement>('a', indice);
    const partes = links.map((a) => document.getElementById(a.hash.slice(1))!);
    const marca = (): void => {
      const n = Math.max(0, partes.findLastIndex((h) => h.getBoundingClientRect().top < innerHeight * 0.35));
      links.forEach((a, i) => a.setAttribute('aria-current', i === n ? 'location' : 'false'));
      indice.style.setProperty('--y', `${links[n]!.offsetTop + links[n]!.offsetHeight / 2 - 4.5}px`);
      indice.classList.add('le');
    };
    addEventListener('scroll', () => requestAnimationFrame(marca), { passive: true });
    new ResizeObserver(marca).observe(indice);
  }
}
