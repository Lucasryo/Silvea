// Tira as telas do filme do sistema de verdade, com dado de exemplo:
//   BANCO=postgres://... CERTIFICADO=arquivo.pfx SENHA=... node telas.js http://lumiar.localhost:8090
// Mexe no banco (atende, assina, recebe a chegada): rode sempre num banco de exemplo recém-criado, só para isto.
// A hora da tela é a da história, não a do relógio. As posições vão para telas/lugares.js.
const { chromium } = require('playwright');
const fs = require('fs');
const { execFileSync } = require('child_process');
const base = process.argv[2] || 'http://lumiar.localhost:8081';
const pasta = __dirname + '/telas';
const [PIN, LARG, ALT] = ['2468', 1360, 850];
const lugar = {}, rolos = {};
const sql = (q) => execFileSync('psql', [process.env.BANCO, '-Atc', q]).toString().trim();
const CASA = "clinica_id = (select id from clinicas where slug = 'lumiar')";
const doDia = (n) => sql(`select c.id || ' ' || p.nascimento from compromissos c join pacientes p on p.id = c.paciente_id where p.nome = '${n}' and c.inicio::date = current_date and c.${CASA} and c.situacao in ('marcado', 'confirmado', 'chegou') order by c.inicio limit 1`).split(' ');

/* Com relogio.sql no banco, o que o servidor lê e imprime também segue a hora da história. Sem argumento, volta à hora de verdade. */
const horaDoBanco = (h, m) => {
  if (sql("select to_regclass('historia.anda') is not null") !== 't') return;
  const alvo = new Date(); if (h !== undefined) alvo.setUTCHours(h + 3, m, 20, 0);
  sql(`update historia.anda set quanto = '${Math.round((alvo - Date.now()) / 1000)} seconds'`);
};

/* Empurra para a hora da história tudo que o servidor carimbou agora há pouco. */
const relogio = ([h, m]) => {
  const alvo = new Date();
  alvo.setUTCHours(h + 3, m, 20, 0);
  const d = alvo - Date.now(), min = Math.round(d / 6e4);
  const anda = (x, k) => {
    if (typeof x === 'string') {
      if (/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3,}/.test(x)) { const q = Date.parse(x), n = Date.now(); return q > n - 54e5 && q < n + 6e4 ? new Date(q + d).toISOString() : x; }
      if (['quando', 'frase'].includes(k)) return x.replace(/(\d\d):(\d\d)/, (_, a, b) => { const t = (+a * 60 + +b + min + 1440) % 1440; return `${String(t / 60 | 0).padStart(2, '0')}:${String(t % 60).padStart(2, '0')}`; });
      return x;
    }
    if (Array.isArray(x)) return x.map((y) => anda(y, k));
    if (x && typeof x === 'object') for (const c in x) x[c] = anda(x[c], c);
    return x;
  };
  const espera = window.setTimeout;
  window.setTimeout = (f, ms = 0, ...q) => espera(f, ms * (window.lento || 1), ...q);
  const corpo = Response.prototype.json, le = JSON.parse;
  Response.prototype.json = async function () { return anda(await corpo.call(this)); };
  JSON.parse = (...q) => anda(le(...q));
};

