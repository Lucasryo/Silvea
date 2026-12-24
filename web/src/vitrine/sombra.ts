/** Os programas da placa de vídeo do site: a gota que vira peça, o estúdio escuro e o acabamento. */

/** Ruído suave, a forma da gota e o que mais os dois lados usam. */
const COMUM = `
float acaso(vec3 p){ p = fract(p * .3183099 + .1); p *= 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float ruido(vec3 x){ vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f);
  return mix(mix(mix(acaso(i), acaso(i + vec3(1,0,0)), f.x), mix(acaso(i + vec3(0,1,0)), acaso(i + vec3(1,1,0)), f.x), f.y),
             mix(mix(acaso(i + vec3(0,0,1)), acaso(i + vec3(1,0,1)), f.x), mix(acaso(i + vec3(0,1,1)), acaso(i + vec3(1,1,1)), f.x), f.y), f.z); }`;

export const VERT = `#version 300 es
precision highp float;
in vec3 p; in vec3 n; in float o;
uniform mat4 uP, uV, uM; uniform vec4 uG; uniform mat3 uInc; uniform vec3 uC; uniform float uF, uT, uMole, uAgua, uVoz;
out vec3 vw, vn, vl, vnl; out float vo, vk;
${COMUM}
vec3 gota(vec3 d){ float c = clamp((d.y - .5) / .5, 0., 1.); return d * (.77 + .48 * c * c * c * c * c) * (1. + .035 * sin(d.x * 3. + uT * 1.3) * sin(d.y * 2.6 - uT) + uMole * .16 * sin(d.y * 5. + uT * 9.)); }
float onda(vec2 q){ float r = length(q); return uVoz * exp(-r * .55) * (sin(r * 13. - uT * 6.) * .055 + sin(r * 23. - uT * 9.4 + 1.) * .022 * (.5 + .5 * sin(uT * 2.1))) + .008 * sin(q.x * 3. + uT) * sin(q.y * 4. - uT * .8); }
void main(){
  vec3 e = p - uC; float l = length(e); vec3 d = l > 1e-5 ? e / l : vec3(0, 1, 0);
  // Cada parte sai da gota na sua hora: umas correm na frente, outras escorrem.
  float q = ruido(d * 2.1 + 3.); float f = smoothstep(q * .5, q * .5 + .5, uF);
  vec3 t = normalize(abs(d.y) < .9 ? cross(d, vec3(0, 1, 0)) : vec3(1, 0, 0)), b = cross(d, t);
  vec3 g0 = gota(d), g1 = gota(normalize(d + t * .02)), g2 = gota(normalize(d + b * .02));
  vec3 ng = normalize(cross(g1 - g0, g2 - g0)); ng *= sign(dot(ng, d));
  vec3 pp = p, nn = n;
  if (uAgua > .5) { pp.y += onda(p.xz); float h = .012; nn = normalize(vec3(onda(p.xz - vec2(h, 0)) - onda(p.xz + vec2(h, 0)), 2. * h, onda(p.xz - vec2(0, h)) - onda(p.xz + vec2(0, h)))); }
  vec3 a = uG.xyz + uG.w * .985 * (uInc * g0), w = (uM * vec4(pp, 1.)).xyz, nw = normalize(mat3(uM) * nn);
  vec3 pw = mix(a, w, f); pw += nw * sin(f * 3.14159) * .06 * uG.w * sin(d.y * 7. + d.x * 5. + uT * 3.);
  vw = pw; vn = normalize(mix(uInc * ng, nw, f) + 1e-5); vl = pp; vnl = nn; vo = mix(1., o, f); vk = f;
  gl_Position = uP * uV * vec4(pw, 1.);
}`;

