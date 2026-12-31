// Fotografa as peças do próprio sistema, sem fundo, para a página de cada profissão no site.
// node ferramentas/vitrine_pecas.js [profissao...]   precisa do servidor na 8081 com todos os exemplos, SILVEA_COFRE e Playwright. Com `menores` no lugar da profissão, refaz só as cópias pequenas, sem servidor.
// Só entram os nomes inventados dos exemplos. A saída vai para web/src/vitrine/pecas, com a origem em ORIGEM.md ao lado.
const { chromium } = require('playwright'); const fs = require('fs'); const path = require('path');
const PASTA = path.join(__dirname, '../web/src/vitrine/pecas');
const RELACOES = ['mãe Rosa, 61, próxima', 'pai Otávio, 64, distante', 'irmã Clara, 38, próxima', 'filho Davi, 9, próxima', 'amiga Teresa, 45, próxima'];
// Quem abre, a parte da consulta, o botão da peça, o que fotografar, a cor do papel e onde cortar.
const PECAS = {
  medica: { quem: 'marina@lumiar', botao: 'Órgãos', grande: 'Abrir em grande', peca: 'canvas', corta: 0.62 },
  odonto: { quem: 'taina@aroeira', parte: 'Boca e plano', peca: 'canvas' },
  veterinaria: { quem: 'yara@quintal', grande: 'Ampliar', peca: 'canvas' },
  nutricao: { quem: 'lia@horta', parte: 'Medidas', peca: 'canvas' },
  psicologia: { quem: 'inara@ipe', parte: 'Relações', peca: 'svg', pai: true, escreve: RELACOES },
  fisioterapia: { quem: 'caetano@vertice', botao: 'Ossos', grande: 'Abrir em grande', peca: 'canvas', corta: 0.62 },
  fono: { quem: 'nara@vertice', parte: 'Boca e garganta', peca: 'svg', papel: '#f8f8f7' },
  terapia_ocupacional: { quem: 'dora@vertice', parte: 'A casa', peca: 'canvas' },
  estetica: { quem: 'noemi@alva', parte: 'Mapa de aplicação', peca: 'svg' },
  podologia: { quem: 'rita@alva', parte: 'Mapa do pé', peca: 'svg', quantas: 2 },
};
const LADO = 900;
/** O cartão da profissão, na inicial, mostra a peça pequena: cada uma ganha uma cópia que cabe nele, em `menores`, com nitidez de sobra no celular. */
async function menores(b) {
  const p = await b.newPage(); fs.mkdirSync(path.join(PASTA, 'menores'), { recursive: true });
  for (const f of fs.readdirSync(PASTA).filter((x) => x.endsWith('.webp'))) {
    const webp = await p.evaluate(async (de) => {
      const im = await createImageBitmap(await (await fetch(`data:image/webp;base64,${de}`)).blob()); const e = Math.min(1, 462 / im.width, 348 / im.height);
      const c = new OffscreenCanvas(Math.round(im.width * e), Math.round(im.height * e)), g = c.getContext('2d'); g.imageSmoothingQuality = 'high'; g.drawImage(im, 0, 0, c.width, c.height);
      let s = ''; for (const v of new Uint8Array(await (await c.convertToBlob({ type: 'image/webp', quality: 0.8 })).arrayBuffer())) s += String.fromCharCode(v); return btoa(s);
    }, fs.readFileSync(path.join(PASTA, f)).toString('base64'));
    fs.writeFileSync(path.join(PASTA, 'menores', f), Buffer.from(webp, 'base64')); console.log('menor', f, `${(webp.length * 0.75 / 1024) | 0} KB`);
  }
  await p.close();
}
(async () => {
  fs.mkdirSync(PASTA, { recursive: true });
  const b = await chromium.launch({ args: ['--use-gl=swiftshader', '--enable-webgl', '--ignore-gpu-blocklist'] });
  const fila = Object.entries(PECAS).filter(([n]) => process.argv.length < 3 || process.argv.includes(n));
  let falhou = false;
  const uma = async ([nome, x]) => {
    const c = await b.newContext({ viewport: { width: 1440, height: 1100 }, deviceScaleFactor: 2, locale: 'pt-BR', timezoneId: 'America/Sao_Paulo', reducedMotion: 'reduce' });
    const p = await c.newPage(); const [quem, casa] = x.quem.split('@'); const base = `http://${casa}.localhost:8081`;
    await p.goto(`${base}/entrar`); await p.fill('input[type=email]', `${quem}@${casa}.exemplo`); await p.fill('input[type=password]', 'silvea-exemplo'); await p.keyboard.press('Enter'); await p.waitForURL(/hoje|agenda|comecar/);
    await p.goto(`${base}/atendimento`); await p.waitForTimeout(1500);
    const abre = p.locator('main button').filter({ hasText: /^(Continuar|Atender)/ }).first();
    if (await abre.count()) { await abre.click(); await p.waitForTimeout(2000); }
    await p.keyboard.press('Escape');
    if (x.parte) await p.locator('main button, main [role=tab]').filter({ hasText: new RegExp(`^\\s*${x.parte}`) }).first().click();
    if (x.botao) await p.locator('main').getByRole('button', { name: x.botao, exact: true }).or(p.locator('main').getByRole('tab', { name: x.botao, exact: true })).or(p.locator('main').getByRole('radio', { name: x.botao, exact: true })).first().click();
    if (x.escreve) for (const linha of x.escreve) { await p.locator('main input[placeholder*="Rosa"]').fill(linha); await p.keyboard.press('Enter'); await p.waitForTimeout(700); }
    await p.waitForTimeout(6500);
    if (x.grande) { await p.getByRole('button', { name: x.grande, exact: true }).first().click(); await p.waitForTimeout(5000); }
    // Fica só a peça: o que está em volta dela some, e o fundo de quem a segura fica transparente.
    const area = await p.evaluate(({ peca, quantas = 1, pai, papel }) => {
      const de = (e) => e.getBoundingClientRect(); const lado = quantas > 1 ? 90 : 150;
      const usa = [...document.querySelectorAll(peca)].filter((e) => de(e).width > lado * 0.4 && de(e).height > lado && !(peca === 'svg' && e.parentElement.querySelector('textarea, canvas')))
        .sort((a, z) => de(z).width * de(z).height - de(a).width * de(a).height).slice(0, quantas).map((e) => (pai ? e.parentElement : e));
      if (!usa.length) return null;
      const segura = new Set(); for (const e of usa) for (let q = e; q; q = q.parentElement) segura.add(q);
      for (const q of segura) { q.style.setProperty('background', 'transparent', 'important'); q.style.setProperty('box-shadow', 'none', 'important'); q.style.setProperty('border-color', 'transparent', 'important'); if (!usa.includes(q)) for (const f of q.children) if (!segura.has(f)) f.style.setProperty('visibility', 'hidden', 'important'); }
      if (papel) document.querySelectorAll('*').forEach((e) => e.style.setProperty('--papel', papel));
      const f = document.createElement('style'); f.textContent = '*::before,*::after,::backdrop{background:transparent!important}'; document.head.append(f);
      const r = usa.map(de); const x0 = Math.min(...r.map((q) => q.left)), y0 = Math.min(...r.map((q) => q.top));
      return { x: x0, y: y0, width: Math.max(...r.map((q) => q.right)) - x0, height: Math.min(1100, Math.max(...r.map((q) => q.bottom))) - y0 };
    }, x);
    if (!area) throw new Error('não achei a peça');
    await p.waitForTimeout(300);
    const png = (await p.screenshot({ clip: area, omitBackground: true })).toString('base64');
    // Apara a sobra vazia em volta e guarda em WebP com transparência.
    const limpa = await c.newPage(); const webp = await limpa.evaluate(async ({ png, LADO, corta }) => {
      const im = await createImageBitmap(await (await fetch(`data:image/png;base64,${png}`)).blob()); const t = new OffscreenCanvas(im.width, im.height), g = t.getContext('2d'); g.drawImage(im, 0, 0);
      const d = g.getImageData(0, 0, im.width, im.height).data; let [a, b, z, w] = [im.width, im.height, 0, 0];
      for (let y = 0; y < im.height; y += 1) for (let k = 0; k < im.width; k += 1) if (d[(y * im.width + k) * 4 + 3] > 12) { a = Math.min(a, k); z = Math.max(z, k); b = Math.min(b, y); w = Math.max(w, y); }
      w = b + Math.round((w - b) * corta);
      const e = Math.min(1, LADO / Math.max(z - a, w - b)); const f = new OffscreenCanvas(Math.round((z - a) * e), Math.round((w - b) * e)); const h = f.getContext('2d'); h.imageSmoothingQuality = 'high'; h.drawImage(im, a, b, z - a, w - b, 0, 0, f.width, f.height);
      const bytes = new Uint8Array(await (await f.convertToBlob({ type: 'image/webp', quality: 0.84 })).arrayBuffer()); let s = ''; for (const v of bytes) s += String.fromCharCode(v); return { b64: btoa(s), w: f.width, h: f.height };
    }, { png, LADO, corta: x.corta ?? 1 });
    fs.writeFileSync(path.join(PASTA, `${nome}.webp`), Buffer.from(webp.b64, 'base64'));
    console.log(nome, webp.w, webp.h, `${(webp.b64.length * 0.75 / 1024) | 0} KB`); await c.close();
  };
  for (let k = 0; k < fila.length; k += 5) await Promise.all(fila.slice(k, k + 5).map((f) => uma(f).catch((e) => { falhou = true; console.log(f[0], e.message.slice(0, 300)); })));
  await menores(b);
  await b.close(); process.exit(falhou ? 1 : 0);
})();
