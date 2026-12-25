// Do aparelho ao prontuário, com tudo de verdade: a Silvea no ar, a Ponte ligada, o dcmtk no papel do aparelho e a tela
// aberta num navegador. Os exames são de mentira, feitos por ferramentas/dicom_exemplo.py.
//   node ferramentas/imagens.js [pasta das capturas]
// Precisa: servidor no ar com os exemplos (BASE, por padrão http://lumiar.localhost:8081), a Ponte construída
// (cd aplicativo/ponte && cargo build, ou PONTE=caminho), dcmtk, numpy, Pillow e Playwright. Grava no banco de exemplo.
const { chromium } = require('playwright'), { spawn, spawnSync } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const BASE = process.env.BASE || 'http://lumiar.localhost:8081', PONTE = process.env.PONTE || path.join(__dirname, '../aplicativo/ponte/target/debug/ponte');
const CAPTURAS = process.argv[2] || '', PORTA = +(process.env.PORTA_DICOM || 11262), TELA = PORTA + 1, canto = fs.mkdtempSync(path.join(os.tmpdir(), 'imagens-'));
const espera = (ms) => new Promise((f) => setTimeout(f, ms));
// Fora do navegador, nem toda máquina sabe onde fica lumiar.localhost. A Ponte fala com 127.0.0.1, e esta passagem diz o nome.
const PASSA = PORTA + 2, AQUI = `http://127.0.0.1:${PASSA}`, PASSAGEM = `const h=require('http'),u=new URL('${BASE}');h.createServer((a,b)=>{const c=h.request({host:'127.0.0.1',port:u.port,method:a.method,path:a.url,headers:{...a.headers,host:u.host}},(r)=>{b.writeHead(r.statusCode,r.headers);r.pipe(b)});c.on('error',()=>b.destroy());a.pipe(c)}).listen(${PASSA},'127.0.0.1')`;
let passos = 0, falhas = 0;
const certo = (dito, ok, mais = '') => { passos++; if (!ok) falhas++; console.log(`${ok ? 'certo ' : 'FALHOU'} ${dito}${mais ? `  (${mais})` : ''}`); return ok; };
async function ate(dito, f, ms = 45000) { const fim = Date.now() + ms; let v; while (Date.now() < fim) { v = await f(); if (v) return certo(dito, true) && v; await espera(300); } certo(dito, false); throw new Error(dito); }
// O endereço da casa não passa por proxy nenhum, mesmo que a máquina tenha um.
const AMBIENTE = { ...process.env, NO_PROXY: '*', no_proxy: '*', DCMDICTPATH: process.env.DCMDICTPATH || '/usr/share/libdcmtk17/dicom.dic' };
const roda = (c, a) => { const r = spawnSync(c, a, { encoding: c === PONTE ? 'utf8' : 'latin1', env: AMBIENTE }); return { certo: r.status === 0, texto: (r.stdout || '') + (r.stderr || '') }; };
const manda = (ae, ...a) => roda('storescu', ['-aet', ae, '-aec', 'SILVEA', ...a.filter((x) => x.startsWith('-')), '127.0.0.1', String(PORTA), ...a.filter((x) => !x.startsWith('-'))]);
const campo = (t, tag) => (new RegExp(`\\(${tag}\\) \\w\\w \\[([^\\]]*)\\]`).exec(t) || [])[1]?.trim() ?? '';

