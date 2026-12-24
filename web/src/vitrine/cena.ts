/** Desenha um quadro do site. Quem decide o que aparece é `roteiro.ts`; aqui só há placa de vídeo. */
import type { Ponto } from '../corpo/dados';
import { escala, giraX, giraY, move, mul, persp, type M4 } from '../corpo/matriz';
import type { Forma } from './gota';
import { FRAG, FRAG_BRILHO, FRAG_FIM, FRAG_FOTO, VERT, VERT_FOTO, VERT_TELA } from './sombra';

export interface Foto {
  /** Os dois quadros vizinhos e quanto já passou de um para o outro. */
  a: string;
  b: string;
  mix: number;
  /** O caminho de um ao outro e o maior passo dele. Sem caminho, os dois só se misturam. */
  vai?: string;
  passo?: number;
  p: Ponto;
  /** Meio lado do quadrado, no mundo. */
  e: number;
  raio: number;
  redonda: number;
  ve: number;
  pulso?: number;
  /** Recortada: tem fundo transparente e passa na frente ou atrás da gota. */
  solta?: boolean;
}
export interface Quadro {
  gota: { p: Ponto; e: number; mole: number; corta: number; ve: number; /** Quanto ela ainda ilumina em volta. */ luz: number };
  fotos: Foto[];
  /** De que lado está o texto (0 é embaixo) e quanto a cena se apaga ali. */
  veu: [number, number];
  T: number;
  mx: number;
  my: number;
}
export interface Palco { gota(f: Forma): void; sobe(chave: string, b: ImageBitmap): void; desce(chave: string): void; tem(chave: string): boolean; mede(largura: number, altura: number, nitido: number): void; pinta(q: Quadro): void }

