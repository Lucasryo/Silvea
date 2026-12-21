// node ferramentas/ver.js Tela saida.png "Botao 1" "Botao 2"   (servidor em http://localhost:8080)
const { chromium } = require('playwright');
(async () => {
  const [tela, saida = 'saida.png', ...cliques] = process.argv.slice(2);
  const b = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
  const p = await b.newPage({ viewport: { width: 1440, height: 960 } });
  p.on('console', (m) => m.type() === 'error' && console.log('erro:', m.text()));
  p.on('pageerror', (e) => console.log('erro:', e.message));
  await p.goto(`http://localhost:8080/prototipo/${tela}.dc.html`);
  await p.waitForTimeout(3500);
  for (const c of cliques) { await p.getByRole('button', { name: c }).first().click(); await p.waitForTimeout(900); }
  await p.screenshot({ path: saida });
  await b.close();
})();
