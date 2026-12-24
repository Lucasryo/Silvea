import './vitrine.css';
import type { Ponto } from '../corpo/dados';
import { MEIA, monta, type Palco, type Quadro } from './cena';
import { conversa, WHATSAPP } from './contato';
import { ARQUIVO, capitulo, CLINICAS, DENTES, falando, roda, suave, tempo, type Cena, type Clinica, type Lugar } from './roteiro';

const raiz = document.documentElement;
const quieto = matchMedia('(prefers-reduced-motion: reduce)');
const tela = document.querySelector<HTMLCanvasElement>('#palco')!;
const cenas = [...document.querySelectorAll<HTMLElement>('[data-cena]')].map((el) => ({ el, nome: el.dataset['cena']!, topo: 0, alto: 1 }));
const nomes = new Map([...document.querySelectorAll<HTMLAnchorElement>('#clinicas a')].map((a) => [a.hash.slice(1) as Clinica, a.textContent!]));

/** O texto nasce palavra por palavra. */
for (const el of document.querySelectorAll('main h1, main h2, main .fala > p:not(.acao)')) {
  let n = 0;
  const parte = (no: Node): void => {
    for (const f of [...no.childNodes]) {
      if (f.nodeType !== 3) {
        parte(f);
        continue;
      }
      const g = document.createDocumentFragment();
      for (const t of f.textContent!.split(/(\s+)/)) {
        if (!t.trim()) {
          g.append(t);
          continue;
        }
        const s = document.createElement('span');
        s.textContent = t;
        s.style.setProperty('--i', String(n++));
        g.append(s);
      }
      f.replaceWith(g);
    }
  };
  parte(el);
}

/** Quem escolheu a clínica já chega na conversa com ela dita. */
let escolhida: Clinica | null = null;
function contatos(): void {
  for (const a of document.querySelectorAll<HTMLAnchorElement>('[data-contato]')) {
    if (WHATSAPP) {
      a.href = conversa(WHATSAPP, escolhida ? nomes.get(escolhida)! : null);
      a.target = '_blank';
      a.rel = 'noreferrer';
    } else if (a.closest('#fim')) a.closest('.acao')!.textContent = 'O contato entra aqui em breve.';
  }
}
contatos();

const trilho = document.querySelector('.trilho')!;
for (const [c, nome] of nomes) {
  const a = document.createElement('a');
  a.href = `#${c}`;
  a.innerHTML = '<i></i>';
  const s = document.createElement('span');
  s.textContent = nome;
  a.append(s);
  trilho.append(a);
}

let palco: Palco | null = null;
try {
  palco = monta(tela);
} catch {
  palco = null;
}
raiz.classList.add(palco ? 'viva' : 'sem3d');
if (palco) void roda3d(palco);

