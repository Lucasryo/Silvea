/** O palco em WebGL. Desenha só enquanto algo se mexe e para sozinho. */
import { ORGAOS, orgaoDe, VASOS, type Ponto } from './dados';
import { bate, type Malha } from './malha';
import { escala, giraX, giraY, move, mul, persp, poe, volta, type M4 } from './matriz';
import { busca, type Parte } from './modelo';
import { FRAG, VERT } from './sombreador';

export type Camada = 'corpo' | 'orgaos' | 'vasos' | 'ossos';
export interface MarcaNaCena { id: string; p: Ponto; forca: number }
export interface Ouvinte {
  toque: (p: Ponto, na: { x: number; y: number }) => void;
  orgao: (k: string, na: { x: number; y: number }) => void;
  sobre: (s: { p: Ponto | null; o: string | null; x: number; y: number } | null) => void;
  quadro: () => void;
}
interface NaPlaca { vao: WebGLVertexArrayObject; n: number }

const LONGE = 4.9;
const MEIO = 0.8;
const UNI = ['uP', 'uM', 'uS', 'uI', 'uN', 'uH', 'uT', 'uNivel', 'uRaio', 'uTipo', 'uSel', 'uApaga', 'uCor', 'uVe'] as const;
const PARTES: Record<Camada, Parte[]> = { corpo: [], orgaos: ['orgaos', 'ossos'], vasos: ['vasos', 'orgaos', 'ossos'], ossos: ['ossos'] };
const suave = (t: number): number => 1 - (1 - Math.max(0, Math.min(1, t))) ** 4;
const parado = (): boolean => matchMedia('(prefers-reduced-motion: reduce)').matches;

export class Cena {
  readonly tela = document.createElement('canvas');
  #gl: WebGL2RenderingContext | null;
  #u = {} as Record<(typeof UNI)[number], WebGLUniformLocation | null>;
  #ouve: Ouvinte;
  #malhas = new Map<string, Malha>();
  #placa = new Map<string, NaPlaca>();
  #marcas: MarcaNaCena[] = [];
  #forca = new Map<string, number>();
  #apaga = new Map<string, number>();
  #camada: Camada = 'corpo';
  #escolhida: string | null = null;
  #orgao: string | null = null;
  // Câmera: o valor de agora e o alvo.
  #g = 0;
  #gA = 0;
  #vel = 0;
  #inc = 0.05;
  #incA = 0.05;
  #dist = LONGE;
  #distA = LONGE;
  #foco: Ponto = [0, MEIO, 0];
  #focoA: Ponto = [0, MEIO, 0];
  #raio = 0;
  #ve = { orgaos: 0, vasos: 0, ossos: 0 };
  #hov: Ponto | null = null;
  #hovO: string | null = null;
  #hv = 0;
  #hp: Ponto = [0, 9, 0];
  #enche = 0;
  #nivel = -1;
  #rel = 0;
  #ate = 0;
  #ult = 0;
  #raf = 0;
  #fim = false;
  #M: M4 | null = null;
  #P: M4 | null = null;
  #olho: ResizeObserver;
  #vista: IntersectionObserver;
  #aparece = true;

