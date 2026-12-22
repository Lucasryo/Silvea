/* O corte em pé, 1080x1920. Não é o filme deitado encolhido: cada momento mostra um recorte só, grande, da mesma foto.
   Nada importante nos 250 px do alto nem nos 340 px de baixo, onde os aplicativos põem os botões deles. */
const DURA = 27;

/* ---------- A linha do dia ---------- */
const TRACOS = [...L.dia0.map((d) => ({ ...d })), ...L.dia2.filter((d) => d.x === 60 && d.f === 0).map((d) => ({ ...d, nova: 1 }))].map((d, i) => ({ ...d, i, e: el('traco', $('tracos')) }));
const selma = TRACOS.find((d) => d.x === 60 && d.f === 0 && !d.nova), odete = TRACOS.find((d) => d.nova);
const MIN = [[0, 480], [1.3, 620, 1.1], [9.6, 666, 1], [16.7, 647, 2, 1], [19.3, 666, .8]];
const PE = [[0, 960], [1, 720, 1.3], [14.9, 1290, .9], [19.25, 720, .8], [21.7, 760, 1]];
const GROSSO = [[0, 2.6], [1, 1.5, 1.3], [14.9, 3.4, .9], [19.25, 1.5, .8], [21.7, 1.7, 1]];
const VE = [[0, 0, 100], [14.9, 27.2, 34.2, .9], [19.25, 0, 100, .8]];
const BANDEIRAS = [
  { min: 648.6, t: 'Chegou', s: 'Ângela, pelo celular', alto: 400, some: 18.38 },
  { min: 657, t: 'R$ 350 no Pix', s: 'Recebido no balcão', alto: 190, some: 17.64 },
].map((b) => { const h = el('haste', $('bandeiras')), e = el('bandeira', $('bandeiras')); e.innerHTML = `<b>${b.t}</b><small>${b.s}</small>`; return { ...b, e, h }; });

/* ---------- Os recortes ---------- */
/* r: o pedaço da foto, em px da tela. W: a largura dele no quadro. A menor letra da tela tem 13 px e sai com 34 ou mais. */
const CARTAO = [551, 383, 255, 49], FATIA = [229, 552, 319, 148], LINHA = [834, 543, 398, 62];
const PECAS = [
  { de: 1.75, ate: 5.8, x: 60, y: 810, W: 936, r: FATIA, muda: [{ em: 0, i: 'agenda' }, { em: 3.15, i: 'abriu', de: [410, 597] }] },
  { de: 3.35, ate: 5.8, x: 60, y: 1300, W: 1000, r: [926, 684, 366, 79], muda: [{ em: 0, i: 'abriu' }], toques: [[5.4, 1237, 724]] },
  { de: 5.8, ate: 8.2, x: 60, y: 810, W: 936, r: [430, 172, 290, 86], borda: 24, muda: [{ em: 0, i: 'quem' }] },
  { de: 5.92, ate: 8.2, x: 60, y: 1150, W: 936, r: [716, 196, 211, 41], liso: 1, muda: [{ em: 0, i: 'quem' }, { em: 6.6, i: 'chamou', de: [783, 217] }], toques: [[6.6, 783, 217], [7.8, 883, 217]] },
  { de: 8.2, ate: 9.7, x: 60, y: 810, W: 936, r: FATIA, muda: [{ em: 0, i: 'odete' }] },
  { de: 9.75, ate: 11.75, x: 32.5, y: 810, W: 936, r: CARTAO, muda: [{ em: 0, i: 'antes' }] },
  { de: 9.95, ate: 11.75, x: 32.5, y: 1020, W: 960, r: [836, 494, 364, 46], muda: [{ em: 0, i: 'pagou' }] },
  { de: 10.15, ate: 11.75, x: 32.5, y: 1170, W: 700, r: [836, 650, 177, 34], liso: 1, muda: [{ em: 0, i: 'pagou' }], toques: [[11.35, 925, 667]] },
  { de: 11.72, ate: 14.85, x: 32.5, y: 810, W: 1044, r: LINHA, liso: 1, muda: [{ em: 0, i: 'pergunta' }, { em: 12.4, i: 'junto', de: [860, 564], dy: -129.5 }], toques: [[12.4, 860, 564]] },
  { de: 12.6, ate: 14.85, x: 32.5, y: 1005, W: 1044, r: [834, 482, 398, 73], liso: 1, muda: [{ em: 0, i: 'junto' }, ...[1, 2, 3, 4].map((k) => ({ em: 12.75 + k * 0.12, i: 'porque' + k }))] },
  { de: 13.05, ate: 14.85, x: 32.5, y: 1218, W: 1044, r: [834, 652, 398, 122], liso: 1, muda: [{ em: 0, i: 'porque4' }, ...[1, 2, 3, 4].map((k) => ({ em: 13.35 + k * 0.15, i: 'pin' + k }))], toques: [[14.4, 1033, 755]] },
  { de: 19.6, ate: 21.75, x: 32.5, y: 810, W: 936, r: CARTAO, muda: [{ em: 0, i: 'pagou' }, { em: 20.1, i: 'voltou', de: [678, 407] }] },
  { de: 20.35, ate: 21.75, x: 32.5, y: 1040, W: 984, r: [495, 787, 368, 38], canto: 22, muda: [{ em: 0, i: 'voltou' }] },
];
for (const c of PECAS) {
  c.e = el('peca', $('pecas'));
  c.z = c.W / c.r[2]; c.H = c.r[3] * c.z;
  for (const m of c.muda) { m.e = pega(m.i).cloneNode(); c.e.append(m.e); }
  c.onda = el('onda', c.e); c.tinge = el('tinge', c.e);
}

