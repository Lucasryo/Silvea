import { conversa, WHATSAPP } from './contato';
import { enderecoDe } from './endereco';
import { cupomDe, jaViu, pedeOferta, poePrecos } from './oferta';

const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches;
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];
/** O endereço do site sem o `www`: é dele que saem o da abertura e o de cada clínica. */
const BASE = location.host.replace(/^www\./, '');

/** Leva a profissão da página, o plano do cartão e o cupom da promoção: quem já escolheu aqui não escolhe de novo lá. */
const abertura = (d: DOMStringMap): string => {
  const leva = (['area', 'plano', 'cupom'] as const).flatMap((k) => (d[k] ? [`${k}=${encodeURIComponent(d[k])}`] : [])).join('&');
  return `${location.protocol}//abrir.${BASE}/abrir/${leva && `?${leva}`}`;
};
function ligaAbrir(a: HTMLAnchorElement): void {
  a.href = abertura(a.dataset);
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
const entrar = document.querySelector<HTMLElement>('#pop-entrar')!;
document.querySelector<HTMLFormElement>('[data-entrar]')!.addEventListener('submit', (ev) => {
  ev.preventDefault();
  const campo = document.querySelector<HTMLInputElement>('#slug')!;
  const slug = enderecoDe(campo.value, BASE);
  if (slug) return location.assign(`${location.protocol}//${slug}.${BASE}/`);
  const diz = document.querySelector('#diz-slug')!;
  diz.textContent = campo.value.includes('@') ? 'Aqui vai o endereço da clínica, não o seu e-mail. Está no link que ela mandou.' : 'Escreva o endereço da clínica. Está no link que ela mandou para você entrar.';
  diz.classList.add('ruim');
  campo.setAttribute('aria-invalid', 'true');
  campo.focus();
});
// No celular, uma janela sai para a outra entrar.
document.querySelector('.menu-celular [popovertarget="pop-entrar"]')!.addEventListener('click', (ev) => {
  ev.preventDefault();
  document.querySelector<HTMLElement>('#menu-celular')!.hidePopover();
  entrar.showPopover();
});
// Quem errou o endereço volta para cá, já no lugar de escrever de novo.
// "Ver todos os guias" chega já com a profissão aberta.
const abreArea = (): void => {
  const area = document.querySelector<HTMLDetailsElement>(`.por-area details[id="${CSS.escape(location.hash.slice(1))}"]`);
  if (!area) return;
  area.open = true;
  area.scrollIntoView();
};
abreArea();
addEventListener('hashchange', abreArea);

if (location.hash === '#entrar') {
  entrar.showPopover();
  history.replaceState(null, '', location.pathname);
}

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
  todos('.barras').forEach((el) => aparece.observe(el));
}

// O Assistente trabalhando: a frase é escrita, sobe, a gota lê e a resposta chega. Tudo já está no HTML.
const LE = 8000;
for (const palco of todos<HTMLElement>('[data-palco]')) {
  const demo = palco.querySelector<HTMLElement>('[data-demo]');
  if (!demo) continue;
  const cenas = todos<HTMLElement>('[data-cena]', demo);
  const botoes = todos<HTMLButtonElement>('.trilho button', palco);
  const pausa = palco.querySelector<HTMLButtonElement>('[data-pausa]')!;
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
      digita.scrollLeft = digita.scrollWidth;
      await espera(26);
      if (minha !== vez) return;
    }
    await espera(280);
    if (minha !== vez) return;
    digita.textContent = '';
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

// A cena de arrastar só desce quando está para aparecer. Sem ela, fica na tela a resposta pronta.
for (const m of todos<HTMLElement>('[data-muda]')) {
  const chega = new IntersectionObserver(([v]) => {
    if (!v!.isIntersecting) return;
    chega.disconnect();
    void import('./arrasta').then(({ ligaMuda }) => ligaMuda(m, quieto), () => undefined);
  }, { rootMargin: '600px' });
  chega.observe(m);
}

