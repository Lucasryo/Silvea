// As imagens que aparecem quando um endereço do site é mandado numa conversa. A do site tem a paisagem do início, a gota,
// o nome e a frase. A de cada profissão tem o título da página e a peça dela, e mora em `web/public/compartilhar`.
// node ferramentas/compartilhar.js   precisa de Playwright. Grava em JPG porque os aplicativos de conversa pedem.
const { chromium } = require('playwright'); const fs = require('fs'); const path = require('path');
const de = (...p) => path.join(__dirname, '../web', ...p);
const dado = (tipo, ...p) => `data:${tipo};base64,${fs.readFileSync(de(...p)).toString('base64')}`;
const L = 1200, A = 630;
/** Peça desenhada em linha fina, que no âmbar some. */
const NO_BRANCO = ['psicologia', 'fono', 'terapia_ocupacional'];
const LETRA = `@font-face { font-family: Titulo; src: url(${dado('font/woff2', 'src/fontes/funnel.woff2')}); font-weight: 300 800; }`;
const MARCA = `<div class="marca"><img src="${dado('image/svg+xml', 'public/gota.svg')}" />silvea</div>`;

// O texto fica em cima, no céu, e longe das bordas: alguns aplicativos cortam a imagem em quadrado, pelo meio.
const doSite = () => `<style>${LETRA}
    body { margin: 0; width: ${L}px; height: ${A}px; display: grid; align-content: start; justify-items: center; gap: 26px; padding-top: 62px; box-sizing: border-box; text-align: center; color: #17181a; font-family: Titulo;
      background: linear-gradient(rgb(255 255 255 / 0.72), rgb(255 255 255 / 0.4) 52%, rgb(255 255 255 / 0) 74%), url(${dado('image/avif', 'src/vitrine/fotos/inicio-2000.avif')}) 50% 100% / cover; }
    div { display: flex; align-items: center; gap: 12px; font-size: 46px; font-weight: 600; letter-spacing: -0.02em; } img { height: 54px; }
    p { margin: 0; font-size: 98px; line-height: 1.02; font-weight: 600; letter-spacing: -0.035em; }
  </style>${MARCA}<p>Você pede.<br />A Silvea faz.</p>`;

const daProfissao = (x) => `<style>${LETRA}
    * { margin: 0; box-sizing: border-box; }
    body { width: ${L}px; height: ${A}px; display: grid; grid-template-columns: 610px 1fr; background: #fff; color: #17181a; font-family: Titulo; }
    .diz { display: flex; flex-direction: column; padding: 56px 24px 56px 60px; }
    .marca { display: flex; align-items: center; gap: 12px; font-size: 44px; font-weight: 600; letter-spacing: -0.03em; } .marca img { height: 52px; }
    h1 { margin-top: auto; font-size: ${x.titulo.length > 34 ? 62 : 70}px; line-height: 1.02; font-weight: 560; letter-spacing: -0.045em; text-wrap: balance; }
    p { margin-top: 24px; font-size: 32px; letter-spacing: -0.02em; color: #45474b; }
    .peca { margin: 28px 28px 28px 0; padding: 34px; border-radius: 36px; overflow: hidden; background: ${NO_BRANCO.includes(x.area) ? '#fff; box-shadow: inset 0 0 0 2px #e6e6e3' : '#f9b52b'}; }
    .peca img { width: 100%; height: 506px; object-fit: contain; }
  </style><div class="diz">${MARCA}<h1>${x.titulo}</h1><p>Você pede. A Silvea faz.</p></div><div class="peca"><img src="${dado('image/webp', `src/vitrine/pecas/${x.area}.webp`)}" /></div>`;

(async () => {
  const { PROFISSOES } = await import('../web/ferramentas/site-conteudo.mjs');
  const b = await chromium.launch({ executablePath: process.env.NAVEGADOR || undefined });
  const p = await b.newPage({ viewport: { width: L, height: A } });
  const tira = async (html, onde, quality) => {
    await p.setContent(html);
    await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(300);
    await p.screenshot({ path: de('public', onde), type: 'jpeg', quality });
  };
  fs.mkdirSync(de('public/compartilhar'), { recursive: true });
  await tira(doSite(), 'compartilhar.jpg', 84);
  for (const x of PROFISSOES) await tira(daProfissao(x), `compartilhar/${x.id}.jpg`, 80);
  await b.close();
})();
