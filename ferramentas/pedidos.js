// O "Faz para mim" de ponta a ponta: escreve o pedido no Ctrl K, vê os campos, segue e confere a tela que abriu.
// node ferramentas/pedidos.js [porta]   precisa do servidor no ar com os exemplos e do Playwright. Sai com 1 se achar erro.
// Deixa rascunhos e desfaz o que marca e fecha: use só no banco de exemplo.
const { chromium } = require('playwright');
const PORTA = process.argv[2] || '8081';
let falhou = false;
const ok = (n, v, x = '') => { falhou ||= !v; console.log(v ? 'ok   ' : 'FALHA', n, v ? '' : x); };

async function abre(b, quem, casa, o = {}) {
  const c = await b.newContext({ viewport: { width: 1440, height: 960 }, locale: 'pt-BR', timezoneId: 'America/Sao_Paulo', ...o });
  const p = await c.newPage(), erros = [];
  p.on('pageerror', (e) => erros.push(e.message));
  p.on('response', (r) => r.status() >= 400 && r.request().method() !== 'GET' && erros.push(`${r.status()} ${r.url()}`));
  await p.goto(`http://${casa}.localhost:${PORTA}/entrar`);
  await p.fill('input[type=email]', `${quem}@${casa}.exemplo`);
  await p.fill('input[type=password]', 'silvea-exemplo');
  await p.keyboard.press('Enter');
  await p.waitForSelector('main h1, main h2', { timeout: 30000 });
  await p.waitForTimeout(1200);
  return {
    p, erros,
    /** Escreve, espera os campos e devolve cada um como se lê. */
    async pede(t) {
      await p.keyboard.press('Control+k');
      await p.locator('dialog input').first().fill(t);
      await p.waitForSelector('.mesa .gotas button', { timeout: 15000 });
      await p.waitForFunction(() => !document.querySelector('.vendo'));
      await p.waitForTimeout(400);
      return (await p.locator('.gotas button').evaluateAll((l) => l.map((x) => x.innerText.replace(/\n+/g, ' ')))).join(' | ');
    },
    segue: () => p.keyboard.press('Enter'),
    /** A mão passou, nada ficou coberto e o cursor está no passo da pessoa. */
    mao: () => p.waitForFunction(() => document.querySelector('.mao-dela') && !document.documentElement.classList.contains('a-mao') && document.querySelector('.mao-dela').contains(document.activeElement), null, { timeout: 15000 }).then(() => true, () => false),
    texto: () => p.evaluate(() => [document.body.innerText, ...[...document.querySelectorAll('input, textarea')].map((x) => x.value)].join('\n')),
    desfaz: async () => { await p.click('.recado >> text=Desfazer'); await p.waitForTimeout(700); const m = p.locator('dialog[open] input'); if (await m.count()) { await m.first().fill('Teste'); await p.keyboard.press('Enter'); await p.waitForTimeout(700); } },
    fim: () => c.close(),
  };
}
const CASOS = {
  async receita(b) {
    const m = await abre(b, 'marina', 'lumiar');
    const v = await m.pede('receita de amoxicilina 500 mg de 8 em 8 horas por 7 dias pra Nair');
    ok('receita: pessoa e remédio com a origem', /Nair Coelho da sua frase/.test(v) && /Amoxicilina 500 mg.*no catálogo/.test(v), v);
    await m.segue();
    ok('receita: a mão para antes de assinar', await m.mao());
    ok('receita: a alergia continua avisando', /Alergia registrada/.test(await m.texto()));
    ok('receita: ninguém assinou por ela', /Rascunho/.test(await m.texto()));
    ok('receita: sem erro', !m.erros.length, m.erros); await m.fim();
  },
  async papeis(b) {
    const m = await abre(b, 'marina', 'lumiar');
    const v = await m.pede('faz um atestado de 2 dias pra ela e pede hemograma e glicemia');
    ok('atestado: "ela" é quem está em consulta', /Nair Coelho com você agora/.test(v) && /2 dias da sua frase/.test(v), v);
    await m.segue();
    ok('atestado: a mão para no que é da pessoa', await m.mao());
    ok('atestado: os dias na folha', (await m.texto()).includes('2 dias'));
    await m.p.click('.resto >> text=Continuar');
    await m.p.waitForSelector('.mesa .gotas button'); await m.p.waitForTimeout(600);
    await m.p.locator('.mesa footer .bt').first().click();
    await m.p.waitForFunction(() => [...document.querySelectorAll('.folha textarea')].some((x) => /hemograma/i.test(x.value)), null, { timeout: 15000 }).then(() => ok('exame: o segundo pedido da frase', true), () => ok('exame: o segundo pedido da frase', false));
    ok('papéis: sem erro', !m.erros.length, m.erros); await m.fim();
  },
  async marcar(b) {
    const m = await abre(b, 'bia', 'lumiar');
    const v = await m.pede('marca retorno pra Rosa segunda de manhã');
    ok('marcar: com quem veio da última visita e a hora da agenda', /da última visita/.test(v) && /primeira vaga/.test(v), v);
    await m.segue(); await m.p.waitForSelector('.recado >> text=Desfazer', { timeout: 15000 });
    ok('marcar: feito ali, com Desfazer', true); await m.desfaz();
    ok('marcar: sem erro', !m.erros.length, m.erros); await m.fim();
  },
  async receber(b) {
    const m = await abre(b, 'bia', 'lumiar');
    const v = await m.pede('recebe 200 no pix da Nair');
    ok('receber: valor, forma e a visita de hoje', /R\$\s200/.test(v) && /Pix/.test(v) && /da agenda de hoje/.test(v), v);
    await m.segue();
    ok('receber: a mão para no botão', await m.mao());
    ok('receber: nada recebido antes de confirmar', /Vi o Pix cair, receber/.test(await m.texto()));
    ok('receber: sem erro', !m.erros.length, m.erros); await m.fim();
  },
  async fechar(b) {
    const m = await abre(b, 'bia', 'lumiar');
    const v = await m.pede('fecha a agenda do Dr. Davi dia 20 das 12 às 13, reunião');
    ok('fechar: de quem, quando e motivo', /Davi/.test(v) && /12:00 às 13:00/.test(v) && /Reunião/i.test(v), v);
    await m.segue(); await m.p.waitForSelector('.recado >> text=Desfazer', { timeout: 15000 });
    ok('fechar: feito ali, com Desfazer', true); await m.desfaz();
    ok('fechar: sem erro', !m.erros.length, m.erros); await m.fim();
  },
  async interrompe(b) {
    const m = await abre(b, 'nico', 'lumiar');
    await m.pede('despesa de luz 230 reais vence dia 10 no boleto'); await m.segue();
    await m.p.waitForSelector('.mao-ja', { timeout: 15000 });
    await m.p.click('[data-mao-fim]', { force: true });
    ok('interromper: tudo à vista na hora', await m.p.evaluate(() => !document.documentElement.classList.contains('a-mao')));
    await m.p.waitForTimeout(900);
    ok('interromper: o toque não lançou nada', await m.p.locator('[data-mao-fim]').count() === 1); await m.fim();
    const c = await abre(b, 'marina', 'lumiar', { reducedMotion: 'reduce' });
    await c.pede('atestado de 3 dias pra Rosa'); await c.segue();
    ok('movimento reduzido: preenchido de uma vez', await c.mao() && await c.p.evaluate(() => getComputedStyle(document.querySelector('.mao')).display === 'none')); await c.fim();
  },
  async profissao(b) {
    const m = await abre(b, 'inara', 'ipe');
    await m.p.keyboard.press('Control+k'); await m.p.locator('dialog input').first().fill('receita de sertralina 50 mg pra Clara'); await m.p.waitForTimeout(1500);
    ok('psicologia: receita não é oferecida', !(await m.p.locator('.mesa h3', { hasText: 'Receita' }).count())); await m.fim();
  },
};
(async () => {
  const b = await chromium.launch();
  for (const [n, f] of Object.entries(CASOS)) await f(b).catch((e) => ok(n, false, e.message.split('\n')[0]));
  await b.close();
  process.exit(falhou ? 1 : 0);
})();