// Quem pede: uma lista por cargo. O fundo branco escorrega de um para o outro.
for (const caixa of todos<HTMLElement>('[data-abas]')) {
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

// A caixa de escrever um pedido traz o leitor de verdade, que pesa: só desce para quem chega perto dela, ou toca na do alto.
const prova = document.querySelector<HTMLElement>('[data-experimenta]');
if (prova) {
  let veio: Promise<unknown> | undefined;
  const traz = (): Promise<unknown> => (veio ??= import('./experimenta').then(({ ligaExperimenta }) => ligaExperimenta(prova, quieto), () => undefined));
  const chega = new IntersectionObserver(([v]) => { if (v!.isIntersecting) { chega.disconnect(); void traz(); } }, { rootMargin: '600px' });
  chega.observe(prova);
  document.querySelector('.caixa[href^="#"]')?.addEventListener('click', () => void traz().then(() => {
    document.querySelector('.papo')?.scrollIntoView({ behavior: quieto ? 'auto' : 'smooth' });
    document.querySelector<HTMLElement>('#pedido')?.focus({ preventScroll: true });
  }));
}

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

// O dia do canhoto é sempre o próximo de verdade: quem abre o site em junho não vê dezembro.
for (const d of todos<HTMLElement>('[data-dia]')) {
  const hoje = new Date();
  const falta = (Number(d.dataset['dia']) - hoje.getDay() + 7) % 7 || 7;
  const dia = new Date(hoje.getFullYear(), hoje.getMonth(), hoje.getDate() + falta);
  d.querySelector('b')!.textContent = String(dia.getDate());
  d.querySelector('small:last-child')!.textContent = dia.toLocaleDateString('pt-BR', { month: 'long' });
}

// O passador de profissões só existe nas páginas de dentro: a inicial não baixa o que o move.
if (document.querySelector('[data-passa]')) void import('./passa').then(({ ligaPassa }) => ligaPassa(quieto), () => undefined);

// Tocar em qualquer parte do campo do endereço, até no fim dele, já deixa escrever.
document.querySelector<HTMLElement>('.endereco')?.addEventListener('click', () => document.querySelector<HTMLInputElement>('#slug')!.focus());

// Os preços e as promoções chegam do painel. Enquanto não chegam, ou se não chegarem, a página se lê inteira sem eles.
const comCupom = (cupom: string | undefined): string => abertura({ ...(document.querySelector<HTMLElement>('main [data-area]')?.dataset ?? {}), plano: undefined, cupom });
void pedeOferta().then((o) => {
  if (!o) return;
  poePrecos(o);
  const cupom = cupomDe(o);
  // O cupom só tem preço para os planos em que cabe: o botão de um plano de fora vai sem ele.
  if (cupom) {
    for (const a of todos<HTMLAnchorElement>('[data-abrir]')) {
      if (a.dataset['plano'] && cupom.precos[a.dataset['plano']] === undefined) continue;
      a.dataset['cupom'] = cupom.codigo;
      ligaAbrir(a);
    }
  }
  const { faixa } = o;
  if (faixa && !jaViu('faixa', faixa)) void import('./faixa').then(({ poeFaixa }) => poeFaixa(faixa, comCupom), () => undefined);
  const { entrada } = o;
  if (entrada && 'entrada' in document.body.dataset && !jaViu('entrada', entrada)) void import('./entrada').then(({ esperaEntrada }) => esperaEntrada(entrada, o.planos, comCupom), () => undefined);
});

// A conta do horário vazio, com os números de quem lê.
for (const conta of todos<HTMLElement>('[data-conta]')) {
  const [vezes, valor] = todos<HTMLInputElement>('input', conta) as [HTMLInputElement, HTMLInputElement];
  const soma = (): void => {
    const n = Math.round((Math.max(0, Number(vezes.value)) * Math.max(0, Number(valor.value)) * 52) / 12);
    conta.querySelector('output')!.textContent = `são R$ ${n.toLocaleString('pt-BR')} por mês`;
    for (const x of [vezes, valor]) x.style.width = `${Math.max(1, x.value.length) + 0.1}ch`;
  };
  conta.addEventListener('input', soma);
  soma();
}

// No celular, o botão de assinar acompanha a leitura, e sai quando já há outro igual na tela ou a pessoa está escrevendo um pedido.
const fixa = document.querySelector<HTMLElement>('.fixa');
if (fixa) {
  const vistos = new Set<Element>();
  const olha = new IntersectionObserver((l) => {
    for (const v of l) if (v.isIntersecting) vistos.add(v.target); else vistos.delete(v.target);
    const some = vistos.size > 0;
    fixa.classList.toggle('la', !some);
    fixa.inert = some;
  });
  todos('main .bt[data-abrir], .garantia, .pedidos, footer').forEach((x) => olha.observe(x));
}
