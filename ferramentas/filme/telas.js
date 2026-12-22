// Tira as telas do filme do sistema de verdade, com dado de exemplo: node telas.js http://lumiar.localhost:8081
// Faz e desfaz ações, então rode num banco de exemplo. As posições vão para telas/lugares.js.
const { chromium } = require('playwright');
const fs = require('fs');
const { execFileSync } = require('child_process');
const base = process.argv[2] || 'http://lumiar.localhost:8081';
const pasta = __dirname + '/telas';
fs.mkdirSync(pasta, { recursive: true });
const lugar = {};
(async () => {
  const b = await chromium.launch({ args: ['--no-proxy-server'] });
  const entra = async (quem, casa = 'lumiar') => {
    const site = base.replace('//lumiar.', `//${casa}.`);
    const p = await (await b.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: 2, locale: 'pt-BR' })).newPage();
    p.setDefaultTimeout(9000);
    await p.goto(site + '/entrar');
    p.api = (m, r, d) => p.evaluate(async ([m, r, d]) => { const x = await fetch('/api/v1' + r, { method: m, headers: { 'x-silvea': '1', 'content-type': 'application/json' }, body: d && JSON.stringify(d) }); return x.status === 204 ? null : x.json(); }, [m, r, d]);
    await p.api('POST', '/entrar', { email: `${quem}@${casa}.exemplo`, senha: 'silvea-exemplo' });
    const dia = new Date(); dia.setUTCHours(13, 20, 0, 0);
    await p.clock.setFixedTime(dia);
    p.vai = async (c, ms = 2600) => { await p.goto(site + c); await p.waitForTimeout(ms); };
    p.foto = (n) => p.screenshot({ path: `${pasta}/${n}.png` });
    // Onde está uma peça, no centro, para a câmera e a mão do filme.
    p.onde = async (n, l) => { const r = await l.boundingBox(); lugar[n] = [Math.round(r.x + r.width / 2), Math.round(r.y + r.height / 2), Math.round(r.width), Math.round(r.height)]; return l; };
    return p;
  };
  const cenas = {
    async agenda() {
      const p = await entra('bia');
      await p.vai('/agenda'); await p.foto('agenda');
      const c = await p.onde('horario', p.locator('button', { hasText: 'Ângela Moura' }).last());
      await c.click(); await p.waitForTimeout(900); await p.foto('horario');
      const chegou = await p.onde('chegou', p.getByRole('button', { name: 'Chegou', exact: true }).last());
      await chegou.click(); await p.waitForTimeout(1100); await p.foto('chegou');
      const volta = await p.onde('desfazer', p.getByRole('button', { name: 'Desfazer' }).last());
      await volta.click(); await p.waitForTimeout(1200); await p.foto('desfeito');
    },
    async caixa() { const p = await entra('nico'); await p.vai('/caixa'); await p.foto('caixa'); },
    async atendimento() {
      const p = await entra('marina');
      const nair = (await p.api('GET', '/pacientes?busca=Nair')).itens[0];
      const a = (await p.api('GET', `/pacientes/${nair.id}/linha`)).itens.find((x) => x.tipo === 'atendimento' && x.situacao === 'aberto') ?? (await p.api('POST', '/atendimentos', { id: crypto.randomUUID(), paciente_id: nair.id }));
      await p.vai(`/atendimento/${a.id}`, 4000);
      const t = p.locator('textarea').first();
      const partes = ['Queixa\nDor no joelho direito há 3 semanas, ao subir escada.\n', '\nExame\nPA 12x8. Joelho sem calor.\n', '\nConduta\nRaio X do joelho.\n', '\nOrientações\nGelo por 15 minutos, três vezes ao dia.'];
      for (let i = 0; i <= partes.length; i++) { await t.fill(partes.slice(0, i).join('') || ' '); await p.waitForTimeout(900); await p.foto('folha' + i); }
      const corpo = await p.onde('corpo', p.locator('canvas').first());
      const [x, y] = lugar.corpo; const r = await corpo.boundingBox();
      await p.mouse.move(x, y); await p.mouse.down();
      for (let i = 0; i < 24; i++) { await p.mouse.move(x - i * 6, y); await p.waitForTimeout(140); await p.screenshot({ path: `${pasta}/corpo${i}.png`, clip: r }); }
      await p.mouse.up(); lugar.quadroCorpo = [r.x, r.y, r.width, r.height].map(Math.round);
    },
    // Só com IA e transcrição ligadas no servidor: o som é silêncio, quem fala é o transcritor de exemplo.
    async conversa() {
      const p = await entra('marina');
      const nair = (await p.api('GET', '/pacientes?busca=Nair')).itens[0];
      const a = (await p.api('GET', `/pacientes/${nair.id}/linha`)).itens.find((x) => x.tipo === 'atendimento' && x.situacao === 'aberto') ?? (await p.api('POST', '/atendimentos', { id: crypto.randomUUID(), paciente_id: nair.id }));
      const g = await p.api('POST', `/atendimentos/${a.id}/gravacoes`, { concordou: true });
      if (!g?.id) return console.log('conversa: a IA não está ligada, a cena ficou de fora');
      await p.evaluate(async (id) => {
        for (let i = 0; i < 7; i++) {
          const b = new DataView(new ArrayBuffer(3244)), t = (n, x) => [...x].forEach((c, k) => b.setUint8(n + k, c.charCodeAt(0)));
          t(0, 'RIFF'); t(8, 'WAVEfmt '); b.setUint32(16, 16, true); b.setUint16(20, 1, true); b.setUint16(22, 1, true); b.setUint32(24, 16000, true); b.setUint32(28, 32000, true); b.setUint16(32, 2, true); b.setUint16(34, 16, true); t(36, 'data'); b.setUint8(44, i + 1);
          await fetch(`/api/v1/gravacoes/${id}/pedacos/${i}?de_ms=${i * 9000}`, { method: 'PUT', headers: { 'x-silvea': '1' }, body: b.buffer });
        }
      }, g.id);
      await p.waitForTimeout(3500); await p.api('POST', `/gravacoes/${g.id}/parar`);
      await p.vai(`/atendimento/${a.id}`, 3500);
      await p.getByRole('button', { name: 'Do que foi dito' }).click(); await p.waitForSelector('.quadro'); await p.waitForTimeout(700);
      await p.locator('.quadro .texto').nth(1).click(); await p.waitForTimeout(700); await p.foto('rascunho');
    },
    // A mesma agenda com a marca de outra clínica, para a cena da cor.
    async marca() {
      const outra = await entra('taina', 'aroeira');
      const dela = (await outra.api('GET', '/eu')).clinica;
      const p = await entra('bia');
      const eu = await p.api('GET', '/eu');
      for (const k of Object.keys(dela)) if (!['id', 'versao', 'fuso'].includes(k)) eu.clinica[k] = dela[k];
      await p.route('**/api/v1/eu', (r) => r.fulfill({ json: eu }));
      await p.vai('/agenda'); await p.foto('aroeira');
    },
  };
  // Os documentos de exemplo da crate papel, em PDF: PAPEIS=pasta node telas.js <endereço> papeis
  cenas.papeis = async () => {
    const de = { laudo: 'laudo', atestado: 'atestado-afastamento', pedido: 'pedido-exame', comprovante: 'comprovante', receita: 'receita' };
    if (!process.env.PAPEIS) return console.log('papeis: falta PAPEIS, a cena ficou de fora');
    for (const [n, f] of Object.entries(de)) execFileSync('pdftoppm', ['-r', '200', '-png', '-singlefile', `${process.env.PAPEIS}/${f}.pdf`, `${pasta}/papel-${n}`]);
  };
  const so = process.argv.slice(3);
  await Promise.all(Object.entries(cenas).filter(([n]) => !so.length || so.includes(n)).map(([n, f]) => f().catch((e) => { console.log(n, e.message.slice(0, 300)); process.exitCode = 1; })));
  const arq = pasta + '/lugares.js';
  const antes = fs.existsSync(arq) ? JSON.parse(fs.readFileSync(arq, 'utf8').replace(/^window\.LUGAR = |;$/g, '')) : {};
  fs.writeFileSync(arq, `window.LUGAR = ${JSON.stringify({ ...antes, ...lugar })};`);
  await b.close();
})();
