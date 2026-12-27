// A imagem que aparece quando o endereço do site é compartilhado: a paisagem do início, a gota, o nome e a frase.
// node ferramentas/compartilhar.js   precisa de Playwright. Grava web/public/compartilhar.jpg, em JPG porque os aplicativos de conversa pedem.
const { chromium } = require('playwright'); const fs = require('fs'); const path = require('path');
const de = (...p) => path.join(__dirname, '../web', ...p);
const dado = (tipo, ...p) => `data:${tipo};base64,${fs.readFileSync(de(...p)).toString('base64')}`;
const L = 1200, A = 630;
(async () => {
  const b = await chromium.launch({ executablePath: process.env.NAVEGADOR || undefined });
  const p = await b.newPage({ viewport: { width: L, height: A } });
  // O texto fica em cima, no céu, e longe das bordas: alguns aplicativos cortam a imagem em quadrado, pelo meio.
  await p.setContent(`<style>
    @font-face { font-family: Titulo; src: url(${dado('font/woff2', 'src/fontes/funnel.woff2')}); font-weight: 300 800; }
    body { margin: 0; width: ${L}px; height: ${A}px; display: grid; align-content: start; justify-items: center; gap: 26px; padding-top: 62px; box-sizing: border-box; text-align: center; color: #17181a; font-family: Titulo;
      background: linear-gradient(rgb(255 255 255 / 0.72), rgb(255 255 255 / 0.4) 52%, rgb(255 255 255 / 0) 74%), url(${dado('image/avif', 'src/vitrine/fotos/inicio-2000.avif')}) 50% 100% / cover; }
    div { display: flex; align-items: center; gap: 12px; font-size: 46px; font-weight: 600; letter-spacing: -0.02em; } img { height: 54px; }
    p { margin: 0; font-size: 98px; line-height: 1.02; font-weight: 600; letter-spacing: -0.035em; }
  </style><div><img src="${dado('image/svg+xml', 'public/gota.svg')}" />silvea</div><p>Você pede.<br />A Silvea faz.</p>`);
  await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(300);
  await p.screenshot({ path: de('public/compartilhar.jpg'), type: 'jpeg', quality: 84 });
  await b.close();
})();
