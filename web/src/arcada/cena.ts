/** A boca em WebGL: abre como um livro, fecha num dente e muda com o plano. Desenha só enquanto algo se mexe. */
import { bate, type Malha } from '../corpo/malha';
import { giraX, giraY, move, mul, persp, poe, volta, type M4 } from '../corpo/matriz';
import { ajusta, parado, programa, sobe, type NaPlaca } from '../corpo/placa';
import type { Ponto } from '../corpo/dados';
import type { FaceDente } from '../nucleo/tipos';
import { BAIXO, CIMA, FACES, molde, sinal, TODOS, type Boca, type Visto } from './dados';
import { cruz, dentes, norma, parafuso, peca, soma, tubo, type Eixos, type Peca } from './pecas3d';
import { FRAG, VERT } from './sombreador';

export type Vista = 'fechada' | 'aberta' | 'mapa';
export interface Toque { n: number; f: FaceDente | null }
export interface OuvinteBoca {
  toque: (h: Toque) => void;
  sobre: (h: Toque | null, x: number, y: number) => void;
  quadro: (tam: { w: number; h: number }) => void;
  esc: () => void;
}
/** O que a tela quer ver agora. A cena anda até lá sozinha. */
export interface Alvo {
  boca: Boca;
  /** O dente aberto. */
  aberto: number | null;
  /** O dente aberto, visto por dentro. */
  dentro: boolean;
  raizes: boolean;
  /** Dentes que acabaram de mudar: brilham um instante. */
  brilha: Set<number>;
  cor: Ponto;
}

const UNIF = ['uP', 'uM', 'uL', 'uF', 'uG', 'uCor', 'uMarca', 'uU', 'uV', 'uTipo', 'uFace', 'uHov', 'uSel', 'uCoroa', 'uSo', 'uPost', 'uApaga', 'uVe', 'uTrinca', 'uReal', 'uT'] as const;
const ZB = -1.06;
const MAPA = 0.9;
const ABERTURA = 0.42;
/** Três paradas do mesmo movimento. */
const POSES: Record<Vista, { ab: number; inc: number; dist: number }> = {
  fechada: { ab: 0, inc: 0.06, dist: 5.6 },
  aberta: { ab: 0.3, inc: 0.05, dist: 7.35 },
  mapa: { ab: MAPA, inc: 0, dist: 10.6 },
};
const EST = { carie: 1, rest: 2, nova: 3 };
interface Anda { ve: number; coroa: number; impl: number; so: boolean; sobe: number; trinca: number; canal: number; polpa: number; real: number; apaga: number; sel: number; g: Float32Array<ArrayBuffer>; f: Float32Array<ArrayBuffer> }
interface Item { n: number; q: Eixos; a: Anda; D: M4; alfa: number; sel: boolean; oco: boolean }
const metade = (n: number): 'cima' | 'baixo' => (n < 30 ? 'cima' : 'baixo');
const limita = (v: number, de: number, ate: number): number => Math.max(de, Math.min(ate, v));

export class CenaBoca {
  readonly tela = document.createElement('canvas');
  #gl: WebGL2RenderingContext | null;
  #u = {} as Record<(typeof UNIF)[number], WebGLUniformLocation | null>;
  #ouve: OuvinteBoca;
  #pecas = new Map<string, Peca>();
  #placa = new Map<string, NaPlaca>();
  #anda = new Map<number, Anda>();
  #alvo: Alvo;
  #vista: Vista = 'aberta';
  #g = 0;
  #gA = 0;
  #vel = 0;
  /** O dedo está na boca: o embalo só vale depois de soltar. */
  #preso = false;
  #inc = 0.06;
  #incA = 0.06;
  #dist = 7;
  #distA = 6;
  #foco: Ponto = [0, 0, -0.15];
  #ab = 0;
  #abA = 0;
  #lado = 0;
  #vidro = 0;
  #meia = { cima: 1, baixo: 1 };
  /** Face sob o mouse, no dente aberto. */
  #face = -1;
  #hvA = 0;
  #hv = 0;
  #sobre: number | null = null;
  #rel = 0;
  #ate = 0;
  #ult = 0;
  #raf = 0;
  #fim = false;
  #P: M4 | null = null;
  #A: Record<'cima' | 'baixo', M4> | null = null;
  #olho = new ResizeObserver(() => this.acorda(400));
  #naVista: IntersectionObserver;
  #aparece = true;
  /** Fora da vista ninguém desenha. Ao voltar, o quadro parado se refaz. */
  #volta = (): void => void (document.hidden || this.acorda(400));

