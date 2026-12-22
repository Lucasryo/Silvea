const DIAS = ['Maio', 'Agosto', 'Outubro', 'Hoje'], TIPOS = ['Aperta', 'Queima', 'Pontada', 'Formiga'], LONGE = 5.3, MEIO = .875;
const FALA = 'Quando eu desço a escada dói aqui, no joelho direito. Faz umas duas semanas.', JOELHO = [-.085, .485, .08];
const ESTADO = { ok: ['Sem alteração', 'M5 12.5l4.5 4.5L19 7.5', '#1F7A4D', '#E8F3EC'], olho: ['Acompanhar', 'M12 7v5.5l3.5 2M21 12a9 9 0 1 1-18 0a9 9 0 0 1 18 0', '#A85800', '#FFF3DC'], alt: ['Alterado', 'M12 4L2.8 20h18.4zM12 10.5v4M12 17.3v.1', '#B4232A', '#FDECEC'] };
const fem = (t) => /^(testa|garganta|boca|clavícula|costela|barriga|virilha|coxa|canela|panturrilha|mão|lombar|nuca)/.test(t);
const corDe = (n) => n < 0.35 ? '#F2A20C' : n < 0.65 ? '#E5701C' : '#D3331F', corTx = (n) => n < 0.35 ? '#A85800' : n < 0.65 ? '#B4430B' : '#B4232A';
const ORG = Object.fromEntries(ORGAOS.map((o) => [o[0], o])), centro = (k) => { const m = camada(k); return m ? m.c : [0, 1.1, 0]; };
const rgb = (c) => `rgb(${c.map((v) => Math.round(v * 235)).join(',')})`;
const MARCAS = [{ id: 1, p: [-.05, 1.09, -.15], h: [.3, .5, .4, .6], t: 'Aperta', d: 'há 3 semanas' }, { id: 2, p: [-.19, 1.44, .05], h: [0, .6, .4, .2], t: 'Pontada', d: 'desde agosto' }, { id: 3, p: [0, 1.60, -.12], h: [.6, .5, .2, 0], t: 'Queima', d: 'passou em novembro' }];
const PONTOS = new Map(), gruda = (p) => { if (!window.__silvea3d || !window.__silvea3d.m) return p; const k = p.join(); if (!PONTOS.has(k)) PONTOS.set(k, encosta(p)); return PONTOS.get(k); };

