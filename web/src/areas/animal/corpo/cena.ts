/** O palco do cão e do gato. Desenha só enquanto algo se mexe. A malha é a mesma peça do corpo humano, com outra forma de engordar. */
import type { Ponto } from '../../../corpo/dados';
import { bate } from '../../../corpo/malha';
import { escala, giraX, giraY, move, mul, persp, poe, volta, type M4 } from '../../../corpo/matriz';
import { ajusta, parado, programa, sobe, type NaPlaca } from '../../../corpo/placa';
import { VERT } from '../../../corpo/sombreador';
import { ORGAOS } from './dados';
import { agora, busca, deforma, naBase, paraFora, perto, type Esp3d, type Parte, type Peca } from './modelo';
import { FRAG } from './sombreador';

export type Camada = 'corpo' | 'orgaos' | 'ossos' | 'pontos';
export type Vista = 'esquerdo' | 'direito' | 'frente' | 'cima';
export interface NaCena { id: string; p: Ponto; forca: number }
interface Na { x: number; y: number }
export interface Ouvinte {
  toque: (p: Ponto, na: Na) => void;
  orgao: (k: string, na: Na) => void;
  sobre: (s: { p: Ponto | null; o: string | null; x: number; y: number } | null) => void;
  quadro: () => void;
}
/** Onde o corte para: fora da cauda, na paleta e no focinho. */
export const FECHADO = -0.9;
export const ABERTO = 0.72;
const CORTE: Record<Camada, number> = { corpo: FECHADO, pontos: FECHADO, orgaos: 0.3, ossos: ABERTO };
const GIRO: Record<Vista, [number, number]> = { esquerdo: [-1.2, 0.1], direito: [1.2, 0.1], frente: [-0.12, 0.08], cima: [-Math.PI / 2, 1.42] };
const T = Math.tan(0.21);
const UNI = ['uP', 'uM', 'uS', 'uI', 'uN', 'uH', 'uT', 'uTipo', 'uSel', 'uApaga', 'uCor', 'uVe', 'uCorte', 'uFundo', 'uGato'] as const;
const PELO: Record<Esp3d, Ponto> = { cao: [0.93, 0.85, 0.74], gato: [0.88, 0.85, 0.81] };

export class Cena {
  readonly tela = document.createElement('canvas');
  #gl: WebGL2RenderingContext | null;
  #u = {} as Record<(typeof UNI)[number], WebGLUniformLocation | null>;
  #esp: Esp3d;
  #ouve: Ouvinte;
  #pecas = new Map<string, Peca>();
  #placa = new Map<string, NaPlaca>();
  /** Com que nota e porte cada peça foi moldada por último. */
  #feita = new Map<string, string>();
  #marcas: (NaCena & { i: number })[] = [];
  /** De que ponto da pele é cada lugar escrito na tela. A base não muda, e procurar custa a pele inteira: uma vez basta. */
  #lugar = new Map<string, number>();
  #forca = new Map<string, number>();
  #apaga = new Map<string, number>();
  #camada: Camada = 'corpo';
  #escolhida: string | null = null;
  #orgao: string | null = null;
  #nota = 5;
  #notaA = 5;
  #porte = 0;
  #porteA = 0;
  #corte = FECHADO;
  #corteA = FECHADO;
  #g = -1.2;
  #gA = -1.2;
  #vel = 0;
  #preso = false;
  #inc = 0.1;
  #incA = 0.1;
  #longe = 4;
  /** Zoom: 1 mostra o animal inteiro. */
  #z = 1;
  #zA = 1;
  #foco: Ponto = [0, 0.48, -0.06];
  #focoA: Ponto = [0, 0.48, -0.06];
  #meio: Ponto = [0, 0.48, -0.06];
  #hov: Ponto | null = null;
  #hovO: string | null = null;
  #hv = 0;
  #hp: Ponto = [0, 9, 0];
  #rel = 0;
  #ate = 0;
  #ult = 0;
  #raf = 0;
  #fim = false;
  #M: M4 | null = null;
  #P: M4 | null = null;
  #olho = new ResizeObserver(() => this.acorda(400));
  #vista: IntersectionObserver;
  #aparece = true;

