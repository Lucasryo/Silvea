/**
 * Prova avulsa no navegador, para script de uma vez só. Não substitui volta.js nem robo.js.
 *
 *   const prova = require('/caminho/da/raiz/ferramentas/agente/prova.js');
 *   prova(async (p) => {
 *     await p.entra('marina@lumiar');        // clínica de exemplo, na 8081 (ou PORTA)
 *     await p.vai('/agenda');
 *     await p.clica('Marcar');               // botão, link, aba ou texto exato; dentro da janela aberta, se houver
 *     await p.escreve('Paciente', 'Nair');   // pelo rótulo ou pelo texto apagado do campo
 *     await p.ve('Nair Coelho');
 *     await p.foto('marcar');                // diz o caminho do arquivo
 *   }, { largura: 390 });
 *
 * Não achou em 2 s, para ali: diz o que há na tela, guarda a foto e sai com 1. `p.pagina` é a página do Playwright.
 */
const fs = require('node:fs');
const path = require('node:path');

const RAIZ = path.join(__dirname, '../..');
const PRAZO = 2000;
const PAPEIS = ['button', 'link', 'tab', 'menuitem', 'option', 'checkbox', 'radio', 'switch'];

/** Os lugares do Playwright: a cópia de trabalho não tem node_modules, então vale também o da pasta principal. */
function lugares(raiz = RAIZ) {
  const l = [raiz];
  const git = path.join(raiz, '.git');
  if (fs.statSync(git, { throwIfNoEntry: false })?.isFile()) l.push(path.resolve(raiz, fs.readFileSync(git, 'utf8').replace(/^gitdir:\s*/, '').trim(), '../../..'));
  return l.map((x) => path.join(x, 'ferramentas/ci/node_modules/playwright'));
}
function playwright() {
  const aqui = lugares().find((x) => fs.existsSync(x));
  try {
    return require(aqui ?? 'playwright');
  } catch {
    throw new Error('Playwright não está instalado. Rode: cd ferramentas/ci && npm ci --ignore-scripts && npx playwright install chromium');
  }
}

/** O que se vê agora, para a pessoa escolher o nome certo sem abrir a foto. */
const olha = () => {
  const limpo = (t) => (t ?? '').replace(/\s+/g, ' ').trim();
  const janela = [...document.querySelectorAll('dialog[open], [role=dialog]')].filter((e) => e.checkVisibility()).at(-1);
  const nomes = (seletor) => [
    ...new Set(
      [...(janela ?? document).querySelectorAll(seletor)]
        .filter((e) => e.checkVisibility({ visibilityProperty: true }))
        .map((e) => limpo(e.getAttribute('aria-label') || e.labels?.[0]?.textContent || e.innerText || e.placeholder || e.name).slice(0, 50) + (e.disabled ? ' (apagado)' : ''))
        .filter(Boolean),
    ),
  ];
  return {
    onde: location.href,
    janela: janela && limpo(janela.innerText),
    botões: nomes('button:not([role=tab]), [role=button], [role=menuitem], [role=switch]'),
    links: nomes('a[href]'),
    abas: nomes('[role=tab]'),
    campos: nomes('input:not([type=hidden]), select, textarea, [contenteditable=true]'),
    texto: janela ? '' : limpo((document.querySelector('main') ?? document.body).innerText),
  };
};
function relato(motivo, v, foto) {
  const lista = (n) => (v[n].length ? [`  ${n}: ${v[n].slice(0, 40).join(' | ')}${v[n].length > 40 ? ` | e mais ${v[n].length - 40}` : ''}`] : []);
  const corta = (t, n) => (t.length > n ? `${t.slice(0, n)}...` : t);
  return [
    `PAROU: ${motivo}`,
    `  em ${v.onde}`,
    ...(v.janela ? [`  janela aberta: ${corta(v.janela, 600)}`] : []),
    ...['botões', 'links', 'abas', 'campos'].flatMap(lista),
    ...(v.texto ? [`  tela: ${corta(v.texto, 300)}`] : []),
    `  foto: ${foto}`,
  ].join('\n');
}

class Prova {
  constructor(pagina, { prazo = PRAZO } = {}) {
    this.pagina = pagina;
    this.prazo = prazo;
    this.base = '';
    this.ruim = new Set();
    pagina.setDefaultTimeout(prazo);
    pagina.setDefaultNavigationTimeout(15000);
    pagina.on('pageerror', (e) => this.ruim.add(`erro da página: ${e.message.slice(0, 200)}`));
    pagina.on('response', (r) => r.status() >= 400 && this.ruim.add(`${r.status()} ${r.request().method()} ${r.url()}`));
  }

  async entra(quem, senha = 'silvea-exemplo') {
    const [nome, casa] = quem.replace(/\.exemplo$/, '').split('@');
    this.base = `http://${casa}.localhost:${process.env.PORTA || 8081}`;
    await this.vai('/entrar');
    await this.pagina.fill('input[type=email]', `${nome}@${casa}.exemplo`);
    await this.pagina.fill('input[type=password]', senha);
    await this.pagina.keyboard.press('Enter');
    await this.pagina.waitForURL(/hoje|comecar|agenda/, { timeout: 15000 }).catch(() => { throw new Error(`${quem} não entrou`); });
  }

