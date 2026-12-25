'use strict';
// Tudo o que vem de fora entra por `textContent`: nome de aparelho é escrito por quem está na rede.
const tela = document.getElementById('tela');
const semMovimento = matchMedia('(prefers-reduced-motion: reduce)');
let antes = null;
let montada = '';
let testando = false;

const el = (nome, dentro, classe) => {
  const e = document.createElement(nome);
  if (classe) e.className = classe;
  if (dentro !== undefined) e.append(...(Array.isArray(dentro) ? dentro.filter(Boolean) : [dentro]));
  return e;
};
const conta = (n, um, varios) => `${n.toLocaleString('pt-BR')} ${n === 1 ? um : varios}`;
const hora = (t) => new Date(t).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
const quando = (t) => {
  const d = new Date(t);
  const hoje = d.toDateString() === new Date().toDateString();
  return hoje ? `às ${hora(t)}` : `em ${d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' })} às ${hora(t)}`;
};
const ha = (t) => {
  const m = Math.floor((Date.now() - new Date(t)) / 60000);
  if (m < 1) return 'agora há pouco';
  if (m < 60) return `há ${conta(m, 'minuto', 'minutos')}`;
  if (m < 1440) return `há ${conta(Math.floor(m / 60), 'hora', 'horas')}`;
  return `há ${conta(Math.floor(m / 1440), 'dia', 'dias')}`;
};

async function pede(caminho, corpo) {
  const r = await fetch(caminho, corpo === undefined ? {} : {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-ponte': '1' },
    body: JSON.stringify(corpo),
  });
  const v = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(v.erro?.mensagem ?? 'A Ponte não respondeu. Tente de novo.');
  return v;
}

function resumo(texto, torto) {
  const r = document.getElementById('resumo');
  if (r.textContent !== texto) r.textContent = texto;
  r.className = torto ? 'torto' : '';
}

// Parear

function telaParear(e) {
  document.getElementById('clinica').textContent = '';
  resumo(e.chave_vencida ? 'Precisa parear de novo' : 'Falta parear', true);
  if (montada === 'parear') return;
  montada = 'parear';
  const endereco = el('input');
  Object.assign(endereco, { id: 'endereco', autocomplete: 'off', spellcheck: false, placeholder: 'suaclinica.silvea.app' });
  endereco.value = e.pareado?.endereco ?? '';
  const codigo = el('input');
  Object.assign(codigo, { id: 'codigo', autocomplete: 'off', spellcheck: false, maxLength: 9 });
  codigo.setAttribute('autocapitalize', 'characters');
  const falha = el('p', '', 'falha');
  falha.hidden = true;
  falha.setAttribute('role', 'alert');
  const botao = el('button', 'Ligar esta Ponte', 'cor');
  const rotulo = (para, texto) => { const l = el('label', texto); l.htmlFor = para; return l; };
  const f = el('form', [
    el('h1', e.chave_vencida ? 'Pareie de novo' : 'Ligue este computador à clínica'),
    el('p', 'Na Silvea, abra Ligar aparelhos e peça um código. Ele vale por poucos minutos e serve uma vez.'),
    rotulo('endereco', 'Endereço da clínica'), endereco,
    rotulo('codigo', 'Código de 8 letras'), codigo,
    falha, botao,
  ], 'parear');
  f.addEventListener('submit', async (ev) => {
    ev.preventDefault();
    falha.hidden = true;
    botao.disabled = true;
    botao.textContent = 'Ligando';
    try {
      await pede('/parear', { endereco: endereco.value, codigo: codigo.value });
      await atualiza();
    } catch (x) {
      falha.textContent = x.message;
      falha.hidden = false;
      codigo.select();
    } finally {
      botao.disabled = false;
      botao.textContent = 'Ligar esta Ponte';
    }
  });
  tela.replaceChildren(f);
  (endereco.value ? codigo : endereco).focus();
}

// A travessia

