/**
 * Mede o Assistente como a pessoa sente: do Enter à resposta na tela, quadros do movimento, memória e peso.
 * node ferramentas/assistente.js [marina] [lumiar]     (PORTA=8081; LENTO=4 imita um celular simples)
 */
const { chromium } = require('playwright');
const [quem = 'marina', casa = 'lumiar'] = process.argv.slice(2);
const B = `http://${casa}.localhost:${process.env.PORTA || 8081}`;
const LENTO = Number(process.env.LENTO || 1);
const VOLTAS = Number(process.env.VOLTAS || 5);
const FRASES = [
  ['pergunta', 'Quem vem amanhã?'],
  ['pedido que se confere', 'atestado de 2 dias para Nair Coelho'],
  ['pedido que falta algo', 'marca a Nair Coelho na sexta'],
  ['não entendeu', 'xpto qualquer coisa sem sentido aqui'],
];
const meio = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];

(async () => {
  const b = await chromium.launch();
  const c = await b.newContext({ viewport: { width: 1280, height: 800 }, locale: 'pt-BR', timezoneId: 'America/Sao_Paulo' });
  await c.addInitScript(() => localStorage.setItem('silvea:instalar', 'nao'));
  const p = await c.newPage();
  const erros = [];
  p.on('pageerror', (e) => erros.push(e.message));
  const d = await c.newCDPSession(p);
  await d.send('Network.enable');
  await d.send('Performance.enable');
  let peso = 0;
  d.on('Network.loadingFinished', (e) => (peso += e.encodedDataLength));
  await p.goto(`${B}/entrar`);
  await p.fill('input[type=email]', `${quem}@${casa}.exemplo`);
  await p.fill('input[type=password]', process.env.SENHA || 'silvea-exemplo');
  await p.keyboard.press('Enter');
  await p.waitForURL(/hoje|agenda/);
  await p.waitForTimeout(2500);
  if (LENTO > 1) await d.send('Emulation.setCPUThrottlingRate', { rate: LENTO });

  const memoria = async () => {
    await d.send('HeapProfiler.collectGarbage');
    const { metrics } = await d.send('Performance.getMetrics');
    const v = (n) => metrics.find((m) => m.name === n).value;
    return { mb: v('JSHeapUsedSize') / 1048576, nos: v('Nodes') };
  };
  const abre = () => p.evaluate(() => new Promise((ok) => {
    const t = performance.now();
    const olha = () => (document.querySelector('.assistente textarea') ? requestAnimationFrame(() => ok(performance.now() - t)) : requestAnimationFrame(olha));
    document.querySelector('.flutua').click();
    olha();
  }));
  const antes = await memoria();
  peso = 0;
  const abriu = [await abre()];
  await p.waitForTimeout(2500);
  const desceu = peso;
  await p.goBack();
  await p.waitForSelector('.flutua');
  await p.waitForTimeout(900);
  abriu.push(await abre());
  await p.waitForTimeout(900);
  const aberta = await memoria();
  console.log(`abrir a tela: ${abriu.map((x) => x.toFixed(0)).join(' ms na primeira vez, ')} ms depois. Desceu ${(desceu / 1024).toFixed(0)} KB, com foto e dados`);

  /** Da tecla ao que aparece: a frase na conversa, e a resposta pronta. E cada quadro até 900 ms depois. */
  const mede = async (frase) => {
    await p.locator('.assistente textarea').fill(frase);
    await p.evaluate(() => {
      const n = document.querySelectorAll('.disse').length;
      window.__m = new Promise((ok) => addEventListener('keydown', () => {
        const t = performance.now();
        let disse = 0, fim = 0, de = t, era = '';
        const q = [];
        const anda = (agora) => {
          q.push(agora - de);
          de = agora;
          const x = document.querySelectorAll('.disse');
          if (!disse && x.length > n) disse = performance.now() - t;
          // A resposta acabou quando a última coisa escrita nela parou de mudar.
          const f = [...document.querySelectorAll('.fez')].at(-1);
          const diz = f && !f.querySelector('.lendo') ? f.textContent.trim() : '';
          if (disse && diz && diz !== era) {
            era = diz;
            fim = performance.now() - t;
          }
          if ((fim && performance.now() - t > fim + 900) || performance.now() - t > 8000) ok({ disse, fim, q: q.slice(1) });
          else requestAnimationFrame(anda);
        };
        requestAnimationFrame(anda);
      }, { once: true, capture: true }));
    });
    await p.keyboard.press('Enter');
    return p.evaluate(() => window.__m);
  };
  const quadros = [];
  for (const [nome, frase] of FRASES) {
    const v = [];
    for (let i = 0; i < VOLTAS; i++) {
      const m = await mede(frase);
      v.push(m);
      quadros.push(...m.q);
      const nao = p.getByRole('button', { name: 'Agora não' }).last();
      if (await nao.isVisible().catch(() => false)) await nao.click();
      await p.waitForTimeout(150);
    }
    console.log(`${nome}: frase na tela em ${meio(v.map((x) => x.disse)).toFixed(0)} ms, resposta em ${meio(v.map((x) => x.fim)).toFixed(0)} ms (a pior, ${Math.max(...v.map((x) => x.fim)).toFixed(0)})`);
  }
  const s = [...quadros].sort((a, c2) => a - c2);
  console.log(`quadros: ${(1000 / (s.reduce((a, x) => a + x, 0) / s.length)).toFixed(0)} por segundo, 95 em cada 100 em até ${s[Math.floor(s.length * 0.95)].toFixed(0)} ms, o pior ${s.at(-1).toFixed(0)} ms, ${s.filter((x) => x > 34).length} de ${s.length} atrasados`);
  const depois = await memoria();
  console.log(`memória da aba: ${antes.mb.toFixed(1)} MB em Hoje, ${aberta.mb.toFixed(1)} com o Assistente, ${depois.mb.toFixed(1)} depois de ${FRASES.length * VOLTAS} frases (${aberta.nos} e ${depois.nos} peças na página)`);
  if (erros.length) console.log('ERROS', erros);
  await b.close();
  process.exit(erros.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
