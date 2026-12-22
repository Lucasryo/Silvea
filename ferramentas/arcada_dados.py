DADOS=r'''
const NOMES = ['', 'incisivo central', 'incisivo lateral', 'canino', 'primeiro pré-molar', 'segundo pré-molar', 'primeiro molar', 'segundo molar', 'siso'];
const CIMA = [18, 17, 16, 15, 14, 13, 12, 11, 21, 22, 23, 24, 25, 26, 27, 28], BAIXO = [48, 47, 46, 45, 44, 43, 42, 41, 31, 32, 33, 34, 35, 36, 37, 38], TODOS = [...CIMA, ...BAIXO];
const FACES = ['O', 'V', 'L', 'M', 'D'];
const faceNome = (f, n) => f === 'O' ? (n % 10 < 4 ? 'incisal' : 'oclusal') : f === 'L' ? (n < 30 ? 'palatina' : 'lingual') : { V: 'vestibular', M: 'mesial', D: 'distal' }[f];
// preco de exemplo. Cada etapa: [visita, o que se faz, quanto, minutos]. As visitas vazias somem da linha do tempo
const VISITAS = [['5 de janeiro', '5 jan'], ['12 de janeiro', '12 jan'], ['26 de janeiro', '26 jan'], ['11 de maio', '11 mai']];
const TRAT = {
  rest: { nome: 'Restauração', dura: 'uma visita', etapas: (t) => [[0, 'Restauração', t.f && nf(t, 'carie') ? 240 + 90 * (nf(t, 'carie') - 1) : 380, 50]] },
  canal: { nome: 'Canal e coroa', dura: 'duas visitas', etapas: () => [[1, 'Tratamento de canal', 980, 90], [2, 'Coroa', 1650, 60]] },
  coroa: { nome: 'Coroa', dura: 'uma visita', etapas: () => [[2, 'Coroa', 1650, 60]] },
  impl: { nome: 'Implante', dura: 'duas visitas, 4 meses', etapas: () => [[1, 'Implante', 2400, 80], [3, 'Coroa do implante', 1650, 40]] },
  ponte: { nome: 'Ponte', dura: 'duas visitas', etapas: () => [[1, 'Preparo da ponte', 1500, 90], [2, 'Ponte de três dentes', 1950, 60]] },
  extr: { nome: 'Extração', dura: 'uma visita', etapas: () => [[1, 'Extração', 420, 40]] },
  espera: { nome: 'Esperar', dura: 'rever em 6 meses', etapas: () => [] }
};
const nf = (t, e) => Object.values(t.f || {}).filter((v) => v === e).length;
// quem decide e a pessoa: aqui so a ordem e o motivo de cada caminho, por regra visivel
function caminhos(n, t) {
  const c = nf(t, 'carie'), v = vizinhos(n).filter(Boolean), lados = v.join(' e o ');
  if (t.falta) return [['impl', `Não mexe nos vizinhos. O ${lados} estão inteiros.`, 'média'], ['ponte', `Mais rápida, mas desgasta o ${lados}.`], ['espera', 'Não custa nada hoje. Os vizinhos podem inclinar para o espaço.']];
  if (t.polpa) return [['canal', 'O nervo foi atingido. Trata por dentro e protege por fora.', 'alta'], ['extr', 'Se a raiz não puder ser salva.']];
  if (c > 2) return [['coroa', `${c} faces com cárie: sobra pouco dente para segurar a restauração.`, 'média'], ['rest', 'Guarda mais dente, com mais chance de quebrar.']];
  if (c) return [['rest', c === 1 ? 'Cárie em uma face só, sem nervo atingido.' : 'Cárie em duas faces, sem nervo atingido.', 'alta'], ['coroa', 'Se a cárie for mais funda do que parece.']];
  if (t.trinca) return [['rest', 'Quebra pequena, longe do nervo.', 'alta'], ['coroa', 'Se a quebra passar do meio do dente.']];
  return [];
}
const linhaDe = (n) => n < 30 ? CIMA : BAIXO, vizinhos = (n) => { const l = linhaDe(n), i = l.indexOf(n); return [l[i - 1], l[i + 1]]; };
const lugar = (n) => `${n < 30 ? 'em cima' : 'embaixo'}, à ${n % 100 < 20 || n > 40 ? 'direita' : 'esquerda'}`;
const simples = (n) => `dente ${n % 10 < 4 ? 'da frente' : 'de trás'}, ${lugar(n)}`;
const BOCA = { 21: { trinca: 1, nota: 'Quebrou em novembro.' }, 24: { canal: 1, coroa: 1, nota: 'Canal e coroa em 2019.' }, 26: { f: { O: 'rest' }, nota: 'Restaurado em 2021.' }, 36: { falta: 1, nota: 'Extraído em 2023.' }, 46: { f: { O: 'carie', D: 'carie' }, nota: 'Visto hoje no exame.' } };
const PLANO = [{ id: 1, n: 46, k: 'rest' }, { id: 2, n: 21, k: 'rest' }];
const FALA = 'Dezesseis, cárie na oclusal e na mesial. Quatorze, restauração antiga na distal. Vinte e sete, cárie na oclusal.';
// le o que foi dito ou escrito, por regras: numero do dente, o que tem e em qual face
const UNI = { um: 1, dois: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8 }, DEZ = { onze: 11, doze: 12, treze: 13, quatorze: 14, catorze: 14, quinze: 15, dezesseis: 16, dezessete: 17, dezoito: 18, vinte: 20, trinta: 30, quarenta: 40 };
function entende(txt) {
  let s = txt.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
  s = s.replace(/\b(vinte|trinta|quarenta) e (um|dois|tres|quatro|cinco|seis|sete|oito)\b/g, (_, a, b) => DEZ[a] + UNI[b]).replace(/\b(um|dois|tres|quatro) (um|dois|tres|quatro|cinco|seis|sete|oito)\b/g, (_, a, b) => `${UNI[a]}${UNI[b]}`).replace(/\b[a-z]+\b/g, (w) => DEZ[w] && DEZ[w] < 20 ? DEZ[w] : w);
  const r = [], m = [...s.matchAll(/(?<!\d)([1-4][1-8])(?!\d)/g)];
  m.forEach((x, i) => {
    const t = s.slice(x.index + 2, i + 1 < m.length ? m[i + 1].index : undefined), n = Number(x[1]), f = [[/oclus|incis|mastig/, 'O'], [/vestib/, 'V'], [/lingu|palat/, 'L'], [/mesia/, 'M'], [/dista/, 'D']].filter((q) => q[0].test(t)).map((q) => q[1]);
    const e = /ausente|falta|extraid/.test(t) ? 'falta' : /nervo|polpa/.test(t) ? 'polpa' : /quebr|fratur|trinc/.test(t) ? 'trinca' : /cari/.test(t) ? 'carie' : /restaur/.test(t) ? 'rest' : /canal/.test(t) ? 'canal' : /coroa/.test(t) ? 'coroa' : /higid|sadio|sem altera|normal/.test(t) ? 'ok' : ''; if (!e) return;
    const face = e === 'carie' || e === 'rest', chuta = face && !f.length; if (chuta) f.push('O'); const j = r.findIndex((q) => q.n === n && q.e === e); if (j >= 0) r[j].f = [...new Set([...r[j].f, ...f])]; else r.push({ id: `${n}${e}`, n, e, f: face ? f : [], cert: chuta ? 'média' : 'alta' });
  }); return r;
}
const DIZ = { falta: 'ausente', polpa: 'nervo atingido', trinca: 'quebrado', carie: 'cárie', rest: 'restaurado', canal: 'canal feito', coroa: 'coroa', ok: 'sem alteração' };
const juntaE = (l) => l.length < 2 ? l.join('') : `${l.slice(0, -1).join(', ')} e ${l[l.length - 1]}`;
const rs = (v) => `R$ ${String(Math.round(v)).replace(/\B(?=(\d{3})+$)/g, '.')}`;
const rsC = (v) => Math.abs(v - Math.round(v)) < .005 ? rs(v) : `${rs(Math.floor(v))},${String(Math.round(v % 1 * 100)).padStart(2, '0')}`;
const ICO = { carie: 'M12 5.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM12 9v3.5M12 15.2v.1', trinca: 'M13 3l-4 7 5 3-4 8', falta: 'M5 5l14 14M19 5L5 19', polpa: 'M13 3L6 13h5l-1 8 8-11h-6z', ok: 'M5 12.5l4.5 4.5L19 7.5', plano: 'M5 5h14v15H5zM5 10h14M9 3v4M15 3v4', mais: 'M12 5v14M5 12h14' };
const FRAG = `#version 300 es
precision highp float; in vec3 vp, vl, vn, vw; in float vo; out vec4 cor;
uniform mat4 uL; uniform float uF[5], uG[5]; uniform vec3 uCor, uMarca, uU, uV; uniform float uTipo, uFace, uHov, uSel, uCoroa, uSo, uPost, uApaga, uVe, uTrinca, uReal, uT;
float ruido(vec3 p){ return sin(p.x * 61. + sin(p.y * 47.) * 1.7) * sin(p.y * 53. + sin(p.z * 59.)) * sin(p.z * 49. + p.x * 31.); }
void main(){
  vec3 n = normalize(vn), v = normalize(-vw), l = normalize(vec3(-.45, .75, .80)), l2 = normalize(vec3(.85, .10, .45)); if (!gl_FrontFacing) n = -n; float nv = clamp(dot(n, v), 0., 1.), rim = pow(1. - nv, 2.6);
  float c = pow(clamp(dot(n, l) * .5 + .5, 0., 1.), 1.5), c2 = clamp(dot(n, l2), 0., 1.), ceu = n.y * .5 + .5, ao = vo * vo * .5 + vo * .5; vec3 hv = normalize(l + v); float e1 = pow(max(dot(n, hv), 0.), 70.), e2 = pow(max(dot(n, hv), 0.), 14.), e3 = pow(max(dot(n, normalize(l2 + v)), 0.), 40.);
  vec3 b; float a = uVe;
  if (uTipo < .5) {
    vec3 q = (uL * vec4(vp, 1.)).xyz; float au = abs(q.x), av = abs(q.y), lado = au * au / max(au * au + av * av, 1e-5), colo = q.z + lado * mix(.27, .16, uPost) - .04, ru = ruido(vp);
    if (uSo > .5 && colo > 1.05) discard;
    float quebra = uPost > .5 ? q.z * 1.5 + (1. - q.x) * .55 + (1. - q.y) * .35 - .62 : q.z * 1.35 + (1. - q.x) * .62 - .52; quebra += .035 * sin(q.x * 9. + q.y * 5.) + .02 * ru;
    float dentro = 0.; if (uTrinca > .01) { if (quebra < 0. && uTrinca > .99) discard; if (!gl_FrontFacing) dentro = 1.; } else if (!gl_FrontFacing) discard;
    float nu = dot(normalize(vl), uU), nw = dot(normalize(vl), uV), ro = pow(au * au * au + av * av * av, .3333), id, bd;
    if (uPost > .5) { float s = au - av, dO = ro - .60; if (dO < 0. && q.z < .75) { id = 0.; bd = -dO; } else { id = s > 0. ? (q.x > 0. ? 3. : 4.) : (q.y > 0. ? 1. : 2.); bd = min(q.z < .75 ? dO : 9., abs(s) * .75); } }
    else { float dO = q.z - .15, s = au - .70 + .25 * (abs(nu) - abs(nw)); if (dO < 0.) { id = 0.; bd = -dO * 1.6; } else { id = s > 0. ? (q.x > 0. ? 3. : 4.) : (nw > 0. ? 1. : 2.); bd = min(dO * 1.2, abs(s) * .8); } }
    bd = min(bd, abs(1. - colo) * .8); float raiz = smoothstep(.96, 1.05, colo); if (colo > 1.02) id = -1.;
    vec3 esm = mix(vec3(.94, .955, .97), vec3(1., .955, .865), smoothstep(-.05, .55, q.z)); esm = mix(esm, vec3(.98, .89, .745), smoothstep(.50, 1.05, q.z)); vec3 base = mix(esm, vec3(.955, .86, .70), raiz);
    if (dentro > .5) base = vec3(.93, .80, .58);
    float brilho = 1. - raiz * .75; if (uCoroa > .01) { float ate = smoothstep(0., .04, uCoroa * 1.12 - colo); base = mix(base, vec3(.985, .985, .97), ate * (1. - raiz)); brilho += ate * .5 * (1. - raiz); base = mix(base, uMarca * .8 + .12, smoothstep(.035, .012, abs(colo - .985)) * ate * .75); }
    int k = int(id + .5); float est = 0., g = 0.; if (id > -.5) { est = uF[k]; g = uG[k]; }
    float sulco = mix(1., vo, .65) * mix(1., smoothstep(-.02, .10, bd), .0);
    b = base * (mix(vec3(.47, .435, .43), vec3(.975, .97, .955), c * .86 + ceu * .14) * mix(vec3(.66, .54, .44), vec3(1.), ao)) + vec3(.035, .045, .06) * c2;
    if (est > .5) {
      float meio = k == 0 ? bd * (uPost > .5 ? 1.7 : 5.) : min(bd * 1.7, min(smoothstep(.98, .50, colo), smoothstep(.0, .35, q.z)) * .9);
      if (est < 1.5) { float m = meio + .07 * ru + .05 * sin(q.x * 13. + q.y * 11.) - (k == 0 ? .40 : .46) + (1. - g) * .9; float som = smoothstep(-.24, .10, m), nuc = smoothstep(.03, .30, m); b = mix(b, b * vec3(.76, .55, .35), som * .8); b = mix(b, vec3(.30, .165, .09) * (.45 + c * .8), nuc); brilho *= 1. - som; }
      else { float m = meio + .025 * sin(q.x * 9. + q.y * 7.) - .10, dg = smoothstep(.0, .035, m), lin = smoothstep(.035, .0, abs(m)); vec3 res = (est < 2.5 ? vec3(.86, .885, .90) : vec3(1., .995, .97)) * mix(.70, 1.04, c); float ch = smoothstep(0., .12, g * 1.15 - (1. - meio)); if (est > 2.5) { b = mix(b, vec3(.17, .085, .045), dg * (1. - ch) * .7); dg *= ch; } b = mix(b, res, dg); b = mix(b, est > 2.5 ? uMarca : vec3(.48, .52, .55), lin * .75 * (est > 2.5 ? g : 1.)); brilho += dg * .3; }
    }
    if (uTrinca > .01 && uTrinca < .99 && quebra < .0) { b = mix(b, vec3(1., .995, .97) * mix(.72, 1.04, c), .9); b = mix(b, uMarca, smoothstep(-.05, -.0, quebra) * .8); }
    if (uTrinca > .99 && quebra < .045) b *= vec3(.88, .78, .62);
    b += (vec3(.42) * e1 + vec3(.07, .07, .065) * e2 + vec3(.16, .18, .20) * e3) * brilho + vec3(.05, .06, .075) * rim * (1. - raiz * .6);
    if (uSel > .01 && id > -.5) { float ln = smoothstep(.020, .006, bd); b = mix(b, uMarca, ln * .55 * uSel); if (abs(id - uFace) < .5) b = mix(b, b * .35 + uMarca * .75, uHov * .55); }
    b = mix(b, b * .55 + uMarca * .62, uReal * .5 * (.55 + .45 * rim)); b += uMarca * uReal * rim * .7;
    float vid = clamp(.10 + rim * .75 + e1 * .5, 0., 1.); a *= mix(1., vid, uApaga); b = mix(b, b * vec3(.86, .90, .95), uApaga * .5);
  } else if (uTipo < 1.5) {
    float pt = ruido(vp * 1.9) * .5 + .5; b = mix(vec3(.52, .20, .22), vec3(.93, .585, .565), c * .86 + ceu * .14) * mix(vec3(.60, .36, .36), vec3(1.), ao); b += vec3(.30, .26, .25) * e2 * (.55 + .45 * pt) + vec3(.28) * e1 + vec3(.10, .06, .06) * c2 + vec3(.13, .06, .06) * rim;
    float vid = clamp(.07 + rim * .62, 0., 1.); a *= mix(1., vid, uApaga); b = mix(b, vec3(.93, .60, .58), uApaga * .5);
  } else if (uTipo < 2.5) { float fx = smoothstep(.25, .75, n.x * .5 + .5) * .5 + smoothstep(-.2, .9, n.y) * .5; b = mix(vec3(.30, .33, .37), vec3(.90, .92, .95), fx * .6 + c * .4) + vec3(.7) * e1 + vec3(.25) * e3; b = mix(b, uMarca, uReal * .35 * rim); }
  else { b = uCor * mix(.55, 1.12, c) + vec3(.35) * e1 + uCor * rim * .3; }
  cor = vec4(clamp(b, 0., 1.) * a, a);
}`;
'''