async function roda3d(pl: Palco): Promise<void> {
  const P = await import('./pecas');
  pl.poe('gota', P.gota());

  const vindo = new Map<Clinica, Promise<void>>();
  /** Traz a peça de uma clínica uma vez só. Enquanto não chega, a gota segue inteira. */
  function traz(c: Clinica): Promise<void> {
    const ja = vindo.get(c);
    if (ja) return ja;
    const v = (async () => {
      if (c === 'nutricao') pl.poe('laranja', P.rodela(-0.999, 0));
      if (c === 'nutricao') for (let i = 0; i < 7; i++) pl.poe(`laranja${i}`, P.rodela(-1 + (i * 2) / 7, -1 + ((i + 1) * 2) / 7));
      else if (c === 'psicologia') pl.poe('fio', (fio = P.fio(null, 0, 0, 4)));
      else if (c === 'fonoaudiologia') pl.poe('agua', P.agua());
      const arq = ARQUIVO[c];
      if (!arq) return;
      const m = await P.busca(arq);
      if (c === 'medica') {
        for (const k of ['arterias', 'veias']) pl.poe(k, m.get(k)!);
        pl.poe('coracao', P.alisa(m.get('coracao')!));
      } else if (c === 'odontologia') {
        for (const n of DENTES) {
          const d = n === '46' ? P.alisa(m.get(n)!) : m.get(n)!;
          pl.poe(`d${n}`, d);
          pl.poe(`d${n}e`, P.espelha(d, false));
        }
      } else if (c === 'veterinaria') {
        for (const k of ['ossos', 'nariz', 'olhos', 'pele']) pl.poe(`cao-${k}`, P.inteiro(m.get(k)!));
        pl.poe('cao-coracao', P.alisa(m.get('coracao')!));
      } else if (c === 'fisioterapia') {
        pl.poe('femur', P.alisa(P.alisa(m.get('femur')!)));
        pl.poe('patela', P.alisa(P.alisa(m.get('patela')!)));
        pl.poe('perna', P.alisa(m.get('baixo')!));
      } else if (c === 'terapia-ocupacional') {
        pl.poe('botao', P.botao());
        pl.poe('mao', P.alisa(m.get('pele')!));
      } else if (c === 'estetica') pl.poe('busto', P.alisa(m.get('pele')!));
      else {
        pl.poe('pe-ossos', P.alisa(m.get('ossos')!));
        pl.poe('pe', P.alisa(m.get('pele')!));
      }
      chega.add(c);
    })();
    v.then(() => chega.add(c), () => vindo.delete(c));
    vindo.set(c, v);
    return v;
  }
  const chega = new Set<Clinica>();
  let fio: ReturnType<typeof P.fio> | null = null;

  let [larga, alta, asp] = [1, 1, 1];
  let nitido = Math.min(devicePixelRatio || 1, 2);
  // A mesma conta do estilo: ou o texto fica ao lado da peça, ou embaixo.
  const aoLado = matchMedia('(min-width: 700px) and (min-aspect-ratio: 21 / 20)');
  const deitada = (): boolean => aoLado.matches;
  function mede(): void {
    [larga, alta] = [tela.clientWidth, tela.clientHeight];
    asp = larga / alta;
    pl.mede(larga, alta, nitido);
    for (const c of cenas) {
      const r = c.el.getBoundingClientRect();
      [c.topo, c.alto] = [r.top + scrollY, r.height];
    }
  }

  /** Onde a gota mora no alto da página, onde a peça mora em cada capítulo e onde tudo se encontra na troca. */
  const meia = (): number => MEIA * asp;
  const ALTO = (): Ponto => (deitada() ? [Math.min(1.45, meia() * 0.52), 0.02, 0] : [0, MEIA * 0.50, 0]);
  const TROCA = (): Ponto => [0, deitada() ? 0 : MEIA * 0.29, 0];
  const casa = (lado: number): Ponto => (deitada() ? [lado * Math.min(1.12, meia() * 0.40), 0, 0] : [0, MEIA * (alta < 700 ? 0.38 : 0.29), 0]);
  const tam = (): number => (deitada() ? Math.min(1.06, meia() * 0.42) : Math.min(0.92, meia() * 0.80) * (alta < 700 ? 0.78 : 1));
  const gotinha = (): number => (deitada() ? 0.42 : 0.31);
  const entre = (a: Ponto, b: Ponto, k: number): Ponto => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, 0];

  let y = scrollY;
  let [mx, my, ax, ay] = [0, 0, 0, 0];
  let T = 3;
  let antes = performance.now();
  /** A clínica sob o dedo, na abertura: a gota vira a peça dela ali mesmo. */
  let quer: Clinica | null = null;
  let mostra: Clinica | null = null;
  let espia = 0;
  /** Pulo entre capítulos: tudo se recolhe na gota, a página muda por baixo e a gota se abre de novo. */
  let junta = 1;
  let pulo: number | null = null;
  let foca: HTMLElement | null = null;
  let mole = 0;
  let atual = '';

  function quadro(): Quadro {
    let i = cenas.length - 1;
    while (i > 0 && cenas[i]!.topo > y + 0.5) i--;
    const s = cenas[i]!;
    const t = quieto.matches ? 0.5 : Math.min(1, Math.max(0, (y - s.topo) / s.alto));
    const lado: 1 | -1 = 1;
    let gota: Quadro['gota'] = { p: TROCA(), e: gotinha(), mole, corta: 0, ve: 1 };
    let c: Cena = { desenhos: [], riscos: [], luz: 0 };
    let veu: Quadro['veu'] = [deitada() ? -1 : 0, 0];
    let fala = true;
    const l = (p: Ponto, e: number, ld: 1 | -1 = lado): Lugar => ({ p, e, lado: ld, T, mx, my, vao: meia() });
    if (s.nome === 'topo') {
      const k = quieto.matches ? 0 : suave(t, 0.12, 0.95);
      const p = entre(ALTO(), TROCA(), k);
      const e = (deitada() ? 1.06 : 0.56) * (1 - k) + gotinha() * k;
      const f = suave(espia) * (1 - suave(t, 0, 0.3)) * junta;
      gota = { p, e, mole, corta: 1 - suave(k, 0.1, 0.7), ve: 1 - suave(f, 0.05, 0.55) };
      if (mostra && f > 0.001) c = capitulo(mostra, l(p, deitada() ? 0.86 : 0.56), PARADA[mostra], f);
      fala = t < 0.34;
      veu[1] = 1 - suave(t, 0.2, 0.5);
    } else if (s.nome === 'roda') {
      const w = quieto.matches ? { f: 1, u: 0.5, fora: 1 } : tempo(t);
      const f = w.f * junta;
      const p = entre(TROCA(), [0, deitada() ? 0.42 : MEIA * 0.42, 0], suave(t, 0, 0.2) * (1 - suave(t, 0.84, 1)));
      gota = { p, e: gotinha(), mole, corta: suave(f), ve: 1 };
      c = roda(l(p, deitada() ? 1.15 : 0.74), w.u, f);
      if (!deitada()) veu[1] = w.fora;
      fala = quieto.matches || falando(t);
      if (!CLINICAS.every((x) => chega.has(x))) c.desenhos = c.desenhos.filter((d) => pl.tem(d.q));
    } else if (s.nome === 'fim') {
      const k = quieto.matches ? 1 : t;
      // Termina onde começou: a gota inteira, com o corte da marca, e a página em volta dela.
      const vai = suave(k, 0, 0.42);
      gota = { p: entre(TROCA(), ALTO(), vai), e: gotinha() + ((deitada() ? 1.06 : 0.56) - gotinha()) * vai, mole, corta: vai, ve: 1 };
      fala = k > 0.22;
      veu[1] = vai;
    } else {
      const q = s.nome as Clinica;
      const ld: 1 | -1 = CLINICAS.indexOf(q) % 2 ? -1 : 1;
      const w = quieto.matches ? { f: 1, u: PARADA[q], fora: 1 } : tempo(t);
      const f = chega.has(q) ? w.f * junta : 0;
      const p = entre(TROCA(), casa(ld), w.fora);
      gota = { p, e: gotinha(), mole, corta: 0, ve: 1 - suave(f, 0.05, 0.55) };
      if (f > 0.001) c = capitulo(q, l(p, tam(), ld), w.u, f);
      fala = quieto.matches || falando(t);
      veu = [deitada() ? -ld : 0, w.fora];
    }
    if (c.fio !== undefined && fio) {
      P.fio(fio, c.fio, T, meia() * 2.5, deitada() ? 0.034 : 0.026);
      pl.poe('fio', fio);
    }
    if (atual !== s.nome) {
      atual = s.nome;
      raiz.dataset['onde'] = atual;
      const n = CLINICAS.indexOf(atual as Clinica);
      trilho.querySelectorAll('a').forEach((a, j) => (j === n ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current')));
      if (n >= 0) {
        escolhida = CLINICAS[n]!;
        contatos();
        // A próxima já vem vindo.
        const prox = CLINICAS[n + 1];
        void traz(CLINICAS[n]!).then(() => prox && traz(prox));
      }
    }
    for (const x of cenas) x.el.classList.toggle('on', x === s && fala && (junta > 0.5 || s.nome === 'topo'));
    // Quem anda pelo teclado chega junto com o texto.
    if (foca && pulo === null && foca.closest('.on')) {
      foca.focus({ preventScroll: true });
      foca = null;
    }
    return { gota, ...c, veu, T, mx, my };
  }

  let lentos = 0;
  let parado = false;
  function passo(agora: number): void {
    requestAnimationFrame(passo);
    if (document.hidden || parado) return;
    const dt = Math.min(0.05, Math.max(0, (agora - antes) / 1000));
    // Aparelho que não acompanha ganha uma imagem menos fina, nunca um movimento travado.
    lentos = agora - antes > 26 ? lentos + 1 : Math.max(0, lentos - 0.5);
    if (lentos > 24 && nitido > 0.7) {
      nitido = Math.max(0.7, nitido * 0.8);
      lentos = 0;
      pl.mede(larga, alta, nitido);
    }
    antes = agora;
    T += dt;
    const puxa = 1 - Math.exp(-dt / 0.12);
    const v = scrollY - y;
    y += Math.abs(v) < 0.3 ? v : v * puxa;
    mole += (Math.min(1, Math.abs(v) / alta) * 0.8 - mole) * (1 - Math.exp(-dt / 0.2));
    mx += (ax - mx) * (1 - Math.exp(-dt / 0.35));
    my += (ay - my) * (1 - Math.exp(-dt / 0.35));
    if (pulo !== null) {
      junta = Math.max(0, junta - dt / 0.30);
      if (!junta) {
        scrollTo({ top: pulo, behavior: 'instant' });
        y = pulo;
        pulo = null;
      }
    } else junta = Math.min(1, junta + dt / 0.75);
    const pode = quer && chega.has(quer) ? quer : null;
    if (mostra !== pode && espia > 0) espia = Math.max(0, espia - dt / 0.28);
    else {
      mostra = pode;
      if (mostra) espia = Math.min(1, espia + dt / 0.8);
    }
    pl.pinta(quadro());
  }

  for (const a of document.querySelectorAll<HTMLAnchorElement>('#clinicas a')) {
    const c = a.hash.slice(1) as Clinica;
    const olha = (): void => {
      quer = c;
      void traz(c);
    };
    a.addEventListener('pointerenter', (e) => e.pointerType === 'mouse' && olha());
    a.addEventListener('focus', () => a.matches(':focus-visible') && olha());
  }
  document.querySelector('#clinicas')!.addEventListener('pointerleave', () => (quer = null));
  addEventListener('pointermove', (e) => {
    if (e.pointerType !== 'mouse' || quieto.matches) return;
    ax = (e.clientX / larga) * 2 - 1;
    ay = (e.clientY / alta) * 2 - 1;
  }, { passive: true });

  document.addEventListener('click', (e) => {
    const a = (e.target as Element).closest<HTMLAnchorElement>('a[href^="#"]');
    const s = a && cenas.find((x) => `#${x.el.id}` === a.hash);
    if (!s || quieto.matches || e.metaKey || e.ctrlKey) return;
    e.preventDefault();
    // Cai já dentro da cena, com a peça nascendo na frente da pessoa.
    pulo = s.nome === 'topo' ? 0 : s.nome === 'fim' ? document.documentElement.scrollHeight : s.topo + s.alto * 0.24;
    if (s.nome === 'fim') pulo -= innerHeight;
    quer = null;
    void traz(s.nome as Clinica);
    history.replaceState(null, '', s.nome === 'topo' ? location.pathname : a.hash);
    foca = s.el.querySelector<HTMLElement>('h1, h2');
    foca?.setAttribute('tabindex', '-1');
  });

  mede();
  new ResizeObserver(() => {
    mede();
    if (quieto.matches) pl.pinta(quadro());
  }).observe(tela);
  quieto.addEventListener('change', () => location.reload());
  if (location.hash) y = scrollY;
  if (quieto.matches) {
    const pinta = (): void => {
      y = scrollY + innerHeight * 0.5;
      pl.pinta(quadro());
    };
    addEventListener('scroll', () => requestAnimationFrame(pinta), { passive: true });
    void Promise.all(CLINICAS.map((c) => traz(c).then(pinta)));
    pinta();
  } else {
    // Só em desenvolvimento: para no instante pedido, para fotografar a cena.
    if (import.meta.env.DEV) Object.assign(window, { quadroEm: (telas: number, tempo: number) => {
      const antes = y;
      y = telas * alta;
      scrollTo({ top: y, behavior: 'instant' });
      T = tempo;
      mole += (Math.min(1, (Math.abs(y - antes) * 3.6) / alta) * 0.8 - mole) * 0.15;
      pl.pinta(quadro());
    }, instante: async (em: string, t: number, tempo = 3, sobre?: Clinica) => {
      parado = true;
      const s = cenas.find((x) => x.nome === em)!;
      nitido = devicePixelRatio;
      mede();
      await Promise.all(CLINICAS.map(traz));
      scrollTo({ top: s.topo + s.alto * t, behavior: 'instant' });
      y = s.topo + s.alto * t;
      [T, mole, mostra, espia] = [tempo, 0, sobre ?? null, sobre ? 1 : 0];
      const q = quadro();
      pl.pinta(q);
      return { junta, f: q.desenhos.map((d) => d.f) };
    } });
    requestAnimationFrame(passo);
    // Uma de cada vez, sem brigar com a abertura.
    for (const c of CLINICAS) {
      await new Promise<unknown>((r) => ('requestIdleCallback' in window ? requestIdleCallback(r, { timeout: 1500 }) : setTimeout(r, 300)));
      await traz(c).catch(() => undefined);
    }
  }
}
/** O melhor momento de cada cena, para quem só espia ou prefere sem movimento. */
const PARADA: Record<Clinica, number> = { medica: 0.12, odontologia: 0.12, veterinaria: 0.48, nutricao: 0.6, psicologia: 0.05, fisioterapia: 0.42, fonoaudiologia: 0.7, 'terapia-ocupacional': 0.7, estetica: 0.62, podologia: 0.46 };