function monta() {
  if (montada === 'ponte') return;
  montada = 'ponte';
  const parte = (id) => { const s = el('section', undefined, 'margem'); s.id = id; return s; };
  const travessia = el('div', [parte('aparelhos'), parte('aqui'), parte('silvea')], 'travessia');
  const testar = el('button', 'Testar tudo', 'cor');
  testar.id = 'testar';
  testar.addEventListener('click', testa);
  const passos = el('ul', undefined, 'passos');
  passos.id = 'passos';
  passos.setAttribute('aria-live', 'polite');
  const bloco = (id, ...dentro) => { const b = el('section', dentro, 'bloco'); b.id = id; return b; };
  const destino = el('section', undefined, 'destino');
  destino.id = 'destino';
  tela.replaceChildren(
    travessia, destino,
    bloco('teste', el('div', [el('h2', 'Está tudo certo?'), testar], 'topo'), passos),
    bloco('pastas'), bloco('pacs'),
    bloco('registro', el('div', el('h2', 'O que aconteceu'), 'topo'), el('ul', undefined, 'registro')),
  );
}

/** Redesenha só quando mudou: quem está lendo ou selecionando não perde o lugar. */
function troca(id, chave, faz) {
  const alvo = document.getElementById(id);
  const c = JSON.stringify(chave);
  if (alvo.dataset.chave === c) return alvo;
  alvo.dataset.chave = c;
  alvo.replaceChildren(...faz().filter(Boolean));
  return alvo;
}

function linhaDoAparelho(a) {
  const nome = a.nome || a.ae || 'Sem nome';
  const etiqueta = a.situacao === 'espera' ? el('span', 'Quer entrar', 'etiqueta agora')
    : a.erro ? el('span', 'Veja', 'etiqueta torta') : null;
  const li = el('li', [el('strong', nome), ' ', etiqueta]);
  if (etiqueta) etiqueta.style.display = 'inline-block';
  if (a.erro) li.append(el('span', a.erro));
  else if (a.situacao === 'nunca_visto') li.append(el('span', 'Ainda não procurou a Ponte.'));
  else if (a.situacao === 'espera') li.append(el('span', 'Aceite na Silvea, em Ligar aparelhos.'));
  const partes = [a.ip, a.recebidos ? conta(a.recebidos, 'imagem', 'imagens') : '', a.visto_em ? `visto ${ha(a.visto_em)}` : ''];
  li.append(el('span', partes.filter(Boolean).join(', ')));
  return li;
}

