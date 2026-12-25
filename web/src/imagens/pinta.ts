import type { Quadro } from './decodifica';
import type { Mapa } from './regra';
import type { Dados } from './tipos';

export interface Jeito { mapa: Mapa; c: number; l: number; avesso: boolean; liso: boolean }
export interface Pincel {
  /** Troca a imagem que está na placa. */
  poe(q: Quadro, d: Dados): void;
  desenha(j: Jeito): void;
  larga(): void;
  readonly nome: 'placa' | 'papel';
}

const V = `#version 300 es
in vec2 p;void main(){gl_Position=vec4(p,0.,1.);}`;
// O brilho é conta da placa: arrastar não refaz imagem nenhuma. Os dois bytes de cada ponto chegam como vieram.
const F = `#version 300 es
precision highp float;precision highp int;
uniform sampler2D t;uniform ivec2 tam;uniform mat3 volta;uniform float alto;
uniform int modo;uniform bool sinal,avesso,liso;uniform vec2 reta,jan;
out vec4 cor;
float um(ivec2 q){vec4 x=texelFetch(t,clamp(q,ivec2(0),tam-1),0);
 float v=floor(x.r*255.+.5);
 if(modo==2){v+=floor(x.g*255.+.5)*256.;if(sinal&&v>32767.)v-=65536.;}
 else if(sinal&&v>127.)v-=256.;
 return v*reta.x+reta.y;}
vec3 tres(ivec2 q){return texelFetch(t,clamp(q,ivec2(0),tam-1),0).rgb*255.;}
void main(){
 vec2 q=(volta*vec3(gl_FragCoord.x,alto-gl_FragCoord.y,1.)).xy;
 if(q.x<0.||q.y<0.||q.x>=float(tam.x)||q.y>=float(tam.y)){cor=vec4(0.,0.,0.,1.);return;}
 vec3 v;
 if(liso){vec2 a=q-.5;ivec2 i=ivec2(floor(a));vec2 f=fract(a);
  if(modo==4)v=mix(mix(tres(i),tres(i+ivec2(1,0)),f.x),mix(tres(i+ivec2(0,1)),tres(i+ivec2(1,1)),f.x),f.y);
  else v=vec3(mix(mix(um(i),um(i+ivec2(1,0)),f.x),mix(um(i+ivec2(0,1)),um(i+ivec2(1,1)),f.x),f.y));}
 else{ivec2 i=ivec2(floor(q));v=modo==4?tres(i):vec3(um(i));}
 v=clamp((v-(jan.x-jan.y*.5))/max(jan.y,1e-6),0.,1.);
 cor=vec4(avesso?1.-v:v,1.);}`;

function volta(m: Mapa, k: number): number[] {
  // O avesso do mapa, com a tela em pontos da placa. Em colunas, como o WebGL pede.
  const [a, b, c, d, e, f] = m.map((x) => x * k) as Mapa, det = a * d - b * c || 1;
  return [d / det, -b / det, 0, -c / det, a / det, 0, (c * f - d * e) / det, (b * e - a * f) / det, 1];
}

