// Mede se cada tela cabe: rolagem de lado, coisa fora da tela, texto cortado ou por cima de outro, alvo pequeno para o dedo,
// campo que faz o iPhone dar zoom e fim da página escondido atrás do menu de baixo. Com "janelas", abre os pop-outs.
// node ferramentas/responsivo.js <320|360|390|deitado|tablet|tablet-deitado|1280> [dentro|janelas] [email...]
// Com "dentro", entra na ficha, na consulta e em cada parte dela (abre consulta de verdade, no banco de exemplo).
// GENTE=1/2 leva só a primeira metade das pessoas, e 2/2 a outra: é como a CI divide entre máquinas.
// Com janelas nada é gravado: todo pedido que grava é barrado. Precisa do servidor na 8081 (ou PORTA) com os exemplos e do Playwright.
const { chromium } = require('playwright'); const fs = require('fs');
const TAMANHOS = { 320: [320, 568, 1], 360: [360, 740, 1], 390: [390, 844, 1], deitado: [844, 390, 1], tablet: [820, 1180, 1], 'tablet-deitado': [1180, 820, 1], 1280: [1280, 720, 0], 1440: [1440, 900, 0] };
const [, , qual = '390', ...resto] = process.argv; const JANELAS = resto.includes('janelas'), DENTRO = resto.includes('dentro'); const T = TAMANHOS[qual]; const PASTA = process.env.CAPTURAS || '';
const [PARTE, DE] = (process.env.GENTE || '1/1').split('/').map(Number);
const GENTE = 'marina@lumiar sofia@lumiar bia@lumiar taina@aroeira gerencia@aroeira lia@horta yara@quintal celia@quintal inara@ipe caetano@vertice nara@vertice dora@vertice berta@vertice noemi@alva rita@alva'.split(' ').map((x) => `${x}.exemplo`).filter((_, i) => i % DE === PARTE - 1);
const TELAS = 'hoje assistente agenda atendimento pacientes contatos interno receita prescricao documentos arcada infusao plano grupos empresas internacao cirurgias vacinas tutores tratamentos orcamentos servicos planos convenios pacotes custo caixa adiante devedores extrato notas repasses direcao retorno relatorios estoque vigilancia configuracoes salas regras modulos importar clinica equipe acessos historico ia ligacoes meu-plano ajuda comecar ensaio conta'.split(' ');
// O Chromium de teste cai ao perguntar pela voz do próprio computador (SpeechRecognition.available), em qualquer página.
const PERIGO = /^(falar|sair|travar|atualizar|instalar|entrar|desfazer|voltar)$/i;

