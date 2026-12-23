/** Quem põe o corpo na tela: a placa de vídeo ou, sem ela, um desenho simples no mesmo lugar. */
import { mul, poe, type M4 } from '../../../corpo/matriz';
import { programa } from '../../../corpo/placa';
import { MEDIDAS, type Malha, type Medida } from './malha';
import { meioCaminho, PASSOS, type Quadro } from './quadro';

export interface Passagem { a: Quadro; b: Quadro; t: number }
export interface NaCena { quem: 0 | 1; M: M4; /** `cheio` é o corpo; `contorno` é a silhueta por trás; `sobra` é a mesma, cheia; `nevoa` é só a linha, por cima. */ como: 'cheio' | 'contorno' | 'sobra' | 'nevoa'; aneis: boolean }
export interface Pedido { P: M4; corpos: NaCena[]; anel: Record<Medida, { medido: boolean; luz: number }>; w: number; h: number }
export interface Pintor { poe(quem: 0 | 1, p: Passagem): void; pinta(p: Pedido): void; solta(): void }

const VERT = `#version 300 es
layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec3 o; layout(location=3) in vec3 p2; layout(location=4) in vec3 n2;
uniform mat4 uP, uM; uniform float uT, uTipo, uGrosso; uniform vec2 uTela; out vec3 vn, vw, vo; out vec2 vq;
void main(){
  vec3 q = mix(p, p2, uT), m = normalize(mix(n, n2, uT)); vo = o; vq = p.xz;
  if (uTipo < 1.5) { float roupa = max(smoothstep(.5, .62, o.y), smoothstep(.5, .62, o.z)); if (uTipo < .5) q += m * roupa * .0035; }
  vec4 w = uM * vec4(q, 1.); vw = w.xyz; vn = mat3(uM) * m; gl_Position = uP * w;
  if (uTipo > .5 && uTipo < 1.5) { vec2 d = vn.xy; gl_Position.xy += d / max(length(d), .001) * uGrosso * 2. / uTela * gl_Position.w; }
}`;
const FRAG = `#version 300 es
precision highp float; in vec3 vn, vw, vo; in vec2 vq; out vec4 cor; uniform float uTipo, uLuz, uMedido; uniform vec4 uCor;
void main(){
  if (uTipo > 3.5) { float r = length(vq) ; cor = vec4(.08, .08, .09, 1.) * uCor.a * pow(max(0., 1. - r), 1.8); return; }
  if (uTipo > .5 && uTipo < 1.5) { cor = vec4(uCor.rgb * uCor.a, uCor.a); return; }
  vec3 n = normalize(vn), v = normalize(-vw), l = normalize(vec3(-.55, .72, .72)), l2 = normalize(vec3(.85, .10, .30));
  if (uTipo > 1.5) {
    if (uMedido < .5 && fract(vo.x * 30.) > .55) discard;
    vec3 c = mix(vec3(.09, .094, .102), vec3(.976, .710, .169), uLuz); cor = vec4(c * (.86 + .14 * abs(n.z)), 1.); return;
  }
  float c = pow(clamp(dot(n, l) * .5 + .5, 0., 1.), 1.5), c2 = clamp(dot(n, l2), 0., 1.), ceu = n.y * .5 + .5, nv = clamp(dot(n, v), 0., 1.), ao = mix(.42, 1., vo.x);
  float a1 = fwidth(vo.y) * .8 + 1e-4, a2 = fwidth(vo.z) * .8 + 1e-4, reg = smoothstep(.5 - a1, .5 + a1, vo.y), sho = smoothstep(.5 - a2, .5 + a2, vo.z);
  vec3 tom = mix(mix(vec3(.885, .850, .820), vec3(.975, .972, .968), reg), vec3(.60, .605, .62), sho);
  float barra = max(reg * (1. - smoothstep(.0, .055, vo.y - .5)), sho * (1. - smoothstep(.0, .055, vo.z - .5)));
  tom *= 1. - barra * .10;
  float luz = .47 + .53 * c + .09 * ceu; vec3 b = tom * luz * mix(vec3(.70, .66, .65), vec3(1.), ao) + vec3(.045) * c2 * ao;
  b *= 1. - .30 * pow(1. - nv, 2.6);
  cor = vec4(clamp(b, 0., 1.), 1.);
}`;
const UNI = ['uP', 'uM', 'uT', 'uTipo', 'uGrosso', 'uTela', 'uLuz', 'uMedido', 'uCor'] as const;

