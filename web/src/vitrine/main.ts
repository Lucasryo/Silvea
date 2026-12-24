import './vitrine.css';
import type { Ponto } from '../corpo/dados';
import { MEIA, monta, type Foto, type Palco, type Quadro } from './cena';
import { conversa, WHATSAPP } from './contato';
import { Fita } from './quadros';
import { batida, CLINICAS, falando, inercia, janela, PARADA, resta, roda, suave, tempo, type Clinica } from './roteiro';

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
const PARADAS = import.meta.glob<string>('./quadros/*.webp', { query: '?url', import: 'default', eager: true });
const FITAS = import.meta.glob<string>('./quadros/*.bin', { query: '?url', import: 'default', eager: true });
if (palco) void roda3d(palco);
// Sem placa de vídeo a peça ainda aparece, parada, ao lado do texto dela.
else for (const c of CLINICAS) document.getElementById(c)!.style.setProperty('--peca', `url("${PARADAS[`./quadros/${c}.webp`]}")`);

async function roda3d(pl: Palco): Promise<void> {
  const { gota: molda } = await import('./gota');
  pl.gota(molda());

  // Tela larga recebe os quadros grandes; o celular, os que cabem nele.
  const tamanho = Math.min(innerWidth, 1.3 * innerHeight) * Math.min(devicePixelRatio || 1, 2) > 900 ? 'g' : 'p';
  const abre = (b: Blob): Promise<ImageBitmap> => createImageBitmap(b, { colorSpaceConversion: 'none', premultiplyAlpha: 'premultiply' });
  /** Sem movimento a página só se pinta quando algo muda: rolagem ou imagem que chega. */
  let repinta = (): void => undefined;
  const sobe = (k: string, b: ImageBitmap): void => {
    pl.sobe(k, b);
    repinta();
  };
  const fitas = new Map(CLINICAS.map((c) => [c, new Fita<ImageBitmap>(`${c}:`, FITAS[`./quadros/${c}-${tamanho}.bin`]!, { abre, sobe, desce: pl.desce })]));
  /** Baixa a peça de uma clínica uma vez só. Enquanto não chega, a gota segue inteira. */
  const traz = (c: Clinica): Promise<void> => fitas.get(c)!.baixa().then(() => repinta(), () => undefined);
  const paradas = new Map<Clinica, Promise<void>>();
  /** A imagem recortada, para quem espia na abertura e para a roda do fim. */
  function trazParada(c: Clinica): Promise<void> {
    const v = paradas.get(c) ?? fetch(PARADAS[`./quadros/${c}.webp`]!).then((r) => (r.ok ? r.blob() : Promise.reject(new Error('parada')))).then(abre).then((b) => sobe(`p:${c}`, b)).catch(() => void paradas.delete(c));
    paradas.set(c, v);
    return v;
  }
  /** Quanto a peça já pôde aparecer: se o quadro chega no meio da cena, ela se abre, não pula. */
  const pronta = new Map<Clinica, number>();
  /** O mesmo na roda do fim: a peça que a rede traz depois surge aos poucos no lugar dela. */
  const surgiu = new Map<Clinica, number>();
  const surge = (c: Clinica): number => {
    const v = pl.tem(`p:${c}`) ? Math.min(1, (surgiu.get(c) ?? 0) + (quieto.matches ? 1 : passou / 0.6)) : 0;
    surgiu.set(c, v);
    return suave(v);
  };
  /** Há quanto tempo a gota segura a cena, à espera do que a rede ainda traz. */
  const espera = new Map<Clinica, number>();
  let agora = 0;
  /** Onde a fita estava há pouco e para que lado vai. */
  let onde: { c: Clinica | null; x: number; v: number } = { c: null, x: 0, v: 0 };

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
  /** Meio lado do quadro filmado. */
  const tam = (): number => (deitada() ? Math.min(MEIA * 1.02, meia() * 0.64) : Math.min(1.15, meia() * 1.14) * (alta < 700 ? 0.82 : 1));
  /** Arcada aberta, laranja cortada e mão são as peças mais largas: um pouco menores, para não encostarem no texto. */
  const cabe = (q: Clinica): number => (!deitada() ? 1 : q === 'odontologia' ? 0.82 : q === 'nutricao' ? 0.76 : q === 'terapia-ocupacional' ? 0.92 : 1);
  const gotinha = (): number => (deitada() ? 0.42 : 0.31);
  const entre = (a: Ponto, b: Ponto, k: number): Ponto => [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, 0];

  let y = scrollY;
  let mira = y;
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
  let passou = 0;

  function quadro(): Quadro {
    let i = cenas.length - 1;
    while (i > 0 && cenas[i]!.topo > y + 0.5) i--;
    const s = cenas[i]!;
    const t = quieto.matches ? 0.5 : Math.min(1, Math.max(0, (y - s.topo) / s.alto));
    let gota: Quadro['gota'] = { p: TROCA(), e: gotinha(), mole, corta: 0, ve: 1, luz: 1 };
    let fotos: Foto[] = [];
    let veu: Quadro['veu'] = [deitada() ? -1 : 0, 0];
    let fala = true;
    if (s.nome === 'topo') {
      const k = quieto.matches ? 0 : suave(t, 0.12, 0.95);
      const p = entre(ALTO(), TROCA(), k);
      const e = (deitada() ? 1.06 : 0.56) * (1 - k) + gotinha() * k;
      const f = suave(espia) * (1 - suave(t, 0, 0.3)) * junta;
      const lado = e * 1.42;
      const j = janela(f, e / lado);
      gota = { p, e, mole, corta: 1 - suave(k, 0.1, 0.7), ...resta(f) };
      if (mostra && f > 0.001) fotos = [{ a: `p:${mostra}`, b: `p:${mostra}`, mix: 0, p, e: lado, ...j, solta: true, pulso: mostra === 'medica' ? batida(T) : 0 }];
      fala = t < 0.34;
      veu[1] = 1 - suave(t, 0.2, 0.5);
    } else if (s.nome === 'roda') {
      const w = quieto.matches ? { f: 1, u: 0.5, fora: 1 } : tempo(t);
      const f = w.f * junta;
      const p = entre(TROCA(), [0, deitada() ? 0.42 : MEIA * 0.42, 0], suave(t, 0, 0.2) * (1 - suave(t, 0.84, 1)));
      gota = { p, e: gotinha(), mole, corta: suave(f), ve: 1, luz: 1 };
      fotos = roda(p, deitada() ? 1.15 : 0.74, meia(), T, w.u).map((x): Foto => ({ a: `p:${x.c}`, b: `p:${x.c}`, mix: 0, p: x.p, e: x.e * suave(f, 0.1, 1), raio: 9, redonda: 1, ve: suave(f, 0.05, 0.4) * surge(x.c), solta: true }));
      if (!deitada()) veu[1] = w.fora;
      fala = quieto.matches || falando(t);
    } else if (s.nome === 'fim') {
      const k = quieto.matches ? 1 : t;
      // Termina onde começou: a gota inteira, com o corte da marca, e a página em volta dela.
      const vai = suave(k, 0, 0.42);
      gota = { p: entre(TROCA(), ALTO(), vai), e: gotinha() + ((deitada() ? 1.06 : 0.56) - gotinha()) * vai, mole, corta: vai, ve: 1, luz: 1 };
      fala = k > 0.22;
      veu[1] = vai;
    } else {
      const q = s.nome as Clinica;
      const ld: 1 | -1 = CLINICAS.indexOf(q) % 2 ? -1 : 1;
      const w = quieto.matches ? { f: 1, u: PARADA[q], fora: 1 } : tempo(t);
      const fita = fitas.get(q)!;
      // O mouse também gira a peça: um nada para cada lado, em volta de onde a rolagem parou.
      const cru = fita.acha(w.u + (quieto.matches ? 0 : mx * 0.022));
      const x = quieto.matches ? Math.round(cru) : cru;
      agora = x;
      // Só o sentido importa: diz para que lado abrir os próximos.
      if (onde.c !== q || Math.abs(x - onde.x) > 0.2) onde = { c: q, x, v: onde.c === q ? x - onde.x : 1 };
      fita.quer(x, onde.v);
      const par = fita.par(x);
      // Em rede lenta a gota segura mais um instante e se abre já com a cena andando, em vez de se abrir numa imagem parada.
      const ja = pronta.get(q) ?? 0;
      const segura = ja ? 0 : (espera.get(q) ?? 0) + passou;
      espera.set(q, segura);
      const abre = par && (ja > 0 || quieto.matches || fita.veio(x) || segura > 2.5);
      const abriu = abre ? Math.min(1, ja + (quieto.matches ? 1 : passou / 0.6)) : 0;
      pronta.set(q, abriu);
      const f = w.f * junta * suave(abriu);
      const p = entre(TROCA(), casa(ld), w.fora);
      const e = tam() * cabe(q);
      const j = janela(f, gotinha() / e);
      gota = { p, e: gotinha(), mole, corta: 0, ...resta(f) };
      if (par && f > 0.001) fotos = [{ ...par, p, e, ...j, pulso: q === 'medica' ? batida(T) : 0 }];
      fala = quieto.matches || falando(t);
      veu = [deitada() ? -ld : 0, w.fora];
    }
    if (atual !== s.nome) {
      atual = s.nome;
      raiz.dataset['onde'] = atual;
      const n = CLINICAS.indexOf(atual as Clinica);
      trilho.querySelectorAll('a').forEach((a, j) => (j === n ? a.setAttribute('aria-current', 'true') : a.removeAttribute('aria-current')));
      if (n >= 0) {
        escolhida = CLINICAS[n]!;
        contatos();
        // As duas próximas já vêm vindo, uma de cada vez.
        void (async () => {
          // Primeiro a do lado para onde a pessoa vai: quem entra pelo menu também sobe.
          await traz(CLINICAS[n]!);
          const vai = mira < y ? -1 : 1;
          for (const k of [n + vai, n - vai, n + 2 * vai]) if (CLINICAS[k]) await traz(CLINICAS[k]);
        })();
      }
      CLINICAS.forEach((c, j) => {
        if (Math.abs(j - n) < 2) return;
        fitas.get(c)!.solta();
        pronta.delete(c);
        espera.delete(c);
      });
    }
    // Perto do fim de um capítulo, o começo do próximo já se abre; perto do começo, o fim do anterior.
    const segue = CLINICAS[CLINICAS.indexOf(s.nome as Clinica) + 1];
    if (segue && (s.nome === 'topo' || t > 0.6)) fitas.get(segue)!.quer(0);
    const volta = CLINICAS[CLINICAS.indexOf(s.nome as Clinica) - 1];
    if (volta && t < 0.3 && mira < y) fitas.get(volta)!.quer(fitas.get(volta)!.acha(1));
    for (const x of cenas) x.el.classList.toggle('on', x === s && fala && (junta > 0.5 || s.nome === 'topo'));
    // Quem anda pelo teclado chega junto com o texto.
    if (foca && pulo === null && foca.closest('.on')) {
      foca.focus({ preventScroll: true });
      foca = null;
    }
    return { gota, fotos, veu, T, mx, my };
  }

  let lentos = 0;
  /** Quanto dura um quadro, em média, e quanto durava antes de baixar a nitidez. */
  let dura = 16;
  let durava = 0;
  let deTrinta = false;
  let parado = false;
  function passo(agora: number): void {
    requestAnimationFrame(passo);
    if (document.hidden || parado) return;
    const dt = Math.min(0.05, Math.max(0, (agora - antes) / 1000));
    // Aparelho que não acompanha ganha uma imagem menos fina, nunca um movimento travado.
    lentos = agora - antes > 26 ? lentos + 1 : Math.max(0, lentos - 0.5);
    dura += (Math.min(100, agora - antes) - dura) * 0.08;
    if (lentos > 24 && nitido > 1 && !deTrinta) {
      lentos = 0;
      // Baixou e não ficou mais rápido? A tela é que anda a 30 quadros: devolve a nitidez e não mexe mais.
      if (durava && dura > durava * 0.88) {
        nitido = Math.min(2, nitido / 0.8);
        deTrinta = true;
      } else {
        durava = dura;
        nitido = Math.max(1, nitido * 0.8);
      }
      pl.mede(larga, alta, nitido);
    }
    antes = agora;
    passou = dt;
    T += dt;
    // Dois passos de inércia: a roda do mouse anda aos degraus, e a cena desliza de um ao outro. Quanto mais perto, mais macia.
    const puxa = 1 - Math.exp(-dt / inercia(Math.abs(scrollY - y) / alta));
    mira += (scrollY - mira) * puxa;
    const v = mira - y;
    y += Math.abs(v) < 0.05 && Math.abs(scrollY - mira) < 0.05 ? scrollY - y : v * puxa;
    mole += (Math.min(1, Math.abs(v) / alta) * 0.8 - mole) * (1 - Math.exp(-dt / 0.2));
    mx += (ax - mx) * (1 - Math.exp(-dt / 0.35));
    my += (ay - my) * (1 - Math.exp(-dt / 0.35));
    if (pulo !== null) {
      junta = Math.max(0, junta - dt / 0.30);
      if (!junta) {
        scrollTo({ top: pulo, behavior: 'instant' });
        y = mira = pulo;
        pulo = null;
      }
    } else junta = Math.min(1, junta + dt / 0.75);
    const pode = quer && pl.tem(`p:${quer}`) ? quer : null;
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
      void trazParada(c);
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
    if (fitas.has(s.nome as Clinica)) void traz(s.nome as Clinica);
    history.replaceState(null, '', s.nome === 'topo' ? location.pathname : a.hash);
    foca = s.el.querySelector<HTMLElement>('h1, h2');
    foca?.setAttribute('tabindex', '-1');
  });

  mede();
  new ResizeObserver(() => {
    mede();
    repinta();
  }).observe(tela);
  quieto.addEventListener('change', () => location.reload());
  if (location.hash) y = mira = scrollY;
  if (quieto.matches) {
    let marcado = false;
    repinta = (): void => {
      if (marcado) return;
      marcado = true;
      requestAnimationFrame(() => {
        marcado = false;
        y = scrollY + innerHeight * 0.5;
        pl.pinta(quadro());
      });
    };
    addEventListener('scroll', repinta, { passive: true });
    void Promise.all(CLINICAS.map(trazParada));
    repinta();
  } else {
    // Só em desenvolvimento: para no instante pedido, para fotografar a cena.
    if (import.meta.env.DEV) {
      /** Espera a fita abrir o que a cena pede. */
      const firme = async (): Promise<Quadro> => {
        for (let i = 0; i < 400; i++) {
          passou = 1;
          const q = quadro();
          const c = CLINICAS.find((x) => x === atual);
          if (!c || fitas.get(c)!.cheia(agora)) {
            pl.pinta(q);
            return q;
          }
          await new Promise((r) => setTimeout(r, 15));
        }
        throw new Error('sem quadro');
      };
      Object.assign(window, { quadroEm: async (telas: number, tempo: number) => {
        const antes = y;
        y = telas * alta;
        scrollTo({ top: y, behavior: 'instant' });
        T = tempo;
        mole += (Math.min(1, (Math.abs(y - antes) * 3.6) / alta) * 0.8 - mole) * 0.15;
        await firme();
      }, instante: async (em: string, t: number, tempo = 3, sobre?: Clinica) => {
        parado = true;
        const s = cenas.find((x) => x.nome === em)!;
        nitido = devicePixelRatio;
        mede();
        await Promise.all(CLINICAS.map(trazParada));
        scrollTo({ top: s.topo + s.alto * t, behavior: 'instant' });
        y = s.topo + s.alto * t;
        [T, mole, mostra, espia] = [tempo, 0, sobre ?? null, sobre ? 1 : 0];
        const q = await firme();
        return { junta, fotos: q.fotos.map((x) => x.a) };
      } });
    }
    requestAnimationFrame(passo);
    // Uma de cada vez, sem brigar com a abertura: a primeira peça e as imagens da roda.
    const folga = (): Promise<unknown> => new Promise((r) => ('requestIdleCallback' in window ? requestIdleCallback(r, { timeout: 1500 }) : setTimeout(r, 300)));
    await folga();
    await traz('medica');
    for (const c of CLINICAS) {
      await folga();
      await trazParada(c);
    }
  }
}