const mede = (dedo) => {
  const L = innerWidth, sai = new Set(), pop = [...document.querySelectorAll('dialog[open]')].at(-1), raiz = pop || document.body, vistos = new Set(), pequenos = [];
  const nome = (e) => `${e.tagName.toLowerCase()}.${[...e.classList].filter((c) => !c.startsWith('svelte-')).join('.')}`;
  const diz = (e) => `${nome(e)} "${(e.innerText || e.getAttribute('aria-label') || e.placeholder || '').trim().replace(/\s+/g, ' ').slice(0, 40)}"`;
  if (document.documentElement.scrollWidth > L + 1) sai.add('rola de lado');
  // Reticências servem para nome comprido. Nome curto cortado na lista é coluna espremida.
  for (const e of raiz.querySelectorAll('td.um .nome')) if (e.checkVisibility() && (e.firstChild?.data ?? '').trim().length < 20 && (() => { const g = document.createRange(); g.selectNodeContents(e.firstChild); return g.getBoundingClientRect().right > e.getBoundingClientRect().right + 1; })()) sai.add('nome curto cortado: ' + diz(e.closest('table')?.caption ?? e).slice(0, 60));
  if (pop) { const carta = pop.querySelector('.carta-pop') || pop, c = carta.getBoundingClientRect(); if (c.left < -3 || c.right > L + 3 || c.top < -3 || c.bottom > innerHeight + 3) sai.add('janela maior que a tela');
    // O que não cabe na altura tem de rolar por dentro do cartão, senão o botão de baixo fica fora de alcance.
    for (const e of carta.querySelectorAll('button, input, a[href]')) { const r = e.getBoundingClientRect(); if (!r.height || !e.checkVisibility() || r.bottom <= c.bottom + 3) continue; let q = e.parentElement; while (q && q !== pop && !(/auto|scroll/.test(getComputedStyle(q).overflowY) && q.scrollHeight > q.clientHeight)) q = q.parentElement; if (!q || q === pop) { sai.add('fora de alcance na janela: ' + diz(e)); break; } } }
  // Só conta o pedaço do texto que aparece: o resto está escondido pelas reticências ou pela rolagem.
  const corta = (e, q) => { let v = { left: q.left, right: q.right, top: q.top, bottom: q.bottom }; for (let p = e; p && p !== document.body; p = p.parentElement) if (getComputedStyle(p).overflow !== 'visible') { const c = p.getBoundingClientRect(); v = { left: Math.max(v.left, c.left), right: Math.min(v.right, c.right), top: Math.max(v.top, c.top), bottom: Math.min(v.bottom, c.bottom) }; } return v; };
  // O horário curto da agenda e a parada da ronda têm o tamanho do tempo, na casa em 3D o cômodo inteiro também responde, e o gráfico do Retorno se percorre arrastando: não contam como alvo pequeno.
  const posto = (e) => e.matches('.c.linha, .parada, .casa > .nome') || getComputedStyle(e.parentElement).touchAction === 'pan-y';
  const ve = (e) => e.checkVisibility({ opacityProperty: true, visibilityProperty: true }), folhas = [];
  for (const e of raiz.querySelectorAll('*')) {
    if (e.closest('svg, canvas, [aria-hidden=true], .so-leitor') && !e.matches('button, a')) continue; if (!ve(e)) continue;
    const r = e.getBoundingClientRect(); if (r.width < 2 || r.height < 2) continue; const s = getComputedStyle(e); if (s.clip !== 'auto' || [e, e.closest('thead')].some((x) => x && getComputedStyle(x).clipPath !== 'none')) continue;
    const texto = [...e.childNodes].some((n) => n.nodeType === 3 && n.data.trim()), toca = e.matches('button, a[href], input, select, textarea, [role=tab], summary');
    if (texto || toca) {
      if (r.right > L + 1 || r.left < -1) { let p = e.parentElement, solto = true; for (; p; p = p.parentElement) if (/auto|scroll/.test(getComputedStyle(p).overflowX) && p.scrollWidth > p.clientWidth) { solto = false; break; } if (solto) sai.add('fora da tela: ' + diz(e)); }
      else if (!e.matches('input, textarea, select') && e.scrollWidth > e.clientWidth + 8 && s.display !== 'inline' && s.textOverflow !== 'ellipsis' && getComputedStyle(e, '::after').position !== 'absolute' && !/auto|scroll/.test(s.overflowX)) sai.add('texto não cabe: ' + diz(e));
    }
    if (dedo && toca && !e.disabled && !e.matches('[type=hidden], [type=file]')) {
      const emTexto = e.matches('a') && s.display === 'inline', caixa = e.matches('[type=checkbox], [type=radio]') ? (e.closest('label') || e).getBoundingClientRect() : r;
      if (!emTexto && !posto(e) && (caixa.height < 39.5 || caixa.width < 39.5) && !vistos.has(nome(e))) { vistos.add(nome(e)); pequenos.push(e); }
      if (e.matches('input:not([type=checkbox], [type=radio], [type=range], [type=color]), textarea, select') && parseFloat(s.fontSize) < 16) sai.add(`campo com letra ${s.fontSize}: ` + nome(e));
    }
    if (texto) { const g = document.createRange(); for (const n of e.childNodes) if (n.nodeType === 3 && n.data.trim()) { g.selectNodeContents(n); const linhas = [...g.getClientRects()]; if (new Set(linhas.map((q) => Math.round(q.top))).size > 3 && r.width < 100 && L < 900) sai.add('coluna espremida: ' + diz(e)); for (const q of linhas) { const v = corta(e, q); if (v.right - v.left > 3 && v.bottom - v.top > 3) folhas.push([e, v]); } } }
  }
  for (let i = 0; i < folhas.length; i++) for (let j = i + 1; j < folhas.length; j++) { const [a, x] = folhas[i], [b, y] = folhas[j]; if (a === b || a.contains(b) || b.contains(a) || a.closest('.recado, .festa') || b.closest('.recado, .festa')) continue;
    const w = Math.min(x.right, y.right) - Math.max(x.left, y.left), h = Math.min(x.bottom, y.bottom) - Math.max(x.top, y.top); if (w < 4 || h < 5) continue;
    const cx = Math.max(x.left, y.left) + w / 2, cy = Math.max(x.top, y.top) + h / 2, t = document.elementFromPoint(cx, cy); if (!t || !(a.contains(t) || b.contains(t) || t.contains(a) && t.contains(b))) continue;
    const prende = (e) => { for (let p = e; p && p !== document.body; p = p.parentElement) { const c = getComputedStyle(p); if (c.position === 'fixed') return 'fixo'; if (c.position === 'sticky') return c.bottom === 'auto' ? 'alto' : 'pe'; } return ''; }, ka = prende(a), kb = prende(b); if (ka !== kb && !(ka + kb === 'fixope' || ka + kb === 'pefixo')) continue;
    sai.add(`um por cima do outro: ${diz(a)} e ${diz(b)}`); }
  // Por último, porque aqui a página rola: quanto do entorno responde ao dedo.
  for (const e of pequenos) { e.scrollIntoView({ block: 'center', inline: 'nearest' }); const z = e.getBoundingClientRect(), mx = z.left + z.width / 2, my = z.top + z.height / 2, dono = e.closest('label') || (getComputedStyle(e.parentElement).cursor === 'pointer' ? e.parentElement.closest('tr, .cartao, li') : null) || e;
    const pega = (x, y) => { const h = document.elementFromPoint(x, y); return h && (dono.contains(h) || h.closest('label') === dono); }; let a = 0, l = 0; for (let k = -30; k <= 30; k++) { a += pega(mx, my + k) ? 1 : 0; l += pega(mx + k, my) ? 1 : 0; }
    if (a && (Math.max(a, l) < 38 || Math.min(a, l) < 24)) sai.add(`alvo pequeno ${l}x${a}: ${nome(e)}`); }
  return [...sai];
};