/** O estúdio: caixas de luz em volta da peça, e mais nada. É o que se vê refletido no vidro e na porcelana. */
const ESTUDIO = `
uniform float uLuz;
float caixa(vec3 r, vec3 d, vec3 u, vec2 t, float s){ float k = dot(r, d); if (k <= .02) return 0.; vec3 v = cross(d, u); vec2 q = abs(vec2(dot(r, v), dot(r, u)) / k) - t; float e = length(max(q, 0.)) + min(max(q.x, q.y), 0.); return smoothstep(s, -s, e) * smoothstep(.02, .3, k); }
vec3 vira(vec3 r){ float c = cos(uLuz), s = sin(uLuz); return vec3(c * r.x + s * r.z, r.y, c * r.z - s * r.x); }
vec3 estudio(vec3 r0, float s){ vec3 r = vira(r0), c = vec3(0);
  c += vec3(1.00, .985, .96) * 1.55 * caixa(r, normalize(vec3(-.75, .62, .55)), normalize(vec3(.4, .8, -.3)), vec2(.34, .62), .05 + s);
  c += vec3(.92, .96, 1.0) * 1.10 * caixa(r, normalize(vec3(.96, .18, -.10)), vec3(0, 1, 0), vec2(.10, 1.1), .04 + s);
  c += vec3(1.0, .97, .92) * 1.25 * caixa(r, normalize(vec3(-.55, .12, -.83)), vec3(0, 1, 0), vec2(.22, 1.3), .05 + s);
  c += vec3(1.0, .80, .42) * .55 * caixa(r, normalize(vec3(.35, -.85, .30)), normalize(vec3(1., .3, 0.)), vec2(.5, .3), .25 + s);
  return c + vec3(.016, .016, .018) * (r.y * .5 + .5); }`;

