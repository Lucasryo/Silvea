/** O palco: câmera, dedo, teclado e a passagem de um corpo para o outro. Desenha só enquanto algo se mexe. */
import { giraX, giraY, move, mul, persp, poe, type M4 } from '../../../corpo/matriz';
import { ajusta, parado } from '../../../corpo/placa';
import { afina, MEDIDAS, type Malha, type Medida, type P3 } from './malha';
import { PintorGl, PintorSimples, type NaCena, type Passagem, type Pintor } from './pintor';
import { fixos, meioCaminho, PASSOS, type Quadro } from './quadro';

export type Vista = 'um' | 'cima' | 'lado';
export interface Etiqueta { k: Medida; x: number; y: number; lado: -1 | 1 }
export interface Ouvinte { anel: (k: Medida) => void; quadro: () => void }

const FOV = 0.36;
/** Para onde o corpo vira para mostrar cada fita. Braço e panturrilha são os do lado direito da pessoa. */
const VIRA: Record<Medida, number> = { cintura: 0.6, quadril: 1.15, braco: 0.75, panturrilha: 0.95 };
const suave = (t: number): number => 1 - (1 - Math.max(0, Math.min(1, t))) ** 4;

export class Cena {
  readonly tela = document.createElement('canvas');
  readonly simples: boolean;
  #pinta: Pintor;
  #ouve: Ouvinte;
  #p: [Passagem | null, Passagem | null] = [null, null];
  #anda: [number, number] = [0, 0];
  #vista: Vista = 'um';
  /** Quanto os dois corpos já se afastaram um do outro. */
  #abre = 0;
  #medido = Object.fromEntries(MEDIDAS.map((k) => [k, false])) as Record<Medida, boolean>;
  #luz = Object.fromEntries(MEDIDAS.map((k) => [k, 0])) as Record<Medida, number>;
  #foco: Medida | null = null;
  #g = 0.35;
  #gA = 0.35;
  #inc = 0.03;
  #incA = 0.03;
  #vel = 0;
  #preso = false;
  #dist = 0;
  #x = 0;
  #y = 0.85;
  #raf = 0;
  #ult = 0;
  #ate = 0;
  #fim = false;
  #M: M4 | null = null;
  #P: M4 | null = null;
  #olho: ResizeObserver;
  #ve: IntersectionObserver;
  #aparece = true;
  #pe = matchMedia('(pointer: coarse)').matches ? 62 : 52;