(async () => { const b = await chromium.launch(); const tudo = new Map(), abertas = new Set(); let telas = 0, janelas = 0;
  const conta = (o, l) => l.forEach((x) => { if (!tudo.has(x)) tudo.set(x, new Set()); tudo.get(x).add(o); });
  const gente = resto.filter((x) => x.includes('@')); const filaG = gente.length ? gente : [...GENTE];
  await Promise.all([0, 1].map(async () => { while (filaG.length) { const quem = filaG.shift(), slug = quem.split('@')[1].split('.')[0], n = quem.split('@')[0], base = `http://${slug}.localhost:${process.env.PORTA || 8081}`;
    const c = await b.newContext({ viewport: { width: T[0], height: T[1] }, hasTouch: !!T[2], isMobile: !!T[2], timezoneId: 'America/Sao_Paulo', reducedMotion: 'reduce' });
    await c.addInitScript(() => localStorage.setItem('silvea:instalar', 'nao'));
    const p0 = await c.newPage(); await p0.goto(base + '/entrar'); conta(slug + ' /entrar', await p0.evaluate(mede, !!T[2])); await p0.fill('input[type=email]', quem); await p0.fill('input[type=password]', 'silvea-exemplo'); await p0.keyboard.press('Enter'); await p0.waitForURL(/hoje|comecar|agenda/, { timeout: 15000 }).catch(() => console.log('NAO ENTROU', quem)); await p0.close();
    if (JANELAS) await c.route('**/api/**', (r) => r.request().method() === 'GET' ? r.continue() : r.abort());
    const fila = [...TELAS];
    await Promise.all([0, 1, 2].map(async () => { const p = await c.newPage(); p.setDefaultTimeout(2500); p.setDefaultNavigationTimeout(20000);
      const calma = async () => { await p.waitForTimeout(300); await p.waitForFunction(() => !document.querySelector('main .ossos, main [aria-busy=true]') && (document.querySelector('main')?.innerText.length ?? 0) > 20, null, { timeout: 5000 }).catch(() => {}); /* A segunda lista chega depois: só mede quando a tela parou de crescer. */ for (let i = 0, antes = -1, igual = 0; i < 16 && igual < 2; i++) { const n = await p.evaluate(() => document.querySelector('main')?.innerText.length ?? 0).catch(() => 0); igual = n === antes ? igual + 1 : 0; antes = n; await p.waitForTimeout(150); } };
      while (fila.length) { const t = fila.shift(), onde = `${slug} ${n} /${t}`; const abre = async () => { await p.goto(`${base}/${t}`); await calma(); };
        await abre(); if (!new URL(p.url()).pathname.startsWith('/' + t)) continue; telas++;
        if (DENTRO) { telas--;
          const porta = t === 'atendimento' ? p.locator('main button').filter({ hasText: /^(Continuar|Atender)$/ }).first() : p.locator(`main a[href^="/${t}/"], main td .nome, main td .quem, main button.abre, main .lugar`).first();
          if (!(await porta.count())) continue; await porta.click().catch(() => {}); await p.waitForTimeout(900); await calma(); const u = new URL(p.url()).pathname; if (u.split('/').length < 3 || (await p.locator('dialog[open]').count())) continue;
          const la = u.replace(/[0-9a-f-]{36}/g, 'x'); const v = async (o) => { telas++; conta(`${slug} ${n} ${o}`, await p.evaluate(mede, !!T[2])); if (PASTA) await p.screenshot({ path: `${PASTA}/${slug}-${n}-${qual}-${o.replace(/[^\wÀ-ú]+/g, '_')}.png` }); }; await v(la);
          const l = p.locator('main .partes button, main .partes a, main [role=tab], main .abas a, main .abas button'); const q = await l.count(); for (let i = 1; i < q; i++) { const a = l.nth(i); if (!(await a.isVisible().catch(() => false))) continue; const nm = (await a.innerText()).split('\n')[0]; await a.click().catch(() => conta(`${onde} > ${nm}`, ['aba não abriu'])); await p.waitForTimeout(500); await calma(); await v(`${la} ${nm}`); }
        } else if (!JANELAS) { conta(onde, await p.evaluate(mede, !!T[2])); if (PASTA) await p.screenshot({ path: `${PASTA}/${slug}-${n}-${qual}-${t}.png` });
          const fim = await p.evaluate(() => { const m = document.querySelector('main'); let r = m; while (r && !(r.scrollHeight > r.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(r).overflowY))) r = r.parentElement; (r || document.scrollingElement).scrollTop = 1e6; /* A conversa rola por dentro do painel dela. */ for (const e of m.querySelectorAll('*')) if (e.scrollHeight > e.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(e).overflowY)) e.scrollTop = 1e6; const nav = [...document.querySelectorAll('nav')].find((x) => getComputedStyle(x).position === 'fixed' && x.getBoundingClientRect().top > innerHeight / 2 && x.checkVisibility()); if (!nav) return ''; const topo = nav.getBoundingClientRect().top; const u = [...m.querySelectorAll('button, a, p, td, li, input')].filter((x) => x.checkVisibility()).map((x) => x.getBoundingClientRect().bottom); return Math.max(...u) > topo + 6 && Math.max(...u) < innerHeight + 200 ? 'fim da página atrás do menu' : ''; }); if (fim) conta(onde, [fim]);
          const abas = p.locator('main [role=tab], main .abas a, main .abas button'); const q = await abas.count(); for (let i = 1; i < q; i++) { const a = abas.nth(i); if (!(await a.isVisible().catch(() => false))) continue; const nm = (await a.innerText()).split('\n')[0]; await a.click().catch(() => conta(`${onde} > ${nm}`, ['aba não abriu'])); await calma(); conta(`${onde} > ${nm}`, await p.evaluate(mede, !!T[2])); }
        } else { /* A mesma janela, na mesma tela e clínica, é medida uma vez só. */ const feitos = new Set(); for (let volta = 0; volta < 14; volta++) {
            const i = await p.evaluate(([f, per, ja]) => { const l = [...document.querySelectorAll('main button')]; return l.findIndex((x) => { const k = (x.innerText || x.ariaLabel || '').trim().split('\n')[0].replace(/\d+/g, '').slice(0, 24); const cl = [...x.classList].join('.'); return x.checkVisibility() && !x.disabled && k && !new RegExp(per, 'i').test(k) && !f.includes(cl + '|' + k) && !ja.includes(cl + '|' + k) && f.filter((y) => y.startsWith(cl + '|') && cl).length < 4 && !x.matches('[role=tab], .abas *'); }); }, [[...feitos], PERIGO.source, [...abertas].filter((x) => x.startsWith(`${slug}/${t}/`)).map((x) => x.slice(slug.length + t.length + 2))]); if (i < 0) break;
            const a = p.locator('main button').nth(i); const k = await a.evaluate((x) => [...x.classList].join('.') + '|' + (x.innerText || x.ariaLabel || '').trim().split('\n')[0].replace(/\d+/g, '').slice(0, 24)).catch(() => ''); if (!k) break; feitos.add(k); abertas.add(`${slug}/${t}/${k}`);
            await a.click({ timeout: 1500 }).catch(() => {}); await p.waitForTimeout(420); if (!new URL(p.url()).pathname.startsWith('/' + t)) { await abre(); continue; }
            if (await p.locator('dialog[open]').count()) { janelas++; await p.waitForTimeout(250); /* Gaveta no meio do deslize parece maior que a tela. */ await p.evaluate(() => Promise.race([Promise.all([...document.querySelectorAll('dialog[open]')].flatMap((d) => d.getAnimations({ subtree: true })).filter((x) => x.effect?.getTiming().iterations !== Infinity).map((x) => x.finished.catch(() => {}))), new Promise((ok) => setTimeout(ok, 2000))])).catch(() => {}); const nm = k.split('|')[1]; conta(`${onde} > ${nm}`, await p.evaluate(mede, !!T[2])); if (PASTA) await p.screenshot({ path: `${PASTA}/${slug}-${n}-${qual}-${t}-j${janelas}.png` }); await p.keyboard.press('Escape'); await p.waitForTimeout(250); if (await p.locator('dialog[open]').count()) await abre(); } } }
      } await p.close(); })); await c.close(); } }));
  const l = [...tudo].sort((x, y) => y[1].size - x[1].size); console.log(`${qual}${JANELAS ? ' janelas' : DENTRO ? ' dentro' : ''}: ${telas} telas, ${janelas} janelas, ${l.length} achados`);
  l.forEach(([x, o]) => console.log(`${String(o.size).padStart(4)}  ${x}   [${[...o].slice(0, 2).join('; ')}]`)); await b.close(); process.exit(l.length ? 1 : 0); })();
