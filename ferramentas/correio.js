// As capas dos e-mails: foto da natureza e, em cima, um pedaço da tela da Silvea. Grava em web/public/correio.
// node ferramentas/correio.js [nome...]   precisa de Playwright e de ffmpeg (o GIF).
//
// Trocar uma capa: mude o desenho aqui, rode com um nome novo e troque a linha dela em plataforma/src/cartas.rs. O arquivo
// de antes fica: carta que já chegou continua pedindo por ele. A imagem é a mesma para todo mundo, então nela não entra
// dia, hora, valor, nome nem código. O GIF toca uma vez, e o primeiro quadro já é a cena inteira: há programa que só mostra ele.
const { chromium } = require('playwright'); const fs = require('fs'); const os = require('os'); const path = require('path');
const { execFileSync } = require('child_process');
const web = (...p) => path.join(__dirname, '../web', ...p);
const dado = (tipo, ...p) => `data:${tipo};base64,${fs.readFileSync(web(...p)).toString('base64')}`;
const SAI = web('public/correio');
const L = 600, A = 300;

const gota = (t) => `<svg width="${t}" height="${t}" viewBox="3 6.4 40 40" style="display:block;flex:none"><g transform="rotate(42 24 26)"><path fill="#F9B52B" d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="#fff" stroke-width="4.4"/></g></svg>`;
const certo = (t) => `<div class="v" style="width:${t}px;height:${t}px"><svg width="${t * 0.56}" height="${t * 0.56}" viewBox="0 0 20 20"><path d="M4.5 10.5l3.7 3.8 7.4-8.2" fill="none" stroke="#1D1608" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg></div>`;
const janela = (x, y, w, h, meio) => `<div class="j" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px">${meio}</div>`;
const topo = (t) => `<div class="l e" style="margin-bottom:13px"><b style="font-size:20px">${t}</b>${gota(28)}</div>`;

const senha = (n) => janela(120, 96, 360, 260, `${topo('Senha nova')}<div class="c l on" style="gap:7px">${'<i class="pt"></i>'.repeat(n)}<i style="width:2px;height:22px;background:#F2A60F"></i></div>
  <div class="l" style="gap:7px;margin-top:14px">${[2, 4, 6, 8].map((q) => `<i style="width:73.7px;height:7px;border-radius:9px;background:${n >= q ? '#F9B52B' : '#ECECEA'}"></i>`).join('')}</div><div class="s" style="margin-top:12px">${n > 7 ? 'Senha forte' : 'Continue'}</div>`);
const codigo = () => janela(105, 96, 390, 260, `${topo('Confirme o seu e-mail')}<div class="l" style="gap:7px;margin:6px 0 16px">${['•', '•', '•', '', '', ''].map((d, i) => `<div class="c ${i === 3 ? 'on' : ''}" style="width:52px;height:64px;padding:0;display:grid;place-items:center;font-size:30px">${d}</div>`).join('')}</div><div class="s">Seis números, uma vez só</div>`);
const teste = () => `${janela(60, 60, 206, 112, `<div class="l">${gota(36)}<b style="font-size:21px">Silvea</b></div><div class="s" style="margin-top:12px">Saiu daqui</div>`)}${janela(334, 130, 206, 112, `<div class="l">${certo(36)}<b style="font-size:21px">Chegou</b></div><div class="s" style="margin-top:12px">Na sua caixa</div>`)}
  <svg style="position:absolute;left:0;top:0" width="600" height="300"><path d="M276 104C342 96 274 194 322 190" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-dasharray="1 11"/></svg>`;

// Arquivo: a luz, de web/src/assistente/fundos, e a cena. No GIF, cada quadro com o tempo dele em segundos.
const CAPAS = {
  'senha.gif': ['luz', [[senha(9), 1.6], ...Array.from({ length: 9 }, (_, n) => [senha(n), 0.16]), [senha(9), 3]]],
  'codigo.jpg': ['luz', codigo()],
  'teste.jpg': ['nuvem', teste()],
};

const pagina = (luz, meio) => `<!doctype html><meta charset="utf-8"><style>
  @font-face{font-family:Inter;src:url(${dado('font/woff2', 'src/fontes/inter.woff2')});font-weight:400 700}
  *{box-sizing:border-box;margin:0}body{position:relative;width:${L}px;height:${A}px;overflow:hidden;font:500 17px/1.3 Inter;color:#17181A;-webkit-font-smoothing:antialiased;background:url(${dado('image/avif', `src/assistente/fundos/${luz}.avif`)}) 50% 60%/cover}
  .j{position:absolute;padding:20px 22px;background:#fff;border-radius:18px;box-shadow:0 22px 44px -10px rgb(20 20 22/.34),0 3px 10px rgb(20 20 22/.10)}
  b{font-weight:650;letter-spacing:-.02em}.s{color:#6C6E72;font-size:16px}.l{display:flex;align-items:center;gap:12px}.e{justify-content:space-between}
  .c{border:1.5px solid #DCDCD9;border-radius:10px;height:46px;padding:0 14px}.on{border-color:#17181A;box-shadow:0 0 0 4px rgb(249 181 43/.38)}
  .pt{width:10px;height:10px;border-radius:9px;background:#17181A}.v{border-radius:99px;background:#F9B52B;display:grid;place-items:center;flex:none}
</style>${meio}`;

(async () => {
  const quais = process.argv.length > 2 ? process.argv.slice(2) : ['gota.png', ...Object.keys(CAPAS)];
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'correio-'));
  const b = await chromium.launch({ executablePath: process.env.NAVEGADOR || undefined });
  const foto = async (html, dpr, w, h, mais) => {
    const p = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dpr });
    await p.setContent(html); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(120);
    await p.screenshot(mais); await p.close();
  };
  fs.mkdirSync(SAI, { recursive: true });
  for (const nome of quais) {
    const saida = path.join(SAI, nome);
    if (nome === 'gota.png') {
      await foto(`<style>body{margin:0}</style>${gota(96)}`, 1.5, 96, 96, { path: saida, omitBackground: true });
      continue;
    }
    const [luz, cena] = CAPAS[nome];
    if (!nome.endsWith('.gif')) {
      await foto(pagina(luz, cena), 2, L, A, { path: saida, type: 'jpeg', quality: 72 });
      continue;
    }
    let lista = '';
    for (const [i, [quadro, tempo]] of cena.entries()) {
      const f = path.join(tmp, `${i}.png`);
      await foto(pagina(luz, quadro), 1.5, L, A, { path: f });
      lista += `file '${f}'\nduration ${tempo}\n`;
    }
    fs.writeFileSync(path.join(tmp, 'lista.txt'), lista);
    execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', path.join(tmp, 'lista.txt'), '-vf', 'split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle', '-fps_mode', 'passthrough', '-loop', '-1', saida]);
  }
  await b.close(); fs.rmSync(tmp, { recursive: true, force: true });
  for (const n of quais) console.log(n, Math.round(fs.statSync(path.join(SAI, n)).size / 1024), 'KB');
})();
