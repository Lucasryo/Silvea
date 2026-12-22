/** Os dois programas da placa de vídeo. Iguais aos do protótipo em `ferramentas/`. */
export const VERT = `#version 300 es
in vec3 p; in vec3 n; in float o; uniform mat4 uP, uM; out vec3 vp, vl, vn, vw; out float vo;
void main(){ vp = p; vl = n; vo = o; vec4 w = uM * vec4(p, 1.); vw = w.xyz; vn = mat3(uM) * n; gl_Position = uP * w; }`;

export const FRAG = `#version 300 es
precision highp float; in vec3 vp, vl, vn, vw; in float vo; out vec4 cor;
uniform vec4 uS[10]; uniform float uI[10]; uniform int uN; uniform vec4 uH; uniform vec3 uCor; uniform float uT, uNivel, uRaio, uTipo, uSel, uApaga, uVe;
void main(){
  vec3 n = normalize(vn), v = normalize(-vw), l = normalize(vec3(-.55, .70, .75)), l2 = normalize(vec3(.8, .15, .35)); float nv = clamp(dot(n, v), 0., 1.), rim = pow(1. - nv, 2.4);
  float c = pow(clamp(dot(n, l) * .5 + .5, 0., 1.), 1.7), c2 = clamp(dot(n, l2), 0., 1.), ceu = n.y * .5 + .5, ao = vo * vo * .35 + vo * .65, esp = pow(max(dot(n, normalize(l + v)), 0.), 26.);
  vec3 b;
  if (uTipo < .5) { b = mix(vec3(.55, .43, .36), vec3(1.0, .960, .905), c * .86 + ceu * .14); b *= mix(vec3(.56, .40, .33), vec3(1.), ao); b += vec3(.05, .055, .06) * c2 + vec3(.05) * esp - vec3(.10, .085, .07) * rim * (1. - c); }
  else if (uTipo < 1.5) { b = mix(vec3(.47, .37, .26), vec3(1., .955, .865), c * .85 + ceu * .15) * mix(vec3(.38, .30, .24), vec3(1.), ao) + vec3(.06) * esp; }
  else { b = uCor * mix(.46, 1.16, c * .85 + ceu * .15) * mix(vec3(.45, .38, .40), vec3(1.), ao) + vec3(.34) * pow(esp, 1.6) + uCor * c2 * .10 + vec3(.14, .10, .09) * rim; }
  if (uTipo < .5) {
    float onda = uNivel + .010 * sin(vp.x * 26. + uT * 4.) + .007 * sin(vp.z * 34. - uT * 5.), dentro = smoothstep(.004, -.004, vp.y - onda);
    if (uNivel > -.5) { vec3 agua = mix(vec3(.03, .26, .32), vec3(.16, .56, .64), c) + .3 * esp; b = mix(b, agua, dentro); b = mix(b, vec3(.98, .71, .17), smoothstep(.016, .0, abs(vp.y - onda)) * .9); }
    b = mix(b, vec3(.10, .45, .53), smoothstep(uH.w, uH.w * .2, distance(vp, uH.xyz)) * .45);
  }
  float brilho = 0.;
  for (int i = 0; i < 10; i++) { if (i >= uN || uTipo > 1.5) break; float q = uI[i]; if (q < .02) continue; float r = uS[i].w, e = distance(vp, uS[i].xyz) + .003 * sin(vp.y * 90. + uT * 2. + float(i)) + .002 * sin(vp.x * 120. - uT * 1.6);
    vec3 k = mix(vec3(.98, .71, .17), vec3(.84, .15, .09), smoothstep(.2, .8, q)); float m = smoothstep(r, r * .12, e), nuc = smoothstep(r * .55, r * .30, e); b = mix(b, mix(b * k * 1.25, k * mix(.70, 1.08, c) + .16 * esp, nuc), m);
    float f = fract(uT * .32 + float(i) * .37), an = smoothstep(.0035, .0, abs(e - r * (1. + f * 1.1))) * (1. - f); b = mix(b, k, an * (float(i) == uSel ? .9 : .4)); brilho = max(brilho, max(m, an)); }
  float a; if (uTipo > .5) a = mix(1., clamp(.05 + rim * .45, 0., 1.), uApaga); else { a = mix(1., clamp(.045 + rim * .70, 0., 1.), uRaio); b = mix(b, mix(vec3(.16, .47, .55), b, brilho), uRaio); a = max(a, brilho * .92); }
  a *= uVe; cor = vec4(clamp(b, 0., 1.) * a, a);
}`;
