/**
 * As páginas do site, escritas a partir de `site-conteudo.mjs`, `site-sistemas.mjs` e `site-guias.mjs` antes de o Vite ler as entradas. O
 * texto sai pronto no HTML, para a busca e para quem responde com IA. O que é gerado não vai para o repositório.
 *
 * O endereço de cada página é limpo, `/sistema-para-clinica-odontologica/`, e quem serve assim é `servidor/silvea/src/site.rs`, que também
 * troca `https://silvea.invalid` pelo domínio de verdade. No Vite de desenvolvimento, as páginas ficam em `/vitrine/`.
 */
import { existsSync, mkdirSync, rmSync, writeFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { ATUALIZADO, CENAS, CONTROLE, GANHA, GARANTIA, GARANTIAS, MUDA, MUDANCA, PEDIDOS, PERGUNTAS, PERGUNTAS_IA, PROFISSOES, PROVA } from './site-conteudo.mjs';
import { CONFERIDO, GUIAS } from './site-guias.mjs';
import { ARTIGOS, ESCRITO } from './site-artigos.mjs';
import { DESVIOS } from './site-desvios.mjs';
import { SISTEMAS } from './site-sistemas.mjs';
import { agora } from './site-agora.mjs';
import { e, fecha, MOLDES, semMarca } from './site-planos.mjs';
import { conversa } from '../src/vitrine/contato.ts';

const le = (nome) => JSON.parse(readFileSync(new URL(`../src/vitrine/${nome}.json`, import.meta.url), 'utf8'));
/** Os termos são os mesmos que o servidor mostra no aceite: este arquivo entra na compilação dele. Mudou uma palavra, mude a versão. */
const TERMOS = le('termos');
const PRIVACIDADE = le('privacidade');

const RAIZ = fileURLToPath(new URL('../vitrine/', import.meta.url));
const DOMINIO = 'https://silvea.invalid';
/** Onde as páginas moram enquanto se escreve: `/` no site de verdade, `/vitrine/` no Vite. */
let BASE = '/vitrine/';
const casaDe = (caminho = '') => `${BASE}${caminho && `${caminho}/`}`;
const inteiro = (caminho = '') => `${DOMINIO}/${caminho && `${caminho}/`}`;
const porExtenso = (dia) => new Intl.DateTimeFormat('pt-BR', { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(`${dia}T00:00:00Z`));

/** A foto de mata pesa: para o celular ela tem um tamanho do meio, com metade do peso da grande. */
const LARGURAS = [1000, 1600, 2000];
const foto = (nome, alt, classe, { primeiro = false, tamanhos = '(max-width: 620px) 220vw, 100vw' } = {}) => {
  const de = (w) => `/src/vitrine/fotos/${nome}-${w}.avif`;
  const tem = LARGURAS.filter((w) => existsSync(new URL(`..${de(w)}`, import.meta.url)));
  return `<img class="${classe}" src="${de(1000)}" srcset="${tem.map((w) => `${de(w)} ${w}w`).join(', ')}" sizes="${tamanhos}" width="2000" height="1200" alt="${alt}" ${primeiro ? 'fetchpriority="high"' : 'loading="lazy"'} decoding="async" />`;
};
/** Uma peça do sistema, fotografada sem fundo por `ferramentas/vitrine_pecas.js`. O tamanho vem do próprio arquivo, para a página não pular. */
const peca = (area, alt, cartao = false) => {
  const b = readFileSync(new URL(`../src/vitrine/pecas/${area}.webp`, import.meta.url));
  // O cartão da inicial usa a cópia pequena, e a grande só na tela larga de muita nitidez. As larguras são arredondadas, iguais para todas: quem dá o tamanho é o estilo.
  const menor = cartao ? ` srcset="/src/vitrine/pecas/menores/${area}.webp 400w, /src/vitrine/pecas/${area}.webp 900w" sizes="(max-width: 620px) 130px, 340px"` : '';
  return `<img src="/src/vitrine/pecas/${area}.webp"${menor} width="${b.readUIntLE(24, 3) + 1}" height="${b.readUIntLE(27, 3) + 1}" alt="${alt}" loading="lazy" decoding="async" />`;
};
/** A foto da profissão, em pé. O foco diz onde está o assunto, para o corte deitado não perder o rosto. */
const FOCO = JSON.parse(readFileSync(new URL('../src/vitrine/oficios/foco.json', import.meta.url), 'utf8'));
const RETRATO = {
  medica: 'Médica ausculta um paciente que sorri', odonto: 'Sorriso de perto', veterinaria: 'Cachorro caramelo sentado no campo', nutricao: 'Cesta com legumes e frutas colhidos', psicologia: 'Poltrona vazia ao lado da janela, com sol da tarde', fisioterapia: 'Fisioterapeuta avalia as costas de uma paciente sentada', fono: 'Mulher sopra bolhas de sabão ao ar livre', terapia_ocupacional: 'Mãos de criança encaixam blocos de madeira', estetica: 'Massagem no rosto com pedra de quartzo rosa', podologia: 'Pés descalços na grama',
};
const oficio = (area, tamanhos, alt = '') =>
  `<img src="/src/vitrine/oficios/${area}-640.avif"${tamanhos ? ` srcset="/src/vitrine/oficios/${area}-640.avif 640w, /src/vitrine/oficios/${area}-1280.avif 1280w" sizes="${tamanhos}"` : ''} width="640" height="800" style="object-position:50% ${FOCO[area]}%" alt="${alt}" loading="lazy" decoding="async" />`;
/** A mesma foto, quadrada e pequena, no menu. Um tamanho só: o menu vai em toda página, e cada endereço a mais pesa em todas. */
const oficioNoMenu = (area) => `<img src="/src/vitrine/oficios/${area}-cartao-480.avif" width="480" height="480" style="object-position:50% ${FOCO[area]}%" alt="" loading="lazy" decoding="async" />`;

/** A foto do assunto de cada guia, em dois cortes: o do cartão da lista e o da capa, no alto da página. Nasce em `ferramentas/vitrine_guias.py`. */
const cartaoGuia = (g) => `<img src="/src/vitrine/guias/${g.caminho}-cartao-900.avif" width="900" height="563" alt="" loading="lazy" decoding="async" />`;
const capaGuia = (g) =>
  `<img src="/src/vitrine/guias/${g.caminho}-capa-900.avif" srcset="/src/vitrine/guias/${g.caminho}-capa-900.avif 900w, /src/vitrine/guias/${g.caminho}-capa-1600.avif 1600w" sizes="(max-width: 900px) 96vw, 48vw" width="1600" height="1200" alt="${g.retrato}" fetchpriority="high" decoding="async" />`;

/** A paisagem do artigo, uma por página. Nasce em `ferramentas/vitrine_artigos.py`. */
const capaArtigo = (g) => `<img src="/src/vitrine/artigos/${g.caminho}.avif" width="1000" height="750" alt="" fetchpriority="high" decoding="async" />`;

const gota = (veio = '#fff') =>
  `<svg width="26" height="26" viewBox="3 6.4 40 40" aria-hidden="true"><g transform="rotate(42 24 26)"><path d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z" fill="#F9B52B"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="${veio}" stroke-width="4.4"/></g></svg>`;

const abrir = (texto, classe = 'bt', area = '', plano = '') => `<a class="${classe}" href="/abrir/" data-abrir${area ? ` data-area="${area}"` : ''}${plano ? ` data-plano="${plano}"` : ''}>${texto}</a>`;
const ASSINAR = agora('assinar');
/** Diz se a profissão ainda não se assina. Vai na classe da página ou do cartão, e o estilo troca `so-aberta` por `so-fechada`. */
const fechada = (area) => (area ? agora(fecha(area), 'html') : '');
const AVISE = 'Avise quando abrir';
/** O botão de uma página de profissão: assina, ou deixa o e-mail enquanto ela não está à venda. */
const assinar = (area) => (area ? `${abrir(ASSINAR, 'bt so-aberta', area)}<button type="button" class="bt so-fechada" popovertarget="pop-avise">${AVISE}</button>` : abrir(ASSINAR));
/**
 * O preço nunca está aqui: o servidor escreve o que está no painel antes de entregar a página. O texto que vai no HTML é o que
 * fica se o painel não responder, e aí `oferta.ts` ainda tenta. O lugar já tem a altura do preço, para a página não pular.
 */
const partir = () => agora('partir', 'html');
const garante = (area = '') => `<p class="garante${area ? ' so-aberta' : ''}">${partir()}<span>${GARANTIA} dias para pedir tudo de volta.</span></p>`;
const conversar = (texto, classe = 'bt claro', clinica = '') => `<a class="${classe}" href="${conversa(agora('whatsapp'), clinica || null)}" target="_blank" rel="noreferrer">${texto}</a>`;

const topo = () => `
    <a class="pula" href="#conteudo">Ir para o conteúdo</a>
    <header class="barra">
      <a class="marca" href="${BASE}">${gota()} silvea</a>
      <nav aria-label="Principal">
        <a href="${casaDe('assistente')}">Assistente</a>
        <button type="button" popovertarget="menu-profissoes">Profissões</button>
        <a href="${casaDe('planos')}">Planos</a>
        <a href="${casaDe('seguranca')}">Segurança</a>
        <a href="${casaDe('guias')}">Guias</a>
      </nav>
      <button type="button" class="entrar" popovertarget="pop-entrar">Entrar</button>
      ${abrir(ASSINAR, 'bt so-largo so-aberta')}
      <button type="button" class="abre-menu" popovertarget="menu-celular">Menu</button>
    </header>

    <div id="menu-profissoes" class="pop menu-profissoes" popover>
      <ul>
${PROFISSOES.map((p) => `        <li><a href="${casaDe(p.caminho)}">${oficioNoMenu(p.area)}<span>${p.nome}</span></a></li>`).join('\n')}
      </ul>
    </div>

    <div id="menu-celular" class="pop menu-celular" popover>
      <ul>
        <li><a href="${casaDe('assistente')}">Assistente</a></li>
        <li><button type="button" popovertarget="menu-profissoes">Profissões</button></li>
        <li><a href="${casaDe('planos')}">Planos</a></li>
        <li><a href="${casaDe('seguranca')}">Segurança</a></li>
        <li><a href="${casaDe('guias')}">Guias</a></li>
        <li><a href="${BASE}#perguntas">Perguntas</a></li>
      </ul>
      ${abrir(ASSINAR, 'bt so-aberta')}
      <button type="button" class="bt claro" popovertarget="pop-entrar">Entrar na clínica</button>
      ${conversar('Conversar no WhatsApp', 'mais')}
    </div>

    <div id="pop-entrar" class="pop pop-entrar" popover>
      <h2>Entrar na sua clínica</h2>
      <p>Cada clínica tem o próprio endereço. Qual é o seu?</p>
      <form data-entrar novalidate>
        <label for="slug">Endereço da clínica</label>
        <span class="endereco"><input id="slug" name="slug" autocomplete="off" autocapitalize="none" spellcheck="false" autofocus required aria-describedby="diz-slug" /><small data-base></small></span>
        <p id="diz-slug" class="diz-slug" role="status">Está no link que a clínica mandou para você entrar.</p>
        <button class="bt">Entrar</button>
        <a class="mais" href="/abrir/?achar">Não lembro o endereço</a>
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
          <ul class="duas">${PROFISSOES.map((p) => `<li><a href="${casaDe(p.caminho)}">${p.nome}</a></li>`).join('')}</ul>
        </nav>
        <nav aria-label="Guias">
          <h2>Guias</h2>
          <ul>${GUIAS.map((g) => `<li><a href="${casaDe(`guias/${g.caminho}`)}">${g.nome}</a></li>`).join('')}</ul>
        </nav>
        <nav aria-label="Silvea">
          <h2>Silvea</h2>
          <ul>
            ${SISTEMAS.map((s) => `<li><a href="${casaDe(s.caminho)}">${s.nome}</a></li>`).join('')}
            <li><a href="${casaDe('assistente')}">Assistente</a></li>
            <li><a href="${casaDe('planos')}">Planos</a></li>
            <li><a href="${casaDe('seguranca')}">Segurança</a></li>
            <li><a href="${BASE}#perguntas">Perguntas</a></li>
            <li><a href="${casaDe('termos')}">Termos de uso</a></li>
            <li><a href="${casaDe('privacidade')}">Privacidade</a></li>
            <li>${abrir('Abrir minha clínica', '')}</li>
            <li>${conversar('Conversar no WhatsApp', '')}</li>
          </ul>
        </nav>
      </div>
      ${agora('dono', 'html')}<p class="letras">Silvea, sistemas para clínicas e consultórios. Imagens ilustrativas. Corpo e dentes em 3D: <a href="https://lifesciencedb.jp/bp3d/" rel="noreferrer" target="_blank">BodyParts3D</a>, © DBCLS, <a href="https://creativecommons.org/licenses/by-sa/2.1/jp/" rel="license noreferrer" target="_blank">CC BY-SA 2.1 JP</a>.</p>
    </footer>`;

/** No celular, o botão acompanha a leitura. Some onde já há outro igual na tela. */
const fixa = (area) => `
    <aside class="fixa" aria-label="Assinar">${area ? `<span class="partir so-fechada">Ainda não está à venda.</span><span class="so-aberta">${partir()}</span>` : partir()}${assinar(area)}</aside>`;

/** Quem é de uma profissão que ainda não se assina deixa o e-mail. Fica só ele e a profissão, com o sim da pessoa. */
const popAvise = (area) => `
    <div id="pop-avise" class="pop pop-entrar" popover>
      <h2>${AVISE}</h2>
      <p>A Silvea para ${PROFISSOES.find((p) => p.area === area).fala} ainda não está à venda. Deixe o seu e-mail, e a gente escreve uma vez, no dia em que abrir.</p>
      <form data-avise="${area}" novalidate>
        <label for="avise-email">O seu e-mail</label>
        <span class="endereco"><input id="avise-email" name="email" type="email" autocomplete="email" autocapitalize="none" spellcheck="false" maxlength="200" required aria-describedby="diz-avise" /></span>
        <label class="aceito"><input type="checkbox" name="aceito" required /><span>Aceito receber um e-mail da Silvea quando ela abrir para a minha profissão. Só isso, e por até um ano.</span></label>
        <p id="diz-avise" class="diz-slug" role="status">Guardamos só o e-mail e a profissão. <a href="${casaDe('privacidade')}">Privacidade</a></p>
        <button class="bt">Quero o aviso</button>
      </form>
    </div>`;

const fim = (titulo, texto, area = '', clinica = '') => `
      <section class="fim">
        ${foto('noite', '', 'fundo')}
        <div>
          <h2>${titulo}</h2>
          <p>${texto}</p>
          <p class="acoes">${assinar(area)}${conversar('Conversar antes', 'bt claro', clinica)}</p>
          ${garante(area)}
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
/** Um QR de enfeite: tem a cara de um, e nenhum leitor lê. Cada fileira é um traço com falhas, que pesa um terço de um quadrado por ponto. */
const qr = (() => {
  const n = 21;
  const cantos = [[0, 0], [n - 7, 0], [0, n - 7]];
  const cheio = (x, y) => x < n && !cantos.some(([a, b]) => x >= a - 1 && x <= a + 7 && y >= b - 1 && y <= b + 7) && (x * 7 + y * 13 + ((x * y) % 5) * 3) % 11 < 5;
  let d = '';
  for (let y = 0; y < n; y += 1) {
    d += `M0 ${y}`;
    for (let x = 0, de = 0; x < n; x += 1) if (cheio(x, y) !== cheio(x + 1, y)) { d += `${cheio(x, y) ? 'h' : 'm'}${x + 1 - de}${cheio(x, y) ? '' : ' 0'}`; de = x + 1; }
  }
  return `<svg class="qr" viewBox="-1 -1.5 ${n + 2} ${n + 2}" aria-hidden="true"><path d="${d}${cantos.map(([a, b]) => `M${a + 0.5} ${b}h6v6h-6zM${a + 2} ${b + 2}h3m-3 1h3m-3 1h3`).join('')}"/></svg>`;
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
              ${agora('pix', 'html')}`,
};
/** A caixa de baixo leva a quem quer escrever o próprio pedido: ali o leitor é o de verdade. */
const demo = (cenas, aqui = false) => `
        <div class="demo" data-demo>
          <p class="cabo"><span class="gotinha">${gota()}</span><b>Assistente</b><small>Demonstração, nomes inventados</small></p>
          <div class="cenas">
${cenas.map((c, i) => `            <article class="cena" data-cena${i ? '' : ' data-ligada'} aria-label="${e(c.rotulo)}">
              <p class="fala-dela">${marcas(c.frase, 'u')}</p>
              <p class="pensa">${c.pensa}</p>
              <div class="resp">${c.resp.map((r) => RESPOSTA[r.tipo](r)).join('\n              ')}</div>
            </article>`).join('\n')}
          </div>
          <a class="caixa" href="${aqui ? '' : BASE}#experimente" aria-label="Escrever o meu pedido"><span data-digita></span><i>Escreva o seu</i></a>
        </div>`;
const trilho = (cenas) => `
        <div class="escolhe">
          <div class="trilho" role="group" aria-label="Veja o Assistente">
${cenas.map((c, i) => `            <button type="button" aria-pressed="${i === 0}">${c.rotulo}</button>`).join('\n')}
          </div>
          <button type="button" class="pausa" data-pausa aria-pressed="false">Pausar</button>
        </div>`;

const pedidos = () => `
        <div class="pedidos" data-abas data-experimenta>
          <div class="abas" role="group" aria-label="Quem pede">${PEDIDOS.map((g, i) => `<button type="button" aria-pressed="${i === 0}">${g.quem}</button>`).join('')}</div>
${PEDIDOS.map((g, i) => `          <dl data-lista${i ? '' : ' data-ligada'} aria-label="${g.quem}">${g.frases.map(([f, r]) => `<div><dt>${f}</dt><dd>${r}</dd></div>`).join('')}</dl>`).join('\n')}
        </div>`;
/** O limite do Assistente em três linhas, logo depois de a pessoa ver o que ele faz. */
const limites = () => `<ul class="limites">${CONTROLE.map(([t, , l]) => `<li><h3>${t}</h3><p>${l.join(', ').replace(/(?<=, )\p{Lu}/gu, (x) => x.toLowerCase())}.</p></li>`).join('')}</ul>`;
/** Arrastar ou falar: a agenda e a frase são a mesma coisa. Sem o código, fica a cena pronta, que se entende parada. */
const muda = () => {
  const { dono, dias, horas, de, para, vizinhos } = MUDA;
  const [d, h] = para.split('.').map(Number);
  const casa = (onde) => { const [x, y] = onde.split('.').map(Number); return `style="grid-area:${y + 2}/${x + 2}"`; };
  const troca = (nome, lista, i) => `<span class="troca" data-largo="${lista.reduce((a, b) => (b.length > a.length ? b : a))}"><span class="giro" aria-hidden="true"><b>${lista[i]}</b></span><select aria-label="${nome}">${lista.map((x, k) => `<option${k === i ? ' selected' : ''}>${x}</option>`).join('')}</select></span>`;
  return `<div class="mesa" data-muda>
          <p class="frase">Muda a Rosa para ${troca('Dia', dias, d)} às ${troca('Hora', horas, h)}</p>
          <div class="agenda">
            <p class="dono"><b>${dono}</b><small>Nomes inventados</small></p>
            <div class="dias" data-de="${de}" data-para="${para}" data-mostra="${MUDA.mostra}" data-ocupadas="${vizinhos.map(([o]) => o).join(' ')}">
              ${dias.map((x, i) => `<span data-dia-nome style="grid-area:1/${i + 2}"${i === d ? ' class="vale"' : ''} aria-hidden="true">${x}</span>`).join('')}
              ${horas.map((x, i) => `<span data-hora-nome style="grid-area:${i + 2}/1"${i === h ? ' class="vale"' : ''} aria-hidden="true">${x}</span><i style="grid-row:${i + 2}"></i>`).join('')}
              ${vizinhos.map(([o, n, q]) => `<span class="vizinho" ${casa(o)} aria-hidden="true">${n}<small>${q}</small></span>`).join('')}
              <span class="abriu" ${casa(de)} aria-hidden="true"><b>abriu</b><small>${MUDA.espera}<span> pode vir</span></small></span>
              <span class="mira" ${casa(para)} aria-hidden="true"></span>
              <button type="button" class="carta" ${casa(para)} aria-label="Rosa retorno, ${dias[d]} às ${horas[h]}"><b>Rosa</b><small>retorno</small></button>
            </div>
          </div>
          <div class="folga">
            <p class="saiu">Rosa está na ${dias[d]}, às ${horas[h]}. A vaga da ${dias[de.split('.')[0]]} às ${horas[de.split('.')[1]]} já tem quem queira.</p>
            <p class="volta"><button type="button" class="bt claro" data-volta hidden disabled>Desfazer</button><button type="button" class="liso" data-denovo hidden>Ver de novo</button></p>
          </div>
          <svg class="mao" viewBox="0 0 24 24" width="30" height="30" aria-hidden="true" hidden><path d="M2 2l6.4 18.2 3.1-7.5 7.7-2.9z"/><circle cx="2" cy="2" r="13"/></svg>
        </div>`;
};
const controle = () => `<div class="na-paisagem">${foto('fisioterapia', '', 'fundo')}<ul class="controle">${CONTROLE.map(([t, d, l]) => `
          <li data-revela><h3>${t}</h3><p>${d}</p><ul>${l.map((x) => `<li>${x}</li>`).join('')}</ul></li>`).join('')}
        </ul></div>`;

/** A conta é da pessoa, com os números dela: nada aqui promete resultado. Sem o código, a frase já vem somada. */
const conta = () => `<div class="conta" data-conta>
          <p>Se <label><span class="so-leitor">Horários vazios por semana</span><input type="number" inputmode="numeric" min="1" max="99" value="3" data-vezes /></label> horários ficam vazios por semana e a consulta é <label class="em-reais"><span class="so-leitor">Preço da sua consulta, em reais</span>R$<input type="number" inputmode="numeric" min="1" max="9999" value="200" data-valor /></label>, <output>são R$ 2.600 por mês</output> que não entram.</p>
          <small>Troque pelos seus números. A conta fica só nesta tela.</small>
        </div>`;

/** De onde a clínica vem e como ela chega. As abas são as mesmas dos pedidos, e tudo está no HTML. */
const mudanca = () => `<div class="vinda" data-abas>
          <div class="abas" role="group" aria-label="De onde você vem">${MUDANCA.map((m, i) => `<button type="button" aria-pressed="${i === 0}">${m.de}</button>`).join('')}</div>
          <div class="caminhos">${MUDANCA.map((m, i) => `
            <div data-lista${i ? '' : ' data-ligada'}><ol>${m.passos.map(([t, d]) => `<li><h3>${t}</h3><p>${d}</p></li>`).join('')}</ol><a class="mais" href="${casaDe(`guias/${m.guia[0]}`)}">${m.guia[1]}</a></div>`).join('')}
          </div>
          <div class="confere"><p><b>A prova da mudança</b><small>Exemplo</small></p>
            <dl>${PROVA.map(([n, v, nota]) => `<div><dt>${n}${nota ? `<small>${nota}</small>` : ''}</dt><dd>${v}</dd></div>`).join('')}</dl>
            <p>Ela abre de novo cada linha que entrou e compara com o arquivo. Se algo vier torto, a mudança inteira se desfaz.</p></div>
        </div>`;

/* ---------- planos ---------- */
/** Os cartões e a tabela nascem em `site-planos.mjs`, com o que está no painel. */
const planos = (nivel = 'h3') => `<ul class="planos">${agora(`cartoes-${nivel}`, 'html')}
        </ul>`;
const garantia = () => `<div class="garantia" data-revela><p class="dias-g" aria-hidden="true"><span><b>${GARANTIA}</b> dias</span></p><div><h3>Não gostou? Devolvemos tudo.</h3><p>Peça em até ${GARANTIA} dias depois da compra e o valor volta inteiro para o seu cartão. Sem fidelidade: depois disso, você cancela em Meu plano quando quiser.</p></div><a class="mais" href="${casaDe('termos')}#garantia-de-7-dias">Ler a garantia</a></div>`;
const tabela = () => `<div class="rola">${agora('tabela', 'html')}</div>`;

const galeria = () => `<ul class="galeria">${PROFISSOES.map((p) => `
          <li data-revela class="${fechada(p.area)}"><a href="${casaDe(p.caminho)}" class="a-${p.id}">
            <b>${p.nome}</b><small>${p.tem[0][0]}<span class="so-fechada">. Em breve</span></small>
            ${peca(p.area, `${p.tem[0][0]}, no sistema para ${p.fala}`, true)}
          </a></li>`).join('')}
        </ul>`;
const seta = (d) => `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`;
/** O passador: anda com o dedo, com o mouse puxando e com as setas. Sem o código, continua rolando com o dedo. */
const outras = (menos, titulo = 'Outras profissões') => `
      <section class="quem outras" data-passa>
        <div class="alto-passa"><h2>${titulo}</h2>
          <p class="setas" hidden><button type="button" data-lado="-1" aria-label="Ver as anteriores" disabled>${seta('M15 5l-7 7 7 7')}</button><button type="button" data-lado="1" aria-label="Ver as próximas">${seta('M9 5l7 7-7 7')}</button></p></div>
        <ul class="fila">${PROFISSOES.filter((p) => p.id !== menos).map((p) => `
          <li><a href="${casaDe(p.caminho)}" draggable="false"><span class="vt-${p.id}">${oficio(p.area)}</span><b>${p.nome}</b><small>${p.tem[0][0]}</small></a></li>`).join('')}
        </ul>
        <p class="andou" aria-hidden="true"><i></i></p>
      </section>`;

/* ---------- o que a casa inteira ganha: cada desenho diz o que o recurso faz, com nomes inventados ---------- */
const PAGAM = 54;
/** O celular é o aparelho inteiro: metal, borda, câmera e barra. As telas são as do link do paciente, em `web/src/p`. */
const fone = (classe, clinica, tela, agua = '') => `<div class="fone ${classe}"><div class="metal"><div class="vidro ${agua}">
                <p class="barrinha"><b>10:20</b><i></i><svg viewBox="0 0 46 12"><path d="M0 8h2v4H0zM4 6h2v6H4zM8 3h2v9H8zM12 0h2v12h-2z"/><rect x="22.5" y=".5" width="21" height="11" rx="3" fill="none" stroke="currentColor" opacity=".45"/><rect x="24" y="2" width="15" height="8" rx="1.6"/></svg></p>
                <div class="tela"><p class="casa-dela">${gota(agua === 'cheia' ? '#F9B52B' : '#fff')}<b>${clinica}</b></p>${tela}</div><s></s></div></div></div>`;
const copos = (n, feitas) => `<span class="copos">${Array.from({ length: n }, (_, i) => `<i${i < feitas ? ' class="cheio"' : ''}></i>`).join('')}</span>`;
const telaDe = (c) => (c.fazer
  ? `<h4>${c.fazer[0]}</h4><p>${c.fazer[1]}</p><ol class="semana">${[1, 0.6, 1, 0.75, 1, 1, 0.5].map((n, i) => `<li style="--n:${n}"><i></i><span>${'TQQSSDS'[i]}</span></li>`).join('')}</ol>${c.fazer[2].map(([a, b, n, f]) => `<p class="tarefa"><span><b>${a}</b><small>${b}</small></span>${copos(n, f)}</p>`).join('')}`
  : `<h4>${c.papel[0]}</h4><p>${c.clinica}, hoje</p><div class="folhinha"><b>${c.papel[1]}</b><p>${c.papel[2]}</p><svg viewBox="0 0 120 34"><path d="M4 26C16 4 24 4 22 18s8 14 16 0 10-8 9 2 12 8 20-4 10-4 12 3 16 5 37-6"/></svg><small>${c.prof}</small></div><p class="pe"><span class="faz">Baixar o PDF assinado</span></p>`);
const pecas = (c) => ({
  vaga: `<div class="peca vaga"><p class="abriu"><b>14:00</b><span>abriu agora<small>quarta, ${c.curto}</small></span></p>
              <ol><li><b>${c.espera[0]}</b><small>pode à tarde, vem com 1 hora de aviso</small>${falso('Oferecer')}</li><li><b>${c.espera[1]}</b><small>espera desde segunda</small></li><li><b>${c.espera[2]}</b><small>prefere de manhã</small></li></ol></div>`,
  pix: `<div class="peca recebe"><div>${qr}</div><p><b>Recebido</b><small>Bruno Lacerda, consulta de hoje</small></p></div>`,
  escreve: `<div class="peca folha"><p>${marcas(c.texto, 'u')}<i></i></p><ul>${[...c.texto.matchAll(/\[([^\]]+)\]/g)].map(([, f]) => `<li>${/^Volta/.test(f) ? 'Marcar o retorno' : /^Pe/.test(f) ? 'Pedir o exame' : /^Enc/.test(f) ? 'Encaminhar' : 'Marcar no corpo'}</li>`).join('')}</ul></div>`,
  celular: `<div class="peca fones">
              ${fone('tras', c.clinica, `<p class="diz-la">${c.oi}</p><h4 class="hora">09:00</h4><p class="diz-la">${c.com}</p><div class="folhinha"><b>Para esse dia</b><p>${c.para}</p></div><p class="pe"><span class="faz">Vou sim</span><u>Não vou conseguir ir</u></p>`, 'pouca')}
              ${fone('frente', c.clinica, `<div class="meio">${c.vez[0] ? `<p class="diz-la">${c.vez[0]}</p>` : ''}<h4 class="hora vez">${c.vez[1]}</h4>${c.vez[2] ? `<p class="sala">${c.vez[2]}</p>` : ''}<p class="diz-la">${c.vez[3]}</p></div>`, 'cheia')}
              ${fone('tras depois', c.clinica, telaDe(c), 'pouca')}
            </div>`,
  gotas: `<div class="peca gotas">${'<i></i>'.repeat(PAGAM)}${'<i class="fica"></i>'.repeat(96 - PAGAM)}</div>`,
  assina: `<div class="peca assina"><p><b>${c.assina[0]}</b><small>${c.assina[1]}</small></p><svg viewBox="0 0 120 34"><path pathLength="1" d="M4 26C16 4 24 4 22 18s8 14 16 0 10-8 9 2 12 8 20-4 10-4 12 3 16 5 37-6"/></svg><small>${c.prof}, certificado digital</small></div>`,
  convenio: `<div class="peca trilha"><p><b>31</b>feitos</p><p><b>24</b>enviados</p><p><b>19</b>pagos</p><p class="fora"><b>2</b>negados, 6 dias para responder</p></div>`,
  volta: `<div class="peca volta"><p>${c.ato} desmarcada${falso('Desfazer', 'claro')}</p><p>Horário trocado${falso('Desfazer', 'claro')}</p><p>Lembrete criado${falso('Desfazer', 'claro')}</p></div>`,
});
/** Na inicial, os três últimos vão só escritos: a página já é comprida, e o desenho deles está na de cada profissão. */
const casa = (p = PROFISSOES[0], inteira = true) => {
  const desenho = pecas(p.casa);
  const bloco = (classe, qual, titulo, texto) => `<li class="${classe}" data-revela>${desenho[qual].replace('<div class="peca', '<div aria-hidden="true" class="peca')}<div><h3>${titulo}</h3><p>${texto}</p></div></li>`;
  const fecho = [
    ['assina', 'Assinatura com certificado', `${p.casa.assina[2]} saem em PDF, com o seu PIN. Com o seu certificado A1, em arquivo, a assinatura já vai junto. Sem ele, fica a linha para assinar à caneta.`],
    ['convenio', 'Convênio sem dinheiro parado', 'Do feito ao pago, com o prazo de cada um e a carta para o que foi negado. A guia continua indo pelo portal do convênio.'],
    ['volta', 'Errou? Volta', 'Toda ação se desfaz, ou avisa antes que não tem volta.'],
  ];
  return `<ul class="mosaico">
          ${bloco('g7', 'vaga', 'A vaga que abriu não se perde', 'Quem desmarca deixa a vaga à vista, com quem está esperando e pode vir.')}
          ${bloco('g5', 'pix', 'O Pix cai e a conta fecha', 'O código sai com o valor certo e se confirma pelo banco da própria clínica.')}
          ${bloco('g12 no-celular', 'celular', `O ${p.id === 'veterinaria' ? 'tutor' : 'paciente'} resolve pelo celular`, 'Confirma, avisa que chegou, assina, paga e guarda os papéis. É um link: ninguém baixa nada.')}
          ${bloco('g5', 'escreve', 'Escreva ou dite, sem formulário', 'O texto é livre. O que virou pedido aparece ao lado, para um toque.')}
          ${bloco('g7', 'gotas', 'Em que dia do mês a clínica se paga', 'Cada gota é um atendimento. As cinzas pagam a casa. As de cor são o que fica. Mude um preço e veja na hora.')}
          ${inteira ? fecho.map((x) => bloco('g4', ...x)).join('\n          ') : ''}
        </ul>${inteira ? '' : `<ul class="limites">${fecho.map(([, t, d]) => `<li><h3>${t}</h3><p>${d}</p></li>`).join('')}</ul>`}`;
};

const NUMEROS = [
  ['10', 'profissões, cada uma com o próprio sistema'],
  [String(GARANTIA), 'dias para pedir tudo de volta, se não gostar'],
  ['1', 'frase basta para pedir, escrita ou falada'],
  ['0', 'para instalar: abre no celular e no computador'],
];

/* ---------- o que a busca e a IA leem ---------- */
const QUEM = { '@id': `${DOMINIO}/#silvea` };
const PAISAGEM = 'Colinas verdes sob o céu claro, com o nome silvea e a frase Você pede. A Silvea faz.';
/** O cartão que aparece quando o link é mandado numa conversa. Página de uma profissão mostra a dela, de `web/public/compartilhar`. */
const cartao = (area) => {
  const p = PROFISSOES.find((x) => x.area === area);
  return p ? { url: `${DOMINIO}/compartilhar/${p.id}.jpg`, alt: `${p.titulo}, com ${p.tem[0][0].toLowerCase()}, e o nome silvea` } : { url: FIGURA.url, alt: PAISAGEM };
};
const FIGURA = { '@type': 'ImageObject', url: `${DOMINIO}/compartilhar.jpg`, width: 1200, height: 630 };
const ORGANIZACAO = {
  '@type': 'Organization', ...QUEM, name: 'Silvea', url: `${DOMINIO}/`, slogan: 'Você pede. A Silvea faz.', description: PERGUNTAS[0][1],
  '@empresa': 0, logo: { '@type': 'ImageObject', url: `${DOMINIO}/app/icone-512.png`, width: 512, height: 512 }, image: FIGURA, areaServed: { '@type': 'Country', name: 'Brasil' }, knowsLanguage: 'pt-BR',
};
const SITE = { '@type': 'WebSite', '@id': `${DOMINIO}/#site`, name: 'Silvea', url: `${DOMINIO}/`, inLanguage: 'pt-BR', publisher: QUEM };
/** Preço só vai para a busca na página em que ele está à vista: `vende` é a que mostra os cartões. */
const app = (onde, descricao, publico, tem, vende = false) => ({
  '@type': 'SoftwareApplication', '@id': `${inteiro(onde)}#sistema`, ...(vende ? { '@ofertas': 0 } : {}), name: 'Silvea', url: inteiro(onde), applicationCategory: 'BusinessApplication', operatingSystem: 'Web', inLanguage: 'pt-BR',
  description: descricao, featureList: tem, image: FIGURA, publisher: QUEM, audience: { '@type': 'BusinessAudience', audienceType: publico },
});
const faqDados = (lista) => ({ '@type': 'FAQPage', mainEntity: lista.map(([q, r]) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: r } })) });

