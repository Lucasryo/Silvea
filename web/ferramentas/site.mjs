/**
 * As páginas do site, escritas a partir de `site-conteudo.mjs` antes de o Vite ler as entradas. O texto sai pronto
 * no HTML, para a busca e para quem responde com IA. O que é gerado não vai para o repositório.
 */
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { GARANTIAS, PERGUNTAS, PLANOS, PROFISSOES } from './site-conteudo.mjs';

const RAIZ = fileURLToPath(new URL('../vitrine/', import.meta.url));
const e = (t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const foto = (nome, alt, classe, { primeiro = false, tamanhos = '(max-width: 620px) 220vw, 100vw' } = {}) =>
  `<img class="${classe}" src="/src/vitrine/fotos/${nome}-1000.avif" srcset="/src/vitrine/fotos/${nome}-1000.avif 1000w, /src/vitrine/fotos/${nome}-2000.avif 2000w" sizes="${tamanhos}" width="2000" height="1200" alt="${alt}" ${primeiro ? 'fetchpriority="high"' : 'loading="lazy"'} decoding="async" />`;
const quadro = (nome, alt) => `<img src="/src/vitrine/fotos/${nome}-520.avif" width="520" height="650" alt="${alt}" loading="lazy" decoding="async" />`;

const gota = (veio = '#fff') =>
  `<svg width="26" height="26" viewBox="3 6.4 40 40" aria-hidden="true"><g transform="rotate(42 24 26)"><path d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z" fill="#F9B52B"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="${veio}" stroke-width="4.4"/></g></svg>`;

const abrir = (texto, classe = 'bt', area = '') => `<a class="${classe}" href="/abrir/" data-abrir${area ? ` data-area="${area}"` : ''}>${texto}</a>`;
const conversar = (texto, classe = 'bt claro', clinica = '') => `<a class="${classe}" href="#" data-contato${clinica ? ` data-clinica="${clinica}"` : ''} hidden>${texto}</a>`;

const topo = () => `
    <a class="pula" href="#conteudo">Ir para o conteúdo</a>
    <header class="barra">
      <a class="marca" href="/vitrine/">${gota()} silvea</a>
      <nav aria-label="Principal">
        <button type="button" popovertarget="menu-profissoes">Profissões</button>
        <a href="/vitrine/seguranca/">Segurança</a>
        <a href="/vitrine/planos/">Planos</a>
        <a href="/vitrine/#perguntas">Perguntas</a>
      </nav>
      <button type="button" class="entrar" popovertarget="pop-entrar">Entrar</button>
      ${abrir('Abrir minha clínica', 'bt so-largo')}
      <button type="button" class="abre-menu" popovertarget="menu-celular">Menu</button>
    </header>

    <div id="menu-profissoes" class="pop menu-profissoes" popover>
      <ul>
${PROFISSOES.map((p) => `        <li><a href="/vitrine/${p.caminho}/">${quadro(p.area, '')}<span>${p.nome}</span></a></li>`).join('\n')}
      </ul>
    </div>

    <div id="menu-celular" class="pop menu-celular" popover>
      <ul>
        <li><a href="/vitrine/#profissoes">Profissões</a></li>
        <li><a href="/vitrine/seguranca/">Segurança</a></li>
        <li><a href="/vitrine/planos/">Planos</a></li>
        <li><a href="/vitrine/#perguntas">Perguntas</a></li>
      </ul>
      ${abrir('Abrir minha clínica')}
    </div>

    <div id="pop-entrar" class="pop pop-entrar" popover>
      <h2>Entrar na sua clínica</h2>
      <p>Cada clínica tem o próprio endereço. Qual é o seu?</p>
      <form data-entrar>
        <label for="slug">Endereço da clínica</label>
        <span class="endereco"><input id="slug" name="slug" autocomplete="off" autocapitalize="none" spellcheck="false" required pattern="[a-z0-9\\-]{2,40}" /><small data-base></small></span>
        <button class="bt">Entrar</button>
      </form>
    </div>`;

const rodape = () => `
    <footer>
      <div class="colunas">
        <div>
          <p class="marca">${gota()} silvea</p>
          <p>Um sistema para cada profissão da saúde.</p>
        </div>
        <nav aria-label="Profissões">
          <h2>Profissões</h2>
          <ul class="duas">${PROFISSOES.map((p) => `<li><a href="/vitrine/${p.caminho}/">${p.nome}</a></li>`).join('')}</ul>
        </nav>
        <nav aria-label="Silvea">
          <h2>Silvea</h2>
          <ul>
            <li><a href="/vitrine/seguranca/">Segurança</a></li>
            <li><a href="/vitrine/planos/">Planos</a></li>
            <li><a href="/vitrine/#perguntas">Perguntas</a></li>
            <li>${abrir('Abrir minha clínica', '')}</li>
            <li>${conversar('Conversar no WhatsApp', '')}</li>
          </ul>
        </nav>
      </div>
      <p class="letras">Silvea, sistemas para clínicas e consultórios. Imagens ilustrativas.</p>
    </footer>`;

const fim = (titulo, texto, area = '', clinica = '') => `
      <section class="fim">
        ${foto('noite', '', 'fundo')}
        <div>
          <h2>${titulo}</h2>
          <p>${texto}</p>
          <p class="acoes">${abrir('Abrir minha clínica', 'bt', area)}${conversar('Conversar antes', 'bt claro', clinica)}</p>
        </div>
      </section>`;

const perguntas = (lista, titulo = 'Perguntas frequentes') => `
      <section id="perguntas" class="perguntas">
        <h2>${titulo}</h2>
        <div>
${lista.map(([q, r]) => `          <details name="faq"><summary>${e(q)}</summary><p>${e(r)}</p></details>`).join('\n')}
        </div>
      </section>`;

const planos = () => `<ul class="planos">${PLANOS.map(([n, t, d]) => `
          <li data-revela><h3>${n}</h3><p class="tamanho">${t}</p><p>${d}</p><p class="preco">Valor combinado antes de começar</p>${abrir('Começar', 'bt claro')}</li>`).join('')}
        </ul>`;

const galeria = (menos = '') => `<ul class="galeria">${PROFISSOES.filter((p) => p.id !== menos).map((p) => `
          <li data-revela><a href="/vitrine/${p.caminho}/">
            <span class="vt-${p.id}">${quadro(p.area, '')}</span>
            <b>${p.nome}</b><i>${p.lema}</i>
          </a></li>`).join('')}
        </ul>`;

const avisos = (lista) => `<ul class="avisos" aria-label="Exemplos com dados fictícios">${lista.map(([a, b]) => `<li><b>${a}</b><span>${b}</span></li>`).join('')}</ul>`;

/** As cinco peças do que toda clínica tem. Cada miniatura é desenho, não é tela. */
const essencial = () => `
      <section class="essencial">
        <p class="sobre">Em toda profissão</p>
        <h2>O que toda clínica precisa, no mesmo lugar.</h2>
        <ul class="mosaico">
          <li class="largo" data-revela>
            <div class="mini agenda" aria-hidden="true">${Array.from({ length: 20 }, (_, i) => `<i class="s${i}"></i>`).join('')}</div>
            <h3>Agenda</h3><p>O dia inteiro à vista, e a vaga que abriu não fica esquecida.</p>
          </li>
          <li data-revela>
            <div class="mini papel" aria-hidden="true"><i></i><i></i><i></i><svg viewBox="0 0 120 34"><path pathLength="1" d="M4 26C16 4 24 4 22 18s8 14 16 0 10-8 9 2 12 8 20-4 10-4 12 3 16 5 37-6"/></svg></div>
            <h3>Documentos</h3><p>Saem prontos em PDF, com o nome da casa, para assinar.</p>
          </li>
          <li data-revela>
            <div class="mini contas" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i><i></i></div>
            <h3>Dinheiro</h3><p>O que entrou, o que falta e quem combinou de pagar.</p>
          </li>
          <li data-revela>
            <div class="mini fichas" aria-hidden="true"><i></i><i></i><i></i></div>
            <h3>Pessoas</h3><p>Cadastro e história de cada uma, sem pasta de papel.</p>
          </li>
          <li data-revela>
            <div class="mini pin" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
            <h3>Segurança</h3><p>Acesso por cargo, histórico e PIN no que não tem volta.</p>
          </li>
        </ul>
      </section>`;

const ORGANIZACAO = { '@type': 'Organization', name: 'Silvea' };
const app = (descricao, publico) => ({
  '@type': 'SoftwareApplication', name: 'Silvea', applicationCategory: 'BusinessApplication', operatingSystem: 'Web', inLanguage: 'pt-BR',
  description: descricao, publisher: ORGANIZACAO, audience: { '@type': 'BusinessAudience', audienceType: publico },
});
const faqDados = (lista) => ({ '@type': 'FAQPage', mainEntity: lista.map(([q, r]) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: r } })) });

