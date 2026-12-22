import '../app.css';
import './vitrine.css';
import { gotaNoToque } from '../pecas/toque';
import { mount, type Component } from 'svelte';
import Agenda from './Agenda.svelte';
import Aviso from './Aviso.svelte';
import { CONTATO } from './contato';
import { dia } from './dia.svelte';
import Linha from './Linha.svelte';
import { DIA, lugarDe, minutoEm, type No } from './regra';
import { hora } from '../nucleo/tempo';

document.documentElement.classList.add('viva');
if (CONTATO) for (const a of document.querySelectorAll<HTMLAnchorElement>('[data-contato]')) a.href = CONTATO;

const casa = (q: string): HTMLElement => document.querySelector(`[data-peca="${q}"]`)!;
const cenas = [...document.querySelectorAll<HTMLElement>('[data-min]')];

/** Onde a pessoa está lendo: um pouco acima do meio da janela. No alto da página, o próprio alto. */
const olho = (): number => Math.min(scrollY, innerHeight * 0.42);
const nos = (): No[] => {
  // Dentro da cena o relógio anda um quarto de hora; o salto até a próxima acontece no vão entre as duas.
  const n = cenas.flatMap((c, i) => {
    const r = c.getBoundingClientRect();
    const [min, topo] = [minuto(c), r.top + scrollY];
    const teto = cenas[i + 1] ? minuto(cenas[i + 1]!) : DIA.ate;
    return [{ min, topo }, { min: Math.min(teto, min + 15), topo: topo + r.height * 0.78 }];
  });
  return [...n, { min: DIA.ate, topo: document.documentElement.scrollHeight - innerHeight * 0.58 }];
};
/** As cenas da Nair acontecem na hora em que o visitante a deixou. */
const minuto = (c: HTMLElement): number => (c.dataset.nair === undefined ? Number(c.dataset.min) : Math.max(Number(c.dataset.apos || 0), dia.nair.de + Number(c.dataset.nair || 0)));

let pede = 0;
function relogio(): void {
  pede ||= requestAnimationFrame(() => {
    pede = 0;
    dia.minuto = Math.min(DIA.ate, minutoEm(nos(), scrollY + olho()));
  });
}
addEventListener('scroll', relogio, { passive: true });
addEventListener('resize', relogio);
/** Puxar o âmbar rola a página até aquela hora. */
function vai(min: number): void {
  const y = lugarDe(nos(), min);
  scrollTo({ top: y - Math.min(y, innerHeight * 0.42), behavior: 'instant' });
}
function pula(d: 1 | -1): void {
  const m = cenas.map(minuto);
  const alvo = d > 0 ? m.findIndex((x) => x > dia.minuto + 1) : m.findLastIndex((x) => x < dia.minuto - 6);
  cenas[alvo < 0 ? (d > 0 ? m.length - 1 : 0) : alvo]!.scrollIntoView({ behavior: dia.calmo() ? 'instant' : 'smooth' });
}
mount(Linha, { target: casa('linha'), props: { onleva: vai, onpula: pula } });
mount(Agenda, { target: casa('agenda'), props: { onmudou: () => {
  for (const c of cenas) if (c.dataset.nair !== undefined) c.querySelector('.hora')!.textContent = hora(minuto(c));
  relogio();
} } });
// Uma ação âmbar por tela: o botão do alto só aparece quando nenhum outro convite está à vista.
const convites = new Set<Element>();
const topo = document.querySelector('.alto [data-contato]')!;
const vigia = new IntersectionObserver((v) => {
  for (const e of v) convites[e.isIntersecting ? 'add' : 'delete'](e.target);
  topo.classList.toggle('some', convites.size > 0);
}, { rootMargin: '-100px 0px 0px' });
for (const a of document.querySelectorAll('main [data-contato]')) vigia.observe(a);

mount(Aviso, { target: casa('aviso') });
relogio();

/** O resto vem quando está para aparecer. O corpo em 3D é o último e só chega para quem chega nele. */
const PECAS: Record<string, () => Promise<{ default: Component }>> = {
  consulta: () => import('./Consulta.svelte'),
  corpo: () => import('./Onde.svelte'),
  balcao: () => import('./Balcao.svelte'),
  pergunte: () => import('./Pergunte.svelte'),
  extrato: () => import('./Extrato.svelte'),
  fim: () => import('./Fim.svelte'),
};
const perto = new IntersectionObserver((v) => {
  for (const e of v) {
    if (!e.isIntersecting) continue;
    perto.unobserve(e.target);
    const q = (e.target as HTMLElement).dataset.peca!;
    PECAS[q]!().then((m) => {
      mount(m.default, { target: e.target });
      relogio();
    }, () => perto.observe(e.target));
  }
}, { rootMargin: '700px 0px' });
for (const q of Object.keys(PECAS)) perto.observe(casa(q));
gotaNoToque();
