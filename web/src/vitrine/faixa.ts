import './faixa.css';
import { ateQuando, jaViu, lembra, no, type Aviso } from './oferta';

/** A tira encaixa por cima da barra, como a segunda parte dela, e a página embaixo não se mexe. */
export function poeFaixa(a: Aviso, link: (cupom: string | undefined) => string): void {
  if (jaViu('faixa', a)) return;
  const raiz = document.documentElement;
  const vai = no('a', 'vai', a.botao);
  vai.href = link(a.cupom?.codigo);
  const fecha = no('button', 'fecha');
  fecha.type = 'button';
  fecha.setAttribute('aria-label', 'Fechar o aviso');
  const faixa = no('aside', 'faixa', no('p', '', no('b', '', a.titulo), a.texto && no('span', '', a.texto), a.ate && no('small', '', `Só ${ateQuando(a.ate)}`)), vai, fecha);
  faixa.setAttribute('aria-label', 'Promoção');
  document.querySelector('.barra')!.before(faixa);
  const mede = (): void => raiz.style.setProperty('--faixa', `${faixa.offsetHeight}px`);
  const olha = new ResizeObserver(mede);
  olha.observe(faixa);
  // Quem desce está lendo: a tira se recolhe, e volta quando a pessoa volta ao alto.
  const rola = (): void => { raiz.classList.toggle('com-faixa', scrollY < 120); faixa.inert = scrollY >= 120; };
  addEventListener('scroll', rola, { passive: true });
  mede();
  requestAnimationFrame(rola);
  fecha.addEventListener('click', () => {
    lembra('faixa', a);
    removeEventListener('scroll', rola);
    raiz.classList.remove('com-faixa');
    olha.disconnect();
    setTimeout(() => faixa.remove(), 320);
  });
}