function telaPonte(e) {
  monta();
  document.getElementById('clinica').textContent = e.pareado.clinica;
  const querem = e.aparelhos.filter((a) => a.situacao === 'espera').length;
  const tortos = e.aparelhos.filter((a) => a.situacao !== 'espera' && a.erro).length;
  const semSilvea = !e.ligada;
  if (!e.certo_em && !e.erro) resumo('Procurando a Silvea', false);
  else if (semSilvea) resumo(`Sem a Silvea ${e.caiu_em ? `desde ${hora(e.caiu_em)}` : ''}`, true);
  else if (e.escuta_erro) resumo('A porta dos aparelhos não abriu', true);
  else if (querem) resumo(conta(querem, 'aparelho quer entrar', 'aparelhos querem entrar'), true);
  else if (tortos) resumo(conta(tortos, 'aparelho pede atenção', 'aparelhos pedem atenção'), true);
  else resumo('Tudo ligado', false);

  const minuto = Math.floor(Date.now() / 60000);
  const recentes = e.aparelhos.some((a) => a.situacao === 'aceito' && !a.erro);
  const a = troca('aparelhos', [e.aparelhos, minuto], () => [
    el('h2', 'Aparelhos'),
    e.aparelhos.length ? null : el('p', 'Nenhum ainda. Digite no aparelho o destino que está abaixo e mande um teste.'),
    e.aparelhos.length ? el('ul', e.aparelhos.map(linhaDoAparelho), 'lista') : null,
  ]);
  a.className = `margem ${recentes ? 'viva cheia' : ''} ${e.escuta_erro ? 'caida' : ''}`;

  const f = e.fila;
  const aqui = troca('aqui', [f, e.escuta_erro, semSilvea, e.lista, minuto], () => [
    el('h2', 'Este computador'),
    el('p', f.esperando ? String(f.esperando) : 'Nada esperando', f.esperando ? 'grande' : ''),
    f.esperando ? el('p', semSilvea
      ? `${f.esperando === 1 ? 'arquivo espera' : 'arquivos esperam'} aqui. Nada se perde: saem sozinhos quando a Silvea responder.`
      : `${f.esperando === 1 ? 'arquivo saindo' : 'arquivos saindo'}. O mais antigo chegou ${ha(f.mais_velha_em)}.`) : null,
    e.escuta_erro ? el('p', e.escuta_erro, 'torto') : null,
    el('ul', [
      e.lista
        ? el('li', [`${conta(e.lista.quantos, 'paciente', 'pacientes')} na lista de hoje`,
          el('span', `Conferida ${quando(e.lista.conferida_em)}${semSilvea ? '. Os aparelhos continuam recebendo esta.' : ''}`)])
        : el('li', ['A lista de hoje ainda não veio', el('span', 'Os aparelhos esperam por ela para mostrar os pacientes.')]),
      f.recusados ? recusados(f.recusados) : null,
    ], 'lista'),
  ]);
  aqui.className = `margem viva ${semSilvea ? 'caida' : 'cheia'}`;

  const torto = Math.abs(e.relogio_s) >= 180;
  const s = troca('silvea', [semSilvea, e.erro, e.certo_em && minuto, e.enviados, torto], () => [
    el('h2', 'Silvea'),
    semSilvea && e.erro ? el('p', e.erro, 'torto') : null,
    semSilvea && !e.erro ? el('p', 'Procurando') : null,
    semSilvea ? null : el('p', `Ligada. Falou ${ha(e.certo_em)}.`),
    el('ul', [
      el('li', [conta(e.enviados, 'arquivo entregue', 'arquivos entregues'),
        el('span', e.ultimo_envio ? `O último ${quando(e.ultimo_envio)}` : 'Desde que a Ponte ligou')]),
      torto ? el('li', [el('strong', 'Acerte o relógio'), el('span', `Este computador está ${Math.abs(Math.round(e.relogio_s / 60))} minutos ${e.relogio_s > 0 ? 'adiantado' : 'atrasado'}.`)]) : null,
    ], 'lista'),
  ]);
  s.className = `margem ${semSilvea ? 'torta' : 'viva'}`;

  const d = troca('destino', [e.escuta], () => e.escuta ? [
    el('div', [el('div', [el('h2', 'O que digitar no aparelho'), el('p', 'No menu de rede dele, em destino, servidor ou DICOM.')])]),
    el('dl', [['Nome (AE title)', e.escuta.ae], ['Endereço', e.escuta.ip], ['Porta', String(e.escuta.porta)]]
      .map(([t, v]) => el('div', [el('dt', t), el('dd', v)]))),
  ] : []);
  d.hidden = !e.escuta;

  const p = troca('pastas', e.pastas, () => e.pastas.length ? [
    el('div', el('h2', 'Pastas vigiadas'), 'topo'),
    el('ul', e.pastas.map(linhaDaPasta), 'passos'),
  ] : []);
  p.hidden = !e.pastas.length;

  const x = troca('pacs', e.pacs, () => e.pacs.length ? [
    el('div', el('h2', 'Cópia para o PACS'), 'topo'),
    el('ul', e.pacs.map((c) => el('li', [
      el('strong', c.nome),
      el('p', c.erro ?? (c.certo ? 'Recebendo as cópias.' : 'Ainda não recebeu nenhuma.'), c.erro ? 'torto' : ''),
      c.esperando ? el('span', conta(c.esperando, 'esperando', 'esperando'), 'etiqueta') : el('span'),
    ])), 'passos'),
  ] : []);
  x.hidden = !e.pacs.length;

  const r = document.querySelector('#registro .registro');
  const linhas = e.registro.slice(0, 30);
  const chave = JSON.stringify(linhas);
  if (r.dataset.chave !== chave) {
    r.dataset.chave = chave;
    r.replaceChildren(...linhas.map((l) => {
      const t = el('time', new Date(l.quando).toLocaleTimeString('pt-BR'));
      t.dateTime = l.quando;
      return el('li', [t, el('span', l.vezes > 1 ? `${l.texto} (${l.vezes} vezes)` : l.texto, l.peso === 'atencao' ? 'torto' : '')]);
    }));
  }

  if (antes) {
    const soma = (v) => v.aparelhos.reduce((n, i) => n + i.recebidos, 0);
    if (soma(e) > soma(antes)) pinga('aparelhos');
    if (e.enviados > antes.enviados) pinga('aqui');
  }
  antes = e;
}

