// visualizador local do prototipo. A prancha no claude.ai usa o motor dela, nao este arquivo.
// redesenha por comparacao: so troca o que mudou, sem perder foco, animacao nem peca 3D em andamento.
class DCLogic {
  constructor(p) { this.props = p || {}; this.state = {}; }
  setState(s, f) { this.state = { ...this.state, ...(typeof s === 'function' ? s(this.state, this.props) : s) }; if (this.__r) this.__r(f); else if (f) f(); }
  forceUpdate() { if (this.__r) this.__r(); }
  renderVals() { return {}; }
}
window.DCLogic = DCLogic;
const get = (p, s) => { p = p.trim(); if (p === 'true') return true; if (p === 'false') return false; if (/^-?[\d.]+$/.test(p)) return +p; if (/^'.*'$/.test(p)) return p.slice(1, -1); return p.split('.').reduce((o, k) => o == null ? undefined : o[k], s); };
const whole = /^\s*\{\{([^}]+)\}\}\s*$/;
const val = (t, s) => { const m = t.match(whole); if (m) return get(m[1], s); return t.replace(/\{\{([^}]+)\}\}/g, (_, p) => { const v = get(p, s); if (v === undefined) console.error('HOLE indefinido: ' + p); return v ?? ''; }); };
const telas = {};
async function load(n) { if (!telas[n]) telas[n] = (async () => { const d = new DOMParser().parseFromString(await (await fetch(n + '.dc.html')).text(), 'text/html'); await dependencias(d); return telas[n].d = d; })(); return telas[n]; }
async function dependencias(d) { for (const e of d.querySelectorAll('dc-import')) await load(e.getAttribute('name')); }
function cls(d) { if (d.__cls) return d.__cls; const s = d.querySelector('script[data-dc-script]'); return d.__cls = s ? new Function('DCLogic', s.textContent + ';return Component')(DCLogic) : DCLogic; }

// 1. le o modelo com os valores e devolve a lista de nos esperados
let conta = 0;
function espera(n, s, via, out) {
  const id = n.__id || (n.__id = ++conta), k = id + via;
  if (n.nodeType === 3) { const v = val(n.data, s); if (v === undefined) console.error('HOLE indefinido: ' + n.data); out.push({ k, tipo: 'texto', x: v == null || v === false ? '' : String(v) }); return; }
  if (n.nodeType !== 1) return; const t = n.localName, filhos = (s2, v2, o) => { for (const c of n.childNodes) espera(c, s2, v2, o); return o; };
  if (t === 'helmet') { for (const c of n.children) if (![...document.head.children].some((e) => e.outerHTML === c.outerHTML)) document.head.append(c.cloneNode(true)); return; }
  if (t === 'sc-if') { if (val(n.getAttribute('value'), s)) filhos(s, via, out); return; }
  if (t === 'sc-for') { const l = val(n.getAttribute('list'), s); if (!Array.isArray(l)) return console.error('sc-for sem lista: ' + n.getAttribute('list')); l.forEach((x, i) => filhos({ ...s, [n.getAttribute('as')]: x, $index: i }, `${via}/${id}.${i}`, out)); return; }
  if (t === 'dc-import') { const p = {}; for (const a of n.attributes) if (!['name', 'hint-size'].includes(a.name)) p[a.name.replace(/-(\w)/g, (_, c) => c.toUpperCase())] = val(a.value, s); out.push({ k, tipo: 'peca', nome: n.getAttribute('name'), p }); return; }
  const e = { k, tipo: 'no', n, a: {}, on: {} };
  for (const a of n.attributes) {
    if (a.name.startsWith('hint-')) continue; const v = val(a.value, s);
    if (a.name === 'ref') { if (typeof v === 'function') e.ref = v; continue; }
    if (/^on/i.test(a.name)) { if (typeof v !== 'function') { console.error('handler ausente ' + a.value); continue; } let ev = a.name.slice(2).toLowerCase(); if (ev === 'change' && /input|textarea/.test(t)) ev = 'input'; e.on[{ doubleclick: 'dblclick', focus: 'focusin', blur: 'focusout' }[ev] || ev] = v; continue; }
    if (['checked', 'disabled', 'selected', 'readonly'].includes(a.name) && typeof v === 'boolean') { if (v) e.a[a.name] = ''; continue; }
    if (v === undefined) { console.error('ATTR indefinido ' + a.name + '=' + a.value); continue; } if ((v === false || v === null) && !a.name.startsWith('aria')) continue; e.a[a.name] = String(v);
  }
  e.f = filhos(s, via, []); out.push(e);
}

