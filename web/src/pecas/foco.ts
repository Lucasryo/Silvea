/**
 * O botão tocado some quando a tela responde: a ideia que foi experimentada, a dúvida respondida, a linha resolvida.
 * O navegador deixa o foco no vazio, e quem anda pelo teclado ou ouve a tela volta para o começo. Aqui o foco passa para
 * o que ficou no mesmo lugar. Nunca para um botão: um Enter preso não pode resolver a linha seguinte.
 */
interface Degrau { pai: Element; vez: number }

export function caminho(e: Element, ate: Element): Degrau[] {
  const l: Degrau[] = [];
  for (let p = e.parentElement; p; e = p, p = p.parentElement) {
    l.push({ pai: p, vez: [...p.children].indexOf(e) });
    if (p === ate) return l;
  }
  return [];
}
/** O que ocupa hoje o lugar de quem saiu: o vizinho na mesma posição, ou a caixa que o guardava. */
export function noLugar(l: Degrau[], ate: Element): HTMLElement | null {
  const d = l.find((x) => x.pai === ate || ate.contains(x.pai));
  if (!d) return null;
  if (d.pai === ate) return ate as HTMLElement;
  return (d.pai.children[Math.min(d.vez, d.pai.children.length - 1)] ?? d.pai) as HTMLElement;
}

export function seguraFoco(tela: HTMLElement): () => void {
  let quem: Element | null = null, casa: HTMLElement = tela, l: Degrau[] = [], tecla = false, presa = false, t = 0;
  const poe = (): void => {
    if (!quem || quem.isConnected || document.activeElement !== document.body) return;
    // Só na camada da frente: uma janela que fechou já devolve o foco a quem a abriu.
    const janela = [...document.querySelectorAll('dialog[open]')].at(-1);
    if (!casa.isConnected || (janela ? !janela.contains(casa) : casa !== tela)) return;
    const alvo = noLugar(l, casa);
    quem = null;
    if (!alvo) return;
    if (!alvo.hasAttribute('tabindex')) {
      alvo.setAttribute('tabindex', '-1');
      alvo.addEventListener('blur', () => alvo.removeAttribute('tabindex'), { once: true });
    }
    alvo.focus({ preventScroll: true });
    alvo.scrollIntoView({ block: 'nearest' });
  };
  const entra = (e: FocusEvent): void => {
    const x = e.target as Element;
    casa = x.closest<HTMLElement>('dialog[open] .carta-pop') ?? tela;
    quem = x !== casa && casa.contains(x) ? x : null;
    l = quem ? caminho(quem, casa) : [];
  };
  const teclou = (): void => void (tecla = presa = true), soltou = (): void => void (presa = false), tocou = (): void => void (tecla = false);
  // Quem usa o mouse não percebe, e a página não pode andar sozinha. A própria tela tem a primeira palavra: isto espera.
  const olho = new MutationObserver((v) => {
    if (!tecla || !quem) return;
    if (quem.isConnected) {
      // O botão apaga enquanto grava, e apagado solta o foco. Acendeu de novo: o foco volta para ele.
      if (!v.some((m) => m.target === quem && m.type === 'attributes')) return;
      const x = quem as HTMLButtonElement;
      // Tecla ainda presa não conta: devolver o foco ali faria a mesma coisa duas vezes.
      if (!x.disabled) setTimeout(() => !presa && document.activeElement === document.body && x.isConnected && x.focus({ preventScroll: true }), 30);
      return;
    }
    clearTimeout(t);
    t = window.setTimeout(poe, 60);
  });
  olho.observe(document.body, { childList: true, subtree: true, attributeFilter: ['disabled'] });
  document.addEventListener('focusin', entra);
  document.addEventListener('keydown', teclou, true);
  document.addEventListener('keyup', soltou, true);
  document.addEventListener('pointerdown', tocou, true);
  return () => {
    olho.disconnect();
    clearTimeout(t);
    document.removeEventListener('focusin', entra);
    document.removeEventListener('keydown', teclou, true);
    document.removeEventListener('keyup', soltou, true);
    document.removeEventListener('pointerdown', tocou, true);
  };
}