/** O que a busca lê. Lá dentro o valor entra entre aspas, e o preço e a empresa entram como pedaços do objeto. */
const grafo = (l) => JSON.stringify({ '@context': 'https://schema.org', '@graph': l }).replace(/</g, '\\u003c').replace(/\{\{([a-z0-9-]+)\|/g, '{{json:$1|')
  .replaceAll('"@ofertas":0,', agora('ofertas', 'html')).replaceAll('"@empresa":0,', agora('empresa', 'html'));

/**
 * `onde` é o endereço da página, `migalhas` é o caminho até ela, e `guia` diz quando o texto foi conferido na norma.
 * Página que não é para a busca vem sem `onde`.
 */
const pagina = ({ onde, titulo, descricao, classe, corpo, dados = [], migalhas = [], guia = null, dia = ATUALIZADO, area = '' }) => {
  const endereco = inteiro(onde);
  const mostra = cartao(area);
  const folha = {
    '@type': 'WebPage', '@id': `${endereco}#pagina`, url: endereco, name: titulo, description: descricao, inLanguage: 'pt-BR', isPartOf: { '@id': SITE['@id'] }, primaryImageOfPage: { ...FIGURA, url: mostra.url }, dateModified: guia ?? dia,
    ...(guia ? {} : { about: QUEM }),
    ...(migalhas.length ? { breadcrumb: { '@id': `${endereco}#caminho` } } : {}),
  };
  const caminho = migalhas.length ? [{ '@type': 'BreadcrumbList', '@id': `${endereco}#caminho`, itemListElement: [['Silvea', ''], ...migalhas].map(([name, para], i) => ({ '@type': 'ListItem', position: i + 1, name, item: inteiro(para) })) }] : [];
  const busca = onde === undefined ? '<meta name="robots" content="noindex" />' : `<link rel="canonical" href="${endereco}" />
    <meta name="robots" content="index, follow, max-image-preview:large, max-snippet:-1" />
    <meta property="og:type" content="${guia ? 'article' : 'website'}" />
    <meta property="og:site_name" content="Silvea" />
    <meta property="og:title" content="${e(titulo)}" />
    <meta property="og:description" content="${e(descricao)}" />
    <meta property="og:url" content="${endereco}" />
    <meta property="og:image" content="${mostra.url}" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="${e(mostra.alt)}" />
    <meta property="og:locale" content="pt_BR" />${guia ? `
    <meta property="article:modified_time" content="${guia}" />` : ''}
    <meta name="twitter:card" content="summary_large_image" />
    <script type="application/ld+json">${grafo([ORGANIZACAO, SITE, folha, ...caminho, ...dados])}</script>`;
  return `<!doctype html>
<html lang="pt-BR">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
    <meta name="theme-color" content="#ffffff" />
    <meta name="color-scheme" content="only light" />
    <title>${e(titulo)}</title>
    <meta name="description" content="${e(descricao)}" />
    ${busca}
    <link rel="icon" href="/gota.svg" type="image/svg+xml" />
    <link rel="icon" href="/favicon.ico" sizes="48x48" />
    <link rel="apple-touch-icon" href="/app/toque-180.png" />
    <link rel="preload" href="/src/fontes/funnel.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="preload" href="/src/fontes/inter.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/src/vitrine/vitrine.css" />${onde === '' ? '' : `
    <link rel="stylesheet" href="/src/vitrine/dentro.css" />`}
    ${agora('oferta', 'html')}<script type="module" src="/src/vitrine/main.ts"></script>
  </head>
  <body class="${classe}${fechada(area)}"${/^(inicio|profissao|sistema|assistente|planos-pag)/.test(classe) ? ' data-entrada' : ''}>${topo()}

    <main id="conteudo">
${corpo}
    </main>
${/legal|nada/.test(classe) ? '' : fixa(area)}${rodape()}${area ? popAvise(area) : ''}
  </body>
</html>
`;
};

const inicio = () => {
  // Quem chega do Google quer saber, nesta ordem: é para mim, como é, o que muda no meu dia, como eu mudo, é seguro, quanto custa.
  const faq = PERGUNTAS.filter(([q]) => !PERGUNTAS_IA.some(([x]) => x === q));
  const corpo = `
      <section class="palco" data-palco>
        ${foto('inicio', '', 'fundo', { primeiro: true })}
        <div class="fala">
          <h1>Você pede.<br />A Silvea faz.</h1>
          <p class="abre">O sistema para clínicas e consultórios com assistente próprio. Marca, responde, cobra e prepara os papéis. Você confere e volta para quem está na sua frente.</p>
          <p class="acoes"><a class="bt" href="/abrir/" data-abrir ${agora('so-uma', 'html')}>${ASSINAR}</a><a class="bt claro" href="${casaDe(PROFISSOES[0].caminho)}">Ver o sistema do médico</a></p>
          ${garante()}
        </div>
        ${demo(CENAS, true)}
        ${trilho(CENAS)}
      </section>

      <section class="numeros">
        <ul>${NUMEROS.map(([n, t]) => `<li data-revela><b>${n}</b><span>${t}</span></li>`).join('')}</ul>
      </section>

      <section id="profissoes" class="quem">
        <div class="cabeca"><h2>Dentista não usa sistema de médico.</h2><p>Cada profissão tem o próprio menu e as próprias ferramentas. ${agora('vende')} O tamanho também muda: há um <a href="${casaDe('sistema-para-clinicas')}">sistema para clínicas</a> com equipe e um <a href="${casaDe('sistema-para-consultorios')}">sistema para consultórios</a> de quem atende sozinho.</p></div>
        ${galeria()}
      </section>

      <section id="experimente" class="pede">
        <div class="cabeca"><h2>Escreva um pedido e veja.</h2><p>Quem lê é o mesmo leitor que trabalha dentro da Silvea. Não há comando para decorar: se faltar o dia, ela pergunta.</p></div>
        ${pedidos()}
        ${limites()}
      </section>

      <section class="ganha">
        <div class="cabeca"><h2>O dinheiro que escapa sem ninguém ver.</h2><p>Horário vazio, conta esquecida e retorno perdido não aparecem no fim do mês. Aqui eles aparecem no dia.</p></div>
        ${conta()}
        <ul>${GANHA.map(([q, antes, depois], i) => `
          <li><h3>${q}</h3><p><small${i ? ' class="so-leitor"' : ''}>No papel ou na planilha</small>${antes}</p><p><small${i ? ' class="so-leitor"' : ''}>Na Silvea</small>${depois}</p></li>`).join('')}
        </ul>
      </section>

      <section class="muda">
        <div class="cabeca"><h2>Fale ou arraste. Dá no mesmo.</h2><p>Leve a Rosa para outro horário e veja a frase mudar. Troque uma palavra da frase, e a agenda obedece.</p></div>
        ${muda()}
      </section>

      <section class="essencial">
        <div class="cabeca"><h2>E o resto da clínica anda junto.</h2><p>Agenda, consulta, papéis e dinheiro no mesmo lugar, sem copiar de um para o outro.</p></div>
        ${casa(undefined, false)}
      </section>

      <section id="mudanca" class="mudanca">
        <div class="cabeca"><h2>Traga o que você já tem.</h2><p>Ninguém digita tudo de novo. De onde você vem?</p></div>
        ${mudanca()}
      </section>

      <section class="confianca">
        <div class="cabeca"><h2>Dado de saúde é coisa séria.</h2><p><a class="mais" href="${casaDe('seguranca')}">Ver como a Silvea protege</a></p></div>
        <ul>
${[0, 4, 5].map((i) => GARANTIAS[i]).map(([t, d]) => `          <li data-revela><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ul>
      </section>

      <section id="planos" class="precos">
        <div class="cabeca"><h2>${agora('planos-titulo')}</h2><p><a class="mais" href="${casaDe('planos')}">Comparar linha por linha</a></p></div>
        ${planos()}
        ${garantia()}
      </section>
${comeco()}
${perguntas(faq)}
${fim('Comece pela agenda de amanhã.', 'Poucos minutos, o pagamento, e a sua clínica está no ar.')}`;
  return pagina({
    titulo: 'Silvea, sistema para clínicas e consultórios',
    descricao: 'Silvea, sistema para clínicas: agenda, prontuário, cobrança por Pix e um Assistente que marca e cobra. Um sistema para cada profissão.',
    onde: '',
    classe: 'inicio',
    corpo,
    dados: [app('', PERGUNTAS[0][1], PROFISSOES.map((p) => p.nome).join(', '), CENAS.map((c) => c.rotulo), true), faqDados(faq)],
  });
};

const comeco = () => `
      <section class="comeco">
        <div class="cabeca"><h2>Aberta em minutos, na sua profissão.</h2><p>${abrir('Abrir minha clínica')}</p></div>
        <ol class="passos">
          <li data-revela><h3>A sua profissão</h3><p>Um toque. O menu, a consulta e as palavras já vêm da sua área.</p></li>
          <li data-revela><h3>A sua clínica</h3><p>O plano, o seu nome e o da clínica. O endereço de entrada sai dele.</p></li>
          <li data-revela><h3>O seu acesso</h3><p>E-mail, senha e o aceite dos termos. O registro no conselho fica para depois de entrar.</p></li>
          <li data-revela><h3>O pagamento</h3><p>Você diz o CPF ou o CNPJ e o endereço, para a nota, e paga com cartão na página do Stripe. O valor aparece antes.</p></li>
        </ol>
      </section>`;

/** O topo das outras páginas: o texto no branco, e a paisagem ao lado com o que a página mostra. */
const alto = ({ nome, classe = '', caminho = '', titulo, texto, acoes, cenas = null, aqui = false, area = '' }) => `
      <section class="alto" data-palco>
        <div class="fala">
          ${caminho ? `<p class="caminho">${caminho}</p>` : ''}
          <h1>${titulo}</h1>
          <p class="abre">${texto}</p>
          <p class="acoes">${acoes}</p>
          ${garante(area)}
        </div>
        <div class="vista ${classe}">
          ${foto(nome, '', 'fundo', { primeiro: true, tamanhos: '(max-width: 620px) 136vw, (max-width: 900px) 160vw, 90vw' })}
          ${cenas ? demo(cenas, aqui) + trilho(cenas) : ''}
        </div>
      </section>`;

const profissao = (p) => {
  // Nos dados da busca vão só as perguntas da profissão: a mesma pergunta não se marca em duas páginas.
  const faq = [...p.perguntas, PERGUNTAS[1], ...PERGUNTAS.filter(([q]) => /dados que já|não gostar|Quanto custa/.test(q))];
  const [titulo, descricao] = p.busca;
  const corpo = `${alto({
    nome: p.area, classe: `vt-${p.id}`, caminho: `<a href="${BASE}#profissoes">Profissões</a> / ${p.nome}`, titulo: p.titulo, texto: p.abre,
    area: p.area, acoes: `${assinar(p.area)}${conversar('Conversar antes', 'bt claro', p.nome)}`,
    cenas: p.cenas,
  })}

      <section class="proprio">
        <div class="cabeca"><h2>Feito para ${p.fala}.</h2><p>O que só faz sentido na sua profissão, já dentro da consulta.</p></div>
        <ul>
${p.tem.map(([t, d], i) => `          <li data-revela><h3>${t}</h3><p>${d}</p>${i ? '' : peca(p.area, `${t}, no sistema para ${p.fala}`)}</li>`).join('\n')}
        </ul>
      </section>

      <section class="roteiro">
        <figure>${oficio(p.area, '(max-width: 900px) 92vw, 46vw', RETRATO[p.area])}</figure>
        <div><h2>${p.lema}</h2>
        <ol>
${p.dia.map(([q, t, d]) => `          <li data-revela><span>${q}</span><h3>${t}</h3><p>${d}</p></li>`).join('\n')}
        </ol></div>
      </section>

      <section class="essencial">
        <div class="cabeca"><h2>E o resto da clínica anda junto.</h2><p>Agenda, papéis e dinheiro no mesmo lugar, sem copiar de um para o outro.</p></div>
        ${casa(p)}
      </section>

      <section class="precos so-aberta">
        <div class="cabeca"><h2>Escolha pelo tamanho da equipe.</h2><p>Tudo o que é da ${p.fala} vem nos três. <a href="${casaDe('planos')}">Comparar linha por linha</a></p></div>
        ${planos()}
        ${garantia()}
      </section>
${SISTEMAS.filter((s) => s.area === p.area).map((s) => `
      <section class="parte"><h2>Atende por conta própria?</h2><div><p>Quem trabalha sem recepção, em sala alugada ou em domicílio, tem uma página só para isso: <a href="${casaDe(s.caminho)}">${s.titulo.toLowerCase()}</a>.</p></div></section>`).join('')}
${perguntas(faq, `Perguntas de quem trabalha com ${p.fala}`)}
${guiasDe(guiasDa(p.area).slice(0, 4), 'Guias para o seu dia.', `<a class="mais" href="${casaDe('guias')}${ARTIGOS.some((a) => a.area === p.area) ? `#${p.id}` : ''}">Ver todos os guias</a>`)}
${outras(p.id)}
${fim('Comece pela agenda de amanhã.', 'O sistema já abre na sua profissão.', p.area, p.nome)}`;
  return pagina({
    onde: p.caminho, titulo, descricao, classe: `profissao p-${p.id}`, corpo, area: p.area, migalhas: [[p.nome, p.caminho]],
    dados: [app(p.caminho, descricao, p.nome, p.tem.map(([t]) => t)), faqDados(p.perguntas)],
  });
};

/* ---------- quem procura pelo tamanho do lugar, e não pela profissão ---------- */
const PARTE = {
  texto: ({ l }) => l.map((x) => `<p>${x.replaceAll('{casa}', BASE)}</p>`).join(''),
  tabela: ({ nome, alto: colunas, linhas }) => `<div class="rola" tabindex="0" role="region" aria-label="${nome}"><table><thead><tr>${colunas.map((x) => `<th scope="col">${x}</th>`).join('')}</tr></thead><tbody>${linhas.map(([a, ...r]) => `<tr><th scope="row">${a}</th>${r.map((x, i) => `<td data-coluna="${colunas[i + 1]}">${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`,
  passos: ({ l }) => `<ol class="passos">${l.map(([t, d]) => `<li data-revela><h3>${t}</h3><p>${d}</p></li>`).join('')}</ol>`,
};
const sistema = (s) => {
  const [titulo, descricao] = s.busca;
  const guias = (s.area ? GUIAS.filter((g) => g.areas?.includes(s.area)) : GUIAS.filter((g) => !g.areas)).slice(0, 4);
  const corpo = `${alto({
    nome: s.foto, titulo: s.titulo, texto: s.abre, cenas: s.cenas,
    area: s.area ?? '', acoes: `${assinar(s.area ?? '')}${conversar('Conversar antes', 'bt claro', s.nome)}`,
  })}
${s.partes.map(([t, parte, nota]) => `
      <section class="parte parte-${parte.tipo}">
        <h2>${t}</h2>
        <div>${PARTE[parte.tipo](parte)}${nota ? `<p class="nota">${nota}</p>` : ''}</div>
      </section>`).join('')}
${perguntas(s.perguntas, 'O que costumam perguntar')}
${guiasDe(guias, 'Para ler antes de escolher.', `<a class="mais" href="${casaDe('guias')}">Ver todos os guias</a>`)}
${s.area ? '' : outras('', 'Escolha a sua profissão')}
${fim(...s.fim, s.area ?? '', s.nome)}`;
  return pagina({
    onde: s.caminho, titulo, descricao, classe: 'sistema', corpo, area: s.area ?? '', migalhas: [[s.nome, s.caminho]],
    dados: [app(s.caminho, descricao, s.publico, s.partes.map(([t]) => t).filter((t) => !t.endsWith('?'))), faqDados(s.perguntas)],
  });
};

const assistente = () => {
  const corpo = `${alto({
    nome: 'fono', titulo: 'O assistente que trabalha na sua clínica', texto: 'Ele não fica só conversando. Marca, muda, responde, cobra e prepara os papéis, dentro do sistema e com a permissão de quem pediu.',
    acoes: abrir(ASSINAR), cenas: CENAS, aqui: true,
  })}

      <section id="experimente" class="pede">
        <div class="cabeca"><h2>O que dá para pedir.</h2><p>Escreva um pedido seu, ou toque num destes. Cada pessoa só alcança o que o cargo dela já podia fazer.</p></div>
        ${pedidos()}
      </section>

      <section class="manda">
        <div class="cabeca"><h2>Quem manda é você.</h2><p>O pedido volta escrito como frase. Cada parte se troca com um toque, antes de valer.</p></div>
        ${controle()}
      </section>

      <section class="proprio">
        <div class="cabeca"><h2>E na consulta, menos digitação.</h2><p>Você escreve do seu jeito. Quem confere, encerra e assina é você.</p></div>
        <ul>
          <li data-revela><h3>Dite a evolução</h3><p>Você fala, e o texto entra na folha. Quem ouve é o navegador, e o som não fica na Silvea.</p><span class="onda" aria-hidden="true">${Array.from({ length: 34 }, (_, i) => `<i style="--a:${Math.round(18 + 82 * Math.abs(Math.sin(i * 1.7) * Math.sin(i * 0.31 + 0.6)))}%;--n:${i}"></i>`).join('')}</span></li>
          <li data-revela><h3>A frase vira ação</h3><p>Escreveu o retorno ou o exame, e ele aparece ao lado, para um toque.</p></li>
          <li data-revela><h3>Conta quem é a pessoa</h3><p>Pergunte pelo nome: alergia, última vinda e convênio.</p></li>
          <li data-revela><h3>Responde sobre o mês</h3><p>Pergunte quanto entrou, quem deve ou quem faltou. A conta sai do que a clínica registrou.</p></li>
          <li data-revela><h3>Sabe onde parar</h3><p>Não diz dose nem diagnóstico. Papel, dinheiro e mensagem esperam o seu toque.</p></li>
        </ul>
      </section>
${perguntas(PERGUNTAS_IA, 'Perguntas sobre o Assistente')}
${fim('Peça a primeira coisa hoje.', 'Uma frase sua, e a agenda já muda.')}`;
  return pagina({
    onde: 'assistente', titulo: 'Assistente para clínica: marca, responde e cobra | Silvea', migalhas: [['Assistente', 'assistente']],
    descricao: 'O Assistente da Silvea entende o pedido escrito ou falado e faz: agenda, confirmação, Pix, receita e atestado. O que se assina ou se paga espera você.',
    classe: 'assistente', corpo, dados: [app('assistente', PERGUNTAS[1][1], 'Clínicas e consultórios', CENAS.map((c) => c.rotulo)), faqDados(PERGUNTAS_IA)],
  });
};

const seguranca = () => {
  const faq = PERGUNTAS.filter(([q]) => /LGPD|sair|dados que já/.test(q));
  const corpo = `${alto({ nome: 'tarde', titulo: 'O que é da sua clínica fica com ela.', texto: 'Dado de saúde é dado pessoal sensível pela Lei Geral de Proteção de Dados. A Silvea foi desenhada a partir disso.', acoes: abrir(ASSINAR) })}

      <section class="confianca cheia">
        <ul>
${GARANTIAS.map(([t, d]) => `          <li data-revela><h2>${t}</h2><p>${d}</p></li>`).join('\n')}
        </ul>
      </section>

      <section class="leis">
        <h2>Para saber</h2>
        <p>Pela <a href="https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13787.htm" rel="noreferrer" target="_blank">Lei 13.787/2018</a>, o prontuário só pode ser eliminado depois de no mínimo 20 anos do último registro.</p>
        <p>A <a href="https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm" rel="noreferrer" target="_blank">Lei 13.709/2018</a> trata o dado de saúde como sensível. A clínica continua responsável por ele, com a Silvea ou sem.</p>
        <p>Dois guias explicam o que fazer: <a href="${casaDe('guias/guardar-prontuario')}">quanto tempo guardar o prontuário</a> e <a href="${casaDe('guias/lgpd')}">a LGPD na clínica</a>.</p>
      </section>
${perguntas(faq)}
${fim('Comece sabendo onde os dados ficam.', 'E como levá-los embora, se um dia quiser.')}`;
  return pagina({ onde: 'seguranca', titulo: 'Segurança e LGPD: os dados da sua clínica | Silvea', migalhas: [['Segurança', 'seguranca']], descricao: 'Como a Silvea separa uma clínica da outra, controla o acesso por cargo, registra quem fez o quê e deixa os dados saírem com você, em qualquer plano.', classe: 'seguranca', corpo });
};

const paginaPlanos = () => {
  const faq = PERGUNTAS.filter(([q]) => /Quanto custa|não gostar|fidelidade|pago|sair/.test(q));
  const corpo = `
      <section class="precos topo-planos">
        <div class="cabeca"><h1>${agora('planos-titulo')}</h1><p>A profissão não muda o plano. O que muda é quantas pessoas têm acesso e os recursos para cuidar da gestão.</p></div>
        ${planos('h2')}
        <p class="nota">Conta toda pessoa com acesso, e a recepção também. A equipe cresceu? Em Meu plano, dentro do sistema, você ${agora('falta-lugar')}.<br />${conversar(agora('mais-gente'), 'mais')}</p>
        ${garantia()}
      </section>

      <section class="compara">
        <h2>Linha por linha.</h2>
        ${tabela()}
        <p class="nota">Cada clínica liga só o que usa. Alguns recursos valem para as profissões em que fazem sentido, e o desconto aprovado por outra pessoa pede mais de uma com acesso.</p>
      </section>
${perguntas(faq, 'Sobre os planos')}
${fim('Escolha hoje, com volta.', 'Assinou e não era o que esperava? Devolvemos o que você pagou.')}`;
  const descricao = `${agora('planos-resumo')}: o preço por mês e o que vem em cada um, linha por linha. Sem fidelidade e com ${GARANTIA} dias de garantia.`;
  return pagina({ onde: 'planos', titulo: 'Planos do sistema para clínicas e consultórios | Silvea', migalhas: [['Planos', 'planos']], descricao, classe: 'planos-pag', corpo,
    dados: [app('planos', descricao, 'Clínicas e consultórios', MOLDES.destaques.base.map(([t]) => t), true)] });
};

/* ---------- os guias ---------- */
const guiasDa = (area) => [...GUIAS.filter((g) => g.areas?.includes(area)), ...GUIAS.filter((g) => !g.areas)];
const guiasDe = (lista, titulo, texto = '') => `
      <section class="guias">
        <div class="cabeca"><h2>${titulo}</h2>${texto ? `<p>${texto}</p>` : ''}</div>
        <ul>${lista.map((g) => `
          <li data-revela><a href="${casaDe(`guias/${g.caminho}`)}"><b>${g.titulo}</b><small>${g.nome}</small></a></li>`).join('')}
        </ul>
      </section>`;
const ancora = (t) => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

/** Os artigos, juntos por profissão, na ordem do menu. Primeiro os que servem a toda clínica. */
const POR_AREA = [['clinica', 'A rotina de qualquer clínica', ARTIGOS.filter((a) => !a.area)], ...PROFISSOES.map((x) => [x.id, x.nome, ARTIGOS.filter((a) => a.area === x.area)])].filter(([, , l]) => l.length);

const paginaGuias = () => {
  const corpo = `
      <section class="guias todos">
        <div class="cabeca"><h1>Guias para quem cuida de uma clínica.</h1><p>A resposta na primeira frase, e a norma ao lado para você conferir.</p></div>
        <ol>${GUIAS.map((g) => `
          <li data-revela><a href="${casaDe(`guias/${g.caminho}`)}"><span style="view-transition-name:guia-${g.caminho}">${cartaoGuia(g)}</span><h2>${g.titulo}</h2><p>${g.descricao}</p></a></li>`).join('')}
        </ol>
      </section>

      <section class="guias por-area">
        <h2>Perguntas de todo dia, por profissão</h2>
        ${POR_AREA.map(([id, nome, l]) => `
        <details id="${id}">
          <summary><h3>${nome}</h3><span>${l.length} perguntas</span></summary>
          <ul>${l.map((g) => `<li><a href="${casaDe(`guias/${g.caminho}`)}">${g.titulo}</a></li>`).join('')}</ul>
        </details>`).join('')}
      </section>
${fim('Menos papel, mais gente.', 'A sua clínica pode estar no ar ainda hoje.')}`;
  return pagina({
    onde: 'guias', titulo: 'Guias para clínicas e consultórios | Silvea', migalhas: [['Guias', 'guias']], classe: 'guias-pag', corpo,
    descricao: 'Prontuário, receita e atestado digital, Receita Saúde, vídeo, LGPD, confirmação, faltas e IA na clínica: respostas diretas, com a norma ao lado.',
    dados: [{ '@type': 'ItemList', itemListElement: [...GUIAS, ...ARTIGOS].map((g, i) => ({ '@type': 'ListItem', position: i + 1, name: g.titulo, url: inteiro(`guias/${g.caminho}`) })) }],
  });
};

const paginaGuia = (g) => {
  const onde = `guias/${g.caminho}`;
  const artigo = ARTIGOS.includes(g);
  const dia = artigo ? ESCRITO : CONFERIDO;
  // O artigo leva aos quatro seguintes da mesma profissão, em roda: assim nenhum fica sem quem aponte para ele.
  const roda = artigo ? ARTIGOS.filter((x) => x.area === g.area) : [];
  const irmas = artigo ? [1, 2, 3, 4].map((n) => roda[(roda.indexOf(g) + n) % roda.length]).filter((x, i, l) => x !== g && l.indexOf(x) === i)
    : GUIAS.filter((x) => x !== g && (!g.areas || !x.areas || x.areas.some((a) => g.areas.includes(a)))).slice(0, 4);
  const daArea = PROFISSOES.find((x) => x.area === g.area);
  const corpo = `
      <article class="guia">
        <header>
          <div>
            <p class="caminho"><a href="${casaDe('guias')}">Guias</a> / ${g.nome}</p>
            <h1>${g.titulo}</h1>
          </div>
          <div class="resposta" style="view-transition-name:guia-${g.caminho}">${artigo ? capaArtigo(g) : capaGuia(g)}<p>${g.curta}</p></div>
        </header>
        <div class="meio-guia">
          <nav aria-label="Nesta página"><h2>Nesta página</h2><ol>${g.partes.map(([t]) => `<li><a href="#${ancora(t)}">${t}</a></li>`).join('')}</ol></nav>
          <div class="texto">
${g.partes.map(([t, h]) => `            <h2 id="${ancora(t)}">${t}</h2>\n            ${h.replaceAll('{casa}', BASE)}`).join('\n')}
            <aside><p>${g.aqui}${daArea ? ` <a href="${casaDe(daArea.caminho)}">${daArea.titulo}</a>.` : ''}</p>${assinar(g.area ?? '')}</aside>
            <footer>
              ${g.fontes?.length ? `<h2 id="fontes">Fontes</h2>
              <ul>${g.fontes.map(([n, u]) => `<li><a href="${u}" rel="noreferrer" target="_blank">${n}</a></li>`).join('')}</ul>` : ''}
              <p>Escrito pela Silvea${g.fontes?.length ? ' e conferido nas fontes acima' : ''} em <time datetime="${dia}">${porExtenso(dia)}</time>.${artigo ? ' Os nomes dos exemplos são inventados.' : ''}${g.saude ? ' Esta página trata de registro e organização: avaliação e conduta são de quem atende.' : ''}${!artigo || g.fontes?.length ? ' Regra muda: antes de decidir, confirme com o seu conselho, o seu contador ou um advogado.' : ''}</p>
            </footer>
          </div>
        </div>
      </article>
${guiasDe(irmas, 'Leia também')}
${fim('Comece pela agenda de amanhã.', 'O sistema já abre na sua profissão.', g.area ?? '')}`;
  return pagina({
    onde, titulo: g.busca, descricao: g.descricao, classe: artigo ? 'guia-pag artigo' : 'guia-pag', corpo, area: g.area ?? '', guia: dia, migalhas: [['Guias', 'guias'], [g.nome, onde]],
    dados: [{
      '@type': 'Article', '@id': `${inteiro(onde)}#guia`, headline: g.titulo, description: g.descricao, abstract: g.curta, inLanguage: 'pt-BR', image: FIGURA, mainEntityOfPage: { '@id': `${inteiro(onde)}#pagina` },
      author: QUEM, publisher: QUEM, datePublished: g.saiu ?? dia, dateModified: dia, ...(g.fontes?.length ? { citation: g.fontes.map(([name, url]) => ({ '@type': 'CreativeWork', name, url })) } : {}),
    }],
  });
};

/* ---------- termos e privacidade ---------- */
/** Linha que termina em ponto e vírgula, e a última depois delas, é item de lista. */
const paragrafos = (t) => {
  const l = t.split('\n').map(e);
  const de = l.findIndex((x) => x.endsWith(';'));
  if (de < 0) return l.map((x) => `<p>${x}</p>`).join('');
  return `${l.slice(0, de).map((x) => `<p>${x}</p>`).join('')}<ul>${l.slice(de).map((x) => `<li>${x}</li>`).join('')}</ul>`;
};
const legal = ({ onde, nome, titulo, abre, resumo, papel, busca, descricao, outra }) => {
  const corpo = `
      <article class="guia">
        <header>
          <div>
            <p class="caminho">Vale desde <time datetime="${papel.versao}">${porExtenso(papel.versao)}</time></p>
            <h1>${titulo}</h1>
            <p class="abre">${abre}</p>
            ${agora('quem-somos', 'html')}
          </div>
          <div class="em-resumo"><h2>Em resumo</h2><ul>${resumo.map(([t, d]) => `<li><b>${t}</b><span>${d}</span></li>`).join('')}</ul></div>
        </header>
        <div class="meio-guia">
          <nav aria-label="Nesta página"><h2>Nesta página</h2><ol>${papel.partes.map(([t]) => `<li><a href="#${ancora(t)}">${e(t)}</a></li>`).join('')}</ol></nav>
          <div class="texto">
${papel.partes.map(([t, x]) => `            <h2 id="${ancora(t)}">${e(t)}</h2>\n            ${paragrafos(x)}`).join('\n')}
            <aside><p>${outra}</p>${conversar('Tirar uma dúvida', 'bt claro')}</aside>
          </div>
        </div>
      </article>`;
  return pagina({ onde, titulo: busca, descricao, classe: 'legal', corpo, dia: papel.versao, migalhas: [[nome, onde]] });
};
const termos = () => legal({
  onde: 'termos', nome: 'Termos de uso', titulo: 'Termos de uso', papel: TERMOS, busca: 'Termos de uso | Silvea',
  descricao: 'O contrato entre a Silvea e a clínica que assina: plano, pagamento por mês, garantia de 7 dias, cancelamento, dados e o que cabe a cada lado.',
  abre: 'O combinado entre a Silvea e a sua clínica, escrito para ler de uma vez.',
  resumo: [['Por mês, sem fidelidade', 'Você cancela em Meu plano, quando quiser.'], [`${GARANTIA} dias de garantia`, 'Não gostou, devolvemos tudo o que pagou.'], ['Os dados são da clínica', 'Saem com você, em arquivo aberto.'], ['Quem decide é o profissional', 'A Silvea organiza e sugere.']],
  outra: `Como tratamos cada dado está na <a href="${casaDe('privacidade')}">política de privacidade</a>.`,
});
const privacidade = () => legal({
  onde: 'privacidade', nome: 'Privacidade', titulo: 'Política de privacidade', papel: PRIVACIDADE, busca: 'Política de privacidade | Silvea',
  descricao: 'Que dados a Silvea coleta de quem visita o site e de quem compra, para que usa, com quem divide, por quanto tempo guarda e como você pede os seus.',
  abre: 'O que sabemos sobre você, por que sabemos e como você manda nisso.',
  resumo: [['Nada segue você no site', 'Sem anúncio, sem cookie, sem medidor de visita.'], ['O cartão não passa por aqui', 'Ele é digitado na página do Stripe.'], ['Prontuário é da clínica', 'Guardamos para ela, e não lemos.'], ['Você manda nos seus dados', 'Peça para ver, corrigir ou apagar.']],
  outra: `O contrato de quem assina está nos <a href="${casaDe('termos')}">termos de uso</a>.`,
});

/** O que não existe. Fica fora da busca e diz para onde ir. */
const naoAchei = () => pagina({
  titulo: 'Página não encontrada | Silvea', descricao: 'Esta página não existe ou mudou de endereço.', classe: 'nada',
  corpo: `
      <section class="nada-aqui">
        <h1>Esta página não existe.</h1>
        <p class="abre">O endereço pode ter mudado. Procura a sua clínica? Ela tem o próprio endereço, e o botão Entrar leva até ela.</p>
        <p class="acoes"><a class="bt" href="${BASE}">Ir para o início</a><button type="button" class="bt claro" popovertarget="pop-entrar">Entrar na clínica</button></p>
      </section>
${guiasDe(GUIAS.slice(0, 4), 'Talvez você procure')}`,
});

/** Tudo o que o site tem: o endereço e o HTML de cada página. `vivas` deixa marcados os lugares que o servidor troca pelo que está no painel. */
export function paginas(base = '/', vivas = false) {
  BASE = base;
  const todas = [
    ['', inicio()], ['assistente', assistente()], ['seguranca', seguranca()], ['planos', paginaPlanos()], ['termos', termos()], ['privacidade', privacidade()], ...SISTEMAS.map((s) => [s.caminho, sistema(s)]), ...PROFISSOES.map((p) => [p.caminho, profissao(p)]),
    ['guias', paginaGuias()], ...[...GUIAS, ...ARTIGOS].map((g) => [`guias/${g.caminho}`, paginaGuia(g)]), ['nao-achei', naoAchei()],
  ];
  return vivas ? todas : todas.map(([c, h]) => [c, semMarca(h)]);
}

/** Os arquivos que o robô procura na raiz: o mapa, a permissão e o resumo em texto para quem responde com IA. */
export function paraRobos(vivas = false) {
  const mapa = paginas().filter(([c]) => c !== 'nao-achei').map(([c]) => `  <url><loc>${inteiro(c)}</loc><lastmod>${ARTIGOS.some((a) => c === `guias/${a.caminho}`) ? ESCRITO : c.startsWith('guias/') ? CONFERIDO : c === 'termos' ? TERMOS.versao : c === 'privacidade' ? PRIVACIDADE.versao : ATUALIZADO}</lastmod></url>`);
  // Aqui não há HTML para cuidar: o valor entra como está.
  const noTexto = (t) => (vivas ? t.replace(/\{\{([a-z0-9-]+)\|/g, '{{cru:$1|') : semMarca(t));
  const item = (nome, caminho, texto) => `- [${nome}](${inteiro(caminho)}): ${texto}`;
  return {
    'sitemap.xml': `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${mapa.join('\n')}\n</urlset>\n`,
    'robots.txt': `User-agent: *\nAllow: /\nDisallow: /api/\n\nSitemap: ${DOMINIO}/sitemap.xml\n`,
    // Só para o servidor, que não o entrega a ninguém: de onde, para onde.
    'desvios.txt': DESVIOS.map(([de, para]) => `/guias/${de}/ /guias/${para}/\n`).join(''),
    // Só para o servidor também: como cada pedaço que vem do painel se escreve.
    'moldes.json': JSON.stringify(MOLDES),
    'llms.txt': noTexto(`# Silvea

> ${PERGUNTAS[0][1]}

A Silvea é brasileira e atende em português. Cada clínica tem o próprio endereço e só vê o que é dela. A assinatura é por mês, sem fidelidade, com ${GARANTIA} dias de garantia. O valor de cada plano aparece em ${inteiro('planos')}.

## O sistema

${[item('Assistente', 'assistente', PERGUNTAS[1][1]), item('Planos', 'planos', agora('planos-linha')), item('Segurança', 'seguranca', GARANTIAS.map(([t]) => t).join('; ')), item('Termos de uso', 'termos', `Assinatura por mês, garantia de ${GARANTIA} dias, cancelamento e dados`), item('Privacidade', 'privacidade', 'O que coletamos, para quê, com quem dividimos e como pedir'), ...SISTEMAS.map((s) => item(s.nome, s.caminho, s.busca[1]))].join('\n')}

## Uma Silvea para cada profissão

${PROFISSOES.map((p) => item(p.nome, p.caminho, p.busca[1])).join('\n')}

## Guias, com a norma ao lado

${GUIAS.map((g) => item(g.titulo, `guias/${g.caminho}`, g.curta)).join('\n')}

## A rotina da clínica

${ARTIGOS.map((g) => item(g.titulo, `guias/${g.caminho}`, g.descricao)).join('\n')}

## Perguntas

${PERGUNTAS.map(([q, r]) => `### ${q}\n\n${r}`).join('\n\n')}
`),
  };
}

/** Escreve tudo e devolve as entradas do Vite. */
export function geraSite(base = '/vitrine/') {
  // No Vite de desenvolvimento não há quem troque as marcas: a página sai com o texto de reserva.
  const todas = paginas(base, base === '/');
  rmSync(RAIZ, { recursive: true, force: true });
  return Object.fromEntries(todas.map(([caminho, html]) => {
    const pasta = `${RAIZ}${caminho}`;
    mkdirSync(pasta, { recursive: true });
    const arquivo = `${pasta}${caminho ? '/' : ''}index.html`;
    // O recuo só serve para quem lê o molde: sem ele, cada página pesa menos.
    writeFileSync(arquivo, html.replace(/\n\s+/g, '\n'));
    return [caminho ? `vitrine-${caminho.replace('/', '-')}` : 'vitrine', arquivo];
  }));
}