const pagina = ({ titulo, descricao, classe, corpo, dados }) => `<!doctype html>
<html lang="pt-BR">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="#ffffff" />
    <title>${e(titulo)}</title>
    <meta name="description" content="${e(descricao)}" />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content="Silvea" />
    <meta property="og:title" content="${e(titulo)}" />
    <meta property="og:description" content="${e(descricao)}" />
    <meta property="og:image" content="/src/vitrine/fotos/compartilhar.jpg" />
    <meta property="og:locale" content="pt_BR" />
    <meta name="twitter:card" content="summary_large_image" />
    <link rel="icon" href="/gota.svg" type="image/svg+xml" />
    <link rel="preload" href="/src/fontes/newsreader.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="preload" href="/src/fontes/inter.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/src/vitrine/vitrine.css" />
    <script type="module" src="/src/vitrine/main.ts"></script>
    <script type="application/ld+json">${JSON.stringify({ '@context': 'https://schema.org', '@graph': dados }).replace(/</g, '\\u003c')}</script>
  </head>
  <body class="${classe}">${topo()}

    <main id="conteudo">
${corpo}
    </main>
${rodape()}
  </body>
</html>
`;

const inicio = () => {
  const p0 = PROFISSOES[0];
  const momentos = [
    ['07:40', 'medica', 'O dia já chega montado', 'Quem vem, o que ficou pendente e o horário que abriu. Antes do primeiro café.'],
    ['10:20', 'odonto', 'Quem atende, atende', 'A tela espera. A pessoa na sua frente, não.'],
    ['14:00', 'tarde', 'O balcão sem papel solto', 'Chegada, pagamento e retorno passam pelo mesmo lugar.'],
    ['18:30', 'noite', 'Fechou o dia', 'O que entrou e o que ficou para amanhã, sem conferir caderno.'],
  ];
  const corpo = `
      <section class="palco" aria-roledescription="carrossel" aria-label="Silvea em cada profissão">
        <div class="fotos" data-fotos>${foto(p0.area, '', 'ligada', { primeiro: true })}</div>
        <div class="fala">
          <p class="sobre">Sistema para clínicas e consultórios</p>
          <h1>O sistema da clínica que fala <em data-palavra>${p0.fala}.</em></h1>
          <p class="abre" data-abre>${p0.abre}</p>
          <p class="acoes">${abrir('Abrir minha clínica', 'bt', p0.area)}<a class="bt vidro" href="/vitrine/${p0.caminho}/" data-conhecer>Conhecer</a></p>
        </div>
        ${avisos(p0.avisos)}
        <div class="escolhe">
          <div class="trilho" role="group" aria-label="Escolha a profissão">
${PROFISSOES.map((p, i) => `            <button type="button" aria-pressed="${i === 0}" data-id="${p.id}" data-area="${p.area}" data-fala="${p.fala}" data-caminho="${p.caminho}" data-abre="${e(p.abre)}" data-avisos="${e(JSON.stringify(p.avisos))}">${p.nome}</button>`).join('\n')}
          </div>
          <button type="button" class="pausa" data-pausa aria-pressed="false">Pausar</button>
        </div>
      </section>

      <section class="manifesto">
        <p data-acende>Ninguém atende igual. Quem cuida de dente, de bicho, de fala ou de pele tem outro dia, outras palavras e outros papéis. Por isso a Silvea não é uma tela para todo mundo.</p>
      </section>

      <section class="jornada">
        <p class="sobre">Um dia na clínica</p>
        <h2>Do primeiro horário ao último.</h2>
        <div class="dia">
          <div class="janela" aria-hidden="true">
            ${momentos.map(([, f], i) => foto(f, '', i ? '' : 'ligada', { tamanhos: '55vw' })).join('\n            ')}
            <output data-relogio>${momentos[0][0]}</output>
          </div>
          <ol>
${momentos.map(([h, f, t, d]) => `            <li data-hora="${h}">${foto(f, '', 'no-celular', { tamanhos: '100vw' })}<time>${h}</time><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
          </ol>
        </div>
      </section>
${essencial()}

      <section id="profissoes" class="quem">
        <p class="sobre">Dez profissões</p>
        <h2>Cada uma com o seu sistema.</h2>
        ${galeria()}
      </section>

      <section class="comeco">
        <div class="texto">
          <p class="sobre">Começar</p>
          <h2>A clínica nasce enquanto você responde.</h2>
          <p>Sem instalar nada e sem esperar alguém digitar por você.</p>
          <p class="acoes">${abrir('Abrir minha clínica')}</p>
          <p class="nota">Em algumas fases a entrada é por pedido: você deixa o contato e recebe o link.</p>
        </div>
        <ol class="passos">
          <li data-revela><h3>A sua profissão</h3><p>O menu, a consulta e as palavras vêm dela.</p></li>
          <li data-revela><h3>O nome da clínica</h3><p>E o endereço por onde a equipe vai entrar.</p></li>
          <li data-revela><h3>Quem atende</h3><p>Nome e registro, que saem no papel que você assina.</p></li>
          <li data-revela><h3>O seu acesso</h3><p>Uma senha para entrar e um PIN para assinar.</p></li>
        </ol>
      </section>

      <section class="confianca">
        <p class="sobre">Segurança</p>
        <h2>Dado de saúde é coisa séria.</h2>
        <ul>
${GARANTIAS.slice(0, 3).map(([t, d]) => `          <li data-revela><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ul>
        <p><a class="mais" href="/vitrine/seguranca/">Ver como a Silvea protege os dados</a></p>
      </section>

      <section class="precos">
        <p class="sobre">Planos</p>
        <h2>Pelo tamanho da sua equipe.</h2>
        ${planos()}
        <p><a class="mais" href="/vitrine/planos/">O que vem em todos os planos</a></p>
      </section>
${perguntas(PERGUNTAS)}
${fim('Comece pela sua profissão.', 'A Silvea mostra o resto por dentro, já do seu jeito.')}`;
  return pagina({
    titulo: 'Silvea | Sistema para clínicas e consultórios, um para cada profissão',
    descricao: 'Sistema de gestão para clínica médica, odontologia, veterinária, nutrição, psicologia, fisioterapia, fonoaudiologia, terapia ocupacional, estética e podologia.',
    classe: 'inicio',
    corpo,
    dados: [ORGANIZACAO, app(PERGUNTAS[0][1], PROFISSOES.map((p) => p.nome).join(', ')), faqDados(PERGUNTAS)],
  });
};

const alto = ({ nome, classe = '', sobre, titulo, texto, acoes, extra = '' }) => `
      <section class="alto ${classe}">
        ${foto(nome, '', 'fundo', { primeiro: true })}
        <div class="fala">
          <p class="sobre">${sobre}</p>
          <h1>${titulo}</h1>
          <p class="abre">${texto}</p>
          <p class="acoes">${acoes}</p>
        </div>
        ${extra}
      </section>`;

const profissao = (p) => {
  const faq = [...p.perguntas, ...PERGUNTAS.filter(([q]) => /começar|dados que já|sair|Quanto custa/.test(q))];
  const corpo = `${alto({
    nome: p.area, classe: `vt-${p.id}`, sobre: `<a href="/vitrine/#profissoes">Profissões</a> / ${p.nome}`, titulo: p.titulo,
    texto: `<strong>${p.lema}</strong> ${p.abre}`,
    acoes: `${abrir('Abrir minha clínica', 'bt', p.area)}${conversar('Conversar antes', 'bt vidro', p.nome)}`,
    extra: avisos(p.avisos),
  })}

      <section class="roteiro">
        <p class="sobre">Um dia de ${p.fala}</p>
        <h2>Antes, durante e depois.</h2>
        <ol>
${p.dia.map(([q, t, d]) => `          <li data-revela><span>${q}</span><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ol>
      </section>
${essencial()}
${perguntas(faq, `Perguntas de quem trabalha com ${p.fala}`)}

      <section class="quem outras">
        <h2>Outras profissões</h2>
        ${galeria(p.id)}
      </section>
${fim(`A sua clínica de ${p.fala} começa aqui.`, 'Poucas perguntas, e o sistema já vem do seu jeito.', p.area, p.nome)}`;
  const descricao = `${p.titulo}: agenda, cadastro, documentos, dinheiro e segurança, com as palavras e o ritmo de ${p.fala}.`;
  return pagina({
    titulo: `${p.titulo} | Silvea`, descricao, classe: 'profissao', corpo,
    dados: [app(descricao, p.nome), faqDados(faq), { '@type': 'BreadcrumbList', itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Silvea', item: '/vitrine/' }, { '@type': 'ListItem', position: 2, name: p.nome, item: `/vitrine/${p.caminho}/` }] }],
  });
};

const seguranca = () => {
  const faq = PERGUNTAS.filter(([q]) => /LGPD|sair|dados que já/.test(q));
  const corpo = `${alto({ nome: 'tarde', sobre: 'Segurança', titulo: 'O que é da sua clínica fica com ela.', texto: 'Dado de saúde é dado pessoal sensível pela Lei Geral de Proteção de Dados. A Silvea foi desenhada a partir disso.', acoes: abrir('Abrir minha clínica') })}

      <section class="confianca cheia">
        <ul>
${GARANTIAS.map(([t, d]) => `          <li data-revela><h2>${t}</h2><p>${d}</p></li>`).join('\n')}
        </ul>
      </section>

      <section class="leis">
        <h2>Para saber</h2>
        <p>Pela <a href="https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13787.htm" rel="noreferrer" target="_blank">Lei 13.787/2018</a>, o prontuário só pode ser eliminado depois de no mínimo 20 anos do último registro.</p>
        <p>A <a href="https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm" rel="noreferrer" target="_blank">Lei 13.709/2018</a> trata o dado de saúde como sensível. A clínica continua responsável por ele, com a Silvea ou sem.</p>
      </section>
${perguntas(faq)}
${fim('Comece sabendo onde os dados ficam.', 'E como levá-los embora, se um dia quiser.')}`;
  return pagina({ titulo: 'Segurança e proteção de dados de clínica | Silvea', descricao: 'Como a Silvea separa as clínicas, controla o acesso por cargo, registra quem fez o quê e deixa os dados saírem com você.', classe: 'seguranca', corpo, dados: [ORGANIZACAO, faqDados(faq)] });
};

const paginaPlanos = () => {
  const faq = PERGUNTAS.filter(([q]) => /Quanto custa|sozinho|começar|sair/.test(q));
  const corpo = `${alto({ nome: 'odonto', sobre: 'Planos', titulo: 'Um plano para o tamanho da sua equipe.', texto: 'A profissão não muda o plano. O que muda é quantas pessoas trabalham com você.', acoes: abrir('Abrir minha clínica') })}

      <section class="precos">
        ${planos()}
      </section>

      <section class="todos">
        <h2>Em todos os planos</h2>
        <ul>
          <li data-revela>O sistema da sua profissão</li><li data-revela>Agenda</li><li data-revela>Cadastro e história</li><li data-revela>Documentos em PDF</li>
          <li data-revela>Dinheiro da clínica</li><li data-revela>Acesso por cargo</li><li data-revela>Histórico de quem fez o quê</li><li data-revela>Seus dados em arquivo aberto</li>
        </ul>
      </section>
${perguntas(faq)}
${fim('Escolha depois de ver.', 'O valor é combinado antes de qualquer compromisso.')}`;
  return pagina({ titulo: 'Planos para clínicas e consultórios | Silvea', descricao: 'Essencial, Clínica e Rede: os planos da Silvea pelo tamanho da equipe.', classe: 'planos-pag', corpo, dados: [ORGANIZACAO, faqDados(faq)] });
};

/** Escreve tudo e devolve as entradas do Vite. */
export function geraSite() {
  const paginas = [['', inicio()], ['seguranca', seguranca()], ['planos', paginaPlanos()], ...PROFISSOES.map((p) => [p.caminho, profissao(p)])];
  rmSync(RAIZ, { recursive: true, force: true });
  return Object.fromEntries(paginas.map(([caminho, html]) => {
    const pasta = `${RAIZ}${caminho}`;
    mkdirSync(pasta, { recursive: true });
    const arquivo = `${pasta}${caminho ? '/' : ''}index.html`;
    writeFileSync(arquivo, html);
    return [caminho ? `vitrine-${caminho}` : 'vitrine', arquivo];
  }));
}
