LIB=r'''
// motor 3D proprio, sem biblioteca externa. O modelo vem compactado em MODELO (ver ferramentas/modelo/ORIGEM.md)
const abreModelo = () => {
  const C = window.__silvea3d = window.__silvea3d || {}; if (C.vem) return C.vem;
  return C.vem = (async () => {
    const t = atob(MODELO), u = new Uint8Array(t.length); for (let i = 0; i < t.length; i++) u[i] = t.charCodeAt(i);
    const b = new Uint8Array(await new Response(new Blob([u]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer()), n = b[0] | b[1] << 8 | b[2] << 16, cab = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + n)));
    let j = 4 + n; C.m = {}; for (const [nome, nv, nf, lo, lado, x] of cab) { C.m[nome] = { nv, nf, lo, lado, x, de: j }; j += nv * 7 + nf * 9; } C.b = b; return C;
  })();
};
function camada(nome) {
  const C = window.__silvea3d, m = C && C.m && C.m[nome]; if (!m) return null; if (m.V) return m; const { nv, nf, lo, lado, de } = m, b = C.b, V = new Float32Array(nv * 7), I = new Uint32Array(nf * 3), min = [9, 9, 9], max = [-9, -9, -9];
  for (let k = 0; k < 3; k++) { let q = 0; const p = de + k * nv * 2; for (let i = 0; i < nv; i++) { const z = b[p + i] | b[p + nv + i] << 8; q += (z >> 1) ^ -(z & 1); const v = V[i * 7 + k] = lo[k] + q / 16383 * lado; if (v < min[k]) min[k] = v; if (v > max[k]) max[k] = v; } }
  let q = 0; for (let i = 0, p = de + nv * 6; i < nv; i++) { q += b[p + i] << 24 >> 24; V[i * 7 + 6] = q / 63; }
  let topo = -1; for (let i = 0, p = de + nv * 7, n = nf * 3; i < n; i++) { const v = topo + 1 - (b[p + i] | b[p + n + i] << 8 | b[p + 2 * n + i] << 16); I[i] = v; if (v > topo) topo = v; }
  for (let i = 0; i < I.length; i += 3) { const a = I[i] * 7, c = I[i + 1] * 7, d = I[i + 2] * 7, x1 = V[c] - V[a], y1 = V[c + 1] - V[a + 1], z1 = V[c + 2] - V[a + 2], x2 = V[d] - V[a], y2 = V[d + 1] - V[a + 1], z2 = V[d + 2] - V[a + 2], x = y1 * z2 - z1 * y2, y = z1 * x2 - x1 * z2, z = x1 * y2 - y1 * x2; for (const k of [a, c, d]) { V[k + 3] += x; V[k + 4] += y; V[k + 5] += z; } }
  for (let i = 3; i < V.length; i += 7) { const l = Math.hypot(V[i], V[i + 1], V[i + 2]) || 1; V[i] /= l; V[i + 1] /= l; V[i + 2] /= l; }
  m.V = V; m.I = I; m.n = I.length; m.c = min.map((v, i) => (v + max[i]) / 2); m.min = min; m.max = max; return m;
}
// raio contra a malha: devolve a distancia do primeiro toque
function bate(m, o, d) {
  let a = -9, z = 99; for (let k = 0; k < 3; k++) { const u = (m.min[k] - o[k]) / d[k], v = (m.max[k] - o[k]) / d[k]; a = Math.max(a, Math.min(u, v)); z = Math.min(z, Math.max(u, v)); } if (a > z) return 0;
  const { V, I } = m; let t = 99; const [ox, oy, oz] = o, [dx, dy, dz] = d;
  for (let i = 0; i < I.length; i += 3) { const p = I[i] * 7, q = I[i + 1] * 7, r = I[i + 2] * 7, ax = V[p], ay = V[p + 1], az = V[p + 2], ex = V[q] - ax, ey = V[q + 1] - ay, ez = V[q + 2] - az, fx = V[r] - ax, fy = V[r + 1] - ay, fz = V[r + 2] - az, hx = dy * fz - dz * fy, hy = dz * fx - dx * fz, hz = dx * fy - dy * fx, w = ex * hx + ey * hy + ez * hz; if (w < 1e-12) continue;
    const sx = ox - ax, sy = oy - ay, sz = oz - az, u = sx * hx + sy * hy + sz * hz; if (u < 0 || u > w) continue; const gx = sy * ez - sz * ey, gy = sz * ex - sx * ez, gz = sx * ey - sy * ex, v = dx * gx + dy * gy + dz * gz; if (v < 0 || u + v > w) continue; const k = (fx * gx + fy * gy + fz * gz) / w; if (k > 0 && k < t) t = k; }
  return t < 99 ? t : 0;
}
const encosta = (p) => { const m = camada('pele'); if (!m) return p; const V = m.V; let k = 0, d = 9; for (let i = 0; i < V.length; i += 7) { const a = V[i] - p[0], b = V[i + 1] - p[1], c = V[i + 2] - p[2], e = a * a + b * b + c * c; if (e < d) { d = e; k = i; } } return [V[k], V[k + 1], V[k + 2]]; };
const mul = (a, b) => { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3]; return o; };
const persp = (fov, asp, n, f) => { const t = 1 / Math.tan(fov / 2); return new Float32Array([t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, 2 * f * n / (n - f), 0]); };
const move = (x, y, z) => new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]);
const giraY = (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]); };
const giraX = (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]); };
const giraZ = (a) => { const c = Math.cos(a), s = Math.sin(a); return new Float32Array([c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]); };
const escala = (x, y, z) => new Float32Array([x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1]);
const poe = (m, x, y, z) => [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14], m[3] * x + m[7] * y + m[11] * z + m[15]];
const inversaRot = (m, x, y, z) => { const a = x - m[12], b = y - m[13], c = z - m[14]; return [m[0] * a + m[1] * b + m[2] * c, m[4] * a + m[5] * b + m[6] * c, m[8] * a + m[9] * b + m[10] * c]; };
const VERT = `#version 300 es
in vec3 p; in vec3 n; in float o; uniform mat4 uP, uM; out vec3 vp, vl, vn, vw; out float vo;
void main(){ vp = p; vl = n; vo = o; vec4 w = uM * vec4(p, 1.); vw = w.xyz; vn = mat3(uM) * n; gl_Position = uP * w; }`;
class Palco {
  constructor(frag, unis) {
    this.cv = document.createElement('canvas'); this.cv.style.cssText = 'display:block;width:100%;height:100%;touch-action:pan-y;outline:none';
    const gl = this.gl = this.cv.getContext('webgl2', { antialias: true, alpha: true, premultipliedAlpha: true }); if (!gl) return;
    const sh = (t, s) => { const o = gl.createShader(t); gl.shaderSource(o, s); gl.compileShader(o); if (!gl.getShaderParameter(o, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(o)); return o; };
    const pr = this.pr = gl.createProgram(); gl.attachShader(pr, sh(gl.VERTEX_SHADER, VERT)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, frag)); ['p', 'n', 'o'].forEach((a, i) => gl.bindAttribLocation(pr, i, a)); gl.linkProgram(pr); gl.useProgram(pr);
    this.u = {}; ['uP', 'uM', ...unis].forEach((k) => { this.u[k] = gl.getUniformLocation(pr, k); }); gl.enable(gl.DEPTH_TEST); gl.enable(gl.CULL_FACE); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }
  sobe(m) { const gl = this.gl, a = gl.createVertexArray(); gl.bindVertexArray(a); gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ARRAY_BUFFER, m.V, gl.STATIC_DRAW); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.I, gl.STATIC_DRAW); [[3, 0], [3, 12], [1, 24]].forEach(([k, d], i) => { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, k, gl.FLOAT, false, 28, d); }); return { a, n: m.n }; }
  tamanho() { const r = this.cv.parentNode ? this.cv.parentNode.getBoundingClientRect() : { width: 0, height: 0 }, d = Math.min(2, window.devicePixelRatio || 1), w = Math.round((this.cv.parentNode ? this.cv.parentNode.clientWidth : 0) * d), h = Math.round((this.cv.parentNode ? this.cv.parentNode.clientHeight : 0) * d); if (w && h && (this.cv.width !== w || this.cv.height !== h)) { this.cv.width = w; this.cv.height = h; } return { w: w / d, h: h / d, r }; }
  desenha(m, M) { const gl = this.gl; gl.bindVertexArray(m.a); gl.uniformMatrix4fv(this.u.uM, false, M); gl.drawElements(gl.TRIANGLES, m.n, gl.UNSIGNED_INT, 0); }
  solta() { const e = this.gl && this.gl.getExtension('WEBGL_lose_context'); if (e) e.loseContext(); }
}
const suave = (t) => 1 - Math.pow(1 - Math.max(0, Math.min(1, t)), 4);
const parado = () => window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
'''
