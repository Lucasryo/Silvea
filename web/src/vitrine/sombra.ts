/** Os programas da placa de vídeo do site: a gota âmbar ao vivo, a janela que se abre dela para a peça filmada, e o acabamento. */

/** Ruído suave, para a gota se juntar de um jeito e não de uma vez. */
const COMUM = `
float acaso(vec3 p){ p = fract(p * .3183099 + .1); p *= 17.; return fract(p.x * p.y * p.z * (p.x + p.y + p.z)); }
float ruido(vec3 x){ vec3 i = floor(x), f = fract(x); f = f * f * (3. - 2. * f);
  return mix(mix(mix(acaso(i), acaso(i + vec3(1,0,0)), f.x), mix(acaso(i + vec3(0,1,0)), acaso(i + vec3(1,1,0)), f.x), f.y),
             mix(mix(acaso(i + vec3(0,0,1)), acaso(i + vec3(1,0,1)), f.x), mix(acaso(i + vec3(0,1,1)), acaso(i + vec3(1,1,1)), f.x), f.y), f.z); }`;

export const VERT = `#version 300 es
precision highp float;
in vec3 p; in vec3 n; in float o;
uniform mat4 uP, uV, uM; uniform vec4 uG; uniform mat3 uInc; uniform float uF, uT, uMole;
out vec3 vw, vn; out float vo;
${COMUM}
vec3 gota(vec3 d){ float c = clamp((d.y - .5) / .5, 0., 1.); return d * (.77 + .48 * c * c * c * c * c) * (1. + .035 * sin(d.x * 3. + uT * 1.3) * sin(d.y * 2.6 - uT) + uMole * .16 * sin(d.y * 5. + uT * 9.)); }
void main(){
  float l = length(p); vec3 d = l > 1e-5 ? p / l : vec3(0, 1, 0);
  // Cada parte assenta na sua hora: da gota lisa e viva para a gota com o corte da marca.
  float q = ruido(d * 2.1 + 3.); float f = smoothstep(q * .5, q * .5 + .5, uF);
  vec3 t = normalize(abs(d.y) < .9 ? cross(d, vec3(0, 1, 0)) : vec3(1, 0, 0)), b = cross(d, t);
  vec3 g0 = gota(d), g1 = gota(normalize(d + t * .02)), g2 = gota(normalize(d + b * .02));
  vec3 ng = normalize(cross(g1 - g0, g2 - g0)); ng *= sign(dot(ng, d));
  vec3 a = uG.xyz + uG.w * .985 * (uInc * g0), w = (uM * vec4(p, 1.)).xyz, nw = normalize(mat3(uM) * n);
  vec3 pw = mix(a, w, f); pw += nw * sin(f * 3.14159) * .06 * uG.w * sin(d.y * 7. + d.x * 5. + uT * 3.);
  vw = pw; vn = normalize(mix(uInc * ng, nw, f) + 1e-5); vo = mix(1., o, f);
  gl_Position = uP * uV * vec4(pw, 1.);
}`;

/** O estúdio: caixas de luz em volta da peça, e mais nada. É o que se vê refletido na gota. */
const ESTUDIO = `
float caixa(vec3 r, vec3 d, vec3 u, vec2 t, float s){ float k = dot(r, d); if (k <= .02) return 0.; vec3 v = cross(d, u); vec2 q = abs(vec2(dot(r, v), dot(r, u)) / k) - t; float e = length(max(q, 0.)) + min(max(q.x, q.y), 0.); return smoothstep(s, -s, e) * smoothstep(.02, .3, k); }
vec3 estudio(vec3 r, float s){ vec3 c = vec3(0);
  c += vec3(1.00, .985, .96) * 1.55 * caixa(r, normalize(vec3(-.75, .62, .55)), normalize(vec3(.4, .8, -.3)), vec2(.34, .62), .05 + s);
  c += vec3(.92, .96, 1.0) * 1.10 * caixa(r, normalize(vec3(.96, .18, -.10)), vec3(0, 1, 0), vec2(.10, 1.1), .04 + s);
  c += vec3(1.0, .97, .92) * 1.25 * caixa(r, normalize(vec3(-.55, .12, -.83)), vec3(0, 1, 0), vec2(.22, 1.3), .05 + s);
  c += vec3(.88, .93, 1.0) * .34 * caixa(r, normalize(vec3(.35, -.85, .30)), normalize(vec3(1., .3, 0.)), vec2(.5, .3), .25 + s);
  return c + vec3(.016, .016, .018) * (r.y * .5 + .5); }`;