(async () => {
  // Pedindo só algumas cenas, as outras fotos e posições ficam.
  const ja = pasta + '/lugares.js', antes = {};
  if (process.argv.length > 3 && fs.existsSync(ja)) new Function('window', fs.readFileSync(ja, 'utf8'))(antes);
  else fs.rmSync(pasta, { recursive: true, force: true });
  fs.mkdirSync(pasta, { recursive: true });
  const b = await chromium.launch({ channel: 'chromium', args: ['--no-proxy-server'] });
  const veste = (p, sala) => {
    p.setDefaultTimeout(9000);
    p.on('pageerror', (e) => console.log('QUEBROU', e.message.slice(0, 300)));
    p.foto = async (n) => { await p.screenshot({ path: `${pasta}/${n}.png` }); };
    p.onde = async (n, l) => { const r = await l.boundingBox(); lugar[n] = [r.x + r.width / 2, r.y + r.height / 2, r.width, r.height].map((v) => +v.toFixed(1)); return l; };
    // Um movimento de verdade, em câmera lenta: a tela anda a um sexto da velocidade enquanto as fotos saem.
    p.rola = async (n, quantos, faz) => {
      const c = await p.context().newCDPSession(p);
      await c.send('Animation.enable'); await c.send('Animation.setPlaybackRate', { playbackRate: 1 / 6 });
      await p.evaluate(() => { window.lento = 6; });
      await faz();
      const ini = Date.now(), tempos = [];
      for (let i = 0; i < quantos; i++) { tempos.push(+((Date.now() - ini) / 6000).toFixed(3)); await p.screenshot({ path: `${pasta}/${n}-${i}.jpg`, type: 'jpeg', quality: 93 }); }
      await p.evaluate(() => { window.lento = 1; }); await c.send('Animation.setPlaybackRate', { playbackRate: 1 }); await c.detach();
      rolos[n] = tempos;
    };
    return p;
  };
  const entra = async (quem, hora) => {
    const p = veste(await (await b.newContext({ viewport: { width: LARG, height: ALT }, deviceScaleFactor: 2.5, locale: 'pt-BR' })).newPage());
    await p.goto(base + '/entrar');
    p.api = (m, r, d) => p.evaluate(async ([m, r, d]) => { const x = await fetch('/api/v1' + r, { method: m, headers: { 'x-silvea': '1', 'content-type': 'application/json' }, body: d && JSON.stringify(d) }); return x.status === 204 ? null : x.json(); }, [m, r, d]);
    p.pdf = async (r, n) => {
      const t = await p.evaluate(async (r) => { const x = await fetch('/api/v1' + r); if (!x.ok) return ''; const u = new Uint8Array(await x.arrayBuffer()); let s = ''; for (const c of u) s += String.fromCharCode(c); return btoa(s); }, r);
      if (!t) return console.log('papel sem resposta:', r);
      fs.writeFileSync(`${pasta}/${n}.pdf`, Buffer.from(t, 'base64'));
      execFileSync('pdftoppm', ['-r', '220', '-png', '-singlefile', `${pasta}/${n}.pdf`, `${pasta}/papel-${n}`]);
    };
    await p.api('POST', '/entrar', { email: `${quem}@lumiar.exemplo`, senha: 'silvea-exemplo' });
    await p.addInitScript(relogio, hora);
    await p.addInitScript(() => {
      class Voz extends EventTarget { start() { window.voz = this; } stop() {} abort() {} }
      window.SpeechRecognition = window.webkitSpeechRecognition = Voz;
      window.fala = (t, fim) => window.voz.onresult({ resultIndex: 0, results: [Object.assign([{ transcript: t }], { isFinal: fim })] });
    });
    p.vai = async (c, ms = 2600) => { await p.goto(base + c, { waitUntil: 'domcontentloaded' }); await p.waitForTimeout(ms); };
    return p;
  };
  const celular = async (url, nasc) => {
    const t = veste(await (await b.newContext({ viewport: { width: 390, height: 780 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true, locale: 'pt-BR' })).newPage());
    await t.goto(url); await t.locator('input.data').pressSequentially(nasc.split('-').reverse().join(''));
    await t.getByRole('button', { name: 'Abrir' }).tap(); await t.waitForTimeout(1800);
    return t;
  };

  const cenas = {
    // O dia de quem atende, e a consulta que abre com um toque.
    async dia() {
      horaDoBanco(10, 24);
      const p = await entra('marina', [10, 24]);
      await p.vai('/hoje', 3500); await p.foto('hoje');
      await p.onde('seudia', p.locator('.primeira').first());
      const vai = await p.onde('continuar', p.locator('.primeira .tinta').first());
      await vai.click(); await p.waitForTimeout(4500);
      await p.getByLabel('Fechar').first().click({ timeout: 800 }).catch(() => {}); await p.waitForTimeout(400);
      await p.onde('caixa', p.locator('textarea').first()); await p.mouse.move(5, 5); await p.foto('vazia');
      // A voz é a de mentira: o texto entra palavra por palavra, pelo mesmo caminho do navegador.
      await p.locator('textarea').first().click();
      const dita = await p.onde('ditar', p.getByRole('button', { name: 'Ditar', exact: true })); await dita.click();
      await p.getByRole('button', { name: 'Entendi, ditar' }).click(); await p.mouse.move(5, 5); await p.waitForTimeout(400); await p.foto('fala0');
      const partes = ['dor no ombro direito há três semanas vírgula pior à noite ponto', 'pressão de 13 por 8 hoje ponto novo parágrafo', 'mantenho losartana 50 mg uma vez por dia ponto', 'retorno em 30 dias ponto'];
      let n = 0;
      for (const f of partes) {
        const v = f.split(' ');
        for (let i = 1; i <= v.length; i++) { await p.evaluate(([t, fim]) => window.fala(t, fim), [v.slice(0, i).join(' '), i === v.length]); await p.waitForTimeout(i === v.length ? 900 : 90); await p.foto('fala' + ++n); }
      }
      lugar.falas = n;
      await p.getByRole('button', { name: 'Parar' }).click(); await p.mouse.move(5, 5); await p.waitForTimeout(1500); await p.foto('sugere');
      const m = await p.onde('marcar', p.locator('button:visible', { hasText: 'Marcar no corpo' }).first());
      await m.click(); await p.waitForTimeout(2600); await p.foto('marcou');
    },
    async papeis() {
      horaDoBanco(10, 40);
      const p = await entra('marina', [10, 40]);
      if (process.env.CERTIFICADO) { const x = await p.api('POST', '/eu/certificado/confirmar', { arquivo: fs.readFileSync(process.env.CERTIFICADO).toString('base64'), senha: process.env.SENHA, pin: PIN }); if (!x || x.erro) console.log('certificado', JSON.stringify(x)); }
      const quem = (await p.api('GET', '/pacientes?busca=Nair')).itens.find((x) => x.nome === 'Nair Coelho');
      const item = (nome, o) => ({ medicamento_id: null, nome, unidade: 'comprimido', tipo: 'simples', dose: 1, vezes: 1, dias: 30, quantidade: 30, se_precisar: false, continuo: false, ...o });
      let r = await p.api('POST', '/receitas', { paciente_id: quem.id, itens: [item('Losartana 50 mg', { instrucao: '1 comprimido uma vez por dia, por 30 dias.' })] });
      r = await p.api('POST', `/receitas/${r.id}/assinar`, { versao: r.versao, pin: PIN, cientes: (r.avisos ?? []).map((a) => ({ id: a.id, justificativa: 'Conferido na consulta.' })) });
      if (!r.id) console.log('receita', JSON.stringify(r).slice(0, 200));
      await p.pdf(`/receitas/${r.id}/papel?folha=0`, 'receita');
      horaDoBanco(10, 48);
      const bia = await entra('bia', [10, 48]);
      const [c, n] = doDia('Ângela Moura');
      const t = await celular((await bia.api('POST', '/links', { assunto: 'chegada', assunto_id: c })).url, n);
      await t.getByRole('button', { name: 'Cheguei' }).tap(); await t.waitForTimeout(2600); await t.foto('cel-paciente');
    },
    // Uma tela por área, para passar depressa.
    async areas() {
      horaDoBanco(11, 5);
      for (const [quem, hora, v] of [['bia', [11, 5], { agenda: '/agenda' }], ['nico', [11, 5], { caixa: '/caixa' }], ['sofia', [11, 5], { direcao: '/direcao', relatorios: '/relatorios', estoque: '/estoque' }], ['marina', [11, 5], { pacientes: '/pacientes' }]]) {
        const p = await entra(quem, hora);
        for (const [n, c] of Object.entries(v)) { await p.vai(c, 3200); console.log(n, p.url()); await p.foto('area-' + n); }
      }
    },
  };
  const so = process.argv.slice(3);
  for (const [n, f] of Object.entries(cenas)) {
    if (so.length && !so.includes(n)) continue;
    const z = Date.now();
    try { await f(); console.log(n, Math.round((Date.now() - z) / 1000) + ' s'); } catch (e) { console.log('FALHOU', n, e.message.slice(0, 400)); process.exitCode = 1; for (const c of b.contexts()) for (const p of c.pages()) await p.screenshot({ path: `${pasta}/erro-${n}.png` }).catch(() => {}); }
    for (const c of b.contexts()) await c.close();
  }
  fs.writeFileSync(pasta + '/lugares.js', `window.LUGAR = ${JSON.stringify({ ...antes.LUGAR, ...lugar })};\nwindow.ROLO = ${JSON.stringify({ ...antes.ROLO, ...rolos })};`);
  await b.close();
})();
