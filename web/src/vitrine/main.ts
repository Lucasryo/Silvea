import { conversa, WHATSAPP } from './contato';
import { enderecoDe } from './endereco';

const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches;
const todos = <T extends Element>(s: string, de: ParentNode = document): T[] => [...de.querySelectorAll<T>(s)];
/** O endereço do site sem o `www`: é dele que saem o da abertura e o de cada clínica. */
const BASE = location.host.replace(/^www\./, '');

/** Leva a profissão da página e o plano do cartão: quem já escolheu aqui não escolhe de novo lá. */
const abertura = (d: DOMStringMap): string => {
  const leva = (['area', 'plano'] as const).flatMap((k) => (d[k] ? [`${k}=${d[k]}`] : [])).join('&');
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
  const listas = todos<HTMLElement>('dl', caixa);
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
    listas.forEach((l, k) => { l.toggleAttribute('data-ligada', k === i); l.toggleAttribute('data-trocou', k === i); });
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

// O passador de profissões: as setas andam um punhado de cartões, o mouse puxa, e a linha mostra onde se está.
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

// Tocar em qualquer parte do campo do endereço, até no fim dele, já deixa escrever.
document.querySelector<HTMLElement>('.endereco')?.addEventListener('click', () => document.querySelector<HTMLInputElement>('#slug')!.focus());