// 2. compara com o que ja esta na tela
function acerta(pai, novos, prontos) {
  const velhos = new Map((pai.__f || []).map((v) => [v.k, v])), fica = new Set(novos.map((v) => v.k)); let antes = null;
  for (const v of velhos.values()) if (!fica.has(v.k)) { morre(v); v.el.remove(); }
  for (const v of novos) {
    const o = velhos.get(v.k);
    if (v.tipo === 'texto') { v.el = o ? o.el : document.createTextNode(v.x); if (o && o.x !== v.x) v.el.data = v.x; }
    else if (v.tipo === 'peca') { if (o) { v.el = o.el; v.c = o.c; const p0 = v.c.props; v.c.props = v.p; v.c.__pinta(p0, prontos); } else { v.el = document.createElement('div'); v.el.style.display = 'contents'; v.c = nasce(telas[v.nome].d, v.p, v.el, prontos); } }
    else {
      const n = v.n, e = v.el = o ? o.el : document.createElementNS(n.namespaceURI, n.localName), a0 = o ? o.a : {}, t = n.localName;
      for (const k in v.a) if (a0[k] !== v.a[k] || !o) { e.setAttribute(k, v.a[k]); if (k === 'checked') e.checked = true; } for (const k in a0) if (!(k in v.a)) { e.removeAttribute(k); if (k === 'checked') e.checked = false; }
      e.__on = v.on; e.__ev = e.__ev || {}; for (const k in v.on) if (!e.__ev[k]) { e.__ev[k] = 1; e.addEventListener(k, (x) => { const f = e.__on[k]; if (f) f(x); }); }
      acerta(e, v.f, prontos); if ('value' in v.a && /^(input|textarea|select)$/.test(t) && e.value !== v.a.value) e.value = v.a.value;
      if (v.ref && (!o || o.ref !== v.ref)) prontos.push(() => v.ref(e));
    }
    const lugar = antes ? antes.nextSibling : pai.firstChild; if (v.el !== lugar) pai.insertBefore(v.el, lugar); antes = v.el;
  }
  pai.__f = novos;
}
function morre(v) { if (v.tipo === 'peca') { (v.el.__f || []).forEach(morre); v.c.__r = null; if (v.c.componentWillUnmount) v.c.componentWillUnmount(); } if (v.tipo === 'no') { v.f.forEach(morre); if (v.ref) v.ref(null); } }
function nasce(d, p, host, prontos) {
  const c = new (cls(d))(p); c.props = p; const x = d.querySelector('x-dc'); let s0, marcado = false, vivo = false, depois = [];
  let v; c.__pinta = (p0, fila) => { const s1 = s0; s0 = c.state; v = c.renderVals(); const l = []; for (const n of x.childNodes) espera(n, v, '', l); acerta(host, l, fila); if (vivo && c.componentDidUpdate) fila.push(() => c.componentDidUpdate(p0, s1)); };
  c.__r = (f) => { if (f) depois.push(f); if (marcado) return; marcado = true; queueMicrotask(() => { marcado = false; if (!c.__r) return; const fila = []; c.__pinta(c.props, fila); fila.forEach((g) => g()); const d2 = depois; depois = []; d2.forEach((g) => g()); }); };
  c.__pinta(p, prontos); prontos.push(() => { vivo = true; if (c.componentDidMount) c.componentDidMount(); }); return c;
}
document.addEventListener('DOMContentLoaded', async () => {
  const src = document.querySelector('x-dc'), d = new DOMParser().parseFromString(document.documentElement.outerHTML, 'text/html'), h = document.createElement('div'); await dependencias(d); src.replaceWith(h);
  const fila = []; nasce(d, {}, h, fila); fila.forEach((g) => g()); await new Promise((r) => setTimeout(r)); await document.fonts.ready;
  const de = document.documentElement; console.log('TAMANHO ' + de.scrollWidth + 'x' + Math.round(h.firstElementChild?.getBoundingClientRect().height || 0)); document.body.dataset.ok = 1;
});
document.addEventListener('DOMContentLoaded',async()=>{const q=decodeURIComponent(location.hash.slice(1));if(!q)return;while(!document.body.dataset.ok)await new Promise(r=>setTimeout(r,50));
for(const t of q.split('|')){if(t[0]==='!'){new Function(t.slice(1))();await new Promise(r=>setTimeout(r,300));continue}if(t[0]==='~'){const [i,...v]=t.slice(1).split('=');const e=document.getElementById(i);if(!e){console.error('NAO ACHEI campo '+i);continue}e.value=v.join('=');e.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,250));continue}if(/^@\d+$/.test(t)){await new Promise(r=>setTimeout(r,+t.slice(1)));continue}let b;for(let k=0;k<30&&!b;k++){b=[...document.querySelectorAll('button,a,[role=tab]')].find(e=>(e.textContent.trim().replace(/\s+/g,' ')+' '+(e.getAttribute('aria-label')||'')).includes(t.replace(/^=/,''))&&(t[0]!=='='||e.textContent.trim().replace(/\s+/g,' ')===t.slice(1)));if(!b)await new Promise(r=>setTimeout(r,60))}if(!b){console.error('NAO ACHEI: '+t);continue}if(b.disabled)console.error('DESABILITADO: '+t);b.click();await new Promise(r=>setTimeout(r,250));console.log('CLIQUE ok: '+t+' | '+document.body.innerText.replace(/\s+/g,' ').slice(0,0))}});
