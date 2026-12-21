// visualizador local do prototipo. A prancha no claude.ai usa o motor dela, nao este arquivo.
class DCLogic{constructor(p){this.props=p||{};this.state={}}setState(s){Object.assign(this.state,typeof s==='function'?s(this.state):s);this.__r&&this.__r()}forceUpdate(){this.__r&&this.__r()}renderVals(){return{}}}
window.DCLogic=DCLogic;
const get=(p,s)=>{p=p.trim();if(p==='true')return true;if(p==='false')return false;if(/^-?[\d.]+$/.test(p))return +p;if(/^'.*'$/.test(p))return p.slice(1,-1);return p.split('.').reduce((o,k)=>o==null?undefined:o[k],s)};
const whole=/^\s*\{\{([^}]+)\}\}\s*$/;
const val=(t,s)=>{const m=t.match(whole);if(m)return get(m[1],s);return t.replace(/\{\{([^}]+)\}\}/g,(_,p)=>{const v=get(p,s);if(v===undefined)console.error('HOLE indefinido: '+p);return v??''})};
const cache={};
async function load(n){if(cache[n])return cache[n];const t=await(await fetch(n+'.dc.html')).text();const d=new DOMParser().parseFromString(t,'text/html');return cache[n]=d}
function cls(d){const s=d.querySelector('script[data-dc-script]');return s?new Function('DCLogic',s.textContent+';return Component')(DCLogic):DCLogic}
async function kids(n,s,out){for(const c of [...n.childNodes])await R(c,s,out)}
async function R(n,s,out){
 if(n.nodeType===3){const v=val(n.data,s);if(v===undefined)console.error('HOLE indefinido: '+n.data);out.append(document.createTextNode(v==null||v===false?'':v));return}
 if(n.nodeType!==1)return;const t=n.localName;
 if(t==="helmet"){for(const c of n.children)if(![...document.head.children].some(e=>e.outerHTML===c.outerHTML))document.head.append(c.cloneNode(true));return}
 if(t==='sc-if'){if(val(n.getAttribute('value'),s))await kids(n,s,out);return}
 if(t==='sc-for'){const l=val(n.getAttribute('list'),s);if(!Array.isArray(l))return console.error('sc-for sem lista: '+n.getAttribute('list'));let i=0;for(const x of l)await kids(n,{...s,[n.getAttribute('as')]:x,$index:i++},out);return}
 if(t==='dc-import'){const p={};for(const a of n.attributes)if(!['name','hint-size'].includes(a.name))p[a.name.replace(/-(\w)/g,(_,c)=>c.toUpperCase())]=val(a.value,s);const h=document.createElement('div');h.style.display='contents';out.append(h);await mount(await load(n.getAttribute('name')),p,h,true);return}
 const e=document.createElementNS(n.namespaceURI,n.tagName.includes('SVG')?'svg':n.localName);
 for(const a of n.attributes){if(a.name.startsWith('hint-'))continue;const v=val(a.value,s);if(/^on/i.test(a.name)){if(typeof v==='function'){let ev=a.name.slice(2).toLowerCase();if(ev==='change'&&/input|textarea/.test(t))ev='input';e.addEventListener(ev,v)}else console.error('handler ausente '+a.value);continue}
  if(['checked','disabled','selected','readonly'].includes(a.name)&&typeof v==='boolean'){if(v)e.setAttribute(a.name,'');continue}
  if(v===undefined){console.error('ATTR indefinido '+a.name+'='+a.value);continue}if(v===false||v===null)if(!a.name.startsWith('aria'))continue;e.setAttribute(a.name,v)}
 await kids(n,s,e);if((t==='input'||t==='textarea')&&n.hasAttribute('value'))e.value=val(n.getAttribute('value'),s);out.append(e)}
async function mount(d,p,host,imp){const c=new(cls(d))(p);c.props=p;const x=d.querySelector('x-dc');let first=true;const go=async()=>{const f=document.createElement('div');f.__imp=imp||!first;const y=scrollY;await kids(x,c.renderVals(),f);first=false;host.replaceChildren(...f.childNodes);scrollTo(0,y)};let busy=false,again=false;const run=async()=>{if(busy){again=true;return}busy=true;do{again=false;await go()}while(again);busy=false};c.__r=run;await run();c.componentDidMount&&c.componentDidMount()}
document.addEventListener('DOMContentLoaded',async()=>{const src=document.querySelector('x-dc');const d=new DOMParser().parseFromString(document.documentElement.outerHTML,'text/html');const h=document.createElement('div');src.replaceWith(h);await mount(d,{},h,false);await document.fonts.ready;
 const de=document.documentElement;console.log('TAMANHO '+de.scrollWidth+'x'+Math.round(h.firstElementChild?.getBoundingClientRect().height||0));document.body.dataset.ok=1});
document.addEventListener('DOMContentLoaded',async()=>{const q=decodeURIComponent(location.hash.slice(1));if(!q)return;while(!document.body.dataset.ok)await new Promise(r=>setTimeout(r,50));
for(const t of q.split('|')){if(t[0]==='!'){new Function(t.slice(1))();await new Promise(r=>setTimeout(r,300));continue}if(t[0]==='~'){const [i,...v]=t.slice(1).split('=');const e=document.getElementById(i);if(!e){console.error('NAO ACHEI campo '+i);continue}e.value=v.join('=');e.dispatchEvent(new Event('input',{bubbles:true}));await new Promise(r=>setTimeout(r,250));continue}if(/^@\d+$/.test(t)){await new Promise(r=>setTimeout(r,+t.slice(1)));continue}let b;for(let k=0;k<30&&!b;k++){b=[...document.querySelectorAll('button,a,[role=tab]')].find(e=>(e.textContent.trim().replace(/\s+/g,' ')+' '+(e.getAttribute('aria-label')||'')).includes(t.replace(/^=/,''))&&(t[0]!=='='||e.textContent.trim().replace(/\s+/g,' ')===t.slice(1)));if(!b)await new Promise(r=>setTimeout(r,60))}if(!b){console.error('NAO ACHEI: '+t);continue}if(b.disabled)console.error('DESABILITADO: '+t);b.click();await new Promise(r=>setTimeout(r,250));console.log('CLIQUE ok: '+t+' | '+document.body.innerText.replace(/\s+/g,' ').slice(0,0))}});
