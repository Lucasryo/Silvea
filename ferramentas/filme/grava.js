// Quadro a quadro para vídeo: node grava.js saida.mp4 [quadros por segundo] [tempos para só espiar, como 1,8,20]
const { chromium } = require('playwright');
const { spawnSync } = require('child_process');
const fs = require('fs');
const http = require('http');
const path = require('path');
// ESCALA=0.5 grava rascunho leve.
const escala = +(process.env.ESCALA || 1);
// CORTE=em-pe grava o corte de 1080x1920.
const emPe = process.env.CORTE === 'em-pe';
const [largura, altura] = emPe ? [1080, 1920] : [1920, 1080];
const [saida = 'silvea.mp4', fps = '30', espia] = process.argv.slice(2);
const raiz = path.resolve(__dirname, '../..');
const pasta = __dirname + (emPe ? '/quadros/em-pe' : '/quadros/deitado');
(async () => {
  const tipos = { '.html': 'text/html', '.js': 'text/javascript', '.png': 'image/png', '.jpg': 'image/jpeg', '.woff2': 'font/woff2' };
  const s = http.createServer((q, r) => fs.readFile(path.join(raiz, path.normalize(decodeURI(q.url.split('?')[0]))), (e, d) => { r.writeHead(e ? 404 : 200, { 'content-type': tipos[path.extname(q.url)] || '' }); r.end(d); })).listen(0, '127.0.0.1');
  await new Promise((f) => s.once('listening', f));
  // CONTINUA=1 retoma uma gravação parada: os quadros que já existem ficam.
  if (!process.env.CONTINUA) fs.rmSync(pasta, { recursive: true, force: true });
  fs.mkdirSync(pasta, { recursive: true });
  const b = await chromium.launch({ args: ['--no-proxy-server'] });
  const abre = async () => {
    const p = await b.newPage({ viewport: { width: largura, height: altura }, deviceScaleFactor: escala });
    p.on('console', (m) => m.type() === 'error' && console.log(m.text()));
    p.on('pageerror', (e) => console.log('QUEBROU', e.message));
    await p.goto(`http://127.0.0.1:${s.address().port}/ferramentas/filme/index.html${emPe ? '?em-pe' : ''}#grava`);
    await p.evaluate(() => window.pronto);
    return p;
  };
  const um = await abre();
  const dura = await um.evaluate(() => window.DURA);
  const lista = espia ? espia.split(',').map(Number) : Array.from({ length: Math.round(dura * fps) }, (_, i) => i / fps);
  const paginas = espia ? [um] : [um, await abre(), await abre()];
  let n = 0;
  await Promise.all(paginas.map(async (p) => {
    for (let i = n++; i < lista.length; i = n++) {
      const arq = `${pasta}/${String(i).padStart(5, '0')}.jpg`;
      if (process.env.CONTINUA && fs.existsSync(arq)) continue;
      await p.evaluate(async (t) => { await window.quadro(t); return new Promise((f) => requestAnimationFrame(() => f())); }, lista[i]);
      await p.screenshot({ path: arq, type: 'jpeg', quality: 95 });
    }
  }));
  await b.close(); s.close();
  if (espia) return;
  const som = __dirname + '/som.wav';
  const r = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', fps, '-i', pasta + '/%05d.jpg', ...(fs.existsSync(som) ? ['-i', som, '-c:a', 'aac', '-b:a', '192k', '-shortest'] : []), '-c:v', 'libx264', '-crf', '17', '-preset', 'medium', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', saida], { stdio: 'inherit' });
  process.exitCode = r.status ?? 1;
})();