interface Posto { vao: WebGLVertexArrayObject; fita: Record<Medida, WebGLVertexArrayObject>; bufs: Map<Quadro, { p: WebGLBuffer; n: WebGLBuffer; f: Record<Medida, WebGLBuffer> }>; t: number }

export class PintorGl implements Pintor {
  #gl: WebGL2RenderingContext;
  #u;
  #postos: [Posto, Posto];
  #m: Malha;
  #indices: WebGLBuffer;
  #daFita: WebGLBuffer;
  #arco: WebGLBuffer;
  #fixo: WebGLBuffer;
  #chao: WebGLVertexArrayObject;

  constructor(c: HTMLCanvasElement, m: Malha, fixo: Float32Array<ArrayBuffer>) {
    const gl = c.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true, stencil: true });
    if (!gl) throw new Error('sem 3d');
    this.#gl = gl;
    this.#m = m;
    this.#u = programa(gl, VERT, FRAG, UNI);
    const guarda = (alvo: number, v: ArrayBufferView<ArrayBuffer>): WebGLBuffer => {
      const b = gl.createBuffer()!;
      gl.bindBuffer(alvo, b);
      gl.bufferData(alvo, v, gl.STATIC_DRAW);
      return b;
    };
    gl.bindVertexArray(null);
    this.#indices = guarda(gl.ELEMENT_ARRAY_BUFFER, m.I);
    this.#fixo = guarda(gl.ARRAY_BUFFER, fixo);
    // A fita é uma tira em pé, com duas linhas de pontos.
    const I: number[] = [];
    const arco: number[] = [];
    for (let i = 0; i <= PASSOS; i++) {
      arco.push(i / PASSOS, 0, 0, i / PASSOS, 0, 0);
      const a = i * 2;
      if (i < PASSOS) I.push(a, a + 1, a + 2, a + 2, a + 1, a + 3);
    }
    this.#daFita = guarda(gl.ELEMENT_ARRAY_BUFFER, Uint32Array.from(I));
    this.#arco = guarda(gl.ARRAY_BUFFER, Float32Array.from(arco));
    const posto = (): Posto => ({ vao: gl.createVertexArray()!, fita: Object.fromEntries(MEDIDAS.map((k) => [k, gl.createVertexArray()!])) as Posto['fita'], bufs: new Map(), t: 1 });
    this.#postos = [posto(), posto()];
    this.#chao = gl.createVertexArray()!;
    gl.bindVertexArray(this.#chao);
    guarda(gl.ARRAY_BUFFER, Float32Array.from([-1, 0, -1, -1, 0, 1, 1, 0, -1, 1, 0, 1]));
    for (const i of [0, 3]) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, 3, gl.FLOAT, false, 0, 0);
    }
    gl.vertexAttrib3f(1, 0, 1, 0);
    gl.vertexAttrib3f(4, 0, 1, 0);
  }
  /** Sobe só o corpo que ainda não está na placa. Entre um e outro quem mistura é ela, sem conta aqui. */
  poe(quem: 0 | 1, { a, b, t }: Passagem): void {
    const gl = this.#gl;
    const s = this.#postos[quem];
    s.t = t;
    if (s.bufs.has(a) && s.bufs.has(b) && s.bufs.size <= 2 && [...s.bufs.keys()][0] === a) return;
    const antes = s.bufs;
    s.bufs = new Map();
    for (const q of [a, b]) {
      if (s.bufs.has(q)) continue;
      const sobe = (v: Float32Array<ArrayBuffer>): WebGLBuffer => {
        const x = gl.createBuffer()!;
        gl.bindBuffer(gl.ARRAY_BUFFER, x);
        gl.bufferData(gl.ARRAY_BUFFER, v, gl.STATIC_DRAW);
        return x;
      };
      gl.bindVertexArray(null);
      s.bufs.set(q, antes.get(q) ?? { p: sobe(q.V), n: sobe(q.N), f: Object.fromEntries(MEDIDAS.map((k) => [k, sobe(tira(q, k))])) as Record<Medida, WebGLBuffer> });
    }
    for (const [q, x] of antes) if (!s.bufs.has(q)) [x.p, x.n, ...Object.values(x.f)].forEach((y) => gl.deleteBuffer(y));
    const [x, y] = [s.bufs.get(a)!, s.bufs.get(b)!];
    const liga = (vao: WebGLVertexArrayObject, ind: WebGLBuffer, l: [number, WebGLBuffer, number, number][]): void => {
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ind);
      for (const [i, buf, passo, de] of l) {
        gl.bindBuffer(gl.ARRAY_BUFFER, buf);
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, 3, gl.FLOAT, false, passo, de);
      }
    };
    liga(s.vao, this.#indices, [[0, x.p, 0, 0], [1, x.n, 0, 0], [2, this.#fixo, 0, 0], [3, y.p, 0, 0], [4, y.n, 0, 0]]);
    for (const k of MEDIDAS) liga(s.fita[k], this.#daFita, [[0, x.f[k], 24, 0], [1, x.f[k], 24, 12], [2, this.#arco, 0, 0], [3, y.f[k], 24, 0], [4, y.f[k], 24, 12]]);
  }
  pinta({ P, corpos, anel, w, h }: Pedido): void {
    const gl = this.#gl;
    const u = this.#u;
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.clearColor(0, 0, 0, 0);
    gl.clearStencil(0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT);
    gl.uniformMatrix4fv(u.uP, false, P);
    gl.uniform2f(u.uTela, w, h);
    const corpo = (s: Posto): void => {
      gl.bindVertexArray(s.vao);
      gl.drawElements(gl.TRIANGLES, this.#m.I.length, gl.UNSIGNED_INT, 0);
    };
    /** Só a borda do corpo: primeiro marca onde ele está, depois pinta o que passa um pouco disso. */
    const silhueta = (s: Posto, cor: number[], fundo: number): void => {
      gl.disable(gl.DEPTH_TEST);
      gl.enable(gl.STENCIL_TEST);
      gl.clear(gl.STENCIL_BUFFER_BIT);
      gl.uniform1f(u.uTipo, 1);
      gl.uniform1f(u.uGrosso, 0);
      gl.stencilFunc(gl.ALWAYS, 1, 255);
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE);
      gl.colorMask(false, false, false, false);
      corpo(s);
      gl.colorMask(true, true, true, true);
      if (fundo) {
        gl.stencilFunc(gl.EQUAL, 1, 255);
        gl.stencilOp(gl.KEEP, gl.KEEP, gl.INCR);
        gl.uniform4f(u.uCor, cor[0]!, cor[1]!, cor[2]!, fundo);
        corpo(s);
      }
      gl.stencilFunc(gl.EQUAL, 0, 255);
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.INCR);
      gl.uniform1f(u.uGrosso, 1.2);
      gl.uniform4f(u.uCor, cor[0]!, cor[1]!, cor[2]!, cor[3]!);
      corpo(s);
      gl.disable(gl.STENCIL_TEST);
      gl.enable(gl.DEPTH_TEST);
    };
    for (const c of corpos) {
      const s = this.#postos[c.quem];
      gl.uniform1f(u.uT, s.t);
      gl.uniformMatrix4fv(u.uM, false, c.M);
      if (c.como === 'contorno') silhueta(s, [0.42, 0.43, 0.45, 0.9], 0.08);
      else if (c.como === 'sobra') silhueta(s, [0.42, 0.43, 0.45, 0], 0.42);
      else if (c.como === 'nevoa') silhueta(s, [0.42, 0.43, 0.45, 0.8], 0);
      else {
        // A sombra no chão vem antes, sem tapar nada.
        gl.uniform1f(u.uTipo, 4);
        gl.uniform4f(u.uCor, 0, 0, 0, 0.3);
        gl.depthMask(false);
        gl.disable(gl.CULL_FACE);
        gl.uniformMatrix4fv(u.uM, false, mul(c.M, new Float32Array([0.36, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0.27, 0, 0, -0.004, 0.03, 1])));
        gl.uniform1f(u.uT, 0);
        gl.bindVertexArray(this.#chao);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
        gl.depthMask(true);
        gl.enable(gl.CULL_FACE);
        gl.uniform1f(u.uT, s.t);
        gl.uniformMatrix4fv(u.uM, false, c.M);
        gl.uniform1f(u.uTipo, 0);
        corpo(s);
      }
      if (!c.aneis) continue;
      gl.disable(gl.CULL_FACE);
      gl.uniform1f(u.uTipo, 2);
      for (const k of MEDIDAS) {
        gl.uniform1f(u.uLuz, anel[k].luz);
        gl.uniform1f(u.uMedido, anel[k].medido ? 1 : 0);
        gl.bindVertexArray(s.fita[k]);
        gl.drawElements(gl.TRIANGLES, PASSOS * 6, gl.UNSIGNED_INT, 0);
      }
      gl.enable(gl.CULL_FACE);
    }
  }
  solta(): void {
    this.#gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}
/** A fita como tira: em cada passo, um ponto acima e um abaixo, com a direção para fora. */
function tira(q: Quadro, k: Medida): Float32Array<ArrayBuffer> {
  const { p, normal: n, centro: c } = q.fita[k];
  const r = new Float32Array((PASSOS + 1) * 12);
  const meia = k === 'cintura' || k === 'quadril' ? 0.0065 : 0.005;
  for (let i = 0; i <= PASSOS; i++) {
    const j = (i % PASSOS) * 3;
    const d = [p[j]! - c[0], p[j + 1]! - c[1], p[j + 2]! - c[2]];
    const l = Math.hypot(...d);
    for (const [s, de] of [[1, 0], [-1, 6]] as const) for (let x = 0; x < 3; x++) {
      r[i * 12 + de + x] = p[j + x]! + n[x]! * meia * s;
      r[i * 12 + de + 3 + x] = d[x]! / l;
    }
  }
  return r;
}

/** Sem WebGL: os mesmos corpos, pintados do fundo para a frente, triângulo a triângulo. */
export class PintorSimples implements Pintor {
  #c: CanvasRenderingContext2D;
  #m: Malha;
  #fixo: Float32Array;
  #p: [Passagem | null, Passagem | null] = [null, null];
  constructor(c: HTMLCanvasElement, m: Malha, fixo: Float32Array) {
    this.#c = c.getContext('2d')!;
    this.#m = m;
    this.#fixo = fixo;
  }
  poe(quem: 0 | 1, p: Passagem): void {
    this.#p[quem] = p;
  }
  pinta({ P, corpos, anel, w, h }: Pedido): void {
    const c = this.#c;
    const d = c.canvas.width / w;
    c.setTransform(d, 0, 0, d, 0, 0);
    c.clearRect(0, 0, w, h);
    c.lineJoin = 'round';
    const { G } = this.#m;
    for (const x of corpos) {
      const s = this.#p[x.quem];
      if (!s) continue;
      const q = meioCaminho(s.a, s.b, s.t);
      const n = this.#m.n;
      const T = new Float32Array(n * 3);
      const M = mul(P, x.M);
      for (let i = 0; i < n; i++) {
        const a = poe(M, q.V[i * 3]!, q.V[i * 3 + 1]!, q.V[i * 3 + 2]!);
        T[i * 3] = ((a[0] / a[3]) * 0.5 + 0.5) * w;
        T[i * 3 + 1] = (0.5 - (a[1] / a[3]) * 0.5) * h;
        T[i * 3 + 2] = a[3];
      }
      const f: { i: number; z: number }[] = [];
      for (let i = 0; i < G.length; i += 3) {
        const [a, b, e] = [G[i]! * 3, G[i + 1]! * 3, G[i + 2]! * 3];
        if ((T[b]! - T[a]!) * (T[e + 1]! - T[a + 1]!) - (T[b + 1]! - T[a + 1]!) * (T[e]! - T[a]!) < 0) f.push({ i, z: T[a + 2]! + T[b + 2]! + T[e + 2]! });
      }
      f.sort((a, b) => b.z - a.z);
      const tri = (i: number): void => {
        for (const [k, o] of [G[i]!, G[i + 1]!, G[i + 2]!].entries()) c[k ? 'lineTo' : 'moveTo'](T[o * 3]!, T[o * 3 + 1]!);
        c.closePath();
      };
      if (x.como !== 'cheio') {
        // Risca por fora e limpa por dentro: sobra a borda.
        c.beginPath();
        for (const t of f) tri(t.i);
        c.strokeStyle = '#6c6e72';
        c.lineWidth = 3.5;
        c.stroke();
        c.globalCompositeOperation = 'destination-out';
        c.fill();
        c.lineWidth = 0.8;
        c.stroke();
        c.globalCompositeOperation = 'source-over';
        continue;
      }
      const fita = (frente: boolean): void => {
        if (!x.aneis) return;
        for (const k of MEDIDAS) {
          const { p, centro } = q.fita[k];
          const meio = poe(x.M, ...centro)[2];
          c.strokeStyle = anel[k].luz > 0.5 ? '#f9b52b' : '#17181a';
          c.lineWidth = anel[k].luz > 0.5 ? 4 : 2.6;
          c.setLineDash(anel[k].medido ? [] : [5, 4]);
          c.beginPath();
          let aberto = false;
          for (let i = 0; i <= PASSOS; i++) {
            const j = (i % PASSOS) * 3;
            const v = [p[j]!, p[j + 1]!, p[j + 2]!] as const;
            if (poe(x.M, ...v)[2] > meio !== frente) {
              aberto = false;
              continue;
            }
            const a = poe(M, ...v);
            c[aberto ? 'lineTo' : 'moveTo'](((a[0] / a[3]) * 0.5 + 0.5) * w, (0.5 - (a[1] / a[3]) * 0.5) * h);
            aberto = true;
          }
          c.stroke();
        }
        c.setLineDash([]);
      };
      c.lineWidth = 0.7;
      for (const { i } of f) {
        const [a, b, e] = [G[i]!, G[i + 1]!, G[i + 2]!];
        const o = (k: number): number => (this.#fixo[a * 3 + k]! + this.#fixo[b * 3 + k]! + this.#fixo[e * 3 + k]!) / 3;
        const v = [0, 1, 2].map((k) => q.N[a * 3 + k]! + q.N[b * 3 + k]! + q.N[e * 3 + k]!);
        const g = [0, 1, 2].map((r) => x.M[r]! * v[0]! + x.M[4 + r]! * v[1]! + x.M[8 + r]! * v[2]!);
        const l = Math.max(0, (g[0]! * -0.48 + g[1]! * 0.62 + g[2]! * 0.62) / 6 + 0.5) ** 1.4;
        const luz = (0.46 + 0.58 * l) * (0.72 + 0.28 * o(0));
        // A roupa corta o triângulo na costura: sem isso a barra sai serrilhada.
        const inteira = [2, 1].find((k) => [a, b, e].every((x) => this.#fixo[x * 3 + k]! > 0.5)) ?? 0;
        for (const [k, tom] of [[0, [204, 198, 191]], [1, [249, 248, 247]], [2, [153, 154, 158]]] as const) {
          const l = [a, b, e];
          const veste = l.map((x) => (k ? this.#fixo[x * 3 + k]! - 0.5 : 1));
          if (k < inteira || veste.every((x) => x <= 0)) continue;
          c.fillStyle = c.strokeStyle = `rgb(${tom.map((t) => Math.min(255, Math.round(t * luz))).join()})`;
          c.beginPath();
          let ja = false;
          const ponto = (x: number, y: number): void => {
            c[ja ? 'lineTo' : 'moveTo'](x, y);
            ja = true;
          };
          for (let j = 0; j < 3; j++) {
            const [p1, p2, v1, v2] = [l[j]! * 3, l[(j + 1) % 3]! * 3, veste[j]!, veste[(j + 1) % 3]!];
            if (v1 > 0) ponto(T[p1]!, T[p1 + 1]!);
            if (v1 > 0 !== v2 > 0) {
              const u = v1 / (v1 - v2);
              ponto(T[p1]! + (T[p2]! - T[p1]!) * u, T[p1 + 1]! + (T[p2 + 1]! - T[p1 + 1]!) * u);
            }
          }
          c.closePath();
          c.fill();
          c.stroke();
        }
      }
      fita(true);
    }
  }
  solta(): void {}
}
