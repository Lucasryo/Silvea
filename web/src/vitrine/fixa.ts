/** O botão de assinar do celular sai quando já há outro igual na tela ou a pessoa está escrevendo um pedido. */
export function ligaFixa(fixa: HTMLElement): void {
  const vistos = new Set<Element>();
  const olha = new IntersectionObserver((l) => {
    for (const v of l) if (v.isIntersecting) vistos.add(v.target); else vistos.delete(v.target);
    const some = vistos.size > 0;
    fixa.classList.toggle('la', !some);
    fixa.inert = some;
  });
  document.querySelectorAll('main .bt:is([data-abrir], .so-fechada), .garantia, .pedidos, footer').forEach((x) => olha.observe(x));
}
