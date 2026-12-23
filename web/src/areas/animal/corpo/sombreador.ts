/** O desenho do pelo, do osso e do órgão. Mesmo jeito de luz do corpo humano, com o corte que abre o pelo da cauda para a cabeça. */
export const FRAG = `#version 300 es
precision highp float; in vec3 vp, vl, vn, vw; in float vo; out vec4 cor;
uniform vec4 uS[10]; uniform float uI[10]; uniform int uN; uniform vec4 uH; uniform vec3 uCor; uniform float uT, uTipo, uSel, uApaga, uVe, uCorte, uFundo, uGato;
float h3(vec3 p){ p = fract(p * vec3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return fract((p.x + p.y) * p.z); }
float ruido(vec3 p){ vec3 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(mix(h3(i), h3(i + vec3(1,0,0)), f.x), mix(h3(i + vec3(0,1,0)), h3(i + vec3(1,1,0)), f.x), f.y), mix(mix(h3(i + vec3(0,0,1)), h3(i + vec3(1,0,1)), f.x), mix(h3(i + vec3(0,1,1)), h3(i + vec3(1,1,1)), f.x), f.y), f.z); }
void main(){
  if (uFundo > 1.5) { cor = vec4(vec3(.09, .07, .05), 1.) * (.045 + .17 * exp(-vp.y * 9.)); return; }
  vec3 n = normalize(vn), v = normalize(-vw), l = normalize(vec3(-.45, .78, .70)), l2 = normalize(vec3(.8, .15, .35)); float fio = 0.;
  if (uTipo < .5) { float pe = smoothstep(.36, .26, vp.y) * step(-.45, vp.z); vec3 q = mix(vec3(230., 210., 60.), vec3(240., 60., 240.), pe); fio = ruido(vp * q + ruido(vp * 30.) * 3.) - .5; float g = ruido(vp * q * 2.3 + 9.) - .5; fio = fio * .6 + g * .4; n = normalize(n + vec3(g, fio, g - fio) * .10); }
  float nv = clamp(dot(n, v), 0., 1.), rim = pow(1. - nv, 2.4), c = pow(clamp(dot(n, l) * .5 + .5, 0., 1.), 1.7), c2 = clamp(dot(n, l2), 0., 1.), ceu = n.y * .5 + .5, ao = vo * vo * .35 + vo * .65, esp = pow(max(dot(n, normalize(l + v)), 0.), 26.);
  vec3 b;
  if (uTipo < .5) { vec3 claro = uCor;
    float barriga = smoothstep(.1, -.75, vl.y) * .5; claro = mix(claro, vec3(1., .985, .955), barriga);
    if (uGato > .5) { float r = sin(vp.z * 78. + sin(vp.y * 16.) * 1.5 + ruido(vp * 24.) * 2.6); float t = smoothstep(.15, .85, r) * smoothstep(-.35, .35, vl.y + .15); claro *= 1. - .17 * t; }
    b = mix(claro * vec3(.56, .50, .47), claro * 1.06, c * .84 + ceu * .16) * mix(vec3(.50, .42, .38), vec3(1.), ao); b *= 1. + fio * .075; b += vec3(.05, .055, .06) * c2 + vec3(.10, .095, .085) * rim * (.35 + c); }
  else if (uTipo < 1.5) { b = mix(vec3(.47, .37, .26), vec3(1., .955, .865), c * .85 + ceu * .15) * mix(vec3(.38, .30, .24), vec3(1.), ao) + vec3(.06) * esp; }
  else if (uTipo < 2.5) { b = uCor * mix(.46, 1.16, c * .85 + ceu * .15) * mix(vec3(.45, .38, .40), vec3(1.), ao) + vec3(.34) * pow(esp, 1.6) + uCor * c2 * .10 + vec3(.14, .10, .09) * rim; }
  else { vec3 k = uCor;
    // O olho: pupila em fenda no gato, redonda no cão.
    if (uTipo > 3.5) { vec3 m = normalize(vl); vec3 d = normalize(vec3(sign(vp.x) * .42, .04, .9)); vec3 hz = normalize(cross(vec3(0., 1., 0.), d)); float f = dot(m, d), s = abs(dot(m, hz));
      float pup = uGato > .5 ? smoothstep(.2, .13, s + (1. - f) * .22) : smoothstep(.93, .96, f); k = mix(k * (.75 + .5 * smoothstep(.5, .95, f)), vec3(.03, .025, .02), pup); k *= smoothstep(-.1, .35, f) * .7 + .3; }
    b = k * mix(.5, 1.2, c) + vec3(.95) * pow(esp, 5.) + vec3(.10) * rim; }
  float aberto = 0., borda = 0.;
  if (uTipo < .5 || uTipo > 2.5) { float z = uCorte + (.6 - vp.y) * .25 + .010 * sin(vp.y * 30. + uT * 2.) + .006 * sin(vp.x * 44. - uT * 2.6); aberto = smoothstep(z + .006, z - .006, vp.z); borda = smoothstep(.013, .0, abs(vp.z - z)) * step(-.80, uCorte) * step(uCorte, .66); }
  if (uFundo > .5) { if (aberto > .5) discard; cor = vec4(0.); return; }
  if (uTipo < .5) b = mix(b, vec3(.93, .62, .12), smoothstep(uH.w, uH.w * .2, distance(vp, uH.xyz)) * .45);
  float brilho = 0.;
  if (uTipo < 1.5) for (int i = 0; i < 10; i++) { if (i >= uN) break; float q = uI[i]; if (q < .02) continue; float r = uS[i].w, e = distance(vp, uS[i].xyz) + .002 * sin(vp.y * 120. + uT * 2. + float(i)) + .0015 * sin(vp.x * 150. - uT * 1.6);
    vec3 k = mix(vec3(.98, .71, .17), vec3(.84, .15, .09), smoothstep(.2, .8, q)); float m = smoothstep(r, r * .12, e), nuc = smoothstep(r * .55, r * .30, e); b = mix(b, mix(b * k * 1.25, k * mix(.70, 1.08, c) + .16 * esp, nuc), m);
    float f = fract(uT * .32 + float(i) * .37), an = smoothstep(.0028, .0, abs(e - r * (1. + f * 1.1))) * (1. - f); b = mix(b, k, an * (float(i) == uSel ? .9 : .4)); brilho = max(brilho, max(m, an)); }
  float a = 1.;
  if (uTipo < .5) { a = mix(1., clamp(.045 + rim * .55, 0., 1.), aberto); b = mix(b, mix(vec3(.45, .43, .40), b, brilho), aberto); a = max(a, brilho * .92); b = mix(b, vec3(.98, .71, .17), borda); a = max(a, borda * (.35 + .65 * rim + .3 * (1. - aberto))); }
  else if (uTipo > 2.5) a = 1. - aberto * .85;
  else a = mix(1., clamp(.05 + rim * .45, 0., 1.), uApaga);
  a *= uVe; cor = vec4(clamp(b, 0., 1.) * a, a);
}`;
