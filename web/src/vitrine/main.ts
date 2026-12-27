import { conversa, WHATSAPP } from './contato';

const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches;
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];
/** O endereço do site sem o `www`: é dele que saem o da abertura e o de cada clínica. */
const BASE = location.host.replace(/^www\./, '');

const abertura = (area?: string): string => `${location.protocol}//abrir.${BASE}/abrir/${area ? `?area=${area}` : ''}`;
function ligaAbrir(a: HTMLAnchorElement): void {
  a.href = abertura(a.dataset['area']);
}
todos<HTMLAnchorElement>('[data-abrir]').forEach(ligaAbrir);

// Sem o número, o botão de conversar nem aparece: botão que não leva a nada é pior que nenhum.
if (WHATSAPP) {
  for (const a of todos<HTMLAnchorElement>('[data-contato]')) {
    a.href = conversa(WHATSAPP, a.dataset['clinica'] ?? null);
    a.target = '_blank';
    a.rel = 'noreferrer';
    a.hidden = false;
  }
} else todos<HTMLElement>('footer [data-contato]').forEach((a) => a.parentElement!.remove());

const base = document.querySelector('[data-base]');
if (base) base.textContent = `.${BASE}`;
document.querySelector<HTMLFormElement>('[data-entrar]')?.addEventListener('submit', (ev) => {
  ev.preventDefault();
  const slug = new FormData(ev.target as HTMLFormElement).get('slug');
  location.assign(`${location.protocol}//${String(slug).toLowerCase()}.${BASE}/`);
});

/** O que entra na tela se mostra uma vez, em cascata. */
const aparece = new IntersectionObserver(
  (vistos) => {
    for (const v of vistos) {
      if (!v.isIntersecting) continue;
      v.target.classList.add('viva');
      aparece.unobserve(v.target);
    }
  },
  { rootMargin: '0px 0px -8% 0px' },
);
if (!quieto) {
  document.documentElement.classList.add('anima');
  todos<HTMLElement>('[data-revela]').forEach((el) => {
    el.style.setProperty('--i', String([...el.parentElement!.children].indexOf(el) % 5));
    aparece.observe(el);
  });
}

// O Assistente trabalhando: a frase é escrita, sobe, a gota lê e a resposta chega. Tudo já está no HTML.
const LE = 8000;
for (const palco of todos<HTMLElement>('[data-palco]')) {
  const demo = palco.querySelector<HTMLElement>('[data-demo]');
  if (!demo) continue;
  const cenas = todos<HTMLElement>('[data-cena]', demo);
  const botoes = todos<HTMLButtonElement>('.trilho button', palco);
  const pausa = palco.querySelector<HTMLButtonElement>('[data-pausa]')!;
  const caixa = demo.querySelector<HTMLElement>('.caixa')!;
  const digita = demo.querySelector<HTMLElement>('[data-digita]')!;
  let atual = 0;
  let parado = quieto;
  let visivel = true;
  let vez = 0;
  let relogio: ReturnType<typeof setTimeout> | undefined;
  const espera = (ms: number): Promise<void> => new Promise((ok) => setTimeout(ok, ms));

  const anda = (dura = LE): void => {
    clearTimeout(relogio);
    const vai = !parado && visivel && !document.hidden;
    palco.classList.toggle('andando', vai);
    palco.style.setProperty('--dura', `${dura}ms`);
    if (vai) relogio = setTimeout(() => void mostra(atual + 1), dura);
  };
  async function mostra(n: number): Promise<void> {
    clearTimeout(relogio);
    const minha = (vez += 1);
    atual = (n + cenas.length) % cenas.length;
    const c = cenas[atual]!;
    const b = botoes[atual]!;
    botoes.forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    // Só o trilho anda: rolar a página tiraria a pessoa de onde ela está lendo.
    const trilho = b.parentElement!;
    trilho.scrollTo({ left: b.offsetLeft - (trilho.clientWidth - b.offsetWidth) / 2, behavior: quieto ? 'auto' : 'smooth' });
    cenas.forEach((x) => x.toggleAttribute('data-ligada', x === c));
    if (quieto) return;
    const texto = c.querySelector('.fala-dela')!.textContent!;
    // A barra do botão corre pelo tempo todo da cena: escrever, ler e responder.
    anda(texto.length * 26 + 1200 + LE);
    demo!.dataset['passo'] = 'escreve';
    for (let i = 1; i <= texto.length; i += 1) {
      digita.textContent = texto.slice(0, i);
      caixa.toggleAttribute('data-longa', digita.scrollWidth >= digita.clientWidth - 4);
      await espera(26);
      if (minha !== vez) return;
    }
    await espera(280);
    if (minha !== vez) return;
    digita.textContent = '';
    caixa.removeAttribute('data-longa');
    demo!.dataset['passo'] = 'pensa';
    await espera(950);
    if (minha === vez) demo!.dataset['passo'] = 'responde';
  }
  const para = (v: boolean): void => {
    parado = v;
    pausa.setAttribute('aria-pressed', String(v));
    pausa.textContent = v ? 'Continuar' : 'Pausar';
    anda();
  };
  // Quem escolheu passou a mandar: a volta automática para, e o botão dela sai do caminho.
  botoes.forEach((b, i) => b.addEventListener('click', () => { para(true); pausa.hidden = true; void mostra(i); }));
  pausa.addEventListener('click', () => para(!parado));
  document.addEventListener('visibilitychange', () => anda());
  new IntersectionObserver(([v]) => { if (visivel !== v!.isIntersecting) { visivel = v!.isIntersecting; anda(); } }, { threshold: 0.2 }).observe(demo);
  if (quieto) pausa.hidden = true;
  else void mostra(0);
}

// Quem pede: uma lista por cargo.
for (const caixa of todos<HTMLElement>('[data-abas]')) {
  const botoes = todos<HTMLButtonElement>('.abas button', caixa);
  const listas = todos<HTMLElement>('dl', caixa);
  botoes.forEach((b, i) => b.addEventListener('click', () => {
    botoes.forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    listas.forEach((l, k) => { l.toggleAttribute('data-ligada', k === i); l.toggleAttribute('data-trocou', k === i); });
  }));
}

// O dia do canhoto é sempre o próximo de verdade: quem abre o site em junho não vê dezembro.
for (const d of todos<HTMLElement>('[data-dia]')) {
  const hoje = new Date();
  const falta = (Number(d.dataset['dia']) - hoje.getDay() + 7) % 7 || 7;
  const dia = new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() + falta);
  d.querySelector('b')!.textContent = String(dia.getDate());
  d.querySelector('small:last-child')!.textContent = dia.toLocaleDateString('pt-BR', { month: 'long' });
}