  constructor(ouve: Ouvinte) {
    this.#ouve = ouve;
    const c = this.tela;
    c.style.cssText = 'display:block;width:100%;height:100%;touch-action:pan-y;outline-offset:-2px;border-radius:18px';
    c.tabIndex = 0;
    c.setAttribute('role', 'application');
    c.setAttribute('aria-label', 'Corpo em 3D. Setas giram, mais e menos aproximam. Para marcar sem o mouse, use Escolher na lista.');
    this.#gl = c.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.#olho = new ResizeObserver(() => this.acorda(400));
    this.#vista = new IntersectionObserver((e) => {
      this.#aparece = e.at(-1)?.isIntersecting ?? true;
      if (this.#aparece) this.acorda(800);
    });
    this.#gestos();
  }
  /** Chegou perto: o chão some, porque o pé saiu da tela. */
  get perto(): boolean {
    return this.#dist < LONGE * 0.93;
  }
  get serve(): boolean {
    return this.#gl !== null;
  }
  /** Prepara a placa e traz a pele. Falha se o computador não abre o 3D ou se a rede cair. */
  async liga(marcas: (pele: Malha) => MarcaNaCena[]): Promise<Malha> {
    const gl = this.#gl;
    if (!gl) throw new Error('sem 3d');
    const parte = (tipo: number, fonte: string): WebGLShader => {
      const s = gl.createShader(tipo)!;
      gl.shaderSource(s, fonte);
      gl.compileShader(s);
      return s;
    };
    const pr = gl.createProgram()!;
    gl.attachShader(pr, parte(gl.VERTEX_SHADER, VERT));
    gl.attachShader(pr, parte(gl.FRAGMENT_SHADER, FRAG));
    ['p', 'n', 'o'].forEach((a, i) => gl.bindAttribLocation(pr, i, a));
    gl.linkProgram(pr);
    const pele = (await busca('pele')).get('pele')!;
    if (this.#fim) return pele;
    if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) throw new Error('sem 3d');
    gl.useProgram(pr);
    for (const k of UNI) this.#u[k] = gl.getUniformLocation(pr, k);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.#malhas.set('pele', pele);
    this.marcas(marcas(pele));
    // Já nasce virado para a dor mais forte.
    const top = [...this.#marcas].sort((a, b) => b.forca - a.forca)[0];
    if (top) this.vira(-Math.atan2(top.p[0], top.p[2]) + 0.45);
    if (parado()) this.#g = this.#gA;
    else {
      this.#g = this.#gA - 2.4;
      this.#enche = performance.now();
    }
    this.acorda(3200);
    return pele;
  }
  poeEm(casa: HTMLElement): void {
    casa.prepend(this.tela);
    this.#olho.disconnect();
    this.#olho.observe(casa);
    this.#vista.disconnect();
    this.#vista.observe(casa);
    this.acorda();
  }
  solta(): void {
    this.#fim = true;
    cancelAnimationFrame(this.#raf);
    this.#olho.disconnect();
    this.#vista.disconnect();
    this.tela.remove();
    this.#gl?.getExtension('WEBGL_lose_context')?.loseContext();
  }
  acorda(ms = 5200): void {
    if (this.#fim) return;
    this.#ate = Math.max(this.#ate, performance.now() + ms);
    if (!this.#raf) {
      this.#ult = performance.now();
      this.#raf = requestAnimationFrame(() => this.#quadro());
    }
  }

  marcas(m: MarcaNaCena[]): void {
    this.#marcas = m.slice(0, 10);
    this.acorda();
  }
  camada(c: Camada): Promise<void> {
    this.#camada = c;
    if (c === 'orgaos') this.vira(-0.2);
    this.acorda();
    return Promise.all(
      PARTES[c].map(async (p) => {
        for (const [k, m] of await busca(p)) this.#malhas.set(k, m);
        this.acorda();
      }),
    ).then(() => {});
  }
  centro(k: string): Ponto {
    return this.#malhas.get(k)?.centro ?? [0, 1.1, 0];
  }

  vira(g: number): void {
    let d = (g - this.#gA) % (Math.PI * 2);
    if (d > Math.PI) d -= Math.PI * 2;
    if (d < -Math.PI) d += Math.PI * 2;
    this.#gA += d;
    this.#vel = 0;
    this.acorda();
  }
  /** Vira o corpo para o ponto e chega perto. `sobe` deixa lugar para a folha do celular. */
  mira(id: string | null, p: Ponto, sobe = false): void {
    this.#escolhida = id;
    this.vira(-Math.atan2(p[0], p[2] + (p[2] < 0 ? -0.1 : 0.1)) + 0.3);
    this.#distA = 3.1;
    this.#focoA = [p[0] * 0.5, p[1] - (sobe ? 0.24 * this.#distA : 0), 0];
    this.#incA = 0.06;
  }
  miraOrgao(k: string, sobe = false): void {
    const m = this.#malhas.get(k);
    if (!m) return;
    this.#orgao = k;
    this.#hovO = null;
    const g = m.centro[2] < -0.02 ? Math.PI - 0.35 : -0.32;
    this.vira(g);
    this.#distA = Math.max(1.5, Math.max(...m.max.map((v, i) => v - m.min[i]!)) * 7.4);
    this.#focoA = [m.centro[0], m.centro[1] - (0.03 + (sobe ? 0.14 : 0)) * this.#distA, m.centro[2]];
    this.#incA = 0.08;
    this.acorda(9000);
  }
  inteiro(): void {
    this.#escolhida = this.#orgao = null;
    this.#focoA = [0, MEIO, 0];
    this.#distA = LONGE;
    this.#incA = 0.05;
    this.acorda();
  }
  zoom(f: number): void {
    this.#distA = Math.max(1.1, Math.min(LONGE, this.#distA * f));
    if (this.#distA > 4.4) this.#focoA = [0, MEIO, 0];
    else if (this.#distA > 2.6 && this.#focoA[1] === MEIO && f < 1) this.#focoA = [0, 1.15, 0];
    this.acorda();
  }
  espia(p: Ponto | null, o: string | null = null): void {
    this.#hov = p;
    this.#hovO = o;
    if (p) this.vira(-Math.atan2(p[0], p[2] * 1.6) + 0.15);
    this.acorda(1600);
  }

  /** Onde um ponto do corpo está na tela agora, e a que distância. */
  naTela(p: Ponto): { x: number; y: number; z: number } | null {
    if (!this.#M || !this.#P) return null;
    const a = poe(this.#M, ...p);
    const c = poe(this.#P, a[0], a[1], a[2]);
    return { x: ((c[0] / c[3]) * 0.5 + 0.5) * this.tela.clientWidth, y: (0.5 - (c[1] / c[3]) * 0.5) * this.tela.clientHeight, z: a[2] + this.#dist };
  }

  #acha(e: PointerEvent): { p: Ponto | null; o: string | null } | null {
    const r = this.tela.getBoundingClientRect();
    if (!this.#M || !r.width) return null;
    const t = Math.tan(0.21);
    const x = (((e.clientX - r.left) / r.width) * 2 - 1) * t * (r.width / r.height);
    const y = (1 - ((e.clientY - r.top) / r.height) * 2) * t;
    const l = Math.hypot(x, y, 1);
    const o = volta(this.#M, 0, 0, 0);
    const d = volta(this.#M, x / l, y / l, -1 / l).map((v, i) => v - o[i]! || 1e-9) as Ponto;
    if (this.#camada === 'orgaos') {
      let m = 99;
      let k: string | null = null;
      for (const g of ORGAOS) {
        const c = this.#malhas.get(g.k);
        const s = c ? bate(c, o, d) : 0;
        if (s && s < m) {
          m = s;
          k = g.k;
        }
      }
      return k ? { o: k, p: null } : null;
    }
    const pele = this.#malhas.get('pele');
    const s = pele ? bate(pele, o, d) : 0;
    return s ? { o: null, p: o.map((v, i) => v + d[i]! * s) as Ponto } : null;
  }
  #gestos(): void {
    const c = this.tela;
    let b: { x: number; y: number; g: number; i: number; m: number } | null = null;
    let espera = 0;
    c.addEventListener('pointerdown', (e) => {
      b = { x: e.clientX, y: e.clientY, g: this.#gA, i: this.#incA, m: 0 };
      c.setPointerCapture(e.pointerId);
      this.#vel = 0;
      this.#ouve.sobre(null);
    });
    c.addEventListener('pointermove', (e) => {
      if (b) {
        const dx = e.clientX - b.x;
        const dy = e.clientY - b.y;
        b.m = Math.max(b.m, Math.hypot(dx, dy));
        if (b.m > 5) {
          const n = b.g + dx * 0.011;
          this.#vel = n - this.#gA;
          this.#gA = this.#g = n;
          this.#incA = Math.max(-0.5, Math.min(0.7, b.i + dy * 0.005));
        }
        this.acorda();
      } else if (e.pointerType === 'mouse' && !espera) {
        // Uma conta por quadro: o mouse manda bem mais que isso.
        espera = requestAnimationFrame(() => {
          espera = 0;
          const h = this.#acha(e);
          this.#hov = h?.p ?? null;
          this.#hovO = h?.o ?? null;
          c.style.cursor = h ? 'pointer' : 'grab';
          const r = c.getBoundingClientRect();
          this.#ouve.sobre(h && { ...h, x: e.clientX - r.left, y: e.clientY - r.top });
          this.acorda(600);
        });
      }
    });
    const solta = (e: PointerEvent): void => {
      const toque = b && b.m <= 5 && e.type === 'pointerup';
      b = null;
      if (toque) {
        const h = this.#acha(e);
        if (h?.o) this.#ouve.orgao(h.o, { x: e.clientX, y: e.clientY });
        else if (h?.p) this.#ouve.toque(h.p, { x: e.clientX, y: e.clientY });
      }
      this.acorda();
    };
    c.addEventListener('pointerup', solta);
    c.addEventListener('pointercancel', solta);
    c.addEventListener('pointerleave', () => {
      cancelAnimationFrame(espera);
      espera = 0;
      this.#ouve.sobre(null);
      this.#hov = this.#hovO = null;
      this.acorda(600);
    });
    c.addEventListener('keydown', (e) => {
      const k = { ArrowLeft: -0.35, ArrowRight: 0.35 }[e.key];
      if (k) {
        e.preventDefault();
        this.#gA += k;
        this.acorda();
      } else if (e.key === '+' || e.key === '=') this.zoom(1 / 1.3);
      else if (e.key === '-') this.zoom(1.3);
    });
  }

  #naPlaca(nome: string): NaPlaca | null {
    const ja = this.#placa.get(nome);
    if (ja) return ja;
    const m = this.#malhas.get(nome);
    const gl = this.#gl;
    if (!m || !gl) return null;
    const vao = gl.createVertexArray()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, m.V, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.I, gl.STATIC_DRAW);
    [[3, 0], [3, 12], [1, 24]].forEach(([n, d], i) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, n!, gl.FLOAT, false, 28, d!);
    });
    const r = { vao, n: m.I.length };
    this.#placa.set(nome, r);
    return r;
  }

  #quadro(): void {
    this.#raf = 0;
    const gl = this.#gl;
    const c = this.tela;
    if (this.#fim || !gl || !this.#malhas.has('pele') || !this.#aparece || document.hidden) return;
    const w = c.clientWidth;
    const h = c.clientHeight;
    if (!w || !h) return;
    const d = Math.min(2, devicePixelRatio || 1);
    if (c.width !== Math.round(w * d) || c.height !== Math.round(h * d)) {
      c.width = Math.round(w * d);
      c.height = Math.round(h * d);
    }
    const agora = performance.now();
    const dt = Math.min(0.05, (agora - this.#ult) / 1000);
    this.#ult = agora;
    const k = parado() ? 1 : 1 - Math.exp(-dt * 7);
    if (Math.abs(this.#vel) > 0.0004) {
      this.#gA += this.#vel;
      this.#vel *= Math.exp(-dt * 4.5);
    }
    this.#g += (this.#gA - this.#g) * k;
    this.#inc += (this.#incA - this.#inc) * k;
    this.#dist += (this.#distA * (w / h < 0.5 ? 0.5 / (w / h) : 1) - this.#dist) * k;
    for (const i of [0, 1, 2] as const) this.#foco[i] += (this.#focoA[i] - this.#foco[i]) * k;
    const dentro = this.#camada !== 'corpo' && PARTES[this.#camada].every((p) => this.#malhas.has(p === 'orgaos' ? 'coracao' : p === 'vasos' ? 'arterias' : 'ossos'));
    this.#raio += ((dentro ? 1 : 0) - this.#raio) * k;
    for (const q of ['orgaos', 'vasos', 'ossos'] as const) this.#ve[q] += ((this.#camada === q ? 1 : 0) - this.#ve[q]) * k;
    this.#hv += ((this.#hov && !dentro ? 1 : 0) - this.#hv) * k;
    this.#rel += dt;
    if (this.#enche) {
      // A pele enche como água da cabeça aos pés, uma vez, ao abrir.
      const u = (agora - this.#enche) / 1300;
      this.#nivel = u < 1 ? -0.05 + suave(u) * 1.95 : u < 2 ? 1.9 - suave(u - 1) * 2 : -1;
      if (u >= 2) this.#enche = 0;
    }

    const u = this.#u;
    gl.viewport(0, 0, c.width, c.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const P = (this.#P = persp(0.42, w / h, 0.3, 14));
    const M = (this.#M = mul(move(0, 0, -this.#dist), mul(giraX(this.#inc), mul(giraY(this.#g), move(-this.#foco[0], -this.#foco[1], -this.#foco[2])))));
    gl.uniformMatrix4fv(u.uP, false, P);
    const pontos = new Float32Array(40);
    const forcas = new Float32Array(10);
    let sel = -1;
    this.#marcas.forEach((m, i) => {
      const antes = this.#forca.get(m.id) ?? 0;
      const v = antes + (m.forca / 10 - antes) * k;
      this.#forca.set(m.id, v);
      pontos.set([...m.p, 0.034 + v * 0.05], i * 4);
      forcas[i] = v;
      if (m.id === this.#escolhida) sel = i;
    });
    gl.uniform4fv(u.uS, pontos);
    gl.uniform1fv(u.uI, forcas);
    gl.uniform1i(u.uN, this.#marcas.length);
    gl.uniform1f(u.uSel, sel);
    gl.uniform1f(u.uT, this.#rel);
    gl.uniform1f(u.uNivel, this.#nivel);
    gl.uniform1f(u.uRaio, this.#raio);
    if (this.#hov) this.#hp = this.#hov;
    gl.uniform4f(u.uH, ...this.#hp, 0.012 + 0.055 * this.#hv);

    const desenha = (m: NaPlaca, mat: M4): void => {
      gl.bindVertexArray(m.vao);
      gl.uniformMatrix4fv(u.uM, false, mat);
      gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0);
    };
    const bota = (nome: string, tipo: number, cor: Ponto | null, apaga: number, ve: number, mat: M4 = M): void => {
      if (ve < 0.02) return;
      const m = this.#naPlaca(nome);
      if (!m) return;
      gl.uniform1f(u.uTipo, tipo);
      if (cor) gl.uniform3fv(u.uCor, cor);
      gl.uniform1f(u.uApaga, apaga);
      gl.uniform1f(u.uVe, ve);
      gl.depthMask(apaga < 0.5 && ve > 0.5);
      desenha(m, mat);
      gl.depthMask(true);
    };
    /** O coração bate, o pulmão respira e o órgão tocado cresce um pouco. */
    const pulsa = (o: string): M4 => {
      let e = 1;
      if (!parado()) {
        if (o === 'coracao') {
          const f = (this.#rel * 1.15) % 1;
          e = 1 + 0.045 * Math.exp(-f * 9) + 0.03 * Math.exp(-Math.abs(f - 0.24) * 16);
        }
        if (o === 'pulmao') e = 1 + 0.022 * Math.sin(this.#rel * 1.5);
      }
      if (o === (this.#hovO ?? this.#orgao)) e *= 1.03;
      const q = this.centro(o);
      return e === 1 ? M : mul(M, mul(move(...q), mul(escala(e), move(-q[0], -q[1], -q[2]))));
    };
    if (this.#raio > 0.02) {
      const V = this.#ve;
      if (V.orgaos > 0.02) {
        const l = ORGAOS.map((o) => {
          const alvo = this.#orgao ? (o.k === this.#orgao ? 0 : 0.97) : this.#hovO && this.#hovO !== o.k ? 0.3 : 0;
          const antes = this.#apaga.get(o.k) ?? 0;
          const v = antes + (alvo - antes) * k;
          this.#apaga.set(o.k, v);
          return { o, v };
        }).sort((a, b) => a.v - b.v);
        for (const { o, v } of l) bota(o.k, 2, o.cor, v, V.orgaos, pulsa(o.k));
      }
      if (V.vasos > 0.02) {
        for (const v of VASOS) bota(v.k, 2, v.cor, 0, V.vasos);
        bota('coracao', 2, orgaoDe('coracao')!.cor, 0, V.vasos, pulsa('coracao'));
      }
      bota('ossos', 1, null, V.ossos > 0.5 ? 0 : 0.94, Math.max(V.ossos, Math.max(V.orgaos, V.vasos) * 0.9));
    }
    const pele = this.#naPlaca('pele')!;
    gl.uniform1f(u.uTipo, 0);
    gl.uniform1f(u.uVe, 1);
    if (this.#raio < 0.5) {
      gl.colorMask(false, false, false, false);
      desenha(pele, M);
      gl.colorMask(true, true, true, true);
      gl.depthFunc(gl.LEQUAL);
    }
    desenha(pele, M);
    gl.depthFunc(gl.LESS);
    this.#ouve.quadro();
    if (agora < this.#ate) this.#raf = requestAnimationFrame(() => this.#quadro());
  }
}