function naPlaca(tela: HTMLCanvasElement): Pincel | null {
  const g = tela.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'low-power', preserveDrawingBuffer: false });
  if (!g || g.isContextLost()) return null;
  const pg = g.createProgram();
  for (const [t, f] of [[g.VERTEX_SHADER, V], [g.FRAGMENT_SHADER, F]] as const) {
    const s = g.createShader(t)!;
    g.shaderSource(s, f);
    g.compileShader(s);
    g.attachShader(pg, s);
  }
  g.linkProgram(pg);
  if (!g.getProgramParameter(pg, g.LINK_STATUS)) return null;
  g.useProgram(pg);
  g.bindBuffer(g.ARRAY_BUFFER, g.createBuffer());
  g.bufferData(g.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), g.STATIC_DRAW);
  const lp = g.getAttribLocation(pg, 'p');
  g.enableVertexAttribArray(lp);
  g.vertexAttribPointer(lp, 2, g.FLOAT, false, 0, 0);
  const u = (n: string): WebGLUniformLocation | null => g.getUniformLocation(pg, n);
  const l = { tam: u('tam'), volta: u('volta'), alto: u('alto'), modo: u('modo'), sinal: u('sinal'), avesso: u('avesso'), liso: u('liso'), reta: u('reta'), jan: u('jan') };
  g.bindTexture(g.TEXTURE_2D, g.createTexture());
  for (const x of [g.TEXTURE_MIN_FILTER, g.TEXTURE_MAG_FILTER]) g.texParameteri(g.TEXTURE_2D, x, g.NEAREST);
  for (const x of [g.TEXTURE_WRAP_S, g.TEXTURE_WRAP_T]) g.texParameteri(g.TEXTURE_2D, x, g.CLAMP_TO_EDGE);
  g.pixelStorei(g.UNPACK_ALIGNMENT, 1);
  g.pixelStorei(g.UNPACK_COLORSPACE_CONVERSION_WEBGL, g.NONE);
  const maior = g.getParameter(g.MAX_TEXTURE_SIZE) as number;
  let antes = '';
  return {
    nome: 'placa',
    poe(q, d) {
      if (q.w > maior || q.h > maior) throw new Error('grande');
      const modo = q.tipo === 'cor' ? 4 : q.bytes;
      const [dentro, fora] = modo === 4 ? [g.RGBA8, g.RGBA] : modo === 2 ? [g.RG8, g.RG] : [g.R8, g.RED];
      const chave = `${q.w}/${q.h}/${modo}`;
      const b = q.dados;
      if (b instanceof Uint8Array) {
        // O mesmo tamanho aproveita o lugar que a placa já deu: num filme, é o caso de todo quadro.
        if (chave === antes) g.texSubImage2D(g.TEXTURE_2D, 0, 0, 0, q.w, q.h, fora, g.UNSIGNED_BYTE, b);
        else g.texImage2D(g.TEXTURE_2D, 0, dentro, q.w, q.h, 0, fora, g.UNSIGNED_BYTE, b);
      } else g.texImage2D(g.TEXTURE_2D, 0, g.RGBA8, g.RGBA, g.UNSIGNED_BYTE, b);
      antes = chave;
      g.uniform2i(l.tam, q.w, q.h);
      g.uniform1i(l.modo, modo);
      g.uniform1i(l.sinal, d.sinal && modo !== 4 ? 1 : 0);
      g.uniform2f(l.reta, d.vezes ?? 1, d.mais ?? 0);
    },
    desenha(j) {
      g.viewport(0, 0, tela.width, tela.height);
      g.uniformMatrix3fv(l.volta, false, volta(j.mapa, tela.width / (tela.clientWidth || 1)));
      g.uniform1f(l.alto, tela.height);
      g.uniform2f(l.jan, j.c, j.l);
      g.uniform1i(l.avesso, j.avesso ? 1 : 0);
      g.uniform1i(l.liso, j.liso ? 1 : 0);
      g.drawArrays(g.TRIANGLES, 0, 3);
    },
    larga: () => g.getExtension('WEBGL_lose_context')?.loseContext(),
  };
}

/** Sem placa de vídeo, a mesma imagem no papel comum: mais lento, e com o mesmo resultado. */
function noPapel(tela: HTMLCanvasElement): Pincel {
  const c = tela.getContext('2d')!;
  const f = document.createElement('canvas'), fc = f.getContext('2d', { willReadFrequently: true })!;
  let q: Quadro | null = null, d: Dados = {}, feito = '';
  function refaz(j: Jeito): void {
    const chave = `${j.c}/${j.l}/${j.avesso}`;
    if (!q || chave === feito) return;
    feito = chave;
    const n = q.w * q.h, baixo = j.c - j.l / 2, k = 255 / Math.max(j.l, 1e-6);
    let s: ImageData;
    if (q.tipo === 'cor') {
      if (q.dados instanceof Uint8Array) s = new ImageData(new Uint8ClampedArray(q.dados), q.w, q.h);
      else {
        fc.drawImage(q.dados, 0, 0);
        s = fc.getImageData(0, 0, q.w, q.h);
      }
      for (let i = 0; i < n * 4; i++) if (i % 4 < 3) { const v = (s.data[i]! - baixo) * k; s.data[i] = j.avesso ? 255 - v : v; }
    } else {
      // Uma tabela com a resposta de cada valor possível: a conta é uma só, por mais pontos que haja.
      const dois = q.bytes === 2, tab = new Uint8ClampedArray(dois ? 65536 : 256), meio = tab.length / 2;
      for (let i = 0; i < tab.length; i++) {
        const v = ((d.sinal && i >= meio ? i - tab.length : i) * (d.vezes ?? 1) + (d.mais ?? 0) - baixo) * k;
        tab[i] = j.avesso ? 255 - v : v;
      }
      s = new ImageData(q.w, q.h);
      const p = new Uint32Array(s.data.buffer), b = q.dados;
      for (let i = 0; i < n; i++) p[i] = 0xff000000 | (tab[dois ? b[2 * i]! | (b[2 * i + 1]! << 8) : b[i]!]! * 0x010101);
    }
    fc.putImageData(s, 0, 0);
  }
  return {
    nome: 'papel',
    poe(x, y) {
      [q, d, feito] = [x, y, ''];
      if (f.width !== x.w || f.height !== x.h) [f.width, f.height] = [x.w, x.h];
    },
    desenha(j) {
      refaz(j);
      const k = tela.width / (tela.clientWidth || 1);
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.fillStyle = '#000';
      c.fillRect(0, 0, tela.width, tela.height);
      c.setTransform(...(j.mapa.map((x) => x * k) as Mapa));
      c.imageSmoothingEnabled = j.liso;
      if (q) c.drawImage(f, 0, 0);
    },
    larga: () => void (f.width = 0),
  };
}

/** `papel` força o caminho sem placa: serve para provar que os dois dão a mesma imagem. */
export const pincel = (tela: HTMLCanvasElement, papel = false): Pincel => (papel ? null : naPlaca(tela)) ?? noPapel(tela);