  constructor(alvo: Alvo, ouve: OuvinteBoca) {
    this.#alvo = alvo;
    this.#ouve = ouve;
    const c = this.tela;
    c.style.cssText = 'display:block;width:100%;height:100%;touch-action:pan-y;outline-offset:-2px;border-radius:18px;cursor:grab';
    c.tabIndex = 0;
    c.setAttribute('role', 'application');
    c.setAttribute('aria-label', 'Arcada em 3D. Setas giram, mais e menos aproximam. Para escolher sem o mouse, use a fileira de dentes.');
    this.#gl = c.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.#naVista = new IntersectionObserver((e) => {
      this.#aparece = e.at(-1)?.isIntersecting ?? true;
      if (this.#aparece) this.acorda(800);
    });
    this.tela.addEventListener('acorda', () => this.acorda(60));
    // O navegador pode soltar a placa de vídeo com a tela longe da vista. Ele devolve, e a boca se remonta igual.
    this.tela.addEventListener('webglcontextlost', (e) => {
      e.preventDefault();
      this.#placa.clear();
    });
    this.tela.addEventListener('webglcontextrestored', () => {
      if (this.#fim || !this.#pecas.size) return;
      this.#poeNaPlaca();
      this.acorda(800);
    });
    document.addEventListener('visibilitychange', this.#volta);
    this.#gestos();
  }
  get serve(): boolean {
    return this.#gl !== null;
  }
  async liga(): Promise<void> {
    const gl = this.#gl;
    if (!gl) throw new Error('sem 3d');
    const m = await dentes();
    if (this.#fim) return;
    const poePeca = (nome: string, de: Malha, vira: boolean, gengiva: boolean): void => void this.#pecas.set(nome, peca(de, vira, gengiva));
    for (const n of TODOS) poePeca(String(n), m.get(String(molde(n)))!, sinal(n) < 0, false);
    for (const k of ['cima', 'baixo']) for (const vira of [false, true]) poePeca(k + (vira ? 'e' : ''), m.get(k)!, vira, true);
    this.#poeNaPlaca();
    const quer = this.#vista;
    if (parado()) this.pose(quer);
    else {
      // Entra fechada e abre: a pessoa vê que é a mesma boca.
      this.pose('fechada');
      this.#g = -1.1;
      this.#dist = 8.6;
      setTimeout(() => {
        if (!this.#alvo.aberto && this.#vista === 'fechada') this.pose(quer);
      }, 850);
    }
    this.acorda(3400);
  }
  #poeNaPlaca(): void {
    const gl = this.#gl!;
    this.#u = programa(gl, VERT, FRAG, UNIF);
    for (const [nome, p] of this.#pecas) this.#placa.set(nome, sobe(gl, p));
    this.#placa.set('metal', sobe(gl, parafuso()));
  }
  poeEm(casa: HTMLElement): void {
    casa.prepend(this.tela);
    this.#olho.observe(casa);
    this.#naVista.observe(casa);
    this.acorda();
  }
  solta(): void {
    this.#fim = true;
    cancelAnimationFrame(this.#raf);
    this.#olho.disconnect();
    this.#naVista.disconnect();
    document.removeEventListener('visibilitychange', this.#volta);
    this.tela.remove();
    this.#gl?.getExtension('WEBGL_lose_context')?.loseContext();
  }
  acorda(ms = 3600): void {
    if (this.#fim) return;
    this.#ate = Math.max(this.#ate, performance.now() + ms);
    if (!this.#raf) {
      this.#ult = performance.now();
      this.#raf = requestAnimationFrame(() => this.#quadro());
    }
  }
  mostra(a: Alvo): void {
    const antes = this.#alvo.aberto;
    this.#alvo = a;
    if (a.aberto !== antes) {
      if (a.aberto) this.#mira(a.aberto);
      else this.pose(this.#vista);
    }
    this.acorda();
  }

  #vira(g: number): void {
    let d = (g - this.#gA) % (Math.PI * 2);
    if (d > Math.PI) d -= Math.PI * 2;
    if (d < -Math.PI) d += Math.PI * 2;
    this.#gA += d;
    this.#vel = 0;
  }
  pose(v: Vista): void {
    this.#vista = v;
    this.#vira(0);
    this.#abA = POSES[v].ab;
    this.#incA = POSES[v].inc;
    this.#distA = POSES[v].dist;
    this.acorda();
  }
  /** Para o filme do plano: vira para o lado que muda mais. */
  deLado(l: number): void {
    this.#abA = 0.24;
    this.#incA = 0.16;
    this.#vira(l > 0 ? -0.55 : 0.55);
    this.acorda();
  }
  #mira(n: number): void {
    const q = this.#pecas.get(String(n))?.q;
    if (!q) return;
    this.#vira(-Math.atan2(q.v[0], q.v[2]) - sinal(n) * 0.42 * (n % 10 > 3 ? 1 : 0.8));
    this.#incA = n < 30 ? -0.42 : 0.42;
    this.#distA = 2.75;
  }
  zoom(f: number): void {
    this.#distA = limita(this.#distA * f, 1.5, 12);
    this.acorda();
  }
  espiaFace(f: FaceDente | null): void {
    if (f) this.#face = FACES.indexOf(f);
    this.#hvA = f ? 1 : 0;
    this.acorda(900);
  }
  espiaDente(n: number | null): void {
    this.#sobre = n;
    this.acorda(800);
  }

  /** O ponto de um dente na tela, agora. `falta` aponta para onde o dente estaria. */
  naTela(n: number, onde: 'meio' | 'falta' | 'fora' | 'numero', tam: { w: number; h: number }): { x: number; y: number } | null {
    const q = this.#pecas.get(String(n))?.q;
    if (!q || !this.#A || !this.#P) return null;
    const p = { meio: q.meio, falta: soma(q.o, q.h, q.coroa * 0.9), fora: soma(q.meio, q.v, q.mv * 0.6), numero: soma(soma(q.o, q.v, q.mv + 0.125), q.h, 0.02) }[onde];
    const a = poe(this.#A[metade(n)], ...p);
    const c = poe(this.#P, a[0], a[1], a[2]);
    return { x: ((c[0] / c[3]) * 0.5 + 0.5) * tam.w, y: (0.5 - (c[1] / c[3]) * 0.5) * tam.h };
  }
  /** De 0 a 1: quanto a boca já virou mapa, para os números entrarem no fim do movimento. */
  get mapa(): number {
    return limita((this.#ab - 0.62) / 0.2, 0, 1);
  }

  #arco(cima: boolean): M4 {
    const s = cima ? -1 : 1;
    const t = this.#ab;
    const z = cima ? ZB + 0.24 : ZB;
    return mul(move(0, -s * t * 0.13, z + (ZB - z) * t), mul(giraX((s * t * Math.PI) / 2), move(0, 0, -z)));
  }
  #acha(e: PointerEvent): Toque | null {
    const r = this.tela.getBoundingClientRect();
    if (!this.#A || !r.width) return null;
    const t = Math.tan(ABERTURA / 2);
    const x = (((e.clientX - r.left) / r.width) * 2 - 1) * t * (r.width / r.height);
    const y = (1 - ((e.clientY - r.top) / r.height) * 2) * t;
    const l = Math.hypot(x, y, 1);
    const { aberto, boca } = this.#alvo;
    let m = 99;
    let achou: { n: number; q: Eixos; p: Ponto } | null = null;
    for (const lista of [CIMA, BAIXO]) {
      const lado = metade(lista[0]!);
      if (aberto && metade(aberto) !== lado) continue;
      const A = this.#A[lado];
      const o = volta(A, 0, 0, 0);
      const d = volta(A, x / l, y / l, -1 / l).map((v, i) => v - o[i]! || 1e-9) as Ponto;
      for (const n of lista) {
        const p = this.#pecas.get(String(n))!;
        const z = bate(p, o, d);
        const some = boca[n]!.falta && !boca[n]!.coroa && aberto !== n && this.#vista === 'fechada';
        if (z && z < m && !some) {
          m = z;
          achou = { n, q: p.q!, p: o.map((v, i) => v + d[i]! * z) as Ponto };
        }
      }
    }
    if (!achou) return null;
    const { L } = achou.q;
    const { p } = achou;
    const w = [0, 1, 2].map((i) => L[i]! * p[0] + L[4 + i]! * p[1] + L[8 + i]! * p[2] + L[12 + i]!) as Ponto;
    return { n: achou.n, f: boca[achou.n]!.falta ? null : faceEm(achou.n, w) };
  }
  #gestos(): void {
    const c = this.tela;
    let b: { x: number; y: number; g: number; i: number; m: number } | null = null;
    let espera = 0;
    let andou = 0;
    c.addEventListener('pointerdown', (e) => {
      b = { x: e.clientX, y: e.clientY, g: this.#gA, i: this.#incA, m: 0 };
      c.setPointerCapture(e.pointerId);
      this.#vel = 0;
      this.#preso = true;
      this.#ouve.sobre(null, 0, 0);
    });
    c.addEventListener('pointermove', (e) => {
      if (b) {
        const dx = e.clientX - b.x;
        const dy = e.clientY - b.y;
        b.m = Math.max(b.m, Math.hypot(dx, dy));
        if (b.m > 5) {
          const n = b.g + dx * 0.009;
          this.#vel = n - this.#gA;
          andou = e.timeStamp;
          this.#gA = this.#g = n;
          this.#incA = limita(b.i + dy * 0.008, -1.45, 1.45);
        }
        this.acorda();
      } else if (e.pointerType === 'mouse' && !espera) {
        // Uma conta por quadro: o mouse manda bem mais que isso.
        espera = requestAnimationFrame(() => {
          espera = 0;
          const h = this.#acha(e);
          this.#sobre = h?.n ?? null;
          this.espiaFace((h?.n === this.#alvo.aberto && h?.f) || null);
          c.style.cursor = h ? 'pointer' : 'grab';
          const r = c.getBoundingClientRect();
          this.#ouve.sobre(h, e.clientX - r.left, e.clientY - r.top);
        });
      }
    });
    const solta = (e: PointerEvent): void => {
      const toque = b && b.m <= 5 && e.type === 'pointerup';
      b = null;
      this.#preso = false;
      // Parou com o dedo em cima e soltou: fica onde está.
      if (e.timeStamp - andou > 90) this.#vel = 0;
      if (toque) {
        const h = this.#acha(e);
        if (h) this.#ouve.toque(h);
      }
      this.acorda();
    };
    c.addEventListener('pointerup', solta);
    c.addEventListener('pointercancel', solta);
    c.addEventListener('pointerleave', () => {
      cancelAnimationFrame(espera);
      espera = 0;
      this.#ouve.sobre(null, 0, 0);
      this.#sobre = null;
      this.espiaFace(null);
    });
    c.addEventListener('keydown', (e) => {
      const k = { ArrowLeft: [-0.3, 0], ArrowRight: [0.3, 0], ArrowUp: [0, -0.2], ArrowDown: [0, 0.2] }[e.key];
      if (k) {
        e.preventDefault();
        this.#gA += k[0]!;
        this.#incA = limita(this.#incA + k[1]!, -1.45, 1.45);
        this.acorda();
      } else if (e.key === '+' || e.key === '=') this.zoom(1 / 1.25);
      else if (e.key === '-') this.zoom(1.25);
      else if (e.key === 'Escape') this.#ouve.esc();
    });
  }

  #de(n: number, b: Visto): Anda {
    let a = this.#anda.get(n);
    if (!a) {
      a = { ve: b.falta ? 0 : 1, coroa: b.coroa ? 1 : 0, impl: b.impl ? 1 : 0, so: b.falta, sobe: 0, trinca: b.trinca === 1 ? 1 : 0, canal: b.canal ? 1 : 0, polpa: 0, real: 0, apaga: 0, sel: 0, g: new Float32Array(5), f: new Float32Array(5) };
      this.#anda.set(n, a);
    }
    return a;
  }
  #quadro(): void {
    this.#raf = 0;
    const gl = this.#gl;
    if (this.#fim || !gl || !this.#placa.size || !this.#aparece || document.hidden) return;
    const tam = ajusta(this.tela);
    if (!tam) return;
    const agora = performance.now();
    const dt = Math.min(0.05, (agora - this.#ult) / 1000);
    this.#ult = agora;
    const quieto = parado();
    const passo = (v: number): number => (quieto ? 1 : 1 - Math.exp(-dt * v));
    const k = passo(6.5);
    const lento = passo(4.2);
    const { boca, aberto, dentro, raizes, brilha, cor } = this.#alvo;

    if (!this.#preso && Math.abs(this.#vel) > 0.0004) {
      this.#gA += this.#vel;
      this.#vel *= Math.exp(-dt * 4.5);
    }
    this.#g += (this.#gA - this.#g) * k;
    this.#inc += (this.#incA - this.#inc) * k;
    this.#ab += ((aberto ? 0 : this.#abA) - this.#ab) * (aberto ? k : lento);
    const t = this.#ab / MAPA;
    const asp = tam.w / tam.h;
    // Janela estreita: afasta até a boca caber.
    const cabe = aberto ? Math.max(1, 0.75 / asp) : Math.max(1, (1.32 - 0.62 * t) / asp);
    const eixo = aberto ? this.#pecas.get(String(aberto))?.q : undefined;
    const foco: Ponto = eixo ? soma(eixo.meio, eixo.h, eixo.raiz * 0.18) : [0, 0.02 + 0.06 * Math.sin(t * Math.PI) + 0.12 * t, -0.18 + (ZB + 0.02) * t];
    this.#dist += (this.#distA * cabe - this.#dist) * k;
    for (const i of [0, 1, 2] as const) this.#foco[i] += (foco[i] - this.#foco[i]) * k;
    // Na tela larga o cartão do dente fica à direita: o dente anda para a esquerda.
    const desvio = aberto && tam.w > 700 ? -0.27 * Math.tan(ABERTURA / 2) * this.#dist * asp : 0;
    this.#lado += (desvio - this.#lado) * k;
    this.#hv += (this.#hvA - this.#hv) * passo(12);
    this.#meia.cima += ((aberto && aberto > 30 ? 0 : 1) - this.#meia.cima) * k;
    this.#meia.baixo += ((aberto && aberto < 30 ? 0 : 1) - this.#meia.baixo) * k;
    this.#vidro += ((aberto || raizes ? 1 : 0) - this.#vidro) * k;
    this.#rel += dt;

    gl.viewport(0, 0, this.tela.width, this.tela.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const u = this.#u;
    const f1 = (n: (typeof UNIF)[number], v: number): void => gl.uniform1f(u[n], v);
    const M = mul(move(this.#lado, 0, -this.#dist), mul(giraX(this.#inc), mul(giraY(this.#g), move(-this.#foco[0], -this.#foco[1], -this.#foco[2]))));
    this.#P = persp(ABERTURA, asp, 0.3, 30);
    const A = (this.#A = { cima: mul(M, this.#arco(true)), baixo: mul(M, this.#arco(false)) });
    gl.uniformMatrix4fv(u.uP, false, this.#P);
    gl.uniform3fv(u.uMarca, cor);
    f1('uT', this.#rel);
    const desenha = (nome: string, m: M4): void => {
      const p = this.#placa.get(nome)!;
      gl.bindVertexArray(p.vao);
      gl.uniformMatrix4fv(u.uM, false, m);
      gl.drawElements(gl.TRIANGLES, p.n, gl.UNSIGNED_INT, 0);
    };
    /** Meio transparente sem mostrar o avesso: primeiro a profundidade, depois a cor. */
    const emDuas = (f: () => void): void => {
      gl.colorMask(false, false, false, false);
      f();
      gl.colorMask(true, true, true, true);
      gl.depthFunc(gl.LEQUAL);
      f();
      gl.depthFunc(gl.LESS);
    };

    const vidro: Item[] = [];
    const cheio: Item[] = [];
    const metal: { q: Eixos; a: Anda; MA: M4; ve: number }[] = [];
    const canais: { n: number; q: Eixos; a: Anda; MA: M4; ve: number }[] = [];
    for (const n of TODOS) {
      const b = boca[n]!;
      const a = this.#de(n, b);
      const vai = (q: 've' | 'coroa' | 'impl' | 'canal' | 'polpa' | 'sobe' | 'real' | 'apaga' | 'sel' | 'trinca', v: number, r = k): void => {
        a[q] += (v - a[q]) * r;
        if (Math.abs(v - a[q]) < 0.002) a[q] = v;
      };
      const sel = aberto === n;
      const so = b.falta && b.coroa > 0;
      if (so) a.so = true;
      else if (!b.falta) a.so = false;
      vai('ve', !b.falta || so ? 1 : 0, lento);
      vai('coroa', b.coroa ? 1 : 0, passo(3));
      vai('impl', b.impl ? 1 : 0, passo(2.6));
      vai('canal', b.canal ? 1 : 0, passo(3));
      vai('polpa', b.polpa ? 1 : 0);
      vai('sobe', b.falta && !b.coroa ? 1 : 0, lento);
      vai('real', (this.#sobre === n && !sel) || brilha.has(n) ? 1 : 0, passo(9));
      vai('apaga', sel && dentro ? 1 : 0);
      vai('sel', sel && !dentro ? 1 : 0);
      if (b.trinca === 1) a.trinca = 1;
      else if (a.trinca) {
        a.trinca = Math.min(a.trinca, 0.98);
        vai('trinca', b.trinca === 2 ? 0.5 : 0);
      }
      FACES.forEach((f, i) => {
        const v = b.f[f] ? EST[b.f[f]] : 0;
        if (v !== a.f[i]) {
          a.f[i] = v;
          a.g[i] = 0;
        }
        a.g[i]! += ((v ? 1 : 0) - a.g[i]!) * passo(3.4);
      });
      const q = this.#pecas.get(String(n))!.q!;
      const perto = aberto && !sel ? (sinal(n) === sinal(aberto) || n % 10 < 3 ? 0.3 : 0.09) : 1;
      const ve = this.#meia[metade(n)] * perto;
      if (ve < 0.02) continue;
      const MA = A[metade(n)];
      const sai = a.sobe * 0.32 + (so ? (1 - a.coroa) * 0.34 : 0);
      const D = sai > 0.002 || sel ? mul(MA, move(...(q.h.map((v, i) => -v * sai + (sel ? q.v[i]! * 0.03 : 0)) as Ponto))) : MA;
      const alfa = (so ? Math.min(a.ve, a.coroa * 1.2) : a.ve) * ve;
      if (alfa > 0.015) (a.apaga > 0.02 || alfa < 0.97 ? vidro : cheio).push({ n, q, a, D, alfa, sel, oco: false });
      // Dente que falta, aberto: aparece o vulto de onde ele estava.
      if (sel && a.ve < 0.5) vidro.push({ n, q, a, D: MA, alfa: ve * (1 - a.ve) * 0.9, sel, oco: true });
      if (a.impl > 0.01) metal.push({ q, a, MA, ve: this.#meia[metade(n)] * (aberto && !sel ? 0.3 : 1) });
      if (sel && !a.so && a.ve > 0.4 && a.apaga > 0.02) canais.push({ n, q, a, MA: D, ve: this.#meia[metade(n)] * a.apaga });
    }

    const dente = (x: Item): void => {
      const { q, a, n, oco } = x;
      f1('uTipo', 0);
      gl.uniformMatrix4fv(u.uL, false, q.L);
      gl.uniform3fv(u.uU, q.u);
      gl.uniform3fv(u.uV, q.v);
      gl.uniform1fv(u.uF, a.f);
      gl.uniform1fv(u.uG, a.g);
      f1('uCoroa', a.coroa);
      f1('uSo', a.so && !oco ? 1 : 0);
      f1('uPost', n % 10 > 3 ? 1 : 0);
      f1('uTrinca', oco ? 0 : a.trinca);
      f1('uReal', oco ? 0.5 : a.real);
      f1('uApaga', oco ? 1 : a.apaga);
      f1('uVe', x.alfa);
      f1('uSel', oco ? 0 : a.sel);
      f1('uFace', this.#face);
      f1('uHov', x.sel ? this.#hv : 0);
      const quebra = a.trinca > 0.99 && !oco;
      if (quebra) gl.disable(gl.CULL_FACE);
      if (x.alfa < 0.97 && a.apaga < 0.5 && !oco) emDuas(() => desenha(String(n), x.D));
      else {
        gl.depthMask(!(a.apaga > 0.5 || oco));
        desenha(String(n), x.D);
        gl.depthMask(true);
      }
      if (quebra) gl.enable(gl.CULL_FACE);
    };
    cheio.forEach(dente);
    for (const { q, a, MA, ve } of metal) {
      const topo = soma(q.o, q.h, q.coroa * 1.1 - (1 - a.impl) * 0.62);
      const y = q.h.map((v) => -v);
      const z = norma(cruz(q.u, y));
      const x = cruz(y, z);
      const R = new Float32Array([...x, 0, y[0]!, y[1]!, y[2]!, 0, ...z, 0, ...topo, 1]);
      f1('uTipo', 2);
      f1('uVe', ve * Math.min(1, a.impl * 3));
      f1('uReal', 0);
      desenha('metal', mul(MA, mul(R, giraY((1 - a.impl) * 16))));
    }
    for (const { n, q, a, MA, ve } of canais) {
      const nome = `canal${n}`;
      if (!this.#placa.has(nome)) this.#placa.set(nome, sobe(gl, tubo(q.canais, 0.3)));
      f1('uTipo', 3);
      f1('uVe', ve);
      const c = a.polpa > 0.5 ? [0.78, 0.1, 0.12] : [0.93, 0.42, 0.42];
      gl.uniform3fv(u.uCor, c.map((v, i) => v + ([0.96, 0.72, 0.36][i]! - v) * a.canal));
      desenha(nome, MA);
    }
    f1('uReal', 0);
    const gengiva = (nome: 'cima' | 'baixo'): void => {
      const ve = this.#meia[nome];
      if (ve < 0.02) return;
      f1('uTipo', 1);
      f1('uApaga', this.#vidro);
      f1('uVe', ve);
      for (const g of [nome, `${nome}e`]) {
        if (ve >= 0.97 && this.#vidro <= 0.02) desenha(g, A[nome]);
        else if (this.#vidro < 0.5) emDuas(() => desenha(g, A[nome]));
        else {
          gl.depthMask(false);
          desenha(g, A[nome]);
          gl.depthMask(true);
        }
      }
    };
    const vidrada = this.#vidro >= 0.02;
    if (vidrada) vidro.filter((x) => !x.sel).forEach(dente);
    gengiva('cima');
    gengiva('baixo');
    vidro.filter((x) => !vidrada || x.sel).forEach(dente);
    this.#ouve.quadro(tam);
    // Quem mostra a peça no vídeo copia o quadro agora: depois disto o navegador o apaga.
    this.tela.dispatchEvent(new Event('desenhou'));
    if (agora < this.#ate) this.#raf = requestAnimationFrame(() => this.#quadro());
  }
}

/** Em que face caiu o ponto. É a mesma conta do sombreador: o que acende é o que o toque marca. */
export function faceEm(n: number, [u, v, h]: Ponto): FaceDente | null {
  const au = Math.abs(u);
  const av = Math.abs(v);
  const tras = n % 10 > 3;
  const la = (au * au) / Math.max(au * au + av * av, 1e-5);
  if (h + la * (tras ? 0.16 : 0.27) - 0.04 > 1.02) return null;
  const lado = u > 0 ? 'M' : 'D';
  if (tras) return Math.cbrt(au ** 3 + av ** 3) < 0.6 && h < 0.75 ? 'O' : au > av ? lado : v > 0 ? 'V' : 'L';
  return h < 0.15 ? 'O' : au > 0.78 ? lado : v > (h - 0.15) * 0.2 ? 'V' : 'L';
}