export const FRAG = `#version 300 es
precision highp float;
in vec3 vw, vn, vl, vnl; in float vo, vk; out vec4 cor;
uniform vec3 uOlho; uniform float uT, uMat, uVe, uPulso, uCresce, uSome; uniform vec4 uCorte; uniform vec2 uFaixa; uniform vec3 uCor;
${COMUM}${ESTUDIO}
const vec3 AMBAR = vec3(.976, .655, .115);
vec3 ambar(vec3 n, vec3 v, float ao, float fundo){
  float nv = clamp(dot(n, v), 0., 1.), fr = .04 + .96 * pow(1. - nv, 5.);
  vec3 r1 = refract(-v, n, 1. / 1.36), dentro = normalize(r1 - n * .22);
  // A luz atravessa: do lado oposto à caixa ele acende, e no meio fica fundo como mel.
  vec3 passa = estudio(-reflect(-dentro, n), .55) * 1.25 + estudio(dentro, .7) * .9; float grossa = mix(.35, 1.25, nv) * fundo;
  vec3 mel = exp(-grossa * vec3(.08, .60, 3.0));
  vec3 c = passa * mel * vec3(1., .86, .42) + AMBAR * (.17 + .28 * pow(1. - nv, 1.6)) * mix(.55, 1., ao);
  return (c + estudio(reflect(-v, n), .0) * fr * 1.5 + estudio(reflect(-v, n), .03) * .10) * mix(.10, 1., ao); }
vec3 porcelana(vec3 n, vec3 v, float ao, vec3 base, float brilho){
  float nv = clamp(dot(n, v), 0., 1.), fr = .045 + .955 * pow(1. - nv, 5.); vec3 L1 = vira(n);
  float a = clamp(dot(L1, normalize(vec3(-.75, .62, .55))) * .62 + .38, 0., 1.), b = clamp(dot(L1, normalize(vec3(.96, .18, -.10))) * .7 + .3, 0., 1.), c = clamp(dot(L1, normalize(vec3(-.55, .12, -.83))), 0., 1.);
  float q = clamp(dot(L1, normalize(vec3(.35, -.85, .30))), 0., 1.);
  vec3 luz = vec3(1., .975, .94) * pow(a, 1.7) * 1.12 + vec3(.80, .88, 1.) * b * b * b * .42 + vec3(1., .96, .9) * c * .50 + vec3(1., .72, .30) * q * .16 + .012;
  // No fio entre a luz e a sombra a peça esquenta, como louça fina contra o sol.
  luz += vec3(.10, .042, .014) * smoothstep(.0, .35, a) * smoothstep(.62, .30, a);
  vec3 s = base * luz * mix(vec3(.16, .10, .07), vec3(1.), ao * ao * .5 + ao * .5);
  return s + estudio(reflect(-v, n), .16) * fr * brilho * mix(.25, 1., ao); }
void main(){
  vec3 v = normalize(uOlho - vw), n = normalize(vn); if (!gl_FrontFacing) n = -n;
  float corte = uCorte.w > 90. ? -9. : dot(vw, uCorte.xyz) - uCorte.w; if (corte > 0.) discard;
  float longe = length(vl); if (longe > uCresce) discard;
  vec3 c; float a = 1., nv = clamp(dot(n, v), 0., 1.);
  if (uMat < .5) { // porcelana, com o poro fino que só se vê de perto
    float e = 95.; vec3 g = vec3(ruido(vl * e), ruido(vl * e + 7.), ruido(vl * e + 19.)) - .5; c = porcelana(normalize(n + g * .045), v, vo, uCor, 1.35); }
  else if (uMat < 1.5) c = ambar(n, v, vo, 1.);
  else if (uMat < 2.5) { float r = pow(1. - nv, 2.2); c = mix(vec3(.55, .62, .70), vec3(1.), r) * r * .9; a = 0.; }
  else if (uMat < 3.5) { // fruta: casca por fora, gomos no corte
    float face = smoothstep(.75, .9, abs(vnl.x)), raio = sqrt(max(1. - vl.x * vl.x, .0001)), rr = length(vl.yz) / raio, an = atan(vl.z, vl.y) / 6.28318 * 11., g = abs(fract(an) - .5) * 2.;
    float poro = ruido(vl * 58.), casca2 = ruido(vl * 90.);
    vec3 nc = normalize(n + (vec3(ruido(vl * 58. + 3.), poro, ruido(vl * 58. + 11.)) - .5) * .20);
    vec3 fora = porcelana(nc, v, 1., vec3(1., .40, .035) * (.80 + .32 * poro), 1.) + vec3(.10, .022, 0.);
    float tela = smoothstep(.93, .975, g) * smoothstep(.10, .2, rr) + smoothstep(.13, .09, rr), pele = smoothstep(.885, .915, rr), borda = smoothstep(.965, .985, rr);
    float veia = ruido(vec3(an * 9., rr * 9., vl.x * 4.)) * .6 + ruido(vec3(an * 26., rr * 13., 2.)) * .4;
    vec3 np = normalize(n + (vec3(0., veia, casca2) - .5) * .55);
    vec3 polpa = vec3(1., .43, .04) * (.75 + .75 * veia) * (.70 + .5 * nv) + estudio(reflect(-v, np), .06) * .20; vec3 alva = porcelana(n, v, 1., vec3(1., .93, .78), .4) + vec3(.22, .19, .13);
    vec3 corteza = mix(mix(polpa, alva, clamp(max(tela * .85, pele), 0., 1.)), fora, borda); c = mix(fora, corteza, face); }
  else { // líquido: espelho escuro com o âmbar por baixo
    float fr = .05 + .95 * pow(1. - nv, 4.); c = estudio(reflect(-v, n), .01) * (fr * 1.6 + .34) + AMBAR * (.04 + 1.15 * pow(clamp(1. - n.y, 0., 1.), .6)); float f = smoothstep(1.55, .55, length(vl.xz)); c *= f; a = f; }
  // Saindo da gota, tudo ainda é âmbar.
  if (uMat < .5 || uMat > 2.5) { float m = 1. - smoothstep(.55, .98, vk); if (m > .001) { c = mix(c, ambar(n, v, 1., 1.), m); if (uMat > 3.5) a = max(a, m); } }
  if (uMat > 1.5 && uMat < 2.5) c *= smoothstep(.6, 1., vk);
  c += AMBAR * uPulso * (.35 + .65 * pow(1. - nv, 1.5));
  if (uCorte.w < 90.) c += vec3(1., .86, .55) * 1.5 * smoothstep(-.03, -.001, corte);
  if (uCresce < 90.) c += AMBAR * 1.8 * smoothstep(uCresce * .82, uCresce, longe);
  float faixa = uFaixa.y > uFaixa.x ? smoothstep(uFaixa.x, uFaixa.y, vl.y * uSome) : 1.; c *= faixa * uVe; a *= faixa * uVe;
  // O claro demais vai para o branco sem trocar de cor: âmbar não vira amarelo.
  float mx = max(c.r, max(c.g, c.b)); if (mx > .7) { float cabe = .7 + .3 * (1. - exp(-(mx - .7) * 1.3)); c = mix(c / mx, vec3(1.), .55 * smoothstep(1.1, 2.6, mx)) * cabe; }
  cor = vec4(pow(clamp(c, 0., 1.), vec3(.90)), a);
}`;

