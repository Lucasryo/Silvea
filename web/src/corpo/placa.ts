/** O pouco de WebGL que o corpo e a arcada usam igual: montar o programa e subir uma malha. */
export interface NaPlaca { vao: WebGLVertexArrayObject; n: number }

/** Monta os dois programas e devolve onde fica cada valor. Falha se a placa não aceitar. */
export function programa<K extends string>(gl: WebGL2RenderingContext, vert: string, frag: string, nomes: readonly K[]): Record<K, WebGLUniformLocation | null> {
  const parte = (tipo: number, fonte: string): WebGLShader => {
    const s = gl.createShader(tipo)!;
    gl.shaderSource(s, fonte);
    gl.compileShader(s);
    return s;
  };
  const pr = gl.createProgram()!;
  gl.attachShader(pr, parte(gl.VERTEX_SHADER, vert));
  gl.attachShader(pr, parte(gl.FRAGMENT_SHADER, frag));
  ['p', 'n', 'o'].forEach((a, i) => gl.bindAttribLocation(pr, i, a));
  gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) throw new Error('sem 3d');
  gl.useProgram(pr);
  gl.enable(gl.DEPTH_TEST);
  gl.enable(gl.CULL_FACE);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  return Object.fromEntries(nomes.map((k) => [k, gl.getUniformLocation(pr, k)])) as Record<K, WebGLUniformLocation | null>;
}

/** Sete números por ponto: posição, normal e luz. */
export function sobe(gl: WebGL2RenderingContext, m: { V: Float32Array<ArrayBuffer>; I: Uint32Array<ArrayBuffer> }): NaPlaca {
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
  return { vao, n: m.I.length };
}

/** Ajusta o quadro ao tamanho da casa. Falso quando ainda não tem lugar na tela. */
export function ajusta(c: HTMLCanvasElement): { w: number; h: number } | null {
  const w = c.clientWidth;
  const h = c.clientHeight;
  if (!w || !h) return null;
  const d = Math.min(2, devicePixelRatio || 1);
  if (c.width !== Math.round(w * d) || c.height !== Math.round(h * d)) {
    c.width = Math.round(w * d);
    c.height = Math.round(h * d);
  }
  return { w, h };
}
export const parado = (): boolean => matchMedia('(prefers-reduced-motion: reduce)').matches;
