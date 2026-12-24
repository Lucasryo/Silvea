/** Desenha um quadro do site. Quem decide o que aparece é `roteiro.ts`; aqui só há placa de vídeo. */
import type { Ponto } from '../corpo/dados';
import { giraX, giraY, move, mul, persp, type M4 } from '../corpo/matriz';
import type { Forma } from './pecas';
import { giraZ, type Desenho, type Risco } from './roteiro';
import { FRAG, FRAG_BRILHO, FRAG_FIM, FRAG_RISCO, VERT, VERT_RISCO, VERT_TELA } from './sombra';

export interface Quadro {
  gota: { p: Ponto; e: number; mole: number; corta: number; ve: number };
  desenhos: Desenho[];
  riscos: Risco[];
  luz: number;
  /** Quanto o âmbar já encheu a tela, de baixo para cima. */
  nivel: number;
  /** De que lado está o texto (0 é embaixo) e quanto a cena se apaga ali. */
  veu: [number, number];
  T: number;
  mx: number;
  my: number;
}
interface Peca { va: WebGLVertexArrayObject; vb: WebGLBuffer; n: number }
export interface Palco { poe(nome: string, f: Forma): void; tem(nome: string): boolean; mede(largura: number, altura: number, nitido: number): void; pinta(q: Quadro): void }

export const OLHO: Ponto = [0, 0, 6.4];
const CAMPO = (30 * Math.PI) / 180;
/** Meia altura do que a câmera vê no plano da peça. */
export const MEIA = OLHO[2] * Math.tan(CAMPO / 2);
const TOMBO = (-42 * Math.PI) / 180;