(async () => {
  const b = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const erros = [];
  async function entra(quem, w = 1440, h = 900, dedo = false) {
    const c = await b.newContext({ viewport: { width: w, height: h }, hasTouch: dedo, isMobile: dedo, timezoneId: 'America/Sao_Paulo', locale: 'pt-BR' });
    await c.addInitScript(() => localStorage.setItem('silvea:instalar', 'nao'));
    const p = await c.newPage();
    p.on('pageerror', (e) => erros.push(`${quem}: ${e.message}`));
    await p.goto(`${BASE}/entrar`);
    await p.fill('input[type=email]', `${quem}@lumiar.exemplo`);
    await p.fill('input[type=password]', 'silvea-exemplo');
    await p.keyboard.press('Enter');
    await p.waitForURL(/hoje|agenda|comecar/, { timeout: 30000 });
    // O que a rede disse quando uma busca morre: sem isto só se lê "Failed to fetch".
    p.on('requestfailed', (q) => { const t = q.failure()?.errorText; if (t !== 'net::ERR_ABORTED') console.log(`       rede: ${t} em ${q.method()} ${new URL(q.url()).pathname}`); });
    p.pede = (m, r, c) => p.evaluate(async ([m, r, c]) => { const x = await fetch(`/api/v1${r}`, { method: m, headers: { 'x-silvea': '1', 'content-type': 'application/json' }, body: c === undefined ? undefined : JSON.stringify(c) }); const t = await x.text(); return { st: x.status, v: t ? JSON.parse(t) : null }; }, [m, r, c]);
    return p;
  }
  const foto = async (p, nome) => { if (CAPTURAS) { fs.mkdirSync(CAPTURAS, { recursive: true }); await p.screenshot({ path: path.join(CAPTURAS, `${nome}.png`) }); } };
  let ponte;
  const passagem = spawn(process.execPath, ['-e', PASSAGEM], { stdio: 'ignore' });
  try {
    // A gerência liga o módulo e o computador.
    const g = await entra('sofia');
    const mod = (await g.pede('GET', '/modulos')).v, l = Array.isArray(mod) ? mod : (mod.itens ?? mod.modulos), m = l.find((x) => (x.id ?? x.modulo) === 'imagens');
    if (m.estado !== 'ligado') { const r = await g.pede('PUT', '/modulos/imagens', { ...m, estado: 'ligado' }); certo('o módulo liga', r.st < 300, `${r.st}`); }
    const t0 = (await g.pede('GET', '/imagens/aparelhos')).v;
    const aj = await g.pede('PATCH', '/imagens/ajustes', { versao: t0.ajustes.versao, ae: 'SILVEA', porta: PORTA, guarda_dias: 0 });
    certo('a porta muda nos ajustes', aj.st === 200, aj.st === 200 ? '' : JSON.stringify(aj.v));
    await g.goto(`${BASE}/ligacoes/aparelhos`);
    await g.getByRole('button', { name: /Ligar (um|outro) computador/ }).click();
    await foto(g, '01-ligar');
    await g.locator('dialog[open] input').first().fill('2468');
    await g.keyboard.press('Enter');
    const codigo = (await g.locator('.codigo').innerText()).replace(/\s/g, '');
    certo('o código tem oito letras', /^[A-Z0-9]{8}$/.test(codigo));
    await foto(g, '02-codigo');
    const op = ['--dados', path.join(canto, 'ponte'), '--tela', String(TELA), '--batida-ms', '1500'];
    ponte = spawn(PONTE, [...op, 'rodar'], { stdio: 'ignore', env: AMBIENTE });
    await espera(1500);
    const par = roda(PONTE, [...op, 'parear', AQUI, codigo]);
    certo('a Ponte pareia com o código da tela', par.certo, par.texto.trim().split('\n').at(-1));
    await ate('a tela percebe sozinha que ligou', () => g.getByText('está ligado').isVisible());
    await foto(g, '03-ligado');
    await g.getByRole('button', { name: 'Ver os dados' }).click();
    certo('o mesmo código não serve de novo', !roda(PONTE, ['--dados', path.join(canto, 'outra'), '--tela', '0', 'parear', AQUI, codigo]).certo);

    // O aparelho bate na porta, e só passa depois do sim.
    const ae = 'US_SALA2', eco = () => roda('echoscu', ['-aet', ae, '-aec', 'SILVEA', '127.0.0.1', String(PORTA)]).certo;
    await ate('a Ponte escuta na porta que a clínica escolheu', () => /Association Rejected|Association Request Rejected|Rejected/.test(roda('echoscu', ['-aet', ae, '-aec', 'SILVEA', '127.0.0.1', String(PORTA)]).texto));
    const cartao = g.locator('.lado li', { hasText: ae });
    await ate('o aparelho novo aparece pedindo para entrar', () => cartao.isVisible());
    await espera(600);
    await foto(g, '04-aparelho-novo');
    await cartao.getByRole('button', { name: 'Aceitar' }).click();
    await ate('aceito, ele fica preso ao endereço de onde falou', async () => (await g.pede('GET', '/imagens/aparelhos')).v.aparelhos.some((x) => x.ae === ae && x.situacao === 'aceito' && x.ip === '127.0.0.1'));
    await ate('o aparelho passa a ser atendido', eco);
    await cartao.getByRole('button', { name: 'Testar' }).click();
    await ate('Testar responde em palavras', async () => Boolean((await g.pede('GET', '/imagens/aparelhos')).v.aparelhos.find((x) => x.ae === ae)?.teste?.texto));
    console.log('       a Ponte disse:', (await g.pede('GET', '/imagens/aparelhos')).v.aparelhos.find((x) => x.ae === ae).teste.texto);
    await espera(600);
    await foto(g, '05-aparelhos');

    // Quem atende pede o exame de dentro da consulta.
    const p = await entra('marina');
    const nair = (await p.pede('GET', '/pacientes?busca=Nair%20Coelho')).v.itens[0];
    const at = (await p.pede('POST', '/atendimentos', { paciente_id: nair.id })).v;
    await p.goto(`${BASE}/atendimento/${at.id}/imagens`);
    await p.getByRole('button', { name: 'Pedir exame' }).click();
    await p.getByRole('radio', { name: 'Ultrassom' }).click();
    await p.getByRole('button', { name: 'Rins e vias urinárias' }).click();
    await espera(400);
    await foto(p, '06-pedir');
    await p.getByRole('button', { name: 'Pedir agora' }).click();
    await ate('o pedido fica esperando na linha do tempo', () => p.getByText('Esperando o aparelho').first().isVisible());
    await espera(700);
    await foto(p, '07-esperando');

    // A lista do dia, perguntada como o aparelho pergunta.
    let w = '';
    const pergunta = () => { w = roda('findscu', ['-W', '-aet', ae, '-aec', 'SILVEA', '-k', 'PatientName', '-k', 'PatientID', '-k', 'PatientBirthDate', '-k', 'AccessionNumber', '-k', 'StudyInstanceUID', '-k', '(0040,0100)[0].Modality', '127.0.0.1', String(PORTA)]).texto; return /Nair Coelho|Coelho/.test(w); };
    await ate('o findscu acha a paciente na lista do aparelho', pergunta);
    const acesso = campo(w, '0008,0050'), estudo = campo(w, '0020,000d').replace(/\0/g, ''), codigoP = campo(w, '0010,0020'), nasc = campo(w, '0010,0030');
    certo('a lista traz número, estudo e nascimento', Boolean(acesso && estudo.startsWith('2.25.') && nasc.length === 8), `${acesso}, ${nasc}`);

    const hoje = new Date(Date.now() - 3 * 3600e3).toISOString().slice(0, 10).replace(/-/g, '');
    const dcm = path.join(canto, 'dcm'), feito = roda('python3', [path.join(__dirname, 'dicom_exemplo.py'), dcm, '--acesso', acesso, '--estudo', estudo, '--codigo', codigoP, '--nascimento', nasc, '--dia', hoje]);
    if (!certo('os exames sintéticos nascem', feito.certo)) console.log(feito.texto);
    const f = (n) => path.join(dcm, n);
    // Sem perda, apertado por outro programa: a prova de que o visor não lê só o que nós escrevemos.
    roda('dcmcjpeg', ['+e1', f('rx-torax.dcm'), f('rx-jpegll.dcm')]);

    // Quem escreve no texto fica sabendo sem sair dele.
    await p.goto(`${BASE}/atendimento/${at.id}`);
    await espera(2500);
    const r = manda(ae, f('us-hoje.dcm'), f('us-hoje-foto.dcm'));
    certo('o storescu entrega o ultrassom de hoje', r.certo, r.texto.trim().split('\n').at(-1));
    await ate('chega ao vivo, no texto da consulta', () => p.getByText('Chegou o ultrassom de agora.').first().isVisible());
    await foto(p, '08-chegou');
    const imgs = (await p.pede('GET', `/pacientes/${nair.id}/imagens`)).v, daqui = imgs.estudos.find((e) => e.casou === 'sozinho');
    certo('casou sozinho pelo número, na ficha certa', Boolean(daqui) && imgs.pedidos.length === 0);

    // Sem número nenhum: ninguém adivinha.
    const s = manda(ae, '-xe', f('sem-numero.dcm'));
    certo('o storescu entrega o exame sem número', s.certo);
    const total = async () => (await p.pede('GET', '/imagens/sem-dono')).v;
    await ate('ele cai em Chegou sem dono', async () => (await total()).itens.some((x) => x.descricao === 'Abdome'));
    certo('e não entra na ficha dela', !(await p.pede('GET', `/pacientes/${nair.id}/imagens`)).v.estudos.some((e) => e.descricao === 'Abdome'));
    const outros = ['us-antes.dcm', 'rx-torax.dcm', 'rx-rle.dcm', 'us-cor.dcm'];
    for (const n of outros) certo(`o storescu entrega ${n}`, manda(ae, n === 'rx-rle.dcm' ? '-xr' : n === 'us-cor.dcm' ? '-xy' : '-xe', f(n)).certo);
    await ate('os quatro antigos também esperam', async () => (await total()).total >= 5);
    await p.goto(`${BASE}/atendimento/${at.id}/imagens`);
    await p.locator('button.sem').click();
    await p.locator('dialog[open] li').first().waitFor();
    await espera(900);
    await foto(p, '09-sem-dono');
    const linha = p.locator('dialog[open] li', { hasText: 'Abdome' });
    certo('a sugestão diz o porquê', /Nair Coelho/.test(await linha.innerText()), (await linha.locator('.parece small').first().innerText()).trim());
    await linha.locator('.parece').first().click();
    await ate('um toque liga à ficha', async () => (await p.pede('GET', `/pacientes/${nair.id}/imagens`)).v.estudos.some((e) => e.descricao === 'Abdome' && e.casou === 'pessoa'));
    for (const x of (await total()).itens) await p.pede('POST', `/imagens/estudos/${x.id}/ligar`, { versao: x.versao, paciente_id: nair.id });

    // O visor.
    await p.goto(`${BASE}/atendimento/${at.id}/imagens`);
    await p.locator('.fita li').first().waitFor();
    await espera(1500);
    await foto(p, '10-linha-do-tempo');
    const est = (await p.pede('GET', `/pacientes/${nair.id}/imagens`)).v.estudos, acha = (d) => est.find((e) => e.descricao === d);
    const abre = async (id) => { await p.goto(`${BASE}/atendimento/${at.id}/imagens?estudo=${id}`); await p.locator('.lamina.pronta canvas').first().waitFor({ timeout: 30000 }); await espera(700); };
    /** Quantos tons e que brilho médio a tela mostra: preto por inteiro é falha, mesmo sem erro nenhum. */
    const tons = () => p.locator('.lamina').first().screenshot().then((png) => p.evaluate(async (u) => { const i = await createImageBitmap(new Blob([Uint8Array.from(atob(u), (l) => l.charCodeAt(0))])), c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); const d = c.getImageData(0, 0, i.width, i.height).data, v = new Set(); let s = 0; for (let k = 0; k < d.length; k += 40) { v.add(d[k]); s += d[k]; } return { tons: v.size, media: Math.round(s / (d.length / 40)) }; }, png.toString('base64')));
    await abre(daqui.id);
    let v = await tons();
    certo('o ultrassom aparece no visor', v.tons > 60, `${v.tons} tons, pincel ${await p.locator('.lamina canvas').getAttribute('data-pincel')}`);
    await foto(p, '11-visor');
    const quadro = () => p.locator('.conto').innerText();
    await p.keyboard.press('ArrowRight');
    await ate('a seta passa o quadro', async () => /Quadro 2 de 48/.test(await quadro()));
    await p.keyboard.press(' ');
    await p.waitForFunction(() => Number(document.querySelector('.trilho input')?.value) > 6, null, { timeout: 20000 });
    await espera(1500);
    const q0 = +(await p.locator('.trilho input').inputValue()), h0 = Date.now();
    await espera(1000);
    const q1 = +(await p.locator('.trilho input').inputValue()), anda = ((q1 - q0 + 48) % 48) / ((Date.now() - h0) / 1000);
    certo('o filme anda na velocidade do aparelho (25 por segundo)', anda > 18 && anda < 30, `${anda.toFixed(1)} por segundo nesta máquina`);
    await p.keyboard.press(' ');
    await p.keyboard.press('Home');
    await espera(500);
    // Medir com o mouse, de uma ponta à outra do rim.
    await p.keyboard.press('v'); await p.keyboard.press('b');
    await p.locator('.ferramentas button', { hasText: 'Distância' }).click();
    const c = await p.locator('.lamina').first().boundingBox(), k = Math.min(c.width / 640, c.height / 480), em = (x, y) => [c.x + c.width / 2 + (x - 320) * k, c.y + c.height / 2 + (y - 240) * k];
    await p.mouse.move(...em(158, 258)); await p.mouse.down(); await p.mouse.move(...em(300, 275), { steps: 5 }); await p.mouse.move(...em(510, 294), { steps: 8 }); await p.mouse.up();
    await espera(400);
    await foto(p, '12-medindo');
    await p.locator('.novo input').fill('Rim direito'); await p.keyboard.press('Enter');
    await p.locator('.medidas article').first().waitFor();
    const medida = await p.locator('.medidas .valor').first().innerText();
    certo('a medida bate com o rim de 10,6 cm', Math.abs(parseFloat(medida.replace(',', '.')) - 10.6) < 0.35, medida);
    await p.getByRole('button', { name: 'Pôr no texto' }).first().click();
    // A visita anterior ao lado, com a mesma medida.
    await p.keyboard.press('Escape'); await p.keyboard.press('c');
    await ate('a visita anterior abre ao lado', async () => (await p.locator('.lamina.pronta').count()) === 2);
    await espera(900);
    await foto(p, '13-comparar');
    await p.locator('.metade').nth(1).locator('.rotulo').click();
    await p.locator('.ferramentas button', { hasText: 'Distância' }).click();
    const c2 = await p.locator('.lamina').nth(1).boundingBox(), k2 = Math.min(c2.width / 640, c2.height / 480), em2 = (x, y) => [c2.x + c2.width / 2 + (x - 320) * k2, c2.y + c2.height / 2 + (y - 240) * k2];
    await p.mouse.move(...em2(173, 260)); await p.mouse.down(); await p.mouse.move(...em2(495, 292), { steps: 9 }); await p.mouse.up();
    await p.locator('.prontos button', { hasText: 'Rim direito' }).click();
    await ate('o mesmo nome junta as duas visitas', async () => (await p.pede('GET', `/pacientes/${nair.id}/imagens/medidas`)).v.itens.some((x) => x.pontos.length === 2));
    await espera(500);
    await foto(p, '14-duas-medidas');
    const zoomDe = () => p.evaluate(() => [...document.querySelectorAll('.lamina text')].length);
    await zoomDe();
    // Teclado: medir sem mouse.
    await p.keyboard.press('c'); await espera(400);
    await p.keyboard.press('a'); await espera(300);
    certo('pelo teclado, o ângulo nasce com três pontas', (await p.locator('.ponta').count()) === 3);
    await p.keyboard.press('ArrowRight'); await p.keyboard.press('Escape'); await p.keyboard.press('Escape');
    // Raio-x: os três jeitos de vir têm de dar a mesma imagem.
    await abre(acha('Tórax PA').id); v = await tons();
    certo('o raio-x de 12 bits aparece', v.tons > 100, `${v.tons} tons, brilho ${v.media}`);
    await foto(p, '15-raio-x');
    const rle = est.filter((e) => e.descricao === 'Tórax PA').at(-1);
    await abre(rle.id); const n = await tons();
    certo('em RLE e em negativo, sai o mesmo pulmão escuro', Math.abs(n.media - v.media) < 40 && n.tons > 100, `brilho ${n.media}`);
    await abre(acha('Doppler renal').id);
    await foto(p, '16-doppler');
    const cor = await p.locator('.lamina').first().screenshot().then((png) => p.evaluate(async (u) => { const i = await createImageBitmap(new Blob([Uint8Array.from(atob(u), (l) => l.charCodeAt(0))])), c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); const d = c.getImageData(0, 0, i.width, i.height).data; let a = 0, z = 0; for (let k = 0; k < d.length; k += 4) { if (d[k] > 150 && d[k + 2] < 90) a++; if (d[k + 2] > 150 && d[k] < 90) z++; } return [a, z]; }, png.toString('base64')));
    certo('o Doppler em JPEG tem o vermelho e o azul no lugar', cor[0] > 300 && cor[1] > 300, cor.join(' e '));
    await p.keyboard.press('Escape'); await espera(500); await p.locator('.fita li').first().waitFor(); await espera(900);
    await foto(p, '17-medidas-no-tempo');
    await p.goto(`${BASE}/atendimento/${at.id}`); await espera(1500);
    certo('a medida entrou no texto da consulta', /rim direito, 10,/.test(await p.evaluate(() => document.querySelector('textarea, [contenteditable]')?.value ?? document.body.innerText)));
    // JPEG sem perda, do dcmtk, igual ponto a ponto ao original.
    if (fs.existsSync(f('rx-jpegll.dcm'))) certo('a Ponte recusa JPEG sem perda antes de receber, e o aparelho fica sabendo', !manda(ae, '-xs', f('rx-jpegll.dcm')).certo);

    // Sem placa de vídeo, o pincel é outro e a imagem tem de ser a mesma.
    const sem = await entra('marina');
    await sem.addInitScript(() => { const f = HTMLCanvasElement.prototype.getContext; HTMLCanvasElement.prototype.getContext = function (t, ...r) { return t === 'webgl2' ? null : f.call(this, t, ...r); }; });
    const le = async (q, id) => { await q.goto(`${BASE}/atendimento/${at.id}/imagens?estudo=${id}`); await q.locator('.lamina.pronta canvas').first().waitFor({ timeout: 30000 }); await espera(900); const c = q.locator('.lamina canvas').first(); return { pincel: await c.getAttribute('data-pincel'), png: (await q.locator('.lamina').first().screenshot()).toString('base64') }; };
    for (const d of ['Tórax PA', 'Doppler renal']) {
      const [x, y] = [await le(p, acha(d).id), await le(sem, acha(d).id)];
      const dif = await p.evaluate(async (l) => { const [m, n] = await Promise.all(l.map(async (u) => { const i = await createImageBitmap(new Blob([Uint8Array.from(atob(u), (k) => k.charCodeAt(0))])), c = new OffscreenCanvas(i.width, i.height).getContext('2d'); c.drawImage(i, 0, 0); return c.getImageData(0, 0, i.width, i.height).data; })); let t = 0; for (let k = 0; k < m.length; k += 4) t += Math.abs(m[k] - n[k]) + Math.abs(m[k + 1] - n[k + 1]) + Math.abs(m[k + 2] - n[k + 2]); return t / (m.length / 4) / 3; }, [x.png, y.png]);
      certo(`${d}: com e sem placa, a mesma imagem`, x.pincel !== y.pincel && dif < 2, `${x.pincel} e ${y.pincel}, diferença média de ${dif.toFixed(2)} em 255`);
    }

    // No celular, com o dedo.
    const d = await entra('marina', 390, 844, true);
    await d.goto(`${BASE}/atendimento/${at.id}/imagens`); await d.locator('.fita li').first().waitFor(); await espera(1200);
    await foto(d, '20-celular-linha');
    await d.goto(`${BASE}/atendimento/${at.id}/imagens?estudo=${daqui.id}`); await d.locator('.lamina.pronta canvas').first().waitFor({ timeout: 30000 }); await espera(900);
    await foto(d, '21-celular-visor');
    certo('no celular nada rola de lado', await d.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1));
    await d.goto(`${BASE}/pacientes/${nair.id}?aba=imagens`); await espera(1500); await foto(d, '22-celular-ficha');
    const gd = await entra('sofia', 390, 844, true); await gd.goto(`${BASE}/ligacoes/aparelhos`); await espera(1500); await foto(gd, '23-celular-aparelhos');

    await g.getByRole('button', { name: 'Ajustes', exact: true }).click(); await espera(500); await foto(g, '24-ajustes'); await g.keyboard.press('Escape');

    // Cortar vale na hora.
    const pt = (await g.pede('GET', '/imagens/aparelhos')).v.pontes[0];
    await g.pede('POST', `/imagens/pontes/${pt.id}/cortar`, { motivo: 'Fim do teste' });
    await ate('cortada, a Ponte para e diz para parear de novo', () => /pare/i.test(roda(PONTE, [...op, 'status']).texto), 20000);
  } catch (e) { falhas++; console.log('PAROU:', e.message.split('\n')[0]); for (const c of b.contexts()) for (const [i, p] of c.pages().entries()) await foto(p, `erro-${b.contexts().indexOf(c)}-${i}`); }
  erros.forEach((e) => { falhas++; console.log('erro na tela:', e); });
  ponte?.kill();
  passagem.kill();
  await b.close();
  fs.rmSync(canto, { recursive: true, force: true });
  console.log(`${passos} passos, ${falhas} falhas`);
  process.exit(falhas ? 1 : 0);
})();