export const FRAG = `#version 300 es
precision highp float;
in vec3 vw, vn; in float vo; out vec4 cor;
uniform vec3 uOlho;
${ESTUDIO}
const vec3 AMBAR = vec3(.976, .655, .115);
vec3 ambar(vec3 n, vec3 v, float ao, float fundo){
  float nv = clamp(dot(n, v), 0., 1.), fr = .04 + .96 * pow(1. - nv, 5.);
  vec3 r1 = refract(-v, n, 1. / 1.36), dentro = normalize(r1 - n * .22);
  // A luz atravessa: do lado oposto à caixa ele acende, e no meio fica fundo como mel.
  vec3 passa = estudio(-reflect(-dentro, n), .55) * 1.25 + estudio(dentro, .7) * .9; float grossa = mix(.35, 1.25, nv) * fundo;
  vec3 mel = exp(-grossa * vec3(.08, .60, 3.0));
  vec3 c = passa * mel * vec3(1., .86, .42) + AMBAR * (.17 + .28 * pow(1. - nv, 1.6)) * mix(.55, 1., ao);
  return (c + estudio(reflect(-v, n), .0) * fr * 1.5 + estudio(reflect(-v, n), .03) * .10) * mix(.10, 1., ao); }
void main(){
  vec3 v = normalize(uOlho - vw), n = normalize(vn); if (!gl_FrontFacing) n = -n;
  vec3 c = ambar(n, v, vo, 1.) + AMBAR * .12 * (.35 + .65 * pow(1. - clamp(dot(n, v), 0., 1.), 1.5));
  // O claro demais vai para o branco sem trocar de cor: âmbar não vira amarelo.
  float mx = max(c.r, max(c.g, c.b)); if (mx > .7) { float cabe = .7 + .3 * (1. - exp(-(mx - .7) * 1.3)); c = mix(c / mx, vec3(1.), .55 * smoothstep(1.1, 2.6, mx)) * cabe; }
  cor = vec4(pow(clamp(c, 0., 1.), vec3(.90)), 1.);
}`;

