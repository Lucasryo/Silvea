// Percorre a clínica de cada profissão: cada pessoa, todas as telas e todas as abas.
// Acusa recusa do servidor, erro de página, tela vazia, texto quebrado e rolagem de lado.
// node ferramentas/volta.js [largura] [email...]   sem email, vai uma pessoa de cada profissão e quem cuida de cada casa.
// GENTE=1/2 leva só a primeira metade das pessoas, e 2/2 a outra: é como a CI divide entre máquinas.
// Precisa do servidor na 8081 (ou PORTA) com os exemplos e do Playwright. As capturas ficam em $CAPTURAS, se ela existir.
const { chromium } = require('playwright'); const fs = require('fs');
const PASTA = process.env.CAPTURAS || '';
const W = Number(process.argv[2]) || 1440;
const [PARTE, DE] = (process.env.GENTE || '1/1').split('/').map(Number);
const GENTE = 'marina@lumiar sofia@lumiar bia@lumiar taina@aroeira gerencia@aroeira lia@horta yara@quintal celia@quintal inara@ipe caetano@vertice nara@vertice dora@vertice berta@vertice noemi@alva rita@alva'.split(' ').map((x) => `${x}.exemplo`).filter((_, i) => i % DE === PARTE - 1);
const TELAS = 'hoje assistente agenda atendimento pacientes contatos interno receita prescricao documentos arcada infusao plano grupos empresas internacao cirurgias vacinas tutores tratamentos orcamentos servicos planos convenios pacotes custo caixa adiante devedores extrato notas repasses direcao retorno relatorios estoque vigilancia configuracoes salas regras modulos importar clinica equipe acessos historico ia ligacoes meu-plano ajuda comecar ensaio conta'.split(' ');
if (PASTA) fs.mkdirSync(PASTA, { recursive: true });
let falhou = false;
(async () => { const b = await chromium.launch();
  for (const quem of process.argv.length > 3 ? process.argv.slice(3) : GENTE) { const t0 = Date.now(); const slug = quem.split('@')[1].split('.')[0], n = quem.split('@')[0]; const ruim = new Set(), abriu = [], voltou = []; let abas = 0;
    const c = await b.newContext({ viewport: { width: W, height: W < 500 ? 844 : 900 }, timezoneId: 'America/Sao_Paulo', reducedMotion: 'reduce' }); const base = `http://${slug}.localhost:${process.env.PORTA || 8081}`;
    const p0 = await c.newPage(); await p0.goto(base + '/entrar'); await p0.fill('input[type=email]', quem); await p0.fill('input[type=password]', 'silvea-exemplo'); await p0.keyboard.press('Enter'); await p0.waitForURL(/hoje|comecar|agenda/, { timeout: 15000 }).catch(() => ruim.add('NAO ENTROU ' + p0.url()));
    const fila = [...TELAS];
    await Promise.all([0, 1, 2, 3].map(async () => { const p = await c.newPage(); let onde = '';
      p.on('response', (r) => r.status() >= 400 && ruim.add(`${onde}: ${r.status()} ${r.request().method()} ${r.url().replace(/^https?:\/\/[^/]+/, '').replace(/[0-9a-f-]{36}/g, '{id}')}`)); p.on('pageerror', (e) => ruim.add(`${onde}: ERRO ${e.message.slice(0, 200)}`)); p.on('console', (m) => m.type() === 'error' && !/status of/.test(m.text()) && ruim.add(`${onde}: ${m.text().slice(0, 200)}`));
      const calma = async () => { await p.waitForTimeout(350); await p.waitForFunction(() => !document.querySelector('main .ossos, main [aria-busy=true]') && (document.querySelector('main')?.innerText.length ?? 0) > 20, null, { timeout: 5000 }).catch(() => ruim.add(`${onde}: ficou carregando ou vazia`)); await p.waitForTimeout(250); };
      const ve = async (o) => { const x = await p.evaluate(() => ({ rola: document.documentElement.scrollWidth > innerWidth + 1, t: document.querySelector('main')?.innerText || '' })); if (x.rola) ruim.add(`${o}: rola de lado`); const m = x.t.match(/.{0,30}(undefined|NaN|\bnull\b|\[object|Invalid Date).{0,20}/); if (m) ruim.add(`${o}: texto "${m[0]}"`); const e = await p.locator('main [role=alert]:visible').allInnerTexts(); e.filter((y) => /Tentar|não deu|erro/i.test(y)).forEach((y) => ruim.add(`${o}: aviso "${y.slice(0, 80)}"`)); };
      while (fila.length) { const t = fila.shift(); onde = '/' + t; await p.goto(base + '/' + t); await calma(); const u = new URL(p.url()).pathname;
        if (!u.startsWith('/' + t)) { voltou.push(t); continue; } abriu.push(t); await ve(onde); if (PASTA) await p.screenshot({ path: `${PASTA}/${slug}-${n}-${W}-${t}.png` });
        const q = await p.locator('main [role=tab], main .abas a, main .abas button').count();
        for (let i = 1; i < q; i++) { const a = p.locator('main [role=tab], main .abas a, main .abas button').nth(i); if (!(await a.isVisible().catch(() => false))) continue; const nome = (await a.innerText()).split('\n')[0]; onde = `/${t} > ${nome}`; await a.click({ timeout: 3000 }).catch((e) => ruim.add(`${onde}: não clicou`)); await calma(); await ve(onde); abas++; }
      } }));
    falhou ||= ruim.size > 0;
    console.log(slug, n, W, 'telas', abriu.length, 'fechadas', voltou.length, 'abas', abas, 'erros', ruim.size, ((Date.now() - t0) / 1000 | 0) + 's'); [...ruim].forEach((r) => console.log('   ', r)); await c.close(); }
  await b.close(); process.exit(falhou ? 1 : 0); })();