export function monta(tela: HTMLCanvasElement): Palco | null {
  const gl = tela.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'high-performance' });
  if (!gl) return null;
  const programa = (v: string, f: string): { p: WebGLProgram; u: Record<string, WebGLUniformLocation | null> } => {
    const p = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) {
      const h = gl.createShader(t)!;
      gl.shaderSource(h, s);
      gl.compileShader(h);
      gl.attachShader(p, h);
      if (!gl.getShaderParameter(h, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(h) ?? 'sombra');
    }
    ['p', 'n', 'o'].forEach((k, i) => gl.bindAttribLocation(p, i, k));
    gl.linkProgram(p);
    const u: Record<string, WebGLUniformLocation | null> = {};
    for (let i = 0; i < (gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS) as number); i++) {
      const k = gl.getActiveUniform(p, i)!.name;
      u[k] = gl.getUniformLocation(p, k);
    }
    return { p, u };
  };
  const obra = programa(VERT, FRAG);
  const risco = programa(VERT_RISCO, FRAG_RISCO);
  const brilho = programa(VERT_TELA, FRAG_BRILHO);
  const fim = programa(VERT_TELA, FRAG_FIM);
  const pecas = new Map<string, Peca>();
  const vazio = gl.createVertexArray();
  const riscoVa = gl.createVertexArray();
  const riscoVb = gl.createBuffer();
  gl.bindVertexArray(riscoVa);
  gl.bindBuffer(gl.ARRAY_BUFFER, riscoVb);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);

  let L = 0;
  let A = 0;
  let cheio: WebGLFramebuffer | null = null;
  const guarda: (WebGLRenderbuffer | WebGLTexture)[] = [];
  let alvos: { f: WebGLFramebuffer; t: WebGLTexture; l: number; a: number }[] = [];
  function alvo(l: number, a: number): { f: WebGLFramebuffer; t: WebGLTexture; l: number; a: number } {
    const t = gl!.createTexture();
    gl!.bindTexture(gl!.TEXTURE_2D, t);
    gl!.texStorage2D(gl!.TEXTURE_2D, 1, gl!.RGBA8, l, a);
    for (const [k, v] of [[gl!.TEXTURE_MIN_FILTER, gl!.LINEAR], [gl!.TEXTURE_MAG_FILTER, gl!.LINEAR], [gl!.TEXTURE_WRAP_S, gl!.CLAMP_TO_EDGE], [gl!.TEXTURE_WRAP_T, gl!.CLAMP_TO_EDGE]] as const) gl!.texParameteri(gl!.TEXTURE_2D, k, v);
    const f = gl!.createFramebuffer();
    gl!.bindFramebuffer(gl!.FRAMEBUFFER, f);
    gl!.framebufferTexture2D(gl!.FRAMEBUFFER, gl!.COLOR_ATTACHMENT0, gl!.TEXTURE_2D, t, 0);
    return { f, t, l, a };
  }
  const inclina = (): Float32Array => {
    const m = giraZ(TOMBO);
    return new Float32Array([m[0]!, m[1]!, m[2]!, m[4]!, m[5]!, m[6]!, m[8]!, m[9]!, m[10]!]);
  };
  const INC = inclina();
  const RETO = giraZ(TOMBO);

  return {
    tem: (n) => pecas.has(n),
    poe(nome, f) {
      const ja = pecas.get(nome);
      if (ja) {
        gl.bindBuffer(gl.ARRAY_BUFFER, ja.vb);
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, f.V as Float32Array<ArrayBuffer>);
        return;
      }
      const va = gl.createVertexArray();
      gl.bindVertexArray(va);
      const vb = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vb);
      gl.bufferData(gl.ARRAY_BUFFER, f.V as Float32Array<ArrayBuffer>, nome === 'fio' ? gl.DYNAMIC_DRAW : gl.STATIC_DRAW);
      for (const [i, n, de] of [[0, 3, 0], [1, 3, 12], [2, 1, 24]] as const) {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, n, gl.FLOAT, false, 28, de);
      }
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, f.I as Uint32Array<ArrayBuffer>, gl.STATIC_DRAW);
      pecas.set(nome, { va, vb, n: f.I.length });
    },
    mede(l, a, nitido) {
      const [nl, na] = [Math.max(2, Math.round(l * nitido)), Math.max(2, Math.round(a * nitido))];
      if (nl === L && na === A) return;
      [L, A] = [nl, na];
      tela.width = L;
      tela.height = A;
      for (const x of guarda.splice(0)) if (x instanceof WebGLTexture) gl.deleteTexture(x); else gl.deleteRenderbuffer(x);
      for (const x of alvos) gl.deleteFramebuffer(x.f);
      gl.deleteFramebuffer(cheio);
      cheio = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, cheio);
      const lisa = Math.min(4, gl.getParameter(gl.MAX_SAMPLES) as number);
      for (const [formato, onde] of [[gl.RGBA8, gl.COLOR_ATTACHMENT0], [gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT]] as const) {
        const r = gl.createRenderbuffer();
        gl.bindRenderbuffer(gl.RENDERBUFFER, r);
        gl.renderbufferStorageMultisample(gl.RENDERBUFFER, lisa, formato, L, A);
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, onde, gl.RENDERBUFFER, r);
        guarda.push(r);
      }
      const [ml, ma] = [Math.max(2, L >> 2), Math.max(2, A >> 2)];
      alvos = [alvo(L, A), alvo(ml, ma), alvo(ml, ma)];
      guarda.push(...alvos.map((x) => x.t));
    },
    pinta(q) {
      if (!cheio || gl.isContextLost()) return;
      const P = persp(CAMPO, L / A, 0.3, 40);
      const V = move(-OLHO[0], -OLHO[1], -OLHO[2]);
      gl.bindFramebuffer(gl.FRAMEBUFFER, cheio);
      gl.viewport(0, 0, L, A);
      gl.clearColor(0, 0, 0, 1);
      gl.depthMask(true);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.enable(gl.DEPTH_TEST);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      const u = obra.u;
      gl.useProgram(obra.p);
      gl.uniformMatrix4fv(u['uP']!, false, P);
      gl.uniformMatrix4fv(u['uV']!, false, V);
      gl.uniformMatrix3fv(u['uInc']!, false, INC);
      gl.uniform3fv(u['uOlho']!, OLHO);
      gl.uniform1f(u['uT']!, q.T);
      gl.uniform1f(u['uLuz']!, q.luz);
      const { p, e } = q.gota;
      gl.uniform4f(u['uG']!, p[0], p[1], p[2], e);
      gl.uniform1f(u['uMole']!, q.gota.mole);
      const risca = (d: Desenho): void => {
        const x = pecas.get(d.q);
        if (!x) return;
        gl.uniformMatrix4fv(u['uM']!, false, d.m);
        gl.uniform3fv(u['uC']!, d.c ?? [0, 0, 0]);
        gl.uniform3fv(u['uCor']!, d.cor ?? [1, 1, 1]);
        gl.uniform1f(u['uF']!, d.f);
        gl.uniform1f(u['uMat']!, d.mat);
        gl.uniform1f(u['uVe']!, d.ve ?? 1);
        gl.uniform1f(u['uPulso']!, d.pulso ?? 0);
        gl.uniform1f(u['uCresce']!, d.cresce ?? 99);
        gl.uniform1f(u['uAgua']!, d.mat === 4 ? 1 : 0);
        gl.uniform1f(u['uVoz']!, d.voz ?? 0);
        gl.uniform4fv(u['uCorte']!, d.corte && Math.abs(d.corte[3]) < 80 ? d.corte : [0, 0, 0, 99]);
        gl.uniform2f(u['uFaixa']!, d.faixa?.[0] ?? 0, d.faixa?.[1] ?? 0);
        gl.uniform1f(u['uSome']!, d.faixa?.[2] ?? 1);
        gl.bindVertexArray(x.va);
        gl.drawElements(gl.TRIANGLES, x.n, gl.UNSIGNED_INT, 0);
      };
      if (q.gota.ve > 0.01) {
        const s = e * q.gota.ve;
        const g = mul(mul(mul(move(...p), giraX(q.my * 0.16)), giraY(q.mx * 0.5 + Math.sin(q.T * 0.45) * 0.22)), RETO);
        for (let i = 0; i < 12; i++) g[i] = g[i]! * s;
        gl.uniform4f(u['uG']!, p[0], p[1], p[2], s);
        risca({ q: 'gota', m: g as M4, mat: 1, f: q.gota.corta, pulso: 0.12 });
        gl.uniform4f(u['uG']!, p[0], p[1], p[2], e);
      }
      for (const d of q.desenhos) if (d.mat !== 2 && (d.ve ?? 1) > 0.003) risca(d);
      gl.depthMask(false);
      for (const d of q.desenhos) if (d.mat === 2) risca(d);
      if (q.riscos.length) {
        gl.disable(gl.DEPTH_TEST);
        gl.blendFunc(gl.ONE, gl.ONE);
        gl.useProgram(risco.p);
        gl.uniformMatrix4fv(risco.u['uP']!, false, P);
        gl.uniformMatrix4fv(risco.u['uV']!, false, V);
        gl.bindVertexArray(riscoVa);
        gl.bindBuffer(gl.ARRAY_BUFFER, riscoVb);
        const v: number[] = [];
        for (const { a, b, largo: w } of q.riscos) for (const [o, s] of [[a, -1], [a, 1], [b, -1], [b, -1], [a, 1], [b, 1]] as const) v.push(o[0] + w[0] * s, o[1] + w[1] * s, o[2] + w[2] * s, s);
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(v), gl.DYNAMIC_DRAW);
        q.riscos.forEach((r, i) => {
          gl.uniform4fv(risco.u['uTom']!, r.tom);
          gl.uniform1f(risco.u['uFino']!, r.fino);
          gl.drawArrays(gl.TRIANGLES, i * 6, 6);
        });
      }
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.BLEND);
      const [nitida, b1, b2] = alvos as [typeof alvos[0], typeof alvos[0], typeof alvos[0]];
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, cheio);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, nitida.f);
      gl.blitFramebuffer(0, 0, L, A, 0, 0, L, A, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.bindVertexArray(vazio);
      gl.useProgram(brilho.p);
      gl.activeTexture(gl.TEXTURE0);
      const borra = (de: typeof b1, para: typeof b1, x: number, y: number, so: number): void => {
        gl.bindFramebuffer(gl.FRAMEBUFFER, para.f);
        gl.viewport(0, 0, para.l, para.a);
        gl.bindTexture(gl.TEXTURE_2D, de.t);
        gl.uniform2f(brilho.u['uPasso']!, x / para.l, y / para.a);
        gl.uniform1f(brilho.u['uSo']!, so);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      };
      borra(nitida, b1, 1, 0, 1);
      borra(b1, b2, 0, 1, 0);
      borra(b2, b1, 2.6, 0, 0);
      borra(b1, b2, 0, 2.6, 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.viewport(0, 0, L, A);
      gl.useProgram(fim.p);
      gl.bindTexture(gl.TEXTURE_2D, nitida.t);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, b2.t);
      gl.uniform1i(fim.u['uA']!, 0);
      gl.uniform1i(fim.u['uB']!, 1);
      gl.uniform1f(fim.u['uT']!, q.T);
      gl.uniform1f(fim.u['uNivel']!, q.nivel);
      gl.uniform1f(fim.u['uAsp']!, L / A);
      gl.uniform1f(fim.u['uForca']!, 0.42);
      gl.uniform2f(fim.u['uVeu']!, ...q.veu);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.activeTexture(gl.TEXTURE0);
    },
  };
}