const FRASES = [
  { de: -9, ate: 2.1, y: 340, t: 140, f: ['Aí o', 'telefone tocou.'] },
  { de: 2.35, ate: 9.3, y: 370, t: 114, f: ['A vaga já abre', 'com quem espera.'] },
  { de: 9.65, ate: 14.35, y: 370, t: 220, f: ['Errou?'] },
  { de: 14.62, ate: 19.25, y: 380, t: 260, f: ['Desfaz.'] },
  { de: 19.7, ate: 21.5, y: 350, t: 132, f: ['Até o dinheiro', 'volta.'] },
];
for (const x of FRASES) {
  x.e = document.createElement('p'); x.e.className = 'frase'; x.e.style.cssText = `top:${x.y}px;font-size:${x.t}px`; x.p = [];
  for (const l of x.f) { const d = document.createElement('div'); for (const p of l.split(/(?<= )/)) { const s = document.createElement('span'); s.textContent = p; d.append(s); x.p.push(s); } x.e.append(d); }
  $('frases').append(x.e);
}

/* ---------- O quadro ---------- */
function quadro(t) {
  const linha = { y: anda(t, PE), k: anda(t, GROSSO), a: anda(t, VE.map(([e, x, , d]) => [e, x, d])), b: anda(t, VE.map(([e, , x, d]) => [e, x, d])) };
  const px = (p) => (p - linha.a) / (linha.b - linha.a) * 1080;
  const fim = curva(trecho(t, 21.7, 22.8)), minuto = anda(t, MIN), aqui = (minuto - 480) / 6, K = linha.k;

  for (const d of TRACOS) {
    let o = 1, w = d.w;
    const bate = curva(trecho(t, acaso(d.i) * 0.1, 0.55 + acaso(d.i) * 0.2)), volta = curva(trecho(t, 1.0 + acaso(d.i, 3) * 0.2, 1.9 + acaso(d.i, 3) * 0.2)), f = bate * (1 - volta);
    const treme = t < 1.2 ? Math.sin(t * 60 + d.i) * 7 * (trecho(t, 0, 0.08) - trecho(t, 0.35, 0.5)) + Math.sin(t * 60 + d.i * 2) * 6 * (trecho(t, 0.6, 0.68) - trecho(t, 0.9, 1.05)) : 0;
    const dx = (acaso(d.i, 1) - 0.5) * 300 * f + treme + Math.sin(t * 3 + d.i * 2) * 14 * f, dy = (acaso(d.i, 2) - 0.3) * 520 * f + Math.cos(t * 2.6 + d.i) * 14 * f, g = (acaso(d.i, 4) - 0.5) * 70 * f;
    if (d === selma) o = 1 - curva(trecho(t, 3.2, 3.9));
    if (d === odete) o = curva(trecho(t, 8.1, 8.8));
    const passou = trecho(aqui, d.x + d.w - 1, d.x + d.w + 1), X = px(d.x), W = px(d.x + w) - X - 4, h = 7 * K, y = linha.y - (9 + d.f * 13) * K - h;
    const vai = curva(trecho(t, 21.6 + acaso(d.i) * 0.3, 22.5 + acaso(d.i) * 0.3));
    d.e.style.cssText = `left:${entre(X, 540, vai) + dx}px;top:${entre(y, linha.y - 6, vai) + dy}px;width:${Math.max(0, entre(W, 0, vai) * o)}px;height:${h}px;background:${d.c};opacity:${Math.min(1, o * 3) * (1 - 0.68 * passou) * (vai < 1 ? 1 : 0)};transform:rotate(${g}deg)`;
  }

  const surge = curva(trecho(t, 1.3, 1.9)), xa = entre(px(aqui), 540, fim), some = trecho(t, 22.4, 22.7), vira = curva(trecho(t, 22.3, 22.9));
  $('nivel').style.cssText = `top:${linha.y - 2.5 * K}px;height:${5 * K}px;left:${540 * fim}px;width:${Math.max(0, xa - 540 * fim)}px;opacity:${t > 1.3 ? 1 - some : 0}`;
  $('trilho').style.cssText = `top:${linha.y - 1}px;transform:scaleX(${1 - fim})`;
  const cresce = 1 + 0.35 * (K - 1.5) / 1.9 * (1 - fim), aw = entre(142 * cresce, 80, vira), ah = entre(58 * cresce, 80, vira), ax = Math.min(1080 - aw / 2 - 10, Math.max(aw / 2 + 10, xa));
  $('agora').textContent = vira > 0.2 ? '' : `${String(Math.floor(minuto / 60)).padStart(2, '0')}:${String(Math.floor(minuto % 60)).padStart(2, '0')}`;
  const [r1, r2] = [entre(12, 50, vira), entre(0, 50, vira)];
  $('agora').style.cssText = `left:${ax - aw / 2}px;top:${entre(linha.y - ah, 760 - ah / 2, vira)}px;width:${aw}px;height:${ah}px;line-height:${ah}px;font-size:${ah * 0.68}px;border-radius:${r1}px ${r1}px ${r2}px ${r2}px;transform:scale(${surge});transform-origin:50% 100%;opacity:${t > 22.95 ? 0 : 1}`;

  $('dedo').style.opacity = 0;
  for (const c of PECAS) {
    const vivo = t >= c.de && t < c.ate + 0.1;
    c.e.style.visibility = vivo ? 'visible' : 'hidden';
    if (!vivo) { for (const m of c.muda) m.e.style.visibility = 'hidden'; continue; }
    // O primeiro nasce do traço dele na linha; os de baixo nascem no lugar, para não cobrir ninguém. Todos voltam para a linha.
    const p = curva(trecho(t, c.de, c.de + 0.8)) * (1 - curva(trecho(t, c.ate - 0.3, c.ate + 0.1)));
    const tx = px(c.x), X = entre(tx, (1080 - c.W) / 2, p), Y = entre(c.y > 815 && t < c.ate - 0.3 ? c.y : linha.y, c.y, p), W = entre(90, c.W, p), H = entre(8, c.H, p), z = c.z * W / c.W;
    c.e.style.cssText = `visibility:visible;left:${X}px;top:${Y}px;width:${W}px;height:${H}px;border-radius:${entre(4, c.liso ? 18 : c.canto ?? 30, p)}px;mix-blend-mode:${c.liso && p > 0.98 ? 'multiply' : 'normal'};box-shadow:${c.liso ? 'none' : `0 0 0 2px #d6ddd8, 0 40px 90px -40px #10201a66`}`;
    c.tinge.style.background = (TRACOS.find((d) => Math.abs(d.x - c.x) < 0.1 && (c.x !== 32.5 || d.f === 1)) ?? TRACOS[0]).c;
    c.tinge.style.opacity = 1 - macia(trecho(p, 0.1, 0.5));
    c.onda.style.opacity = 0;
    c.muda.forEach((m, k) => {
      const prox = c.muda[k + 1], on = t >= m.em && !(prox && t > prox.em + (prox.de ? 0.7 : 0)), [rx, ry] = c.r;
      m.e.style.cssText = `visibility:${on ? 'visible' : 'hidden'};width:${1360 * z}px;height:${850 * z}px;left:${-rx * z}px;top:${-(ry + (m.dy ?? 0)) * z}px`;
      if (on && m.de) {
        const q = macia(trecho(t, m.em, m.em + 0.65)) ** 1.25, raio = q * c.W * 1.05, [ox, oy] = [m.de[0] * z, (m.de[1] + (m.dy ?? 0)) * z];
        if (q < 1) {
          m.e.style.clipPath = `circle(${raio}px at ${ox}px ${oy}px)`;
          const [wx, wy] = [ox - rx * z, (m.de[1] - ry) * z];
          c.onda.style.cssText = `left:${wx - raio}px;top:${wy - raio}px;width:${raio * 2}px;height:${raio * 2}px;opacity:${0.5 * (1 - q)}`;
        }
      }
    });
    for (const [em, x, y] of c.toques ?? []) if (t > em - 0.7 && t < em + 0.35) {
      const q = curva(trecho(t, em - 0.7, em - 0.08)), aperta = 1 - 0.22 * Math.sin(Math.PI * trecho(t, em - 0.1, em + 0.16));
      const [fx, fy] = [X + (x - c.r[0]) * z, Y + (y - c.r[1]) * z];
      $('dedo').style.opacity = trecho(t, em - 0.7, em - 0.5) * (1 - trecho(t, em + 0.12, em + 0.35));
      $('dedo').style.transform = `translate(${entre(fx + 160, fx, q)}px,${entre(fy + 260, fy, q)}px) scale(${1.5 * aperta})`;
    }
  }

  for (const b of BANDEIRAS) {
    const p = curva(trecho(t, 15.1, 15.75)), s = curva(trecho(t, b.some, b.some + 0.45)), on = t > 14.9 && t < 19.2, X = px((b.min - 480) / 6);
    b.h.style.cssText = `left:${X}px;top:${linha.y - b.alto * p * (1 - s)}px;height:${b.alto * p * (1 - s)}px;opacity:${on ? 1 : 0}`;
    b.e.style.cssText = `left:${X}px;top:${linha.y - b.alto - 160}px;opacity:${on ? Math.min(1, p * 2) * (1 - trecho(s, 0.7, 1)) : 0};transform-origin:0 ${160 + b.alto}px;transform:translateY(${(1 - p) * 120}px) scale(${1 - 0.5 * s},${p * (1 - s)})`;
  }

  const n = curva(trecho(t, 22.85, 23.7)), Gy = entre(760, 720, curva(trecho(t, 23.1, 24.1)));
  $('gota').style.opacity = t >= 22.9 ? 1 : 0;
  $('gota').style.transform = `translate(440px,${Gy - 100}px) rotate(${(1 - n) * -140}deg) scale(${entre(0.42, 1.7, n)})`;
  $('canal').style.strokeDashoffset = 1 - curva(trecho(t, 23.2, 24.3));
  for (const [id, a, y] of [['nome', 23.6, 940], ['lema', 24.2, 1190], ['exemplo', 24.6, 1490]]) { const p = curva(trecho(t, a, a + 0.9)); $(id).style.cssText = `top:${y}px;opacity:${Math.min(1, p * 1.5)};transform:translateY(${(1 - p) * 46}px)`; }
  if (t > 5.9 && t < 9.6) $('exemplo').style.cssText = `top:1490px;opacity:${Math.min(trecho(t, 6, 6.3), 1 - trecho(t, 9.2, 9.5))}`;

  $('frases').style.cssText = `height:${linha.y - 52 * K}px;width:1080px`;
  for (const x of FRASES) {
    const on = t >= x.de && t <= x.ate + 0.3;
    x.e.style.visibility = on ? 'visible' : 'hidden';
    if (on) x.p.forEach((s, i) => {
      const p = curva(trecho(t, x.de + i * 0.06, x.de + i * 0.06 + 0.7)), sai = trecho(t, x.ate - 0.05 + i * 0.02, x.ate + 0.25) ** 2;
      s.style.opacity = Math.min(1, p * 2) * (1 - sai); s.style.transform = `translateY(${(1 - p) * x.t * 1.1 + sai * x.t * 0.8}px)`;
    });
  }
}

window.quadro = quadro;
window.DURA = DURA;
window.pronto = Promise.all([document.fonts.load('650 60px Inter'), document.fonts.load('500 40px Inter'), ...[...document.images].map((i) => i.decode().catch(() => console.error('sem foto', i.src)))]).then(() => quadro(0));
if (!location.hash) {
  const ajusta = () => ($('palco').style.transform = `scale(${Math.min(innerWidth / 1080, innerHeight / 1920)})`);
  ajusta(); addEventListener('resize', ajusta);
  window.pronto.then(() => { const z = performance.now(); const passo = (n) => { quadro(((n - z) / 1000) % DURA); requestAnimationFrame(passo); }; requestAnimationFrame(passo); });
}
