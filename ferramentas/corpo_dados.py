DADOS=r'''
// nome no modelo, nome na tela, cor, achados comuns, registro do paciente, frase de exame normal (so entra se a pessoa marcar)
const ORGAOS = [
  ['cerebro', 'Cérebro', [0.90, 0.70, 0.66], ['Enxaqueca', 'Tontura', 'Esquecimento'], 'Sem registro.', 'Sem déficit neurológico focal.'],
  ['tireoide', 'Tireoide', [0.85, 0.48, 0.36], ['Nódulo', 'Aumentada', 'Dolorida'], 'Exame de sangue normal em setembro.', 'Tireoide de tamanho normal, sem nódulos à palpação.'],
  ['pulmao', 'Pulmões', [0.92, 0.66, 0.62], ['Chiado', 'Tosse', 'Falta de ar'], 'Sem registro.', 'Murmúrio vesicular presente, sem ruídos adventícios.'],
  ['coracao', 'Coração', [0.80, 0.24, 0.21], ['Palpitação', 'Sopro', 'Pressão alta'], 'Pressão 13 por 8 hoje, às 10:17.', 'Ritmo regular em 2 tempos, bulhas normofonéticas, sem sopros.'],
  ['figado', 'Fígado', [0.62, 0.28, 0.22], ['Gordura', 'Aumentado', 'Dolorido'], 'Sem registro.', 'Fígado não palpável.'],
  ['vesicula', 'Vesícula', [0.42, 0.62, 0.34], ['Pedra', 'Cólica', 'Retirada'], 'Sem registro.', 'Sinal de Murphy negativo.'],
  ['estomago', 'Estômago', [0.90, 0.58, 0.47], ['Azia', 'Gastrite', 'Enjoo'], 'Azia com anti-inflamatório, em outubro.', 'Estômago sem dor à palpação.'],
  ['baco', 'Baço', [0.55, 0.24, 0.34], ['Aumentado', 'Dolorido'], 'Sem registro.', 'Baço não palpável.'],
  ['pancreas', 'Pâncreas', [0.93, 0.70, 0.36], ['Inflamado', 'Glicose alta'], 'Glicose 94 em setembro.', 'Sem dor à palpação profunda acima do umbigo.'],
  ['rins', 'Rins', [0.68, 0.31, 0.25], ['Pedra', 'Infecção', 'Dor ao toque'], 'Ultrassom sem alteração, em junho.', 'Sinal de Giordano negativo.'],
  ['grosso', 'Intestino grosso', [0.87, 0.60, 0.50], ['Preso', 'Solto', 'Gases'], 'Sem registro.', 'Abdome flácido, sem massas palpáveis.'],
  ['fino', 'Intestino fino', [0.95, 0.75, 0.67], ['Cólica', 'Sensibilidade a leite'], 'Sem registro.', 'Ruídos do intestino presentes.'],
  ['bexiga', 'Bexiga', [0.95, 0.76, 0.34], ['Ardência', 'Urgência', 'Infecção'], 'Sem registro.', 'Bexiga não palpável, sem dor no baixo ventre.']
];
const VASOS = [['arterias', [0.80, 0.17, 0.15]], ['veias', [0.24, 0.39, 0.66]]];
// nome, x (lado direito negativo), y, z, tem lado
const REG = [['Cabeça e pescoço', [['Testa', 0, 1.74, .1], ['Rosto', .035, 1.65, .1, 1], ['Garganta', 0, 1.53, .1], ['Nuca', 0, 1.60, -.12]]], ['Frente do tronco', [['Peito', .085, 1.37, .15, 1], ['Costela', .11, 1.22, .13, 1], ['Estômago', 0, 1.22, .16], ['Barriga', 0, 1.04, .15], ['Virilha', .075, .925, .13, 1]]], ['Costas', [['Entre os ombros', 0, 1.42, -.15], ['Meio', 0, 1.28, -.15], ['Lombar', .05, 1.09, -.15, 1], ['Glúteo', .08, .92, -.18, 1]]], ['Braços', [['Ombro', .19, 1.44, .05, 1], ['Cotovelo', .235, 1.165, -.08, 1], ['Punho', .27, .925, .06, 1], ['Mão', .295, .86, .07, 1]]], ['Pernas', [['Quadril', .18, .93, .01, 1], ['Coxa', .10, .70, .12, 1], ['Joelho', .085, .485, .08, 1], ['Panturrilha', .085, .33, -.12, 1], ['Tornozelo', .10, .10, .02, 1], ['Pé', .085, .04, .12, 1]]]];
const perto = (a) => a[0].toUpperCase() + a.slice(1);
function regiao(x, y, z) {
  const a = Math.abs(x), L = x > 0, f = z > (y < 0.45 ? -0.02 : -0.004), o = L ? 'esquerdo' : 'direito', e = L ? 'esquerda' : 'direita';
  if (y < 1.36 && y > 0.70 && a > (y > 1.2 ? 0.164 + (y - 1.2) * 0.16 : 0.164 + Math.min(0.03, (1.2 - y) * 0.13))) return y > 1.21 ? `braço ${o}` : y > 1.13 ? `cotovelo ${o}` : y > 0.955 ? `antebraço ${o}` : y > 0.9 ? `punho ${o}` : `mão ${e}`;
  if (y > 1.575) return y > 1.76 ? 'topo da cabeça' : z < -0.035 ? (y < 1.67 ? 'nuca' : 'atrás da cabeça') : a > 0.058 ? `lado ${o} da cabeça` : y > 1.70 ? 'testa' : 'rosto'; if (y > 1.495 && a < 0.09) return f ? 'garganta' : 'nuca';
  if (a > 0.135 && y > 1.35) return `ombro ${o}`;
  if (y > 0.875) { const m = a < (f ? 0.045 : 0.032); if (f) return y > 1.45 ? `clavícula ${e}` : y > 1.27 ? (m ? 'centro do peito' : `peito, lado ${o}`) : y > 1.15 ? (m ? 'boca do estômago' : `costela ${e}`) : a > 0.125 ? `quadril ${o}` : y > 1.0 ? (m ? 'barriga' : `barriga, lado ${o}`) : m ? 'baixo ventre' : `virilha ${e}`; return y > 1.37 ? (m ? 'entre os ombros' : `trapézio ${o}`) : y > 1.18 ? (m ? 'meio das costas' : `costas, lado ${o}`) : y > 1.01 ? (m ? 'lombar' : `lombar, lado ${o}`) : m ? 'cóccix' : a > 0.145 ? `quadril ${o}` : `glúteo ${o}`; }
  return y > 0.55 ? (f ? `coxa ${e}` : `coxa ${e}, atrás`) : y > 0.43 ? (f ? `joelho ${o}` : `joelho ${o}, atrás`) : y > 0.13 ? (f ? `canela ${e}` : `panturrilha ${e}`) : y > 0.075 ? `tornozelo ${o}` : `pé ${o}`;
}
const FRAG = `#version 300 es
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
'''
