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

// O topo: a palavra, a paisagem, os avisos e os caminhos trocam juntos com a profissão.
const palco = document.querySelector<HTMLElement>('.palco');
if (palco) {
  const URLS = import.meta.glob<string>('./fotos/*-{1000,2000}.avif', { eager: true, query: '?url', import: 'default' });
  const botoes = todos<HTMLButtonElement>('.trilho button', palco);
  const fotos = palco.querySelector<HTMLElement>('[data-fotos]')!;
  const pausa = palco.querySelector<HTMLButtonElement>('[data-pausa]')!;
  const prontas = new Map([[botoes[0]!.dataset['area']!, fotos.querySelector('img')!]]);
  let atual = 0;
  let parado = quieto;
  let visivel = true;
  let relogio: ReturnType<typeof setTimeout> | undefined;

  const imagem = (area: string): HTMLImageElement => {
    let img = prontas.get(area);
    if (img) return img;
    img = new Image();
    img.alt = '';
    img.sizes = '(max-width: 620px) 220vw, 100vw';
    img.srcset = `${URLS[`./fotos/${area}-1000.avif`]} 1000w, ${URLS[`./fotos/${area}-2000.avif`]} 2000w`;
    fotos.append(img);
    prontas.set(area, img);
    return img;
  };

  const mostra = async (n: number): Promise<void> => {
    atual = (n + botoes.length) % botoes.length;
    const b = botoes[atual]!;
    const { area, fala, caminho, abre, avisos } = b.dataset as Record<string, string>;
    botoes.forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    // Só o trilho anda: rolar a página tiraria a pessoa de onde ela está lendo.
    const trilho = b.parentElement!;
    trilho.scrollTo({ left: b.offsetLeft - (trilho.clientWidth - b.offsetWidth) / 2, behavior: quieto ? 'auto' : 'smooth' });
    const img = imagem(area!);
    await img.decode().catch(() => {});
    if (botoes[atual] !== b) return;
    prontas.forEach((x) => x.classList.toggle('ligada', x === img));
    palco.querySelector('[data-palavra]')!.textContent = `${fala}.`;
    palco.querySelector('[data-abre]')!.textContent = abre!;
    palco.querySelector<HTMLAnchorElement>('[data-conhecer]')!.href = `/vitrine/${caminho}/`;
    const a = palco.querySelector<HTMLAnchorElement>('.acoes [data-abrir]')!;
    a.dataset['area'] = area!;
    ligaAbrir(a);
    palco.querySelector('.avisos')!.replaceChildren(
      ...(JSON.parse(avisos!) as [string, string][]).map(([t, d]) => {
        const li = document.createElement('li');
        const forte = document.createElement('b');
        const fraco = document.createElement('span');
        forte.textContent = t;
        fraco.textContent = d;
        li.append(forte, fraco);
        return li;
      }),
    );
  };

  const anda = (): void => {
    clearTimeout(relogio);
    const vai = !parado && visivel && !document.hidden;
    palco.classList.toggle('andando', vai);
    if (vai) relogio = setTimeout(() => void mostra(atual + 1).then(anda), 6000);
  };
  const para = (v: boolean): void => {
    parado = v;
    pausa.setAttribute('aria-pressed', String(v));
    pausa.textContent = v ? 'Continuar' : 'Pausar';
    anda();
  };
  // Quem escolheu passou a mandar: a volta automática para, e o botão dela sai do caminho.
  botoes.forEach((b, i) => b.addEventListener('click', () => { para(true); pausa.hidden = true; void mostra(i); }));
  pausa.addEventListener('click', () => para(!parado));
  document.addEventListener('visibilitychange', anda);
  new IntersectionObserver(([v]) => { visivel = v!.isIntersecting; anda(); }, { threshold: 0.4 }).observe(palco);
  para(quieto);
}

// A frase do meio acende palavra por palavra conforme a página desce.
const frase = document.querySelector<HTMLElement>('[data-acende]');
if (frase && !quieto) {
  const palavras = frase.textContent!.trim().split(/\s+/).map((p) => {
    const s = document.createElement('span');
    s.textContent = `${p} `;
    return s;
  });
  frase.replaceChildren(...palavras);
  let pedido = 0;
  const acende = (): void => {
    pedido = 0;
    const r = frase.getBoundingClientRect();
    const quanto = (innerHeight * 0.85 - r.top) / (r.height + innerHeight * 0.3);
    palavras.forEach((s, i) => s.classList.toggle('acesa', i / palavras.length < quanto));
  };
  addEventListener('scroll', () => (pedido ||= requestAnimationFrame(acende)), { passive: true });
  acende();
}

// Um dia na clínica: a janela acompanha o momento que está no meio da tela.
const momentos = todos<HTMLLIElement>('.dia li');
if (momentos.length) {
  const janela = todos<HTMLImageElement>('.janela img');
  const relogio = document.querySelector<HTMLOutputElement>('[data-relogio]')!;
  const liga = (n: number): void => {
    momentos.forEach((m, i) => m.classList.toggle('agora', i === n));
    janela.forEach((j, i) => j.classList.toggle('ligada', i === n));
    relogio.textContent = momentos[n]!.dataset['hora']!;
  };
  const meio = new IntersectionObserver((vistos) => {
    for (const v of vistos) if (v.isIntersecting) liga(momentos.indexOf(v.target as HTMLLIElement));
  }, { rootMargin: '-48% 0px -48% 0px' });
  momentos.forEach((m) => meio.observe(m));
  liga(0);
}