  /** `/agenda` depois de entrar, ou um endereço inteiro. */
  async vai(onde) {
    const url = /^\w+:/.test(onde) ? onde : `${this.base}/${onde.replace(/^\//, '')}`;
    await this.pagina.goto(url).catch((e) => { throw new Error(/ERR_CONNECTION_REFUSED/.test(e.message) ? `nada responde em ${url}: suba o servidor` : e.message.split('\n')[0]); });
    await this.pagina.waitForFunction(() => !document.querySelector('main .ossos, main [aria-busy=true]'), null, { timeout: 5000 }).catch(() => { throw new Error(`${onde} ficou carregando`); });
  }

  /** A janela da frente prende o toque: procurar atrás dela acharia botão que ninguém alcança. A que está fechando não conta. */
  async #onde() {
    const j = this.pagina.locator('dialog[open]:not(:has(> [inert]))');
    return (await j.count()) ? j.last() : this.pagina.locator('body');
  }

  /** Roda as buscas em ordem até uma achar. `buscas(onde, folga)`: nos primeiros 400 ms só vale o nome exato, que pode estar chegando. */
  async #acha(que, buscas, { n, prazo = this.prazo } = {}) {
    const comeco = Date.now();
    for (;;) {
      const onde = await this.#onde();
      for (const b of buscas(onde, Date.now() - comeco > 400)) {
        const l = b.filter({ visible: true });
        const q = await l.count();
        if (q <= (n ?? 0)) continue;
        if (q > 1 && n === undefined) console.log(`${q} iguais a "${que}": vale o primeiro. { n: 1 } pega o segundo`);
        return l.nth(n ?? 0);
      }
      if (Date.now() - comeco > prazo) break;
      await this.pagina.waitForTimeout(100);
    }
    const escondido = (await Promise.all(buscas(this.pagina.locator('body'), true, true).map((b) => b.count()))).some(Boolean);
    throw new Error(`não achei "${que}"${escondido ? ', mas ele existe escondido ou atrás da janela' : ''}`);
  }

  async clica(nome, op) {
    const papel = (o, exact, includeHidden) => PAPEIS.map((r) => o.getByRole(r, { name: nome, exact, includeHidden })).reduce((a, b) => a.or(b));
    // Texto solto só vale inteiro: pedaço de frase tocaria um parágrafo e a prova passaria sem ter feito nada.
    const alvo = await this.#acha(nome, (o, folga, tudo) => [papel(o, true, tudo), ...(folga ? [papel(o, false, tudo)] : []), o.getByText(nome, { exact: true })], op);
    await alvo.click().catch((e) => {
      const porque = /<[^>\n]+>[^\n]*intercepts pointer events|element is not (enabled|stable)/.exec(e.message)?.[0] ?? e.message.split('\n')[0];
      throw new Error(`achei "${nome}", mas não dá para tocar: ${porque}`);
    });
  }

  async escreve(campo, texto, op) {
    await (await this.#acha(campo, (o, folga) => [o.getByLabel(campo, { exact: true }), o.getByPlaceholder(campo, { exact: true }), ...(folga ? [o.getByLabel(campo), o.getByPlaceholder(campo)] : [])], op)).fill(texto);
  }

  async ve(texto, op) {
    await this.#acha(texto, (o) => [o.getByText(texto)], { n: 0, ...op });
  }

  async foto(nome, diz = true) {
    const arquivo = path.resolve(process.env.CAPTURAS || path.join(RAIZ, 'capturas'), `${nome.replace(/[^\p{L}\d-]+/gu, '-')}.png`);
    await this.pagina.screenshot({ path: arquivo, timeout: 10000 });
    if (diz) console.log(`foto: ${arquivo}`);
    return arquivo;
  }
}

async function prova(faz, { largura = 1440, altura = largura < 500 ? 844 : 900, ...op } = {}) {
  const b = await playwright().chromium.launch({ executablePath: process.env.NAVEGADOR || undefined });
  try {
    const c = await b.newContext({ viewport: { width: largura, height: altura }, timezoneId: 'America/Sao_Paulo', locale: 'pt-BR', reducedMotion: 'reduce' });
    const p = new Prova(await c.newPage(), op);
    try {
      await faz(p);
    } catch (e) {
      process.exitCode = 1;
      const foto = await p.foto(`parou-${process.pid}`, false).catch((x) => `não saiu, ${x.message.split('\n')[0]}`);
      const v = await p.pagina.evaluate(olha).catch(() => null);
      // A linha do script que parou, sem a pilha daqui nem a do Playwright.
      const linha = e.stack?.split('\n').find((l) => /^\s+at /.test(l) && !l.includes(__filename) && !/node_modules|node:/.test(l))?.match(/[^/\\(]+:\d+:\d+/)?.[0];
      const espera = /waiting for (.+)/.exec(e.message)?.[1];
      const motivo = `${e.message.split('\n')[0]}${espera ? ` esperando ${espera}` : ''}${linha ? ` (${linha})` : ''}`.replace(/\x1b\[\d+m/g, '');
      console.log(v ? relato(motivo, v, foto) : `PAROU: ${motivo}\n  foto: ${foto}`);
    }
    for (const r of p.ruim) console.log(`no caminho: ${r}`);
  } finally {
    await b.close();
  }
}

module.exports = Object.assign(prova, { relato, lugares });