/** Riscos de luz: a linha que varre a peça e o arco que o movimento deixa no ar. */
export const VERT_RISCO = `#version 300 es
in vec4 p; uniform mat4 uP, uV; out vec2 q; void main(){ q = vec2(p.w, 0.); gl_Position = uP * uV * vec4(p.xyz, 1.); }`;
export const FRAG_RISCO = `#version 300 es
precision highp float; in vec2 q; out vec4 cor; uniform vec4 uTom; uniform float uFino;
void main(){ float d = abs(q.x); float k = exp(-d * d * uFino) + .28 * exp(-d * 5.); cor = vec4(uTom.rgb * k * uTom.a, 0.); }`;

export const VERT_TELA = `#version 300 es
out vec2 q; void main(){ q = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(q * 2. - 1., 0., 1.); }`;
/** Guarda só o que brilha, borrado. */
export const FRAG_BRILHO = `#version 300 es
precision highp float; in vec2 q; out vec4 cor; uniform sampler2D uA; uniform vec2 uPasso; uniform float uSo;
void main(){ vec3 s = vec3(0); float t = 0.; for (int i = -6; i <= 6; i++) { float w = exp(-float(i * i) / 14.); vec3 c = texture(uA, q + uPasso * float(i)).rgb; if (uSo > .5) c *= smoothstep(.62, 1., max(c.r, max(c.g, c.b))); s += c * w; t += w; } cor = vec4(s / t, 1.); }`;
/** Junta tudo, põe grão para o preto não fazer degrau, e no fim o âmbar sobe e enche a tela. */
export const FRAG_FIM = `#version 300 es
precision highp float; in vec2 q; out vec4 cor; uniform sampler2D uA, uB; uniform float uT, uNivel, uAsp, uForca; uniform vec2 uVeu;
float gr(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main(){
  float x = q.x * uAsp, on = uNivel + (.020 * sin(x * 3.2 + uT * 1.4) + .011 * sin(x * 7.1 - uT * 2.1)) * smoothstep(0., .08, uNivel) * smoothstep(1.12, .9, uNivel), d = on - q.y;
  vec2 u = q; if (d > 0.) u.x += .012 * sin(q.y * 24. + uT * 2.) * smoothstep(0., .1, d);
  vec3 c = texture(uA, u).rgb + texture(uB, u).rgb * uForca;
  c *= 1. - .30 * smoothstep(.45, 1.05, length((q - .5) * vec2(1.15, 1.)));
  // Onde há texto, a cena baixa a luz: a palavra nunca briga com a peça.
  float perto = uVeu.x == 0. ? smoothstep(.50, .36, q.y) : smoothstep(.55, .34, uVeu.x < 0. ? q.x : 1. - q.x); c *= (1. - .84 * uVeu.y * perto) * (1. - .65 * smoothstep(.86, .97, q.y) * uVeu.y);
  if (uNivel > .001) { vec3 am = vec3(.976, .710, .169); vec3 fu = mix(am, am * 1.03 + .02, smoothstep(.0, .5, d)) + c * .10; c = mix(c, fu, smoothstep(-.0015, .0015, d)); c += vec3(1., .80, .45) * .30 * smoothstep(.007, .0, abs(d - .002)) * smoothstep(1.12, .98, uNivel); }
  c += (gr(gl_FragCoord.xy + fract(uT) * 61.) - .5) * .014; cor = vec4(c, 1.);
}`;