class Component extends DCLogic {
  constructor(p) {
    super(p); p = p || {};
    this.state = { aba: 'org', camada: 'corpo', lado: -1, dia: 3, pop: null, rasc: null, voz: 0, dita: '', foto: '', pronto: false, sem: false, grande: false, exame: p.exame || { estomago: { e: 'olho', t: ['Azia'] } }, marcas: p.marcas || MARCAS };
    this.g = 0; this.gA = 0; this.vel = 0; this.inc = .05; this.incA = .05; this.dist = LONGE; this.distA = LONGE; this.foco = [0, MEIO, 0]; this.focoA = [0, MEIO, 0]; this.raio = 0; this.ve = { org: 0, vaso: 0, osso: 0 }; this.int = {}; this.apaga = {}; this.hov = null; this.hv = 0; this.nivel = -1; this.ate = 0; this.rel = 0; this.ts = [];
    this.host = (e) => { this.hostEl = e; if (e) this.acorda(500); };
  }
  hostDe() { return this.hostEl && this.hostEl.isConnected ? this.hostEl : document.getElementById('c3-host'); }
  depois(f, t) { const i = setTimeout(f, t); this.ts.push(i); return i; }
  componentDidMount() {
    if (!document.getElementById('c3-css')) { const s = document.createElement('style'); s.id = 'c3-css'; s.textContent = CSS3; document.head.append(s); }
    this.depois(() => this.liga(), 60);
  }
  componentDidUpdate(antes) { const q = this.props.pedido; if (q && q !== this.feito && (!antes || antes.pedido !== q)) { this.feito = q; this.atende(q); } }
  componentWillUnmount() { this.fim = true; this.ts.forEach(clearTimeout); cancelAnimationFrame(this.raf); if (this.ro) this.ro.disconnect(); if (this.P) this.P.solta(); }
  // a tela de fora pede: { marcas, exame } troca tudo, { abre } mostra uma dor, { orgao } mostra um orgao, { grande } amplia
  atende(q) { if (q.marcas) { this.inteiro(); this.muda({ marcas: q.marcas.map((m) => ({ ...m, p: gruda(m.p) })), exame: q.exame || this.state.exame, pop: null, rasc: null, camada: 'corpo' }); } if (q.abre) this.abre(q.abre); if (q.orgao) this.orgao(q.orgao); if (q.grande) this.amplia(); }
  resumo() {
    const S = this.state; return { marcas: S.marcas, exame: S.exame,
      dores: S.marcas.filter((m) => m.h[3] > 0).sort((a, b) => b.h[3] - a.h[3]).map((m) => ({ id: m.id, nome: regiao(...m.p), n: Math.round(m.h[3] * 10), antes: Math.round(m.h[2] * 10), t: m.t.toLowerCase(), d: m.d })),
      achados: ORGAOS.filter((o) => S.exame[o[0]]).map((o) => { const x = S.exame[o[0]]; return { id: o[0], nome: o[1], e: x.e, frase: this.frase(o, x) }; }) };
  }
  frase(o, x) { return x.e === 'ok' ? o[5] : `${o[1]}: ${x.t.length ? x.t.join(', ').toLowerCase() : x.e === 'alt' ? 'alterado' : 'a acompanhar'}.`; }
  conta() { const f = this.props.avisa; if (f) f(this.resumo()); }
  async liga() {
    if (this.fim) return; const P = this.P = new Palco(FRAG, ['uS', 'uI', 'uN', 'uH', 'uT', 'uNivel', 'uRaio', 'uTipo', 'uSel', 'uApaga', 'uCor', 'uVe']); if (!P.gl) return this.setState({ sem: true, pronto: true });
    try { await abreModelo(); } catch (e) { return this.setState({ sem: true, pronto: true }); } if (this.fim) return;
    this.M3 = { pele: P.sobe(camada('pele')) }; const cv = P.cv; cv.tabIndex = 0; cv.setAttribute('role', 'img'); cv.setAttribute('aria-label', 'Corpo em 3D. Setas giram, mais e menos aproximam. Use as listas para escolher região ou órgão.');
    let b = null; cv.addEventListener('pointerdown', (e) => { b = { x: e.clientX, y: e.clientY, g: this.gA, i: this.incA, m: 0 }; try { cv.setPointerCapture(e.pointerId); } catch (_) {} this.vel = 0; this.dica(); });
    cv.addEventListener('pointermove', (e) => { if (b) { const dx = e.clientX - b.x, dy = e.clientY - b.y; b.m = Math.max(b.m, Math.hypot(dx, dy)); if (b.m > 5) { const n = b.g + dx * .011; this.vel = n - this.gA; this.gA = this.g = n; this.incA = Math.max(-.5, Math.min(.7, b.i + dy * .005)); } this.acorda(); } else { const h = this.acha(e); this.hov = h && h.p; this.hovO = h && h.o; cv.style.cursor = h ? 'pointer' : 'grab'; this.dica(h, e); this.acorda(600); } });
    const solta = (e) => { if (!b) return; const c = b.m <= 5; b = null; if (c && e.type === 'pointerup') { const h = this.acha(e); if (h) h.o ? this.orgao(h.o) : this.rascunho(h.p); } this.acorda(); }; cv.addEventListener('pointerup', solta); cv.addEventListener('pointercancel', solta); cv.addEventListener('pointerleave', () => { this.dica(); if (!b) { this.hov = this.hovO = null; this.acorda(600); } });
    cv.addEventListener('keydown', (e) => { const k = { ArrowLeft: -.35, ArrowRight: .35 }[e.key]; if (k) { e.preventDefault(); this.gA += k; this.acorda(); } if (e.key === '+' || e.key === '=') this.zoom(1 / 1.3); if (e.key === '-') this.zoom(1.3); if (e.key === 'Escape' && this.state.pop) { e.preventDefault(); e.stopPropagation(); this.fechaPop(); } });
    if (window.ResizeObserver) this.ro = new ResizeObserver(() => this.acorda(400));
    this.t0 = performance.now(); this.setState((S) => ({ pronto: true, marcas: S.marcas.map((m) => ({ ...m, p: gruda(m.p) })) }));
    const top = [...this.state.marcas].sort((x, y) => y.h[3] - x.h[3])[0]; if (this.props.modo === 'peca' && top && top.h[3]) this.vira(-Math.atan2(top.p[0], top.p[2]) + .45);
    if (parado()) this.g = this.gA; else { this.g = this.gA - 2.4; this.enche = this.t0; } this.acorda(3200);
    if (this.props.pedido) { this.feito = this.props.pedido; this.atende(this.feito); }
    const fila = ['ossos', ...ORGAOS.map((o) => o[0]), 'arterias', 'veias'], um = () => { if (this.fim || !fila.length) return; this.malhaDe(fila.shift()); this.depois(um, 30); }; this.depois(um, 700); this.conta();
  }
  malhaDe(k) { const M = this.M3; if (!M) return null; if (!M[k]) { const m = camada(k); if (m) M[k] = this.P.sobe(m); } return M[k]; }
  dica(h, e) { const el = document.getElementById('c3-dica'); if (!el) return; if (!h || !e) { el.style.opacity = 0; return; } const t = perto(h.o ? ORG[h.o][1] : regiao(...h.p)); if (el.textContent !== t) el.textContent = t; const r = this.P.cv.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top; el.style.transform = `translate(${Math.min(r.width - el.offsetWidth - 4, x + 16).toFixed(0)}px,${Math.max(4, y - 34).toFixed(0)}px)`; el.style.opacity = 1; }
  acorda(ms = 5200) { if (!this.P || !this.P.gl || this.fim) return; this.ate = Math.max(this.ate, performance.now() + ms); if (!this.raf) { this.ult = performance.now(); this.raf = requestAnimationFrame(() => this.quadro()); } }
  muda(o, ms) { const antes = this.state; this.setState(o); this.acorda(ms); this.depois(() => this.acorda(ms), 40); if (('marcas' in o && o.marcas !== antes.marcas) || ('exame' in o && o.exame !== antes.exame)) this.conta(); }
  matriz() { return mul(move(0, 0, -this.dist), mul(giraX(this.inc), mul(giraY(this.g), move(-this.foco[0], -this.foco[1], -this.foco[2])))); }
  quadro() {
    this.raf = 0; if (this.fim || !this.M3) return; const P = this.P, gl = P.gl, h = this.hostDe(); if (h && P.cv.parentNode !== h) { h.append(P.cv); if (this.ro) { this.ro.disconnect(); this.ro.observe(h); } }
    const s = P.tamanho(), agora = performance.now(), dt = Math.min(.05, (agora - this.ult) / 1000); this.ult = agora; const k = parado() ? 1 : 1 - Math.exp(-dt * 7), S = this.state; if (!s.w || !s.h) { if (agora < this.ate) this.raf = requestAnimationFrame(() => this.quadro()); return; }
    if (Math.abs(this.vel) > .0004) { this.gA += this.vel; this.vel *= Math.exp(-dt * 4.5); } this.g += (this.gA - this.g) * k; this.inc += (this.incA - this.inc) * k; const ajuste = s.w / s.h < .5 ? .5 / (s.w / s.h) : 1; this.dist += (this.distA * ajuste - this.dist) * k; for (let i = 0; i < 3; i++) this.foco[i] += (this.focoA[i] - this.foco[i]) * k;
    const dentro = S.camada !== 'corpo'; this.raio += ((dentro ? 1 : 0) - this.raio) * k; for (const c in this.ve) this.ve[c] += ((S.camada === c ? 1 : 0) - this.ve[c]) * k; this.hv += ((this.hov && !dentro ? 1 : 0) - this.hv) * k; this.rel += dt;
    if (this.enche) { const u = (agora - this.enche) / 1300; this.nivel = u < 1 ? -.05 + suave(u) * 1.95 : u < 2 ? 1.9 - suave(u - 1) * 2 : -1; if (u >= 2) this.enche = 0; }
    gl.viewport(0, 0, P.cv.width, P.cv.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.useProgram(P.pr);
    const pr = this.pr = persp(.42, s.w / s.h, .3, 14), M = this.M = this.matriz(), u = P.u; gl.uniformMatrix4fv(u.uP, false, pr);
    const L = S.rasc ? [...S.marcas, S.rasc] : S.marcas, sp = new Float32Array(40), it = new Float32Array(10); let sel = -1; L.slice(0, 10).forEach((m, i) => { const a = m.h[S.dia]; this.int[m.id] = (this.int[m.id] ?? 0) + (a - (this.int[m.id] ?? 0)) * k; const v = this.int[m.id]; sp.set([...m.p, .034 + v * .05], i * 4); it[i] = v; if (S.pop && S.pop.id === m.id) sel = i; });
    gl.uniform4fv(u.uS, sp); gl.uniform1fv(u.uI, it); gl.uniform1i(u.uN, Math.min(10, L.length)); gl.uniform1f(u.uSel, sel); gl.uniform1f(u.uT, this.rel); gl.uniform1f(u.uNivel, this.nivel); gl.uniform1f(u.uRaio, this.raio); if (this.hov) this.hp = this.hov; gl.uniform4f(u.uH, ...(this.hp || [0, 9, 0]), .012 + .055 * this.hv);
    gl.enable(gl.BLEND); gl.depthMask(true); const orgSel = S.pop && S.pop.o, bota = (nome, tipo, cor, apaga, ve, mat) => { const m = this.malhaDe(nome); if (!m || ve < .02) return; gl.uniform1f(u.uTipo, tipo); if (cor) gl.uniform3fv(u.uCor, cor); gl.uniform1f(u.uApaga, apaga); gl.uniform1f(u.uVe, ve); gl.depthMask(apaga < .5 && ve > .5); P.desenha(m, mat || M); gl.depthMask(true); };
    if (this.raio > .02) {
      const V = this.ve, bate2 = (o) => { let e = 1; if (parado()) return null; if (o === 'coracao') { const f = (this.rel * 1.15) % 1; e = 1 + .045 * Math.exp(-f * 9) + .03 * Math.exp(-Math.abs(f - .24) * 16); } if (o === 'pulmao') e = 1 + .022 * Math.sin(this.rel * 1.5); if (o === (this.hovO || orgSel)) e *= 1.03; if (e === 1) return null; const c = centro(o); return mul(M, mul(move(...c), mul(escala(e, e, e), move(-c[0], -c[1], -c[2])))); };
      if (V.org > .02) { const lista = ORGAOS.map((o) => { const a = orgSel ? (o[0] === orgSel ? 0 : .97) : this.hovO && this.hovO !== o[0] ? .3 : 0, v = this.apaga[o[0]] = (this.apaga[o[0]] ?? 0) + (a - (this.apaga[o[0]] ?? 0)) * k; return [o, v]; }).sort((a, b) => a[1] - b[1]); for (const [o, v] of lista) bota(o[0], 2, o[2], v, V.org, bate2(o[0])); }
      if (V.vaso > .02) { for (const [n, c] of VASOS) bota(n, 2, c, 0, V.vaso); bota('coracao', 2, ORG.coracao[2], 0, V.vaso, bate2('coracao')); }
      bota('ossos', 1, null, V.osso > .5 ? 0 : .94, Math.max(V.osso, Math.max(V.org, V.vaso) * .9));
    }
    gl.uniform1f(u.uTipo, 0); gl.uniform1f(u.uVe, 1); if (this.raio < .5) { gl.colorMask(false, false, false, false); P.desenha(this.M3.pele, M); gl.colorMask(true, true, true, true); gl.depthFunc(gl.LEQUAL); } P.desenha(this.M3.pele, M); gl.depthFunc(gl.LESS); this.segue(s); this.rotula(s);
    if (this.quer) { const f = this.quer; this.quer = null; f(P.cv.toDataURL('image/png')); }
    if (agora < this.ate) this.raf = requestAnimationFrame(() => this.quadro());
  }
  naTela(p, s) { const a = poe(this.M, ...p), c = poe(this.pr, a[0], a[1], a[2]); return [(c[0] / c[3] * .5 + .5) * s.w, (.5 - c[1] / c[3] * .5) * s.h, a[2] + this.dist]; }
  // o pop-out acompanha o ponto enquanto o corpo gira. Na peca ele abre para fora, sobre a folha, se houver espaco
  segue(s) {
    const S = this.state, el = document.getElementById('c3-pop'), li = document.getElementById('c3-fio'); if (!S.pop || !el) return; const p = S.pop.o ? centro(S.pop.o) : (S.rasc && S.rasc.id === S.pop.id ? S.rasc : S.marcas.find((m) => m.id === S.pop.id) || {}).p; if (!p) return;
    const [x, y] = this.naTela(p, s), H = el.offsetHeight, W = 292, r = this.P.cv.getBoundingClientRect(), fora = this.props.modo === 'peca' && !S.grande && r.left > W + 60, junto = !fora && s.w < 560 && innerWidth < 760; let px, py;
    if (junto) { px = Math.max(0, (s.w - W) / 2); py = Math.max(60, s.h - H - 72); } else { px = fora ? Math.min(x - 70 - W, s.w * .30 - W) : Math.min(x + 70, s.w - W + 120, innerWidth - r.left - W - 12); py = Math.max(56, Math.min(y - 90, s.h - H - 20)); if (fora) py = Math.min(py, innerHeight - r.top - H - 12); }
    el.style.transform = `translate(${px.toFixed(1)}px,${py.toFixed(1)}px)`; if (el.firstElementChild) el.firstElementChild.style.transformOrigin = `${fora ? W : 0}px ${Math.max(20, Math.min(H - 20, y - py)).toFixed(0)}px`;
    if (li) { const fx = fora ? px + W - 2 : px + 2, fy = Math.min(py + H - 24, Math.max(py + 24, y)), m = (x + fx) / 2; li.setAttribute('d', junto ? '' : `M${x.toFixed(1)} ${y.toFixed(1)}C${m.toFixed(1)} ${(y - 26).toFixed(1)} ${m.toFixed(1)} ${(fy + 26).toFixed(1)} ${fx.toFixed(1)} ${fy.toFixed(1)}`); }
  }
  // etiquetas ligadas ao ponto por um fio: ficam na margem e nunca se sobrepoem
  rotula(s) {
    const c = document.getElementById('c3-rot'), l = document.getElementById('c3-linhas'); if (!c || !this.rot) return; const bs = [...c.children], fs = [...l.children], cheio = !this.state.pop && !this.enche;
    const it = this.rot.map((r, i) => { const [x, y, z] = this.naTela(r.p(), s); return { x, y, z, b: bs[i], f: fs[i], esq: x < s.w / 2 }; }).filter((q) => q.b);
    if (it.length > 1 && it.every((q) => q.esq === it[0].esq)) it[it.length - 1].esq = !it[0].esq;
    for (const lado of [true, false]) { let y0 = 64; const g = it.filter((q) => q.esq === lado).sort((a, b) => a.y - b.y); g.forEach((q, i) => { const h = q.b.offsetHeight, w = q.b.offsetWidth, y = Math.max(y0, Math.min(q.y - h / 2, s.h - 80 - (g.length - i) * (h + 8))), X = lado ? 0 : s.w - w; y0 = y + h + 8; q.b.style.transform = `translate(${X.toFixed(1)}px,${y.toFixed(1)}px)`; const tras = q.z < -.03; q.b.style.opacity = cheio ? 1 : 0; q.b.style.pointerEvents = cheio ? 'auto' : 'none'; const bx = lado ? X + w : X, by = y + h / 2; if (q.f) { q.f.setAttribute('d', `M${bx.toFixed(1)} ${by.toFixed(1)}C${((bx + q.x) / 2).toFixed(1)} ${by.toFixed(1)} ${((bx + q.x) / 2).toFixed(1)} ${q.y.toFixed(1)} ${q.x.toFixed(1)} ${q.y.toFixed(1)}`); q.f.setAttribute('stroke-dasharray', tras ? '2 6' : 'none'); q.f.style.opacity = cheio ? (tras ? .5 : 1) : 0; } }); }
  }
  acha(e) {
    const r = this.P.cv.getBoundingClientRect(); if (!this.M || !r.width || !this.M3) return null; const t = Math.tan(.21), x = ((e.clientX - r.left) / r.width * 2 - 1) * t * r.width / r.height, y = (1 - (e.clientY - r.top) / r.height * 2) * t, l = Math.hypot(x, y, 1), o = inversaRot(this.M, 0, 0, 0), q = inversaRot(this.M, x / l, y / l, -1 / l), d = q.map((v, i) => v - o[i] || 1e-9);
    if (this.state.camada === 'org') { let m = 99, k = null; for (const g of ORGAOS) { const c = camada(g[0]), s = c ? bate(c, o, d) : 0; if (s && s < m) { m = s; k = g[0]; } } return k ? { o: k, p: null } : null; }
    const s = bate(camada('pele'), o, d); return s ? { p: o.map((v, i) => v + d[i] * s) } : null;
  }
  vira(g) { let d = (g - this.gA) % (Math.PI * 2); if (d > Math.PI) d -= Math.PI * 2; if (d < -Math.PI) d += Math.PI * 2; this.gA += d; this.vel = 0; }
  // no celular o pop fica embaixo: o ponto sobe para continuar visivel
  sobe() { return this.props.modo === 'peca' && !this.state.grande && innerWidth < 760 ? .11 : 0; }
  mira(p, dist, solto = .3) { this.vira(-Math.atan2(p[0], p[2] + (p[2] < 0 ? -.10 : .10)) + solto); this.focoA = [p[0] * .5, dist > 4 ? MEIO : p[1] - this.sobe() * dist, 0]; this.distA = dist; this.incA = .06; }
  inteiro() { this.focoA = [0, MEIO, 0]; this.distA = LONGE; this.incA = .05; }
  zoom(f) { this.distA = Math.max(1.1, Math.min(LONGE, this.distA * f)); if (this.distA > 4.4) this.focoA = [0, MEIO, 0]; else if (this.distA > 2.6 && this.focoA[1] === MEIO && f < 1) this.focoA = [0, 1.15, 0]; this.acorda(); }
  rascunho(p) { const S = this.state, junto = S.marcas.find((m) => Math.hypot(...m.p.map((v, i) => v - p[i])) < .045); if (junto) return this.abre(junto.id); const h = [0, 0, 0, 0]; h[S.dia] = .4; this.mira(p, 3.1); this.dica(); this.muda({ rasc: { id: 'r', p, h, t: '', d: S.dia === 3 ? 'novo hoje' : 'incluído hoje' }, pop: { id: 'r' }, camada: S.camada === 'org' ? 'corpo' : S.camada, foto: '' }); }
  abre(id) { const m = this.state.marcas.find((v) => v.id === id); if (!m) return; this.mira(m.p, 3.1); this.muda({ pop: { id }, rasc: null, camada: this.state.camada === 'org' ? 'corpo' : this.state.camada }); }
  orgao(o) { const c = centro(o), m = camada(o); if (!m) return; const tras = c[2] < -.02, g = tras ? Math.PI - .35 : -.32; this.vira(g); this.distA = Math.max(1.5, Math.max(...m.max.map((v, i) => v - m.min[i])) * 7.4); const solto = this.props.modo === 'peca' && !this.state.grande ? .02 : .045 * this.distA; this.focoA = [c[0] + Math.cos(g) * solto, c[1] - (.03 + this.sobe()) * this.distA, c[2] + Math.sin(g) * solto]; this.incA = .08; this.hovO = null; this.dica(); this.muda({ pop: { o }, rasc: null, camada: 'org', aba: 'org' }, 9000); }
  fechaPop() { this.inteiro(); this.muda({ pop: null, rasc: null }); }
  salva() { const S = this.state, r = S.rasc; if (r) { const id = Date.now(); this.int[id] = this.int.r; delete this.int.r; this.inteiro(); return this.muda({ marcas: [{ ...r, id }, ...S.marcas], rasc: null, pop: null, foto: '' }); } this.fechaPop(); }
  amplia() { this.volta = document.activeElement; this.inteiro(); this.muda({ grande: true, pop: null, rasc: null }); this.depois(() => { const e = document.getElementById('c3-grande'); if (e) e.focus(); this.acorda(); }, 30); }
  encolhe() { this.inteiro(); this.muda({ grande: false, pop: null, rasc: null, voz: 0, dia: 3 }); this.depois(() => { const e = document.querySelector('[aria-label="Abrir em grande"]'); if (e) e.focus(); this.acorda(); }, 30); }
  ouvir() {
    this.inteiro(); this.muda({ voz: 1, dita: '', pop: null, rasc: null, camada: 'corpo', dia: 3 }); const w = FALA.split(' '); const rapido = parado() ? 5 : 210;
    w.forEach((_, i) => this.depois(() => { if (this.state.voz !== 1) return; this.muda({ dita: w.slice(0, i + 1).join(' ') }); if (i === 8) { const p = gruda(JOELHO); this.mira(p, 3.1, .12); this.hov = p; } }, 400 + i * rapido)); this.depois(() => { if (this.state.voz === 1) this.muda({ voz: 2 }); }, 400 + w.length * rapido + 500);
  }
  renderVals() {
    const S = this.state, peca = this.props.modo === 'peca', L = S.marcas, d = S.dia, at = (i) => `${Math.min(i, 9) * 45}ms`, alt = Number(this.props.altura) || 780;
    const seg = (v, itens) => itens.map(([k, nome, usar]) => { const on = v === k; return { nome, usar, on: on ? 'true' : 'false', bg: on ? '#FFFFFF' : 'transparent', fg: on ? '#1B1712' : '#57534B', sh: on ? '0 1px 4px rgba(27,23,18,.14)' : 'none' }; });
    const cor = (on) => on ? { on: 'true', bg: '#E7F1F3', bd: '#0F6478', fg: '#0F6478' } : { on: 'false', bg: '#FFFFFF', bd: '#D9D7D1', fg: '#1B1712' };
    const top = [...L].sort((a, b) => b.h[d] - a.h[d])[0], sarou = L.filter((m) => m.h[d] === 0 && m.h.slice(0, d).some((v) => v > 0)).map((m) => regiao(...m.p)), nm = top && top.h[d] > 0 ? regiao(...top.p) : '';
    const manchete = nm ? `${d === 3 ? 'O que mais dói é' : 'O que mais doía era'} ${fem(nm) ? 'a' : 'o'} ${nm}.${sarou.length ? ` ${fem(sarou[0]) ? 'A' : 'O'} ${sarou[0]} sarou.` : ''}` : 'Nada dói hoje.';
    let p = { nome: '', sub: '', chips: [], est: [], temChips: false, dor: false, exame: false, frase: '' }; const org = S.pop && S.pop.o ? ORG[S.pop.o] : null, m = S.pop && S.pop.id ? (S.rasc && S.pop.id === 'r' ? S.rasc : L.find((v) => v.id === S.pop.id)) : null;
    const muda = (x) => S.rasc && S.pop.id === 'r' ? this.muda({ rasc: { ...S.rasc, ...x } }) : this.muda({ marcas: L.map((v) => v.id === m.id ? { ...v, ...x } : v), foto: '' });
    if (org) {
      const x = S.exame[org[0]], tem = x ? x.t : [], por = (n) => { const e = { ...S.exame }; if (n) e[org[0]] = n; else delete e[org[0]]; this.muda({ exame: e, foto: '' }, 9000); };
      p = { nome: org[1], sub: org[4], dor: false, exame: true, acao: 'Pronto', salva: () => this.fechaPop(), tira: null, frase: x ? this.frase(org, x) : '', temChips: !!x && x.e !== 'ok',
        est: Object.entries(ESTADO).map(([k, [nome, ico, fg, bg]]) => { const on = !!x && x.e === k; return { nome, ico, on: on ? 'true' : 'false', fg: on ? fg : '#1B1712', bg: on ? bg : '#FFFFFF', bd: on ? fg : '#D9D7D1', usar: () => por(on ? null : { e: k, t: k === 'ok' ? [] : tem }) }; }),
        chips: org[3].map((n) => ({ nome: n, ...cor(tem.includes(n)), usar: () => por({ ...x, t: tem.includes(n) ? tem.filter((v) => v !== n) : [...tem, n] }) })) };
    } else if (m) { const v = m.h[d]; p = { nome: perto(regiao(...m.p)), sub: `${m.d}${d < 3 ? `, vendo ${DIAS[d].toLowerCase()}` : ''}`, dor: true, exame: false, est: [], frase: '', temChips: true, n: String(Math.round(v * 10)), v: `${v * 100}%`, cor: corDe(v), corT: corTx(v), muda: (e) => muda({ h: m.h.map((q, i) => i === d ? Number(e.target.value) / 10 : q) }), acao: S.rasc ? 'Marcar' : 'Pronto', salva: () => this.salva(), tira: S.rasc ? null : () => { this.inteiro(); this.muda({ marcas: L.filter((q) => q.id !== m.id), pop: null, foto: '' }); }, chips: TIPOS.map((n) => ({ nome: n, ...cor(m.t === n), usar: () => muda({ t: m.t === n ? '' : n }) })) }; }
    const pt = (r) => gruda([r[4] ? r[1] * S.lado : r[1], r[2], r[3]]), sel = (o) => { const x = S.exame[o[0]]; return x ? { marca: x.t.length ? (x.t.length > 1 ? `${x.t.length} achados` : x.t[0]) : ESTADO[x.e][0], mfg: ESTADO[x.e][2], mbg: ESTADO[x.e][3] } : { marca: '', mfg: '', mbg: '' }; };
    this.rot = peca && !S.grande ? [...(S.camada === 'org' ? [] : L.filter((v) => v.h[d] > 0).slice(0, 5).map((v) => ({ p: () => v.p, n: String(Math.round(v.h[d] * 10)), ico: '', cor: corDe(v.h[d]), corT: corTx(v.h[d]), nome: perto(regiao(...v.p)), usar: () => this.abre(v.id) }))), ...(S.camada === 'org' ? ORGAOS.filter((o) => S.exame[o[0]]).slice(0, 6).map((o) => { const x = S.exame[o[0]], e = ESTADO[x.e]; return { p: () => centro(o[0]), n: '', ico: e[1], cor: e[2], corT: e[2], nome: x.t.length ? `${o[1]}: ${x.t[0].toLowerCase()}` : o[1], usar: () => this.orgao(o[0]) }; }) : [])] : [];
    return {
      tela: !peca, peca, pequena: peca && !S.grande, grande: peca && S.grande, comRotulo: peca && !S.grande, rotulos: this.rot, alt: `${peca && S.grande ? 780 : alt}px`, altPeca: `${alt}px`, chao: '8%', host: this.host, carregando: !S.pronto, sem3d: S.sem, semTxt: peca && !S.grande ? "Este computador não abriu o 3D. Abra em grande para usar a lista." : "Este computador não abriu o 3D. Use a lista de regiões e órgãos.", sombra: S.pop && this.distA < 4 ? '0' : '.15', manchete, encolhe: () => this.encolhe(),
      teclaGrande: (e) => { if (e.key !== 'Escape' || e.defaultPrevented) return; e.preventDefault(); e.stopPropagation(); S.pop ? this.fechaPop() : this.encolhe(); },
      abas: seg(S.aba, [['org', 'Órgãos', () => this.muda({ aba: 'org', camada: 'org', pop: null, rasc: null })], ['reg', 'Regiões', () => { this.inteiro(); this.muda({ aba: 'reg', camada: 'corpo', pop: null, rasc: null }); }]]), eOrgao: S.aba === 'org', eRegiao: S.aba === 'reg',
      camadas: seg(S.camada, [['corpo', 'Corpo'], ['org', 'Órgãos'], ['vaso', 'Vasos'], ['osso', 'Ossos']].map(([k, n]) => [k, n, () => { this.inteiro(); if (k === 'org') this.vira(-.2); this.muda({ camada: k, pop: null, rasc: null, aba: k === 'org' ? 'org' : S.aba }); }])),
      lados: seg(S.lado, [[-1, 'Direito', () => this.muda({ lado: -1 })], [1, 'Esquerdo', () => this.muda({ lado: 1 })]]),
      grupos: REG.map(([nome, it]) => ({ nome, itens: it.map((r) => { const q = pt(r), on = !!m && Math.hypot(...m.p.map((v, i) => v - q[i])) < .05; return { nome: r[0], ...cor(on), usar: () => this.rascunho(q), espia: () => { this.hov = q; if (!S.pop) this.vira(-Math.atan2(q[0], q[2] * 1.6) + .15); this.acorda(1600); } }; }) })),
      orgaos: ORGAOS.map((o, i) => { const on = !!org && org[0] === o[0]; return { nome: o[1], cor: rgb(o[2]), ...sel(o), bg: on ? '#E7F1F3' : '#FFFFFF', on: on ? 'true' : 'false', wt: on ? 600 : 500, at: at(i), usar: () => on ? this.fechaPop() : this.orgao(o[0]), espia: () => { this.hovO = o[0]; this.acorda(1200); } }; }),
      larga: () => { this.hov = this.hovO = null; this.acorda(800); },
      vistas: [['Frente', 0], ['Costas', Math.PI], ['Lado', Math.PI / 2]].map(([nome, g]) => ({ nome, ico: '', pad: '14px', aria: `Ver ${nome.toLowerCase()}`, usar: () => { this.vira(g); this.acorda(); } })).concat([{ nome: '', ico: 'M6 12h12', pad: '0', aria: 'Afastar', usar: () => this.zoom(1.3) }, { nome: '', ico: 'M12 6v12M6 12h12', pad: '0', aria: 'Aproximar', usar: () => this.zoom(1 / 1.3) }], peca && !S.grande ? [{ nome: '', ico: 'M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7', pad: '0', aria: 'Abrir em grande', usar: () => this.amplia() }] : []),
      pop: !!(org || m), p, fecha: () => this.fechaPop(), tecla: (e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); this.fechaPop(); } },
      marcas: L.map((v, i) => { const n = v.h[d], ant = d ? v.h[d - 1] : n; return { nome: perto(regiao(...v.p)), sub: n === 0 ? (v.h.slice(0, d).some((q) => q) ? 'sarou' : 'ainda não doía') : `${v.t ? v.t.toLowerCase() + ', ' : ''}${n > ant ? 'piorou' : n < ant ? 'melhorou' : v.d}`, n: String(Math.round(n * 10)), pct: `${8 + n * 84}%`, cor: n ? corDe(n) : '#F1F0EC', corT: n ? corTx(n) : '#1F7A4D', bd: m && m.id === v.id ? '#0F6478' : '#ECEBE7', on: m && m.id === v.id ? 'true' : 'false', at: at(i), usar: () => this.abre(v.id), espia: () => { this.hov = v.p; this.acorda(1500); } }; }),
      exames: ORGAOS.filter((o) => S.exame[o[0]]).map((o) => { const x = S.exame[o[0]], e = ESTADO[x.e]; return { nome: x.t.length ? `${o[1]}, ${x.t.join(', ').toLowerCase()}` : `${o[1]}, ${e[0].toLowerCase()}`, ico: e[1], fg: e[2], bg: e[3], usar: () => this.orgao(o[0]) }; }), temExame: Object.keys(S.exame).length > 0,
      dia: String(d), diaNome: DIAS[d], diaV: `${d / 3 * 100}%`, dias: DIAS.map((nome, i) => ({ nome, cor: i === d ? '#0F6478' : '#6B665D', wt: i === d ? 600 : 400 })), mudaDia: (e) => this.muda({ dia: Number(e.target.value) }), filme: () => { this.inteiro(); this.vira(Math.PI - .5); this.muda({ dia: 0, pop: null, rasc: null, camada: 'corpo' }); [1, 2, 3].forEach((i) => this.depois(() => this.muda({ dia: i }), i * 1300)); },
      vozNada: S.voz === 0, vozOuve: S.voz === 1, vozSug: S.voz === 2, dita: S.dita, ondas: Array.from({ length: 18 }, (_, i) => `${-(i * 137) % 900}ms`), ouvir: () => this.ouvir(),
      aceita: () => { const id = Date.now(); this.hov = null; this.muda({ voz: 0, marcas: [{ id, p: gruda(JOELHO), h: [0, 0, 0, .4], t: 'Pontada', d: 'há 2 semanas' }, ...L], pop: { id }, foto: '' }); }, recusa: () => { this.hov = null; this.inteiro(); this.muda({ voz: 0 }); },
      falta: !peca && !S.foto, foi: !peca && !!S.foto, foto: S.foto || 'data:,', quantas: (() => { const n = L.filter((v) => v.h[3] > 0).length; return n === 1 ? '1 ponto de dor' : `${n} pontos de dor`; })(), levar: () => { if (!this.M3) return; this.quer = (f) => { this.conta(); this.muda({ foto: f }); }; this.acorda(); }, desfaz: () => this.muda({ foto: '' })
    };
  }
}
