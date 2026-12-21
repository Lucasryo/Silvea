LIB=r'''
// motor 3D proprio: formas matematicas viram malha, sem biblioteca externa
const cap = (x, y, z, c) => { const ax = x - c[0], ay = y - c[1], az = z - c[2], bx = c[3] - c[0], by = c[4] - c[1], bz = c[5] - c[2]; const h = Math.max(0, Math.min(1, (ax * bx + ay * by + az * bz) / (bx * bx + by * by + bz * bz))); return Math.hypot(ax - bx * h, ay - by * h, az - bz * h) - (c[6] + (c[7] - c[6]) * h); };
const eli = (x, y, z, c) => { const a = (x - c[0]) / c[3], b = (y - c[1]) / c[4], d = (z - c[2]) / c[5], k0 = Math.hypot(a, b, d), k1 = Math.hypot(a / c[3], b / c[4], d / c[5]); return k1 < 1e-6 ? -Math.min(c[3], c[4], c[5]) : k0 * (k0 - 1) / k1; };
const une = (a, b, k) => { const h = Math.max(k - Math.abs(a - b), 0) / k; return Math.min(a, b) - h * h * k * 0.25; };
const tira = (a, b, k) => -une(-a, b, k);
function malha(f, a, b, h) {
  const X = Math.ceil((b[0] - a[0]) / h) + 1, Y = Math.ceil((b[1] - a[1]) / h) + 1, Z = Math.ceil((b[2] - a[2]) / h) + 1, g = new Float32Array(X * Y * Z), B = 4, R = h * B * 1.5, id = (x, y, z) => x + X * (y + Y * z);
  for (let z0 = 0; z0 < Z; z0 += B) for (let y0 = 0; y0 < Y; y0 += B) for (let x0 = 0; x0 < X; x0 += B) {
    const m = (B - 1) / 2, d = f(a[0] + (x0 + m) * h, a[1] + (y0 + m) * h, a[2] + (z0 + m) * h), longe = Math.abs(d) > R;
    for (let z = z0; z < Math.min(z0 + B, Z); z++) for (let y = y0; y < Math.min(y0 + B, Y); y++) for (let x = x0; x < Math.min(x0 + B, X); x++) g[id(x, y, z)] = longe ? d : f(a[0] + x * h, a[1] + y * h, a[2] + z * h);
  }
  const vi = new Int32Array(X * Y * Z).fill(-1), P = [], I = [], C = [0, 1, X, X + 1, X * Y, X * Y + 1, X * Y + X, X * Y + X + 1], E = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
  for (let z = 0; z < Z - 1; z++) for (let y = 0; y < Y - 1; y++) for (let x = 0; x < X - 1; x++) {
    const i = id(x, y, z); let m = 0; for (let c = 0; c < 8; c++) if (g[i + C[c]] < 0) m |= 1 << c; if (m === 0 || m === 255) continue;
    let sx = 0, sy = 0, sz = 0, n = 0; for (const [p, q] of E) { if (((m >> p) & 1) === ((m >> q) & 1)) continue; const u = g[i + C[p]], v = g[i + C[q]], t = u / (u - v); sx += (p & 1) + ((q & 1) - (p & 1)) * t; sy += ((p >> 1) & 1) + (((q >> 1) & 1) - ((p >> 1) & 1)) * t; sz += (p >> 2) + ((q >> 2) - (p >> 2)) * t; n++; }
    vi[i] = P.length / 3; P.push(a[0] + (x + sx / n) * h, a[1] + (y + sy / n) * h, a[2] + (z + sz / n) * h);
  }
  const quad = (p, q, r, s, v) => { if (p < 0 || q < 0 || r < 0 || s < 0) return; v ? I.push(p, r, q, p, s, r) : I.push(p, q, r, p, r, s); };
  for (let z = 1; z < Z - 1; z++) for (let y = 1; y < Y - 1; y++) for (let x = 1; x < X - 1; x++) { const i = id(x, y, z), s = g[i] < 0;
    if (s !== g[i + 1] < 0) quad(vi[i], vi[i - X], vi[i - X - X * Y], vi[i - X * Y], !s); if (s !== g[i + X] < 0) quad(vi[i], vi[i - X * Y], vi[i - X * Y - 1], vi[i - 1], !s); if (s !== g[i + X * Y] < 0) quad(vi[i], vi[i - 1], vi[i - 1 - X], vi[i - X], !s); }
  const V = new Float32Array(P.length / 3 * 7), e = h * 0.7;
  for (let i = 0, j = 0; i < P.length; i += 3, j += 7) { const x = P[i], y = P[i + 1], z = P[i + 2], p = f(x + e, y - e, z - e), q = f(x - e, y - e, z + e), r = f(x - e, y + e, z - e), s = f(x + e, y + e, z + e); let nx = p - q - r + s, ny = -p - q + r + s, nz = -p + q - r + s; const l = Math.hypot(nx, ny, nz) || 1; nx /= l; ny /= l; nz /= l;
    let o = 0; for (const k of [3.5, 8]) o += Math.max(0, Math.min(1, f(x + nx * h * k, y + ny * h * k, z + nz * h * k) / (h * k))) / 2; V.set([x, y, z, nx, ny, nz, o], j); }
  return { V, I: new Uint32Array(I), n: I.length };
}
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