  constructor(esp: Esp3d, ouve: Ouvinte) {
    this.#esp = esp;
    this.#ouve = ouve;
    const c = this.tela;
    c.style.cssText = 'display:block;width:100%;height:100%;touch-action:pan-y;outline-offset:-2px;border-radius:14px';
    c.tabIndex = 0;
    c.setAttribute('role', 'application');
    c.setAttribute('aria-label', `${esp === 'cao' ? 'Cão' : 'Gato'} em 3D. Setas giram, mais e menos aproximam. Para marcar sem o mouse, use Escolher na lista.`);
    this.#gl = c.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true });
    this.#vista = new IntersectionObserver((e) => {
      this.#aparece = e.at(-1)?.isIntersecting ?? true;
      if (this.#aparece) this.acorda(800);
    });
    this.tela.addEventListener('acorda', () => this.acorda(60));
    this.#gestos();
  }
  get serve(): boolean {
    return this.#gl !== null;
  }
  get inteiroAgora(): boolean {
    return this.#z > 0.9;
  }
  async liga(nota: number, porte: number): Promise<void> {
    const gl = this.#gl;
    if (!gl) throw new Error('sem 3d');
    this.#u = programa(gl, VERT, FRAG, UNI);
    this.#nota = this.#notaA = nota;
    this.#porte = this.#porteA = porte;
    await this.#traz('pele');
    if (this.#fim) return;
    // Chega de lado e vira um pouco para quem olha.
    if (!parado()) this.#g = this.#gA - 0.9;
    this.acorda(3000);
  }
  async #traz(p: Parte): Promise<void> {
    for (const [k, m] of await busca(this.#esp, p)) this.#pecas.set(k, m);
    this.acorda();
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
  acorda(ms = 2600): void {
    if (this.#fim) return;
    this.#ate = Math.max(this.#ate, performance.now() + ms);
    if (!this.#raf) {
      this.#ult = performance.now();
      this.#raf = requestAnimationFrame(() => this.#quadro());
    }
  }

  marcas(m: NaCena[]): void {
    const pele = this.#pecas.get('pele');
    if (!pele) return;
    this.#marcas = m.slice(0, 10).map((x) => ({ ...x, i: perto(pele, x.p) }));
    // A marca que saiu leva a força dela: se voltar, nasce de novo.
    for (const id of this.#forca.keys()) if (!m.some((x) => x.id === id)) this.#forca.delete(id);
    this.acorda();
  }
  /** `ja` é o arrasto: o corpo acompanha a mão, sem atraso. */
  nota(n: number, ja = false): void {
    this.#notaA = n;
    if (ja) this.#nota = n;
    this.acorda();
  }
  porte(p: number): void {
    this.#porteA = p;
    this.acorda();
  }
  async camada(c: Camada): Promise<void> {
    this.#camada = c;
    this.#hovO = null;
    // Coração, baço e estômago ficam do lado esquerdo: é por ali que se abre.
    if (c === 'orgaos' || c === 'ossos') await Promise.all([this.#traz('ossos'), c === 'orgaos' ? this.#traz('orgaos') : null]);
    if (this.#camada === c) this.corte(CORTE[c]);
  }
  corte(v: number): void {
    this.#corteA = v;
    this.acorda();
  }
  vista(v: Vista): void {
    const [g, i] = GIRO[v];
    this.inteiro();
    this.vira(g);
    this.#incA = i;
  }
  vira(g: number): void {
    let d = (g - this.#gA) % (Math.PI * 2);
    if (d > Math.PI) d -= Math.PI * 2;
    if (d < -Math.PI) d += Math.PI * 2;
    this.#gA += d;
    this.#vel = 0;
    this.acorda();
  }
  /** Chega perto de um ponto da base. `g` e `inc` são o melhor lado para ver, quando se sabe. `sobe` deixa lugar para a folha do celular. */
  mira(id: string | null, base: Ponto, g?: number, inc?: number, sobe = false): void {
    const pele = this.#pecas.get('pele');
    if (!pele) return;
    const i = perto(pele, base);
    const p = agora(pele, i);
    const n = paraFora(pele, i);
    this.#escolhida = id;
    this.#larga();
    this.vira(g ?? (Math.abs(n[0]) > 0.25 || Math.abs(p[0]) > 0.02 ? -Math.sign(n[0] || p[0]) * (p[2] < -0.3 ? 1.9 : 1.15) : p[2] > 0.3 ? -0.5 : -1.2));
    this.#incA = inc ?? Math.max(-0.35, Math.min(0.9, n[1] * 0.9));
    this.#zA = 0.55;
    this.#focoA = [p[0] * 0.4, p[1] - (sobe ? 0.16 : 0), p[2]];
  }
  miraOrgao(k: string | null): void {
    this.#orgao = k;
    const m = k ? this.#pecas.get(k) : null;
    if (!m) return this.inteiro();
    this.vira(k === 'figado' ? 1.15 : -1.15);
    this.#incA = 0.12;
    this.#zA = 0.55;
    this.#focoA = [...m.centro];
  }
  inteiro(): void {
    this.#escolhida = this.#orgao = null;
    this.#larga();
    this.#focoA = this.#meio;
    this.#zA = 1;
    // Quem viu de baixo volta à altura do olho.
    this.#incA = Math.max(0.1, this.#incA);
    this.acorda();
  }
  /** Tira o destaque do ponteiro. A janela que fecha leva o botão embora sem avisar que o mouse saiu dele. */
  #larga(): void {
    this.#hov = this.#hovO = null;
  }
  zoom(f: number): void {
    this.#zA = Math.max(0.28, Math.min(1, this.#zA * f));
    if (this.#zA > 0.92) this.#focoA = this.#meio;
    this.acorda();
  }
  espia(base: Ponto | null, o: string | null = null): void {
    const pele = this.#pecas.get('pele');
    this.#hov = base && pele ? agora(pele, perto(pele, base)) : null;
    this.#hovO = o;
    if (base && base[0]) this.vira(base[0] < 0 ? 1.2 : -1.2);
    this.acorda(1400);
  }

  /** Um ponto do corpo como está agora: na tela, e se está virado para quem olha. */
  #tela(p: Ponto, n: Ponto): { x: number; y: number; frente: boolean } | null {
    if (!this.#M || !this.#P) return null;
    const a = poe(this.#M, ...p);
    const c = poe(this.#P, a[0], a[1], a[2]);
    const b = poe(this.#M, p[0] + n[0], p[1] + n[1], p[2] + n[2]);
    const olha = -(a[0] * (b[0] - a[0]) + a[1] * (b[1] - a[1]) + a[2] * (b[2] - a[2]));
    return { x: ((c[0] / c[3]) * 0.5 + 0.5) * this.tela.clientWidth, y: (0.5 - (c[1] / c[3]) * 0.5) * this.tela.clientHeight, frente: olha > 0 };
  }
  #onde(pele: Peca, base: Ponto): number {
    const k = base.join();
    let i = this.#lugar.get(k);
    if (i === undefined) this.#lugar.set(k, (i = perto(pele, base)));
    return i;
  }
  naTela(base: Ponto): { x: number; y: number; frente: boolean } | null {
    const pele = this.#pecas.get('pele');
    if (!pele) return null;
    const i = this.#onde(pele, base);
    return this.#tela(agora(pele, i), paraFora(pele, i));
  }
  orgaoNaTela(k: string): { x: number; y: number; frente: boolean } | null {
    const m = this.#pecas.get(k);
    return m ? this.#tela(m.centro, [0, 0, 0.01]) : null;
  }
  /** A pega do escore mora no contorno: na barriga quando se vê de lado, no flanco quando se vê de cima. `dx` e `dy` dizem para onde é engordar. */
  pega(): { x: number; y: number; dx: number; dy: number } | null {
    const pele = this.#pecas.get('pele');
    if (!pele || !this.#M) return null;
    const cao = this.#esp === 'cao';
    const cima = this.#inc > 0.75;
    const base: Ponto = cima ? [0.075, 0.55, cao ? -0.16 : -0.13] : [0, cao ? 0.41 : 0.26, cao ? -0.14 : -0.13];
    const i = this.#onde(pele, base);
    const p = agora(pele, i);
    const n: Ponto = cima ? [1, 0, 0] : [0, -1, 0];
    const a = this.#tela(p, n);
    const b = this.#tela([p[0] + n[0] * 0.1, p[1] + n[1] * 0.1, p[2] + n[2] * 0.1], n);
    if (!a || !b) return null;
    const l = Math.hypot(b.x - a.x, b.y - a.y) || 1;
    return { x: a.x, y: a.y, dx: (b.x - a.x) / l, dy: (b.y - a.y) / l };
  }

  #acha(e: PointerEvent): { p: Ponto | null; o: string | null } | null {
    const r = this.tela.getBoundingClientRect();
    const pele = this.#pecas.get('pele');
    if (!this.#M || !r.width || !pele) return null;
    const x = (((e.clientX - r.left) / r.width) * 2 - 1) * T * (r.width / r.height);
    const y = (1 - ((e.clientY - r.top) / r.height) * 2) * T;
    const l = Math.hypot(x, y, 1);
    const o = volta(this.#M, 0, 0, 0);
    const d = volta(this.#M, x / l, y / l, -1 / l).map((v, i) => v - o[i]! || 1e-9) as Ponto;
    if (this.#camada === 'orgaos') {
      let m = 99;
      let k: string | null = null;
      for (const g of ORGAOS) {
        const c = this.#pecas.get(g.k);
        const s = c ? bate(c, o, d) : 0;
        if (s && s < m && o[2] + d[2] * s < this.#corte) {
          m = s;
          k = g.k;
        }
      }
      if (k) return { o: k, p: null };
    }
    const s = bate(pele, o, d);
    return s ? { o: null, p: naBase(pele, perto(pele, o.map((v, i) => v + d[i]! * s) as Ponto, true)) } : null;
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
      this.#ouve.sobre(null);
    });
    c.addEventListener('pointermove', (e) => {
      if (b) {
        const dx = e.clientX - b.x;
        const dy = e.clientY - b.y;
        b.m = Math.max(b.m, Math.hypot(dx, dy));
        if (b.m > 5) {
          const n = b.g + dx * 0.01;
          this.#vel = n - this.#gA;
          andou = e.timeStamp;
          this.#gA = this.#g = n;
          this.#incA = Math.max(-0.6, Math.min(1.45, b.i + dy * 0.006));
        }
        this.acorda();
      } else if (e.pointerType === 'mouse' && !espera) {
        espera = requestAnimationFrame(() => {
          espera = 0;
          const h = this.#acha(e);
          const pele = this.#pecas.get('pele');
          this.#hov = h?.p && pele ? agora(pele, perto(pele, h.p)) : null;
          this.#hovO = h?.o ?? null;
          c.style.cursor = h ? 'pointer' : 'grab';
          const r = c.getBoundingClientRect();
          this.#ouve.sobre(h && { ...h, x: e.clientX - r.left, y: e.clientY - r.top });
          this.acorda(500);
        });
      }
    });
    const solta = (e: PointerEvent): void => {
      const toque = b && b.m <= 5 && e.type === 'pointerup';
      b = null;
      this.#preso = false;
      if (e.timeStamp - andou > 90) this.#vel = 0;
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
      this.acorda(500);
    });
    c.addEventListener('keydown', (e) => {
      const g = { ArrowLeft: -0.35, ArrowRight: 0.35 }[e.key];
      const i = { ArrowUp: 0.25, ArrowDown: -0.25 }[e.key];
      if (g || i) {
        e.preventDefault();
        this.#gA += g ?? 0;
        this.#incA = Math.max(-0.6, Math.min(1.45, this.#incA + (i ?? 0)));
        this.acorda();
      } else if (e.key === '+' || e.key === '=') this.zoom(1 / 1.3);
      else if (e.key === '-') this.zoom(1.3);
    });
  }

  /** A peça na placa, moldada para a nota e o porte de agora. Só refaz quando um dos dois mudou. */
  #naPlaca(nome: string, tipo: number): NaPlaca | null {
    const m = this.#pecas.get(nome);
    const gl = this.#gl;
    if (!m || !gl) return null;
    const usa = m.notas || tipo === 2 ? this.#nota : 5;
    const chave = `${usa.toFixed(3)}|${this.#porte.toFixed(3)}`;
    const muda = this.#feita.get(nome) !== chave;
    if (muda) {
      deforma(m, usa, this.#porte, this.#esp, tipo === 2);
      this.#feita.set(nome, chave);
    }
    let r = this.#placa.get(nome);
    if (!r) this.#placa.set(nome, (r = sobe(gl, m)));
    else if (muda) {
      gl.bindVertexArray(r.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.getVertexAttrib(0, gl.VERTEX_ATTRIB_ARRAY_BUFFER_BINDING) as WebGLBuffer);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, m.V);
    }
    return r;
  }

  #quadro(): void {
    this.#raf = 0;
    const gl = this.#gl;
    const c = this.tela;
    const corpo = this.#pecas.get('pele');
    if (this.#fim || !gl || !corpo || !this.#aparece || document.hidden) return;
    const tam = ajusta(c);
    if (!tam) return;
    const { w, h } = tam;
    const t = performance.now();
    const dt = Math.min(0.05, (t - this.#ult) / 1000);
    this.#ult = t;
    const calmo = parado();
    const k = calmo ? 1 : 1 - Math.exp(-dt * 7);
    const chega = (a: number, b: number, f = k): number => (Math.abs(b - a) < 0.002 ? b : a + (b - a) * f);
    if (!this.#preso && Math.abs(this.#vel) > 0.0004) {
      this.#gA += this.#vel;
      this.#vel *= Math.exp(-dt * 4.5);
    }
    this.#nota = chega(this.#nota, this.#notaA);
    this.#porte = chega(this.#porte, this.#porteA);
    this.#corte = chega(this.#corte, this.#corteA, calmo ? 1 : 1 - Math.exp(-dt * 4));
    const pele = this.#naPlaca('pele', 0)!;
    const [lo, hi] = [corpo.min, corpo.max];
    this.#meio = [0, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2];
    if (this.#zA === 1) this.#focoA = this.#meio;
    // O animal inteiro cabe em qualquer giro: o comprimento manda na coluna estreita, a altura na larga.
    this.#longe = Math.max(((hi[1] - lo[1]) / 2) * 1.22, (((hi[2] - lo[2]) / 2) * 1.13) / (w / h)) / T + 0.12;
    this.#g += (this.#gA - this.#g) * k;
    this.#inc += (this.#incA - this.#inc) * k;
    this.#z += (this.#zA - this.#z) * k;
    for (const i of [0, 1, 2] as const) this.#foco[i] += (this.#focoA[i] - this.#foco[i]) * k;
    this.#hv += ((this.#hov ? 1 : 0) - this.#hv) * k;
    this.#rel += dt;

    const u = this.#u;
    gl.viewport(0, 0, c.width, c.height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const P = (this.#P = persp(0.42, w / h, 0.2, 24));
    const M = (this.#M = mul(move(0, 0, -this.#longe * this.#z), mul(giraX(this.#inc), mul(giraY(this.#g), move(-this.#foco[0], -this.#foco[1], -this.#foco[2])))));
    gl.uniformMatrix4fv(u.uP, false, P);
    const lugares = new Float32Array(40);
    const forcas = new Float32Array(10);
    let sel = -1;
    this.#marcas.forEach((m, i) => {
      const antes = this.#forca.get(m.id) ?? 0;
      const v = antes + (m.forca / 10 - antes) * k;
      this.#forca.set(m.id, v);
      lugares.set([...agora(corpo, m.i), 0.026 + v * 0.034], i * 4);
      forcas[i] = v;
      if (m.id === this.#escolhida) sel = i;
    });
    gl.uniform4fv(u.uS, lugares);
    gl.uniform1fv(u.uI, forcas);
    gl.uniform1i(u.uN, this.#marcas.length);
    gl.uniform1f(u.uSel, sel);
    gl.uniform1f(u.uT, this.#rel);
    gl.uniform1f(u.uCorte, this.#corte);
    gl.uniform1f(u.uGato, this.#esp === 'gato' ? 1 : 0);
    gl.uniform1f(u.uFundo, 0);
    if (this.#hov) this.#hp = this.#hov;
    // Sem ponteiro em cima, o destaque vai para longe do corpo: nenhum pingo fica no pelo.
    else if (this.#hv < 0.12) this.#hp = [0, 9, 0];
    gl.uniform4f(u.uH, ...this.#hp, 0.008 + 0.04 * this.#hv);

    // A sombra no chão é o próprio animal achatado: o tom mais forte vence, e onde o pé pisa fica mais escuro.
    if (this.#inc > 0.02) {
      gl.uniform1f(u.uFundo, 2);
      gl.disable(gl.CULL_FACE);
      gl.disable(gl.DEPTH_TEST);
      gl.blendEquation(gl.MAX);
      gl.bindVertexArray(pele.vao);
      gl.uniformMatrix4fv(u.uM, false, mul(M, new Float32Array([1, 0, 0, 0, -0.12, 0, -0.16, 0, 0, 0, 1, 0, 0, lo[1], 0, 1])));
      gl.drawElements(gl.TRIANGLES, pele.n, gl.UNSIGNED_INT, 0);
      gl.blendEquation(gl.FUNC_ADD);
      gl.enable(gl.DEPTH_TEST);
      gl.enable(gl.CULL_FACE);
      gl.uniform1f(u.uFundo, 0);
    }
    const bota = (nome: string, tipo: number, cor: Ponto, apaga = 0, mat: M4 = M): void => {
      const m = this.#naPlaca(nome, tipo);
      if (!m) return;
      gl.uniform1f(u.uTipo, tipo);
      gl.uniform3fv(u.uCor, cor);
      gl.uniform1f(u.uApaga, apaga);
      gl.uniform1f(u.uVe, 1);
      gl.bindVertexArray(m.vao);
      gl.uniformMatrix4fv(u.uM, false, mat);
      gl.depthMask(apaga < 0.5);
      gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0);
      gl.depthMask(true);
    };
    const pulsa = (o: string): M4 => {
      let e = o === (this.#hovO ?? this.#orgao) ? 1.03 : 1;
      if (!calmo && o === 'coracao') {
        const f = (this.#rel * 1.6) % 1;
        e *= 1 + 0.045 * Math.exp(-f * 9) + 0.03 * Math.exp(-Math.abs(f - 0.24) * 16);
      }
      const q = this.#pecas.get(o)?.centro;
      return e === 1 || !q ? M : mul(M, mul(move(...q), mul(escala(e), move(-q[0], -q[1], -q[2]))));
    };
    if (this.#corte > FECHADO + 0.02) {
      const orgaos = this.#camada === 'orgaos';
      if (orgaos) {
        const l = ORGAOS.map((o) => {
          // O pulmão envolve o coração: em repouso ele já fica um pouco translúcido.
          const alvo = this.#orgao ? (o.k === this.#orgao ? 0 : 0.96) : this.#hovO && this.#hovO !== o.k ? 0.3 : 0;
          const antes = this.#apaga.get(o.k) ?? 0;
          const v = antes + (alvo - antes) * k;
          this.#apaga.set(o.k, v);
          return { o, v };
        }).sort((a, b) => a.v - b.v);
        for (const { o, v } of l) bota(o.k, 2, o.cor, v, pulsa(o.k));
      }
      bota('ossos', 1, [1, 1, 1], orgaos ? 0.93 : 0);
    }
    bota('nariz', 3, this.#esp === 'gato' ? [0.66, 0.44, 0.41] : [0.17, 0.14, 0.14]);
    bota('olhos', 4, this.#esp === 'gato' ? [0.86, 0.62, 0.2] : [0.22, 0.13, 0.08]);
    // Primeiro só a profundidade do que está fechado, depois a cor: o pelo não mostra o lado de trás dele mesmo.
    gl.uniform1f(u.uTipo, 0);
    gl.uniform3fv(u.uCor, PELO[this.#esp]);
    gl.uniform1f(u.uVe, 1);
    gl.bindVertexArray(pele.vao);
    gl.uniformMatrix4fv(u.uM, false, M);
    gl.uniform1f(u.uFundo, 1);
    gl.colorMask(false, false, false, false);
    gl.drawElements(gl.TRIANGLES, pele.n, gl.UNSIGNED_INT, 0);
    gl.colorMask(true, true, true, true);
    gl.uniform1f(u.uFundo, 0);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(false);
    gl.drawElements(gl.TRIANGLES, pele.n, gl.UNSIGNED_INT, 0);
    gl.depthMask(true);
    gl.depthFunc(gl.LESS);
    this.#ouve.quadro();
    // Quem mostra a peça no vídeo copia o quadro agora: depois disto o navegador o apaga.
    this.tela.dispatchEvent(new Event('desenhou'));
    if (t < this.#ate) this.#raf = requestAnimationFrame(() => this.#quadro());
  }
}