function recusados(n) {
  const b = el('button', 'Mandar de novo');
  b.addEventListener('click', async () => {
    b.disabled = true;
    try { await pede('/recusados', null); } catch (x) { b.textContent = x.message; return; }
    atualiza();
  });
  const texto = `${conta(n, 'arquivo recusado', 'arquivos recusados')} pela Silvea`;
  return el('li', [el('strong', texto), el('span', 'Continuam guardados neste computador, com o motivo.'), b]);
}

function linhaDaPasta(p) {
  const b = el('button', p.permitida ? 'Parar de olhar' : 'Permitir');
  b.addEventListener('click', async () => {
    b.disabled = true;
    try { await pede('/pasta', { id: p.id, permitir: !p.permitida }); await atualiza(); } catch (x) { b.textContent = x.message; }
  });
  const texto = p.erro ?? (p.permitida
    ? p.enviados ? `Olhando. ${conta(p.enviados, 'arquivo', 'arquivos')} desde que a Ponte ligou.` : 'Olhando. Nenhum arquivo novo desde que a Ponte ligou.'
    : 'A clínica pediu na Silvea. A Ponte só lê depois que alguém permite aqui, neste computador.');
  return el('li', [el('strong', p.caminho), el('p', texto, p.erro ? 'torto' : ''), b]);
}

/** A gota atravessa o trecho por onde a imagem passou. */
function pinga(id) {
  const trecho = document.getElementById(id);
  if (semMovimento.matches || !trecho || trecho.querySelector('.gota')) return;
  const g = el('div', undefined, 'gota');
  trecho.append(g);
  const emPe = matchMedia('(max-width: 760px)').matches;
  const ate = emPe ? `translateY(${trecho.offsetHeight - 4}px)` : `translateX(${trecho.offsetWidth - 6}px)`;
  g.animate(
    [{ transform: 'none', opacity: 0 }, { opacity: 1, offset: 0.12 }, { opacity: 1, offset: 0.86 }, { transform: ate, opacity: 0 }],
    { duration: 1100, easing: 'cubic-bezier(.22,1,.36,1)' },
  ).finished.finally(() => g.remove());
}

async function testa() {
  if (testando) return;
  testando = true;
  const b = document.getElementById('testar');
  const lista = document.getElementById('passos');
  b.disabled = true;
  b.textContent = 'Testando';
  try {
    const passos = await pede('/testar', null);
    lista.replaceChildren(...passos.map((p, n) => {
      const li = el('li', [el('strong', p.nome), el('p', p.texto), el('span', p.certo ? 'Certo' : 'Veja', `etiqueta ${p.certo ? '' : 'torta'}`)]);
      li.style.setProperty('--n', n);
      return li;
    }));
  } catch (x) {
    lista.replaceChildren(el('li', [el('strong', 'O teste parou'), el('p', x.message)]));
  } finally {
    testando = false;
    b.disabled = false;
    b.textContent = 'Testar de novo';
  }
  atualiza();
}

async function atualiza() {
  try {
    const e = await pede('/estado');
    if (!e.pareado || e.chave_vencida) telaParear(e);
    else telaPonte(e);
    tela.removeAttribute('aria-busy');
  } catch {
    resumo('A Ponte está desligada neste computador', true);
  }
}
atualiza();
setInterval(() => { if (!document.hidden) atualiza(); }, 2000);
document.addEventListener('visibilitychange', () => { if (!document.hidden) atualiza(); });