/** A peça filmada, num quadrado que se vira de leve para o mouse. */
export const VERT_FOTO = `#version 300 es
uniform mat4 uP, uV, uM; out vec2 q;
void main(){ q = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.; gl_Position = uP * uV * uM * vec4(q, 0., 1.); }`;
export const FRAG_FOTO = `#version 300 es
precision highp float; in vec2 q; out vec4 cor;
uniform sampler2D uA, uB, uVai; uniform float uMix, uPasso, uVe, uPulso, uT, uSolta; uniform vec2 uJanela;
// Quanto cada ponto anda até o quadro seguinte (metade esquerda) e de volta (direita), em fração do quadro.
vec2 anda(vec2 p, float lado){
  vec2 h = vec2(1., .5) / vec2(textureSize(uVai, 0)); p = clamp(p, h, 1. - h);
  return (texture(uVai, vec2(p.x * .5 + lado, p.y)).rg * 255. - 128.) / 127. * uPasso;
}
// O instante entre dois quadros: cada um leva a sua imagem até lá, e onde os dois discordam vale o que não estava escondido.
vec4 meio(vec2 t){
  if (uMix < .002) return texture(uA, t);
  if (uPasso <= 0.) return mix(texture(uA, t), texture(uB, t), uMix);
  vec2 a = t, b = t;
  for (int i = 0; i < 4; i++) { a = t - uMix * anda(a, 0.); b = t - (1. - uMix) * anda(b, .5); }
  vec2 va = anda(a, 0.), vb = anda(b, .5);
  vec2 ea = (va + anda(a + va, .5)) * 180., eb = (vb + anda(b + vb, 0.)) * 180.;
  // Conta que não fechou não vale: sem isto, onde uma parte descobre a outra, sobravam estilhaços.
  vec2 ra = (a + uMix * va - t) * 300., rb = (b + (1. - uMix) * vb - t) * 300.;
  float wa = (1. - uMix) * (exp(-dot(ra, ra)) + 1e-3) * (exp(-dot(ea, ea)) + 1e-2), wb = uMix * (exp(-dot(rb, rb)) + 1e-3) * (exp(-dot(eb, eb)) + 1e-2);
  // Nas duas pontas o par é um quadro só. Sem isto, o pedaço que só um deles tem entrava inteiro no último instante.
  float w = clamp(wb / (wa + wb), smoothstep(.55, 1., uMix), smoothstep(0., .45, uMix));
  // Ler entre dois pontos amacia a imagem, e só no meio do caminho: devagar, ela parecia respirar. O detalhe volta na mesma medida.
  vec2 h = 1. / vec2(textureSize(uA, 0)); vec4 x = mix(texture(uA, a), texture(uB, b), w), y = vec4(0);
  for (int i = 0; i < 4; i++) { vec2 v = (i < 2 ? vec2(h.x, 0.) : vec2(0., h.y)) * (i % 2 == 0 ? 1. : -1.); y += mix(texture(uA, a + v), texture(uB, b + v), w); }
  return clamp(x + (x - y * .25) * .65 * min(1., 6.4 * uMix * (1. - uMix)), 0., 1.);
}
void main(){
  // O contorno da gota da marca, inclinada 42 graus, que cresce e arredonda.
  float l = length(q); vec2 d = l > 1e-4 ? q / l : vec2(0, 1); d = vec2(.7431 * d.x - .6691 * d.y, .6691 * d.x + .7431 * d.y);
  float c = clamp((d.y - .5) / .5, 0., 1.), r = mix(.77 + .48 * c * c * c * c * c, .97, uJanela.y);
  r *= uJanela.x * .985 * (1. + .035 * sin(d.x * 3. + uT * 1.3) * sin(d.y * 2.6 - uT));
  float fora = l - r, abre = smoothstep(1.2, .3, uJanela.x), fio = fwidth(l) * 1.2;
  // Perto da borda a peça se dobra, como vista por dentro da água.
  vec2 s = q * (1. - .42 * abre * pow(clamp(l / max(r, .01), 0., 1.), 3.));
  s *= 1. - uPulso * .030 * smoothstep(.95, .1, l);
  vec2 t = vec2(s.x, -s.y) * .5 + .5;
  vec4 x = meio(t);
  // Recortada, a imagem traz a própria borda; filmada, ela se apaga antes de o quadrado acabar.
  vec2 b = smoothstep(1., .72, abs(q)); float some = uSolta > .5 ? 1. : b.x * b.y, dentro = uJanela.x > 1.7 ? 1. : smoothstep(fio, -fio, fora);
  vec3 luz = x.rgb + vec3(.92, .96, 1.) * abre * (.55 * exp(-pow(fora / .016, 2.)) + .20 * smoothstep(-.22, 0., fora));
  float a = uSolta > .5 ? mix(x.a, 1., abre) : 1.;
  cor = vec4(luz * some, a * some) * dentro * uVe;
}`;

export const VERT_TELA = `#version 300 es
out vec2 q; void main(){ q = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(q * 2. - 1., 0., 1.); }`;
/** Guarda só o que brilha, borrado. */
export const FRAG_BRILHO = `#version 300 es
precision highp float; in vec2 q; out vec4 cor; uniform sampler2D uA; uniform vec2 uPasso; uniform float uSo;
void main(){ vec3 s = vec3(0); float t = 0.; for (int i = -6; i <= 6; i++) { float w = exp(-float(i * i) / 14.); vec3 c = texture(uA, q + uPasso * float(i)).rgb; if (uSo > .5) c *= smoothstep(.62, 1., max(c.r, max(c.g, c.b))); s += c * w; t += w; } cor = vec4(s / t, 1.); }`;
/** Junta tudo e põe grão para o preto não fazer degrau. */
export const FRAG_FIM = `#version 300 es
precision highp float; in vec2 q; out vec4 cor; uniform sampler2D uA, uB; uniform float uT, uForca; uniform vec2 uVeu;
float gr(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
void main(){
  vec3 c = texture(uA, q).rgb + texture(uB, q).rgb * uForca;
  c *= 1. - .30 * smoothstep(.45, 1.05, length((q - .5) * vec2(1.15, 1.)));
  // Onde há texto, a cena baixa a luz: a palavra nunca briga com a peça.
  float perto = uVeu.x == 0. ? smoothstep(.50, .36, q.y) : smoothstep(.55, .34, uVeu.x < 0. ? q.x : 1. - q.x); c *= (1. - .84 * uVeu.y * perto) * (1. - .65 * smoothstep(.86, .97, q.y) * uVeu.y);
  c += (gr(gl_FragCoord.xy + fract(uT) * 61.) - .5) * .014; cor = vec4(c, 1.);
}`;