  constructor(m: Malha, ouve: Ouvinte, simples = false) {
    this.#ouve = ouve;
    const fixo = fixos(m, (P) => afina(m, P));
    let p: Pintor | null = null;
    if (!simples) {
      try {
        p = new PintorGl(this.tela, m, fixo);
      } catch {
        // Tela que já tentou WebGL não aceita desenho simples: começa outra.
        (this as { tela: HTMLCanvasElement }).tela = document.createElement('canvas');
      }
    }
    this.simples = !p;
    this.#pinta = p ?? new PintorSimples(this.tela, m, fixo);
    const c = this.tela;
    c.style.cssText = 'display:block;width:100%;height:100%;touch-action:pan-y;outline-offset:-2px;border-radius:14px;cursor:grab';
    c.tabIndex = 0;
    c.setAttribute('role', 'img');
    this.#olho = new ResizeObserver(() => this.acorda(300));
    this.#ve = new IntersectionObserver((e) => {
      this.#aparece = e.at(-1)?.isIntersecting ?? true;
      if (this.#aparece) this.acorda(400);
    });
    this.tela.addEventListener('acorda', () => this.acorda(60));
    this.#gestos();
  }
  poeEm(casa: HTMLElement): void {
    casa.prepend(this.tela);
    this.#olho.observe(casa);
    this.#ve.observe(casa);
    this.acorda();
  }
  solta(): void {
    this.#fim = true;
    cancelAnimationFrame(this.#raf);
    this.#olho.disconnect();
    this.#ve.disconnect();
    this.tela.remove();
    this.#pinta.solta();
  }
  acorda(ms = 1400): void {
    if (this.#fim) return;
    this.#ate = Math.max(this.#ate, performance.now() + ms);
    if (!this.#raf) {
      this.#ult = performance.now();
      this.#raf = requestAnimationFrame(() => this.#quadro());
    }
  }

  /** O corpo anda até esta forma. Com `t`, fica no meio do caminho entre duas: é o dedo na linha do tempo. */
  mostra(quem: 0 | 1, b: Quadro, a: Quadro | null = null, t = 1): void {
    const ja = this.#p[quem];
    if (a) {
      this.#anda[quem] = 0;
      this.#p[quem] = { a, b, t };
    } else if (!ja || parado()) {
      this.#anda[quem] = 0;
      this.#p[quem] = { a: b, b, t: 1 };
    } else if (ja.b !== b || ja.t < 1) {
      this.#p[quem] = { a: ja.b === b && !this.#anda[quem] ? ja.a : meioCaminho(ja.a, ja.b, ja.t), b, t: ja.b === b && !this.#anda[quem] ? ja.t : 0 };
      const p = this.#p[quem]!;
      if (p.t) this.#p[quem] = { a: meioCaminho(p.a, p.b, p.t), b, t: 0 };
      this.#anda[quem] = performance.now();
    }
    this.#pinta.poe(quem, this.#p[quem]!);
    this.acorda();
  }
  some(): void {
    this.#p[1] = null;
    this.acorda();
  }
  vista(v: Vista): void {
    this.#vista = v;
    this.acorda();
  }
  aneis(medido: Record<Medida, boolean>): void {
    this.#medido = medido;
    this.acorda(300);
  }
  foca(k: Medida | null): void {
    if (k === this.#foco) return;
    this.#foco = k;
    if (k) this.vira(VIRA[k]);
    this.acorda();
  }
  vira(g: number): void {
    let d = (g - this.#gA) % (Math.PI * 2);
    if (d > Math.PI) d -= Math.PI * 2;
    if (d < -Math.PI) d += Math.PI * 2;
    this.#gA += d;
    this.#vel = 0;
    this.acorda();
  }
  /** O ponto da fita mais à beira da tela, onde o fio da etiqueta encosta. */
  etiquetas(): Etiqueta[] {
    const p = this.#p[0];
    if (!p || !this.#M) return [];
    const w = this.tela.clientWidth;
    return MEDIDAS.map((k) => {
      let x = k === 'cintura' || k === 'quadril' ? -1 : 1e9;
      const lado = x < 0 ? 1 : -1;
      let y = 0;
      for (const q of this.#fio(p, k)) if ((q[0] - x) * lado > 0) [x, y] = q;
      return { k, x: Math.max(0, Math.min(w, x)), y, lado };
    });
  }
  /** Até onde o corpo vai para os lados, em pontos da tela: a etiqueta fica perto dele mesmo em tela grande. */
  get beira(): number {
    const p = this.#p[0];
    return p ? ((p.a.largura + (p.b.largura - p.a.largura) * p.t) / this.#dist / Math.tan(FOV / 2)) * 0.5 * this.tela.clientHeight : 0;
  }
  /** O meio de cada corpo quando estão lado a lado: primeiro o de comparar, depois o da vez. */
  centros(): [number, number] {
    const w = this.tela.clientWidth;
    const d = (this.#x / this.#dist / Math.tan(FOV / 2)) * 0.5 * this.tela.clientHeight;
    return [w / 2 - d, w / 2 + d];
  }
  #fio({ a, b, t }: Passagem, k: Medida): [number, number][] {
    const [u, v] = [a.fita[k].p, b.fita[k].p];
    const M = mul(this.#P!, this.#M!);
    const { clientWidth: w, clientHeight: h } = this.tela;
    return Array.from({ length: PASSOS }, (_, i) => {
      const q = [0, 1, 2].map((j) => u[i * 3 + j]! + (v[i * 3 + j]! - u[i * 3 + j]!) * t) as P3;
      const s = poe(M, ...q);
      return [((s[0] / s[3]) * 0.5 + 0.5) * w, (0.5 - (s[1] / s[3]) * 0.5) * h];
    });
  }
  #gestos(): void {
    const c = this.tela;
    let b: { x: number; y: number; g: number; i: number; m: number } | null = null;
    let andou = 0;
    const perto = (e: PointerEvent, folga: number): Medida | null => {
      const p = this.#p[0];
      if (!p || !this.#M) return null;
      const r = c.getBoundingClientRect();
      let k: Medida | null = null;
      let d = folga;
      for (const m of MEDIDAS) for (const [x, y] of this.#fio(p, m)) {
        const n = Math.hypot(x - e.clientX + r.left, y - e.clientY + r.top);
        if (n < d) [d, k] = [n, m];
      }
      return k;
    };
    c.addEventListener('pointerdown', (e) => {
      b = { x: e.clientX, y: e.clientY, g: this.#gA, i: this.#incA, m: 0 };
      c.setPointerCapture(e.pointerId);
      c.style.cursor = 'grabbing';
      this.#vel = 0;
      this.#preso = true;
    });
    c.addEventListener('pointermove', (e) => {
      if (!b) {
        if (e.pointerType === 'mouse') c.style.cursor = perto(e, 12) ? 'pointer' : 'grab';
        return;
      }
      const [dx, dy] = [e.clientX - b.x, e.clientY - b.y];
      b.m = Math.max(b.m, Math.hypot(dx, dy));
      if (b.m <= 5) return;
      const n = b.g + dx * 0.011;
      this.#vel = n - this.#gA;
      andou = e.timeStamp;
      this.#gA = this.#g = n;
      this.#incA = Math.max(-0.15, Math.min(0.5, b.i + dy * 0.004));
      this.acorda();
    });
    const solta = (e: PointerEvent): void => {
      const toque = b && b.m <= 5 && e.type === 'pointerup';
      b = null;
      this.#preso = false;
      c.style.cursor = 'grab';
      if (e.timeStamp - andou > 90 || parado()) this.#vel = 0;
      const k = toque ? perto(e, e.pointerType === 'mouse' ? 12 : 24) : null;
      if (k) this.#ouve.anel(k);
      this.acorda();
    };
    c.addEventListener('pointerup', solta);
    c.addEventListener('pointercancel', solta);
    c.addEventListener('keydown', (e) => {
      const k = { ArrowLeft: -0.35, ArrowRight: 0.35 }[e.key];
      if (!k) return;
      e.preventDefault();
      e.stopPropagation();
      this.#gA += k;
      this.acorda();
    });
  }

  #quadro(): void {
    this.#raf = 0;
    if (this.#fim || !this.#p[0] || !this.#aparece || document.hidden) return;
    const tam = ajusta(this.tela);
    if (!tam) return;
    const { w, h } = tam;
    const agora = performance.now();
    const dt = Math.min(0.05, (agora - this.#ult) / 1000);
    this.#ult = agora;
    const k = parado() ? 1 : 1 - Math.exp(-dt * 8);
    for (const i of [0, 1] as const) {
      const p = this.#p[i];
      if (!p || !this.#anda[i]) continue;
      const u = (agora - this.#anda[i]) / 520;
      p.t = suave(u);
      if (u >= 1) this.#anda[i] = 0;
      this.#pinta.poe(i, p);
    }
    if (!this.#preso && Math.abs(this.#vel) > 0.0004) {
      this.#gA += this.#vel;
      this.#vel *= Math.exp(-dt * 4.5);
    }
    this.#g += (this.#gA - this.#g) * k;
    this.#inc += (this.#incA - this.#inc) * k;
    for (const m of MEDIDAS) this.#luz[m] += ((m === this.#foco ? 1 : 0) - this.#luz[m]) * k;
    const dois = this.#vista === 'lado' && this.#p[1] !== null;
    this.#abre += ((dois ? 1 : 0) - this.#abre) * k;
    if (this.#abre < 0.002) this.#abre = 0;

    const [p, q] = this.#p;
    const mede = (x: Passagem | null, f: 'altura' | 'largura'): number => (x ? x.a[f] + (x.b[f] - x.a[f]) * x.t : 0);
    const alt = Math.max(mede(p, 'altura'), mede(q, 'altura'));
    const larg = Math.max(mede(p, 'largura'), mede(q, 'largura'));
    // Cabe a pessoa inteira, com sobra para as etiquetas dos lados. Todos na mesma escala: quem é mais alto aparece mais alto.
    const passo = larg + 0.05;
    // Lugar das datas em cima e dos botões embaixo, que no dedo são mais altos.
    const teto = dois ? 44 : 20;
    const pe = this.#pe;
    const precisa = Math.max((((alt + 0.05) / 2) * h) / (h - teto - pe), ((larg + (dois ? passo : 0) + 0.06) * h) / (w - (dois ? 16 : w < 420 ? 172 : 236)));
    const quer = precisa / Math.tan(FOV / 2) + 0.25;
    this.#dist = this.#dist ? this.#dist + (quer - this.#dist) * k : quer;
    this.#y += (alt / 2 - ((pe - teto) * precisa) / h - this.#y) * k;
    const P = (this.#P = persp(FOV, w / h, 0.3, 30));
    const de = (x: number): M4 => mul(move(x, 0, -this.#dist), mul(giraX(this.#inc), mul(giraY(this.#g), move(0, -this.#y, 0))));
    const x = (this.#x = this.#abre * passo);
    this.#M = de(x);
    const corpos: NaCena[] = [];
    if (q && this.#abre > 0) corpos.push({ quem: 1, M: de(-x), como: 'cheio', aneis: true });
    else if (q) corpos.push({ quem: 1, M: this.#M, como: this.#vista === 'cima' ? 'sobra' : 'contorno', aneis: false });
    corpos.push({ quem: 0, M: this.#M, como: 'cheio', aneis: true });
    if (q && !this.#abre && this.#vista === 'cima') corpos.push({ quem: 1, M: this.#M, como: 'nevoa', aneis: false });
    this.#pinta.pinta({ P, corpos, w, h, anel: Object.fromEntries(MEDIDAS.map((m) => [m, { medido: this.#medido[m], luz: this.#luz[m] }])) as Record<Medida, { medido: boolean; luz: number }> });
    this.#ouve.quadro();
    // Quem mostra a peça no vídeo copia o quadro agora: depois disto o navegador o apaga.
    this.tela.dispatchEvent(new Event('desenhou'));
    if (agora < this.#ate) this.#raf = requestAnimationFrame(() => this.#quadro());
  }
}