export const OLHO: Ponto = [0, 0, 6.4];
const CAMPO = (30 * Math.PI) / 180;
/** Meia altura do que a câmera vê no plano da peça. */
export const MEIA = OLHO[2] * Math.tan(CAMPO / 2);
const TOMBO = (-42 * Math.PI) / 180;
function giraZ(a: number): M4 {
  const [c, s] = [Math.cos(a), Math.sin(a)];
  return new Float32Array([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
}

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
  const foto = programa(VERT_FOTO, FRAG_FOTO);
  const brilho = programa(VERT_TELA, FRAG_BRILHO);
  const fim = programa(VERT_TELA, FRAG_FIM);
  let gota: { va: WebGLVertexArrayObject; n: number } | null = null;
  const imagens = new Map<string, WebGLTexture>();
  /** Textura que saiu de cena serve à próxima do mesmo tamanho: rolar não fica pedindo memória. */
  const livres = new Map<string, WebGLTexture[]>();
  const medida = new Map<WebGLTexture, string>();
  const vazio = gl.createVertexArray();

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
    tem: (n) => imagens.has(n),
    sobe(chave, b) {
      if (gl.isContextLost()) return;
      const m = `${b.width}x${b.height}`;
      const solta = chave.startsWith('p:');
      let t = livres.get(m)?.pop();
      gl.activeTexture(gl.TEXTURE0);
      if (t) {
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, b);
      } else {
        t = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, t);
        gl.texStorage2D(gl.TEXTURE_2D, solta ? 1 + Math.floor(Math.log2(Math.max(b.width, b.height))) : 1, gl.RGBA8, b.width, b.height);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, b);
        for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, solta ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]] as const) gl.texParameteri(gl.TEXTURE_2D, k, v);
        if (solta) gl.generateMipmap(gl.TEXTURE_2D);
        else medida.set(t, m);
      }
      b.close();
      imagens.set(chave, t);
    },
    desce(chave) {
      const t = imagens.get(chave);
      if (!t) return;
      imagens.delete(chave);
      const m = medida.get(t)!;
      const l = livres.get(m) ?? livres.set(m, []).get(m)!;
      if (l.length < 12) l.push(t);
      else {
        medida.delete(t);
        gl.deleteTexture(t);
      }
    },
    gota(f) {
      const va = gl.createVertexArray();
      gl.bindVertexArray(va);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, f.V as Float32Array<ArrayBuffer>, gl.STATIC_DRAW);
      for (const [i, n, de] of [[0, 3, 0], [1, 3, 12], [2, 1, 24]] as const) {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, n, gl.FLOAT, false, 28, de);
      }
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, f.I as Uint32Array<ArrayBuffer>, gl.STATIC_DRAW);
      gota = { va, n: f.I.length };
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
      // Só a gota precisa de borda alisada; em tela muito fina, duas amostras bastam.
      const lisa = Math.min(L * A > 4e6 ? 2 : 4, gl.getParameter(gl.MAX_SAMPLES) as number);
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
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      const { p, e } = q.gota;
      const mostra = (x: Foto): void => {
        const [a, b] = [imagens.get(x.a), imagens.get(x.b)];
        if (!a || !b || x.ve < 0.003) return;
        gl.useProgram(foto.p);
        const u = foto.u;
        gl.uniformMatrix4fv(u['uP']!, false, P);
        gl.uniformMatrix4fv(u['uV']!, false, V);
        gl.uniformMatrix4fv(u['uM']!, false, mul(mul(mul(move(...x.p), giraX(q.my * 0.07)), giraY(q.mx * 0.10)), escala(x.e)));
        const vai = x.vai ? imagens.get(x.vai) : undefined;
        gl.uniform1f(u['uMix']!, x.mix);
        gl.uniform1f(u['uPasso']!, vai ? x.passo! : 0);
        gl.uniform1f(u['uVe']!, x.ve);
        gl.uniform1f(u['uPulso']!, x.pulso ?? 0);
        gl.uniform1f(u['uT']!, q.T);
        gl.uniform1f(u['uSolta']!, x.solta ? 1 : 0);
        gl.uniform2f(u['uJanela']!, x.raio, x.redonda);
        gl.uniform1i(u['uA']!, 0);
        gl.uniform1i(u['uB']!, 1);
        gl.uniform1i(u['uVai']!, 2);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, vai ?? a);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, b);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, a);
        gl.bindVertexArray(vazio);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      };
      for (const x of q.fotos) if (x.p[2] < 0) mostra(x);
      if (gota && q.gota.ve > 0.01) {
        gl.enable(gl.DEPTH_TEST);
        const u = obra.u;
        gl.useProgram(obra.p);
        gl.uniformMatrix4fv(u['uP']!, false, P);
        gl.uniformMatrix4fv(u['uV']!, false, V);
        gl.uniformMatrix3fv(u['uInc']!, false, INC);
        gl.uniform3fv(u['uOlho']!, OLHO);
        gl.uniform1f(u['uT']!, q.T);
        gl.uniform1f(u['uMole']!, q.gota.mole);
        gl.uniform1f(u['uF']!, q.gota.corta);
        const s = e * q.gota.ve;
        const g = mul(mul(mul(move(...p), giraX(q.my * 0.16)), giraY(q.mx * 0.5 + Math.sin(q.T * 0.45) * 0.22)), RETO);
        for (let i = 0; i < 12; i++) g[i] = g[i]! * s;
        gl.uniform4f(u['uG']!, p[0], p[1], p[2], s);
        gl.uniformMatrix4fv(u['uM']!, false, g);
        gl.bindVertexArray(gota.va);
        gl.drawElements(gl.TRIANGLES, gota.n, gl.UNSIGNED_INT, 0);
        gl.disable(gl.DEPTH_TEST);
      }
      for (const x of q.fotos) if (x.p[2] >= 0) mostra(x);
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
      gl.uniform1f(fim.u['uForca']!, 0.16 + 0.26 * q.gota.luz);
      gl.uniform2f(fim.u['uVeu']!, ...q.veu);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.activeTexture(gl.TEXTURE0);
    },
  };
}
