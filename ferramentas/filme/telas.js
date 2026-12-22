// Tira as telas do filme do sistema de verdade, com dado de exemplo:
//   BANCO=postgres://... CERTIFICADO=arquivo.pfx SENHA=... node telas.js http://lumiar.localhost:8090
// Mexe no banco (desmarca, recebe, desfaz, fecha o dia): rode sempre num banco de exemplo recém-criado, só para isto.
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
    p.vai = async (c, ms = 2600) => { await p.goto(base + c, { waitUntil: 'domcontentloaded' }); await p.waitForTimeout(ms); };
    p.cartao = (n) => p.locator('button', { hasText: n }).last();
    p.linhas = async (n) => { lugar[n] = await p.locator('header .dia i, .dia > i').evaluateAll((v) => v.map((e) => ({ x: parseFloat(e.style.left), w: e.getBoundingClientRect().width / e.parentElement.clientWidth * 100, f: Math.round((parseFloat(e.style.bottom) - 4) / 4), c: getComputedStyle(e).backgroundColor, s: e.className.split(' ')[0] }))); };
    return p;
  };
  const celular = async (url, nasc) => {
    const t = veste(await (await b.newContext({ viewport: { width: 390, height: 780 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true, locale: 'pt-BR' })).newPage());
    await t.goto(url); await t.locator('input.data').pressSequentially(nasc.split('-').reverse().join(''));
    await t.getByRole('button', { name: 'Abrir' }).tap(); await t.waitForTimeout(1800);
    return t;
  };

  /* Só o que a história pede: a Ângela vem para consulta, sem plano, e a Odete quer uma tarde. */
  sql(`update compromissos set tipo_id = (select id from tipos_atendimento where nome = 'Consulta' and ${CASA}) where id = '${doDia('Ângela Moura')[0]}'`);
  sql(`update clube_pessoas set saiu_em = current_date where paciente_id in (select id from pacientes where nome = 'Ângela Moura' and ${CASA})`);
  sql(`update espera set preferencia = 'Qualquer dia depois das 14h' where paciente_id in (select id from pacientes where nome = 'Odete Ramos' and ${CASA})`);

  const cenas = {
    async vaga() {
      const p = await entra('bia', [10, 20]);
      await p.vai('/agenda'); await p.linhas('dia0'); await p.foto('agenda');
      lugar.cartoes = await p.locator('button').evaluateAll((v) => v.filter((e) => e.getBoundingClientRect().x > 280 && e.getBoundingClientRect().x < 1060 && e.getBoundingClientRect().y > 150 && /\d\d:\d\d|em atendimento/.test(e.textContent)).map((e) => { const r = e.getBoundingClientRect(); return { n: e.textContent.trim().slice(0, 24), x: r.x, y: r.y, w: r.width, h: r.height }; }));
      await p.onde('selma', p.cartao('Selma Duarte'));
      const [c, n] = doDia('Selma Duarte');
      const t = await celular((await p.api('POST', '/links', { assunto: 'chegada', assunto_id: c })).url, n);
      await t.foto('selma0'); const nao = await t.onde('nao', t.getByRole('button', { name: /Não vou/ }));
      await nao.tap(); await t.waitForTimeout(900); await t.foto('selma1');
      const so = await t.onde('so', t.getByRole('button', { name: 'Só desmarcar' }));
      await p.rola('abre', 14, async () => { await so.tap(); await p.waitForSelector('.vaga'); });
      await t.waitForTimeout(500); await t.foto('selma2');
      await p.linhas('dia1'); await p.foto('abriu');
      const ver = await p.onde('ver', p.getByRole('button', { name: 'Ver quem' }));
      await ver.click(); await p.waitForTimeout(900); await p.foto('quem');
      await p.evaluate(() => document.querySelectorAll('a[target=_blank]').forEach((a) => a.addEventListener('click', (e) => e.preventDefault())));
      const chama = await p.onde('chama', p.getByRole('link', { name: 'Chamar' }).first());
      await chama.click(); await p.mouse.move(5, 5); await p.waitForTimeout(500); await p.foto('chamou');
      const sim = await p.onde('aceitou', p.getByRole('button', { name: 'Aceitou' }).first());
      await sim.click(); await p.mouse.move(5, 5); await p.waitForTimeout(1500); await p.foto('odete'); await p.linhas('dia2');
      await p.onde('odete', p.cartao('Odete R'));
    },
    async chegada() {
      const p = await entra('bia', [10, 48]);
      await p.vai('/agenda'); await p.foto('espera'); await p.onde('angela', p.cartao('Ângela Moura'));
      const [c, n] = doDia('Ângela Moura');
      const t = await celular((await p.api('POST', '/links', { assunto: 'chegada', assunto_id: c })).url, n);
      await t.foto('angela0'); const cheguei = await t.onde('cheguei', t.getByRole('button', { name: 'Cheguei' }));
      await t.rola('agua', 16, () => cheguei.tap()); await t.waitForTimeout(700); await t.foto('angela1');
      await p.waitForTimeout(600); await p.foto('chegou'); await p.linhas('dia3');
      await p.cartao('Ângela Moura').click(); await p.waitForTimeout(1200); await p.foto('horario');
      const receber = await p.onde('receber', p.locator('dialog button:visible', { hasText: 'Receber' }).first());
      await receber.click(); await p.waitForTimeout(800); await p.foto('recebe0');
      const pix = await p.onde('pix', p.getByRole('radio', { name: 'Pix' }).or(p.getByRole('button', { name: 'Pix', exact: true })).first());
      await pix.click(); await p.waitForTimeout(600); await p.foto('recebe1');
      const viu = await p.onde('viu', p.getByRole('button', { name: /receber$/ }).last());
      await viu.click(); await p.waitForTimeout(1500); await p.foto('recebeu');
    },
    async antes() {
      sql(`update compromissos set situacao = 'finalizado' where id = '${sql(`select c.id from compromissos c join pacientes p on p.id = c.paciente_id where p.nome = 'Nair Coelho' and c.situacao = 'atendimento' and c.${CASA} limit 1`)}'`);
      const davi = await entra('davi', [10, 52]);
      const disse = await davi.api('POST', `/pacientes/${sql(`select id from pacientes where nome = 'Bruno Lacerda' and ${CASA}`)}/alergias/nenhuma`);
      if (disse?.erro) console.log('alergia', JSON.stringify(disse));
      const p = await entra('marina', [10, 58]);
      await p.vai('/hoje', 3500); await p.foto('bruno');
    },
    async consulta() {
      const p = await entra('marina', [10, 58]);
      const [comp] = doDia('Bruno Lacerda');
      const a = await p.api('POST', '/atendimentos', { id: crypto.randomUUID(), compromisso_id: comp });
      if (!a.id) return console.log('atendimento', JSON.stringify(a));
      await p.vai(`/atendimento/${a.id}`, 4500);
      const t = p.locator('textarea').first();
      const corpo = ['Tontura ao levantar', 'rápido, desde sexta.', 'Dor na nuca ao acordar.', 'PA 11x7 em pé.', 'Sem inchaço.', 'Losartana só à noite.', 'Retorno em 15 dias.', 'Levantar devagar', 'e beber mais água.'];
      const parte = (i) => `Queixa\n${corpo.slice(0, Math.min(i, 3)).join(' ')}\n\nExame\n${corpo.slice(3, Math.min(Math.max(i, 3), 5)).join(' ')}\n\nConduta\n${corpo.slice(5, Math.min(Math.max(i, 5), 7)).join(' ')}\n\nOrientações\n${corpo.slice(7, Math.max(i, 7)).join(' ')}`;
      for (let i = 0; i < corpo.length; i++) { await t.fill(parte(i)); await p.waitForTimeout(140); await p.foto('folha' + i); }
      await p.rola('sugere', 12, () => t.fill(parte(9)));
      await p.waitForTimeout(1500); await p.foto('folha9');
      const marca = await p.onde('marca', p.locator('button:visible', { hasText: 'Marcar no corpo' }).first());
      await marca.click(); await p.mouse.move(5, 5); await p.waitForTimeout(2600); await p.foto('doi');
      const marcar = await p.onde('marcar', p.locator('dialog button.tinta:visible, .pop button.tinta:visible').filter({ hasText: 'Marcar' }).last());
      await marcar.click(); await p.mouse.move(5, 5); await p.waitForTimeout(2200); await p.foto('marcou');
      const tela = p.locator('canvas').first(), r = await tela.boundingBox();
      lugar.corpo = [r.x, r.y, r.width, r.height];
      // Uma volta inteira, começando fora do corpo para nada acender debaixo da mão. A aproximação vai junto.
      // Dois avisos no mesmo instante zeram o embalo, e o ângulo sai exato mesmo em máquina lenta.
      const [x, y] = [r.x + r.width - 6, r.y + r.height - 60], N = 112;
      await tela.evaluate((c) => { c.style.outline = 'none'; c.focus(); }); await p.mouse.move(x, y); await p.mouse.down();
      const vira = (dx) => tela.evaluate((c, [x, y]) => { for (const k of [1, 2]) c.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, pointerType: 'mouse', bubbles: true })); }, [x + dx, y]);
      await vira(-7);
      rolos.corpo = [];
      for (let i = 0; i < N; i++) {
        if (i === 2 || i === 8) await p.keyboard.press('+');
        const q = i / (N - 1); await vira(-2 * Math.PI / 0.011 * q * q * (3 - 2 * q)); await p.waitForTimeout(40);
        await p.screenshot({ path: `${pasta}/corpo-${i}.jpg`, type: 'jpeg', quality: 93, clip: r }); rolos.corpo.push(+(i / 30).toFixed(3));
      }
      await p.mouse.up();
    },
    async papeis() {
      horaDoBanco(11, 4);
      const p = await entra('marina', [11, 4]);
      if (process.env.CERTIFICADO) await p.api('POST', '/eu/certificado/confirmar', { arquivo: fs.readFileSync(process.env.CERTIFICADO).toString('base64'), senha: process.env.SENHA, pin: PIN });
      const bruno = (await p.api('GET', '/pacientes?busca=Bruno')).itens.find((x) => x.nome === 'Bruno Lacerda');
      const item = (nome, o) => ({ medicamento_id: null, nome, unidade: 'comprimido', tipo: 'simples', dose: 1, vezes: 1, dias: 30, quantidade: 30, se_precisar: false, continuo: false, ...o });
      let r = await p.api('POST', '/receitas', { paciente_id: bruno.id, itens: [item('Losartana 50 mg', { instrucao: '1 comprimido uma vez por dia, à noite, por 30 dias.' })] });
      r = await p.api('POST', `/receitas/${r.id}/assinar`, { versao: r.versao, pin: PIN, cientes: (r.avisos ?? []).map((a) => ({ id: a.id, justificativa: 'Conferido na consulta.' })) });
      if (!r.id) console.log('receita', JSON.stringify(r).slice(0, 200));
      await p.pdf(`/receitas/${r.id}/papel?folha=0`, 'receita');
      const d = (await p.api('GET', '/documentos')).itens.find((x) => x.situacao === 'rascunho');
      const inteiro = await p.api('GET', `/documentos/${d.id}`);
      await p.api('POST', `/documentos/${d.id}/emitir`, { versao: inteiro.versao, pin: PIN });
      await p.pdf(`/documentos/${d.id}/papel`, 'atestado');
      const bia = await entra('bia', [11, 4]);
      await bia.pdf(`/compromissos/${sql(`select id from compromissos where ${CASA} and situacao = 'finalizado' and inicio::date = current_date limit 1`)}/comprovante?de=comparecimento&papel=folha`, 'comprovante');
      await bia.pdf(`/agenda/papel?de=${new Date().toISOString().slice(0, 10)}`, 'agenda');
      await bia.pdf(`/orcamentos/${sql(`select id from orcamentos where ${CASA} and situacao = 'enviado' limit 1`)}/papel`, 'orcamento');
    },
    async volta() {
      horaDoBanco();
      sql(`update compromissos set situacao = 'atendimento' where ${CASA} and inicio::date = current_date and situacao = 'chegou' and paciente_id = (select id from pacientes where nome = 'Bruno Lacerda' and ${CASA})`);
      sql(`update compromissos set situacao = 'finalizado' where ${CASA} and inicio::date = current_date and situacao = 'atendimento' and paciente_id = (select id from pacientes where nome = 'Nair Coelho' and ${CASA})`);
      const p = await entra('bia', [11, 6]);
      await p.vai('/agenda'); await p.foto('antes'); const cartao = await p.onde('angela2', p.locator('button', { hasText: /Ângela Moura.*chegou/ }).first());
      await cartao.click(); await p.waitForTimeout(1300); await p.foto('pagou');
      const des = await p.onde('desfaz', p.getByRole('button', { name: 'Desfazer chegada' }));
      await des.click(); await p.waitForTimeout(1500); await p.foto('pergunta');
      const junto = await p.onde('junto', p.locator('dialog input[type=checkbox]').first());
      await junto.click(); await p.mouse.move(5, 5); await p.waitForTimeout(700); await p.foto('junto');
      const porque = 'Era outra Ângela';
      const campo = p.locator('dialog input.entrada:visible').first();
      for (let i = 1; i <= 4; i++) { await campo.fill(porque.slice(0, i * 4)); await p.waitForTimeout(120); await p.foto('porque' + i); }
      const pin = await p.onde('pin', p.locator('dialog input[inputmode=numeric]').first());
      await pin.focus();
      for (let i = 0; i < 3; i++) { await p.keyboard.type(PIN[i]); await p.waitForTimeout(150); await p.foto('pin' + (i + 1)); }
      await p.keyboard.type(PIN[3]); await p.waitForTimeout(250); await p.foto('pin4');
      const vai = p.locator('dialog button.tinta:visible', { hasText: 'Desfazer' }).first();
      if (await vai.count()) { await p.onde('confirma', vai); await vai.click().catch(() => {}); }
      await p.mouse.move(5, 5); await p.waitForTimeout(1500); await p.foto('voltou'); await p.linhas('dia4');
      console.log('Ângela agora:', sql(`select situacao from compromissos where id = '${doDia('Ângela Moura')[0]}'`));
    },
    async fecha() {
      sql(`update compromissos set situacao = 'finalizado' where ${CASA} and inicio::date = current_date and situacao not in ('cancelado', 'faltou')`);
      sql(`update compromissos set situacao = 'confirmado' where ${CASA} and inicio::date = current_date + 1 and situacao = 'marcado'`);
      // Na história, quem saiu já acertou: o dia fecha sem ninguém devendo.
      sql(`insert into lancamentos (clinica_id, id, tipo, situacao, descricao, categoria, valor, taxa, forma, vence_em, dia, confirmado_em, confirmado_por, paciente_id, criado_por)
        select c.clinica_id, gen_random_uuid(), 'entrada', 'confirmado', 'Consulta, ' || p.nome, 'atendimentos', 35000, 0, 'pix', current_date, current_date, now(), u.id, p.id, u.id
        from compromissos c join pacientes p on p.id = c.paciente_id join usuarios u on u.clinica_id = c.clinica_id and u.nome = 'Nico Tavares'
        where c.${CASA} and c.inicio::date = current_date and c.situacao = 'finalizado'
          and not exists (select 1 from lancamentos l where l.paciente_id = p.id and l.dia = current_date and l.situacao = 'confirmado' and l.tipo = 'entrada')`);
      // E ninguém deixou nada para trás: tarefa, recado de orçamento, mensagem e aviso já resolvidos.
      sql(`update tarefas set feita_em = now(), feita_por = coalesce(para, de) where ${CASA} and feita_em is null`);
      sql(`update mensagens set situacao = 'enviada' where ${CASA} and situacao = 'pronta'`);
      sql(`update orcamentos set chamar_em = current_date + 5 where ${CASA} and situacao = 'enviado'`);
      sql(`update avisos_paciente set conferido_em = now() where ${CASA} and conferido_em is null`);
      horaDoBanco(17, 56);
      const p = await entra('bia', [17, 56]);
      console.log('ficou pendente:', JSON.stringify(((await p.api('GET', '/painel')).decisoes ?? []).map((d) => d.titulo)));
      await p.vai('/hoje'); await p.linhas('dia5'); await p.foto('noite');
      const f = p.locator('button:visible', { hasText: 'Fechar o dia' }).first();
      await p.onde('fechar0', f); await f.click(); await p.waitForTimeout(1500); await p.foto('fecha0');
      const conta = p.locator('dialog input:visible').first();
      if (await conta.count()) {
        const g = (await p.api('GET', '/caixa/gaveta')).dinheiro;
        await conta.fill(String(Math.round(g / 100))); await p.waitForTimeout(400); await p.foto('fecha1');
        const c = await p.onde('conferir', p.getByRole('button', { name: 'Conferir', exact: true })); await c.click(); await p.mouse.move(5, 5); await p.waitForTimeout(1500);
      }
      await p.foto('fecha2');
      const ok = await p.onde('encerra', p.locator('dialog button.tinta:visible', { hasText: 'Fechar o dia' }).last());
      await p.rola('festa', 26, () => ok.click());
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
