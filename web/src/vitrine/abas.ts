import './abas.css';
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];

/** Quem pede: uma lista por cargo. O fundo branco escorrega de um para o outro. */
export function ligaAbas(caixa: HTMLElement): void {
  const botoes = todos<HTMLButtonElement>('.abas button', caixa);
  const abas = botoes[0]!.parentElement!;
  const marca = (b: HTMLElement): void => {
    abas.style.setProperty('--x', `${b.offsetLeft}px`);
    abas.style.setProperty('--y', `${b.offsetTop}px`);
    abas.style.setProperty('--l', `${b.offsetWidth}px`);
    abas.classList.add('corre');
  };
  new ResizeObserver(() => marca(botoes.find((x) => x.getAttribute('aria-pressed') === 'true')!)).observe(abas);
  botoes.forEach((b, i) => b.addEventListener('click', () => {
    botoes.forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    marca(b);
    todos<HTMLElement>('[data-lista]', caixa).forEach((l, k) => { l.toggleAttribute('data-ligada', k === i); l.toggleAttribute('data-trocou', k === i); });
  }));
}
