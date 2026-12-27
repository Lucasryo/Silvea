/**
 * As páginas do site, escritas a partir de `site-conteudo.mjs` antes de o Vite ler as entradas. O texto sai pronto
 * no HTML, para a busca e para quem responde com IA. O que é gerado não vai para o repositório.
 */
import { mkdirSync, rmSync, writeFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { CENAS, COMPARA, CONTROLE, GARANTIAS, PEDIDOS, PERGUNTAS, PERGUNTAS_IA, PLANOS, PROFISSOES, TESTE } from './site-conteudo.mjs';

const RAIZ = fileURLToPath(new URL('../vitrine/', import.meta.url));
const e = (t) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const foto = (nome, alt, classe, { primeiro = false, tamanhos = '(max-width: 620px) 220vw, 100vw' } = {}) =>
  `<img class="${classe}" src="/src/vitrine/fotos/${nome}-1000.avif" srcset="/src/vitrine/fotos/${nome}-1000.avif 1000w, /src/vitrine/fotos/${nome}-2000.avif 2000w" sizes="${tamanhos}" width="2000" height="1200" alt="${alt}" ${primeiro ? 'fetchpriority="high"' : 'loading="lazy"'} decoding="async" />`;
/** Uma peça do sistema, fotografada sem fundo por `ferramentas/vitrine_pecas.js`. O tamanho vem do próprio arquivo, para a página não pular. */
const peca = (area, alt) => {
  const b = readFileSync(new URL(`../src/vitrine/pecas/${area}.webp`, import.meta.url));
  return `<img src="/src/vitrine/pecas/${area}.webp" width="${b.readUIntLE(24, 3) + 1}" height="${b.readUIntLE(27, 3) + 1}" alt="${alt}" loading="lazy" decoding="async" />`;
};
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
        <a href="/vitrine/assistente/">Assistente</a>
        <button type="button" popovertarget="menu-profissoes">Profissões</button>
        <a href="/vitrine/planos/">Planos</a>
        <a href="/vitrine/seguranca/">Segurança</a>
        <a href="/vitrine/#perguntas">Perguntas</a>
      </nav>
      <button type="button" class="entrar" popovertarget="pop-entrar">Entrar</button>
      ${abrir(`Testar ${TESTE} dias`, 'bt so-largo')}
      <button type="button" class="abre-menu" popovertarget="menu-celular">Menu</button>
    </header>

    <div id="menu-profissoes" class="pop menu-profissoes" popover>
      <ul>
${PROFISSOES.map((p) => `        <li><a href="/vitrine/${p.caminho}/">${quadro(p.area, '')}<span>${p.nome}</span></a></li>`).join('\n')}
      </ul>
    </div>

    <div id="menu-celular" class="pop menu-celular" popover>
      <ul>
        <li><a href="/vitrine/assistente/">Assistente</a></li>
        <li><a href="/vitrine/#profissoes">Profissões</a></li>
        <li><a href="/vitrine/planos/">Planos</a></li>
        <li><a href="/vitrine/seguranca/">Segurança</a></li>
        <li><a href="/vitrine/#perguntas">Perguntas</a></li>
      </ul>
      ${abrir(`Testar ${TESTE} dias`)}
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
          <p>Você pede. A Silvea faz.</p>
        </div>
        <nav aria-label="Profissões">
          <h2>Profissões</h2>
          <ul class="duas">${PROFISSOES.map((p) => `<li><a href="/vitrine/${p.caminho}/">${p.nome}</a></li>`).join('')}</ul>
        </nav>
        <nav aria-label="Silvea">
          <h2>Silvea</h2>
          <ul>
            <li><a href="/vitrine/assistente/">Assistente com IA</a></li>
            <li><a href="/vitrine/planos/">Planos</a></li>
            <li><a href="/vitrine/seguranca/">Segurança</a></li>
            <li><a href="/vitrine/#perguntas">Perguntas</a></li>
            <li>${abrir('Abrir minha clínica', '')}</li>
            <li>${conversar('Conversar no WhatsApp', '')}</li>
          </ul>
        </nav>
      </div>
      <p class="letras">Silvea, sistemas para clínicas e consultórios. Imagens ilustrativas. Corpo e dentes em 3D: <a href="https://lifesciencedb.jp/bp3d/" rel="noreferrer" target="_blank">BodyParts3D</a>, © DBCLS, <a href="https://creativecommons.org/licenses/by-sa/2.1/jp/" rel="license noreferrer" target="_blank">CC BY-SA 2.1 JP</a>.</p>
    </footer>`;

const fim = (titulo, texto, area = '', clinica = '') => `
      <section class="fim">
        ${foto('noite', '', 'fundo')}
        <div>
          <h2>${titulo}</h2>
          <p>${texto}</p>
          <p class="acoes">${abrir(`Testar ${TESTE} dias`, 'bt', area)}${conversar('Conversar antes', 'bt claro', clinica)}</p>
        </div>
      </section>`;

const perguntas = (lista, titulo = 'Antes de decidir') => `
      <section id="perguntas" class="perguntas">
        <h2>${titulo}</h2>
        <div>
${lista.map(([q, r]) => `          <details name="faq"><summary>${e(q)}</summary><p>${e(r)}</p></details>`).join('\n')}
        </div>
      </section>`;

/* ---------- o Assistente, funcionando ---------- */
const marcas = (t, tag) => e(t).replace(/\[([^\]]+)\]/g, `<${tag}>$1</${tag}>`);
const falso = (t, classe = '') => `<span class="faz ${classe}">${t}</span>`;
/** Um QR de enfeite: tem a cara de um, e nenhum leitor lê. */
const qr = (() => {
  const n = 25;
  const canto = (x, y) => [[0, 0], [n - 7, 0], [0, n - 7]].find(([a, b]) => x >= a - 1 && x <= a + 7 && y >= b - 1 && y <= b + 7);
  let d = '';
  for (let y = 0; y < n; y += 1) for (let x = 0; x < n; x += 1) if (!canto(x, y) && (x * 7 + y * 13 + ((x * y) % 5) * 3) % 11 < 5) d += `M${x} ${y}h1v1h-1z`;
  for (const [a, b] of [[0, 0], [n - 7, 0], [0, n - 7]]) d += `M${a} ${b}h7v7h-7zM${a + 1} ${b + 1}v5h5v-5zM${a + 2} ${b + 2}h3v3h-3z`;
  return `<svg class="qr" viewBox="-1 -1 ${n + 2} ${n + 2}" aria-hidden="true"><path fill-rule="evenodd" d="${d}"/></svg>`;
})();

const RESPOSTA = {
  feito: (r) => `<p class="diz">${r.diz}</p>
              <div class="canhoto"><span class="data" data-dia="${r.dia}"><small>${['domingo', 'segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado'][r.dia]}</small><b>${20 + r.dia}</b><small>dezembro</small></span>
                <span class="oque"><b>${r.hora}</b><strong>${r.quem}</strong><small>${r.linha}</small></span></div>
              <p class="fazeres">${r.botoes.map((b, i) => falso(b, i === r.botoes.length - 1 ? 'liso' : 'claro')).join('')}</p>`,
  cartao: (r) => `<div class="papelzinho"><p class="lida">${marcas(r.frase, 'b')}</p>${r.texto ? `<p class="recado">${r.texto}</p>` : ''}
                <p class="fazeres">${falso(r.botao)}${falso('Agora não', 'liso')}</p><small>${r.nota}</small></div>`,
  lista: (r) => `<p class="diz${r.alerta ? ' alerta' : ''}">${r.titulo}</p>${r.sub ? `<p class="sub">${r.sub}</p>` : ''}
              <dl>${r.linhas.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join('')}</dl>
              <p class="fazeres">${falso(r.botao, 'claro')}</p>`,
  pix: (r) => `<div class="papelzinho cobra">${qr}<div><p class="diz">${r.valor}</p><strong>${r.quem}</strong><small>${r.linha}</small>
                <p class="fazeres">${falso('Copiar')}${falso('Mandar', 'claro')}</p></div></div>
              <p class="sub">Quando o Pix cai, a conta fecha sozinha.</p>`,
};
const demo = (cenas) => `
        <div class="demo" data-demo>
          <p class="cabo"><span class="gotinha">${gota()}</span><b>Assistente</b><small>Demonstração, nomes inventados</small></p>
          <div class="cenas">
${cenas.map((c, i) => `            <article class="cena" data-cena${i ? '' : ' data-ligada'} aria-label="${e(c.rotulo)}">
              <p class="fala-dela">${marcas(c.frase, 'u')}</p>
              <p class="pensa">${c.pensa}</p>
              <div class="resp">${c.resp.map((r) => RESPOSTA[r.tipo](r)).join('\n              ')}</div>
            </article>`).join('\n')}
          </div>
          <p class="caixa" aria-hidden="true"><span data-digita></span><i>Falar</i></p>
        </div>`;
const trilho = (cenas) => `
        <div class="escolhe">
          <div class="trilho" role="group" aria-label="Veja o Assistente">
${cenas.map((c, i) => `            <button type="button" aria-pressed="${i === 0}">${c.rotulo}</button>`).join('\n')}
          </div>
          <button type="button" class="pausa" data-pausa aria-pressed="false">Pausar</button>
        </div>`;

const pedidos = () => `
        <div class="pedidos" data-abas>
          <div class="abas" role="group" aria-label="Quem pede">${PEDIDOS.map((g, i) => `<button type="button" aria-pressed="${i === 0}">${g.quem}</button>`).join('')}</div>
${PEDIDOS.map((g, i) => `          <dl${i ? '' : ' data-ligada'} aria-label="${g.quem}">${g.frases.map(([f, r]) => `<div><dt>${f}</dt><dd>${r}</dd></div>`).join('')}</dl>`).join('\n')}
        </div>`;
const controle = () => `<div class="na-paisagem">${foto('fisioterapia', '', 'fundo')}<ul class="controle">${CONTROLE.map(([t, d, l]) => `
          <li data-revela><h3>${t}</h3><p>${d}</p><ul>${l.map((x) => `<li>${x}</li>`).join('')}</ul></li>`).join('')}
        </ul></div>`;

/* ---------- planos ---------- */
const planos = (nivel = 'h3') => `<ul class="planos">${PLANOS.map((p, i) => `
          <li data-revela${i === 1 ? ' class="meio"' : ''}><${nivel}>${p.nome}</${nivel}><p class="tamanho">${p.tamanho}</p><p>${p.para}</p>
            ${abrir(`Testar ${TESTE} dias`, i === 1 ? 'bt' : 'bt claro')}
            <p class="antes">${p.antes}</p><ul>${p.mais.map((m) => `<li>${m}</li>`).join('')}</ul></li>`).join('')}
        </ul>`;
const celula = (v) => (typeof v === 'string' ? `<td>${v}</td>` : v ? '<td><i class="tem"></i><span class="so-leitor">Incluído</span></td>' : '<td><i class="nao"></i><span class="so-leitor">Não incluído</span></td>');
const tabela = () => `<div class="rola"><table>
          <caption class="so-leitor">O que vem em cada plano da Silvea</caption>
          <thead><tr><th scope="col"><span class="so-leitor">Recurso</span></th>${PLANOS.map((p) => `<th scope="col">${p.nome}</th>`).join('')}</tr></thead>
${COMPARA.map(([grupo, linhas]) => `          <tbody><tr><th scope="rowgroup" colspan="4">${grupo}</th></tr>${linhas.map(([n, , em]) => `<tr><th scope="row">${n}</th>${em.map(celula).join('')}</tr>`).join('')}</tbody>`).join('\n')}
        </table></div>`;

const galeria = () => `<ul class="galeria">${PROFISSOES.map((p) => `
          <li data-revela><a href="/vitrine/${p.caminho}/" class="a-${p.id}">
            <b>${p.nome}</b><small>${p.tem[0][0]}</small>
            ${peca(p.area, `${p.tem[0][0]}, no sistema para ${p.fala}`)}
          </a></li>`).join('')}
        </ul>`;
const outras = (menos) => `<ul class="outras-lista">${PROFISSOES.filter((p) => p.id !== menos).map((p) => `
          <li><a href="/vitrine/${p.caminho}/"><span class="vt-${p.id}">${quadro(p.area, '')}</span><b>${p.nome}</b></a></li>`).join('')}
        </ul>`;

/* ---------- o que a casa inteira ganha: cada desenho diz o que o recurso faz, com nomes inventados ---------- */
const PAGAM = 54;
const PECAS = {
  vaga: `<div class="peca vaga"><p class="abriu"><b>14:00</b><span>abriu agora<small>quarta, Dra. Marina</small></span></p>
              <ol><li><b>Selma Duarte</b><small>pode à tarde, vem com 1 hora de aviso</small>${falso('Oferecer')}</li><li><b>Artur Lins</b><small>espera desde segunda</small></li><li><b>Joana Tavares</b><small>prefere de manhã</small></li></ol></div>`,
  pix: `<div class="peca recebe"><div>${qr}</div><p><b>Recebido</b><small>R$ 280,00, Bruno Lacerda</small></p></div>`,
  escreve: `<div class="peca folha"><p>Dor de cabeça há três dias, melhora com repouso. Pressão 130 por 80. Pedi <u>hemograma</u>. <u>Volta em 30 dias</u><i></i></p><ul><li>Pedir hemograma</li><li>Marcar o retorno</li></ul></div>`,
  celular: `<div class="peca celulares"><div class="tel"><b>Oi, Nair.</b><p>Sua consulta é amanhã, às 10:00, com a Dra. Marina.</p>${falso('Confirmar')}${falso('Preciso mudar', 'claro')}</div>
              <div class="tel"><b>Seus documentos</b><p class="linha">Receita<small>segunda</small></p><p class="linha">Pedido de exame<small>segunda</small></p><p class="linha">Recibo<small>segunda</small></p></div>
              <div class="tel"><b>Já chegou?</b><p>Avise daqui. A recepção vê na hora.</p>${falso('Cheguei')}</div></div>`,
  gotas: `<div class="peca gotas">${Array.from({ length: 96 }, (_, i) => `<i${i >= PAGAM ? ' class="fica"' : ''} style="--n:${i}"></i>`).join('')}</div>`,
  assina: `<div class="peca assina"><p><b>Receita</b><small>Losartana 50 mg, 1 comprimido por dia</small></p><svg viewBox="0 0 120 34"><path pathLength="1" d="M4 26C16 4 24 4 22 18s8 14 16 0 10-8 9 2 12 8 20-4 10-4 12 3 16 5 37-6"/></svg><small>Dra. Marina Falcão, certificado digital</small></div>`,
  convenio: `<div class="peca trilha"><p><b>31</b>feitos</p><p><b>24</b>enviados</p><p><b>19</b>pagos</p><p class="fora"><b>2</b>negados, 6 dias para responder</p></div>`,
  volta: `<div class="peca volta"><p>Consulta desmarcada${falso('Desfazer', 'claro')}</p><p>Horário trocado${falso('Desfazer', 'claro')}</p><p>Lembrete criado${falso('Desfazer', 'claro')}</p></div>`,
};
const bloco = (classe, peca, titulo, texto) => `<li class="${classe}" data-revela>${PECAS[peca].replace('<div class="peca', '<div aria-hidden="true" class="peca')}<div><h3>${titulo}</h3><p>${texto}</p></div></li>`;
const casa = () => `<ul class="mosaico">
          ${bloco('g7', 'vaga', 'A vaga que abriu não se perde', 'Quem desmarca deixa a vaga à vista, com quem está esperando e pode vir.')}
          ${bloco('g5', 'pix', 'O Pix cai e a conta fecha', 'O código sai com o valor certo e se confirma pelo banco da própria clínica.')}
          ${bloco('g5', 'escreve', 'Escreva ou dite, sem formulário', 'O texto é livre. O que virou pedido aparece ao lado, para um toque.')}
          ${bloco('g7', 'celular', 'O paciente resolve pelo celular', 'Confirma, avisa que chegou, assina, paga e guarda os papéis. É um link: ninguém baixa nada.')}
          ${bloco('g12', 'gotas', 'Em que dia do mês a clínica se paga', 'Cada gota é um atendimento. As cinzas pagam a casa. As de cor são o que fica. Mude um preço e veja na hora.')}
          ${bloco('g4', 'assina', 'Assinatura com certificado', 'Receita, atestado e exame saem em PDF, assinados com o seu PIN.')}
          ${bloco('g4', 'convenio', 'Convênio sem dinheiro parado', 'Do feito ao pago, com o prazo de cada um e a carta para o que foi negado.')}
          ${bloco('g4', 'volta', 'Errou? Volta', 'Toda ação se desfaz, ou avisa antes que não tem volta.')}
        </ul>`;

const NUMEROS = [
  ['10', 'profissões, cada uma com o próprio sistema'],
  [String(TESTE), 'dias para testar com a sua clínica de verdade'],
  ['1', 'frase basta para pedir, escrita ou falada'],
  ['0', 'para instalar: abre no celular e no computador'],
];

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
    <link rel="preload" href="/src/fontes/funnel.woff2" as="font" type="font/woff2" crossorigin />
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
  const corpo = `
      <section class="palco" data-palco>
        ${foto('inicio', '', 'fundo', { primeiro: true })}
        <div class="fala">
          <h1>Você pede.<br />A Silvea faz.</h1>
          <p class="abre">O sistema com inteligência artificial para clínicas e consultórios. Marca, responde, cobra e prepara os papéis. Você confere e volta para quem está na sua frente.</p>
          <p class="acoes">${abrir(`Testar ${TESTE} dias`)}<a class="bt claro" href="/vitrine/assistente/">Ver o que ela faz</a></p>
        </div>
        ${demo(CENAS)}
        ${trilho(CENAS)}
      </section>

      <section class="numeros">
        <ul>${NUMEROS.map(([n, t]) => `<li data-revela><b>${n}</b><span>${t}</span></li>`).join('')}</ul>
      </section>

      <section class="pede">
        <div class="cabeca"><h2>Fale como falaria com alguém da equipe.</h2><p>Sem comando para decorar. Se faltar o dia, ou houver duas Marias, ela pergunta.</p></div>
        ${pedidos()}
      </section>

      <section class="manda">
        <div class="cabeca"><h2>Quem manda é você.</h2><p>Nada assinado, cobrado ou enviado sem o seu toque.</p></div>
        ${controle()}
      </section>

      <section class="essencial">
        <div class="cabeca"><h2>E o resto da clínica anda junto.</h2><p>Agenda, consulta, papéis e dinheiro no mesmo lugar, sem copiar de um para o outro.</p></div>
        ${casa()}
      </section>

      <section id="profissoes" class="quem">
        <div class="cabeca"><h2>Dentista não usa sistema de médico.</h2><p>São dez profissões, e cada uma abre no próprio menu, com as próprias ferramentas e palavras.</p></div>
        ${galeria()}
      </section>

      <section class="confianca">
        <div class="cabeca"><h2>Dado de saúde é coisa séria.</h2><p><a class="mais" href="/vitrine/seguranca/">Ver como a Silvea protege</a></p></div>
        <ul>
${[0, 4, 5].map((i) => GARANTIAS[i]).map(([t, d]) => `          <li data-revela><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ul>
      </section>

      <section id="planos" class="precos">
        <div class="cabeca"><h2>Três planos. O Assistente vem em todos.</h2><p><a class="mais" href="/vitrine/planos/">Comparar linha por linha</a></p></div>
        ${planos()}
        <p class="nota">O valor é combinado com você antes de qualquer compromisso.</p>
      </section>
${comeco()}
${perguntas(PERGUNTAS)}
${fim('Comece pela agenda de amanhã.', 'Quatro passos, e a sua clínica está no ar.')}`;
  return pagina({
    titulo: 'Silvea | Sistema com IA para clínicas e consultórios',
    descricao: 'Você pede, a Silvea faz: marca, responde, cobra no Pix e prepara receita e atestado. Sistema com inteligência artificial para dez profissões da saúde.',
    classe: 'inicio',
    corpo,
    dados: [ORGANIZACAO, app(PERGUNTAS[0][1], PROFISSOES.map((p) => p.nome).join(', ')), faqDados(PERGUNTAS)],
  });
};

const comeco = () => `
      <section class="comeco">
        <div class="cabeca"><h2>Aberta em minutos, na sua profissão.</h2><p>${abrir('Abrir minha clínica')}</p></div>
        <ol class="passos">
          <li data-revela><h3>A sua profissão</h3><p>O menu, a consulta e as palavras vêm dela.</p></li>
          <li data-revela><h3>O nome da clínica</h3><p>E o endereço por onde a equipe vai entrar.</p></li>
          <li data-revela><h3>Quem atende</h3><p>Nome e registro, que saem no papel que você assina.</p></li>
          <li data-revela><h3>O que você já tem</h3><p>Solte a planilha ou o arquivo do sistema antigo. A Silvea lê, confere e mostra o que ficou de fora.</p></li>
        </ol>
      </section>`;

/** O topo das outras páginas: o texto no branco, e a paisagem ao lado com o que a página mostra. */
const alto = ({ nome, classe = '', caminho = '', titulo, texto, acoes, cenas = null }) => `
      <section class="alto" data-palco>
        <div class="fala">
          ${caminho ? `<p class="caminho">${caminho}</p>` : ''}
          <h1>${titulo}</h1>
          <p class="abre">${texto}</p>
          <p class="acoes">${acoes}</p>
        </div>
        <div class="vista ${classe}">
          ${foto(nome, '', 'fundo', { primeiro: true, tamanhos: '(max-width: 900px) 160vw, 90vw' })}
          ${cenas ? demo(cenas) + trilho(cenas) : ''}
        </div>
      </section>`;

const profissao = (p) => {
  const faq = [...p.perguntas, PERGUNTAS[1], ...PERGUNTAS.filter(([q]) => /dados que já|teste|Quanto custa/.test(q))];
  const corpo = `${alto({
    nome: p.area, classe: `vt-${p.id}`, caminho: `<a href="/vitrine/#profissoes">Profissões</a> / ${p.nome}`, titulo: p.titulo, texto: p.abre,
    acoes: `${abrir(`Testar ${TESTE} dias`, 'bt', p.area)}${conversar('Conversar antes', 'bt claro', p.nome)}`,
    cenas: p.cenas,
  })}

      <section class="proprio">
        <div class="cabeca"><h2>Feito para ${p.fala}.</h2><p>O que só faz sentido na sua profissão, já dentro da consulta.</p></div>
        <ul>
${p.tem.map(([t, d], i) => `          <li data-revela><h3>${t}</h3><p>${d}</p>${i ? '' : peca(p.area, `${t}, no sistema para ${p.fala}`)}</li>`).join('\n')}
        </ul>
      </section>

      <section class="roteiro">
        <h2>${p.lema}</h2>
        <ol>
${p.dia.map(([q, t, d]) => `          <li data-revela><span>${q}</span><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ol>
      </section>

      <section class="essencial">
        <div class="cabeca"><h2>E o resto da clínica anda junto.</h2><p>Agenda, papéis e dinheiro no mesmo lugar, sem copiar de um para o outro.</p></div>
        ${casa()}
      </section>
${perguntas(faq, `Perguntas de quem trabalha com ${p.fala}`)}

      <section class="quem outras">
        <h2>Outras profissões</h2>
        ${outras(p.id)}
      </section>
${fim('Comece pela agenda de amanhã.', 'Quatro passos, e o sistema já abre na sua profissão.', p.area, p.nome)}`;
  const descricao = `${p.titulo}, com assistente de IA: ${p.tem.slice(0, 3).map(([t]) => t.toLowerCase()).join(', ')}, agenda, documentos e Pix.`;
  return pagina({
    titulo: `${p.titulo} | Silvea`, descricao, classe: `profissao p-${p.id}`, corpo,
    dados: [app(descricao, p.nome), faqDados(faq), { '@type': 'BreadcrumbList', itemListElement: [
      { '@type': 'ListItem', position: 1, name: 'Silvea', item: '/vitrine/' }, { '@type': 'ListItem', position: 2, name: p.nome, item: `/vitrine/${p.caminho}/` }] }],
  });
};

const assistente = () => {
  const corpo = `${alto({
    nome: 'fono', titulo: 'A inteligência artificial que trabalha na sua clínica', texto: 'Ela não fica só conversando. Marca, muda, responde, cobra e prepara os papéis, dentro do sistema e com a permissão de quem pediu.',
    acoes: abrir(`Testar ${TESTE} dias`), cenas: CENAS,
  })}

      <section class="pede">
        <div class="cabeca"><h2>O que dá para pedir.</h2><p>Escreva ou fale. Cada pessoa só alcança o que o cargo dela já podia fazer.</p></div>
        ${pedidos()}
      </section>

      <section class="manda">
        <div class="cabeca"><h2>Quem manda é você.</h2><p>O pedido volta escrito como frase. Cada parte se troca com um toque, antes de valer.</p></div>
        ${controle()}
      </section>

      <section class="proprio">
        <div class="cabeca"><h2>E na consulta, ela ajuda a escrever.</h2><p>Você escolhe o que liga. Nada entra no prontuário sem o seu aceite.</p></div>
        <ul>
          <li data-revela><h3>Ouve a consulta</h3><p>Com o sim do paciente, a conversa vira rascunho, separado por quem falou. O som não é guardado.</p><span class="onda" aria-hidden="true">${Array.from({ length: 34 }, (_, i) => `<i style="--a:${Math.round(18 + 82 * Math.abs(Math.sin(i * 1.7) * Math.sin(i * 0.31 + 0.6)))}%;--n:${i}"></i>`).join('')}</span></li>
          <li data-revela><h3>Organiza as anotações</h3><p>Suas notas soltas viram a evolução. Cada linha mostra de onde veio.</p></li>
          <li data-revela><h3>Confere o que escreveu</h3><p>Número que ninguém disse ou um não que sumiu aparecem marcados, antes de você ler.</p></li>
          <li data-revela><h3>Lê os números com você</h3><p>Pergunte pelo mês e o relatório certo se abre. Nenhum número sai da clínica.</p></li>
          <li data-revela><h3>Trabalha com a IA que você já usa</h3><p>Ligue Claude ou ChatGPT à agenda. O que eles querem mudar espera uma pessoa, e o prontuário não sai.</p></li>
        </ul>
      </section>
${perguntas(PERGUNTAS_IA, 'Perguntas sobre a IA')}
${fim('Peça a primeira coisa hoje.', `São ${TESTE} dias para ver se ela entende a sua clínica.`)}`;
  return pagina({
    titulo: 'IA para clínica: o assistente que marca, cobra e prepara os papéis | Silvea',
    descricao: 'O Assistente da Silvea entende o pedido escrito ou falado e faz: agenda, confirmação, Pix, receita, atestado e exame. O que se assina ou se paga espera você.',
    classe: 'assistente', corpo, dados: [app(PERGUNTAS[1][1], 'Clínicas e consultórios'), faqDados(PERGUNTAS_IA)],
  });
};

const seguranca = () => {
  const faq = PERGUNTAS.filter(([q]) => /LGPD|sair|dados que já/.test(q));
  const corpo = `${alto({ nome: 'tarde', titulo: 'O que é da sua clínica fica com ela.', texto: 'Dado de saúde é dado pessoal sensível pela Lei Geral de Proteção de Dados. A Silvea foi desenhada a partir disso.', acoes: abrir(`Testar ${TESTE} dias`) })}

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
  const faq = PERGUNTAS.filter(([q]) => /Quanto custa|sozinho|teste|sair/.test(q));
  const corpo = `
      <section class="precos topo-planos">
        <div class="cabeca"><h1>Três planos. O Assistente vem em todos.</h1><p>A profissão não muda o plano. O que muda é o tamanho da equipe e até onde o sistema trabalha sozinho.</p></div>
        ${planos('h2')}
        <p class="nota">O valor é combinado com você antes de qualquer compromisso.</p>
      </section>

      <section class="compara">
        <h2>Linha por linha.</h2>
        ${tabela()}
        <p class="nota">Cada clínica liga só o que usa. Alguns recursos valem para as profissões em que fazem sentido.</p>
      </section>
${perguntas(faq, 'Sobre os planos')}
${fim('Escolha depois de testar.', `São ${TESTE} dias com a sua clínica de verdade.`)}`;
  return pagina({ titulo: 'Planos para clínicas e consultórios | Silvea', descricao: 'Compare Essencial, Clínica e Rede: pessoas, inteligência artificial, agenda, dinheiro e segurança, linha por linha. Teste por 14 dias.', classe: 'planos-pag', corpo, dados: [ORGANIZACAO, faqDados(faq)] });
};

/** Escreve tudo e devolve as entradas do Vite. */
export function geraSite() {
  const paginas = [['', inicio()], ['assistente', assistente()], ['seguranca', seguranca()], ['planos', paginaPlanos()], ...PROFISSOES.map((p) => [p.caminho, profissao(p)])];
  rmSync(RAIZ, { recursive: true, force: true });
  return Object.fromEntries(paginas.map(([caminho, html]) => {
    const pasta = `${RAIZ}${caminho}`;
    mkdirSync(pasta, { recursive: true });
    const arquivo = `${pasta}${caminho ? '/' : ''}index.html`;
    writeFileSync(arquivo, html);
    return [caminho ? `vitrine-${caminho}` : 'vitrine', arquivo];
  }));
}
