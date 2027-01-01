// As capas dos e-mails: foto da natureza e, em cima, um pedaço da tela da Silvea. Grava em web/public/correio.
// node ferramentas/correio.js [nome...]   precisa de Playwright e de ffmpeg (o GIF).
//
// Trocar uma capa: mude o desenho aqui, rode com um nome novo e troque a linha dela em plataforma/src/cartas.rs. O arquivo
// de antes fica: carta que já chegou continua pedindo por ele. A imagem é a mesma para todo mundo, então nela não entra
// dia, hora, valor, nome nem código. O GIF toca uma vez, e o primeiro quadro já é a cena inteira: há programa que só mostra ele.
const { chromium } = require('playwright'); const fs = require('fs'); const os = require('os'); const path = require('path');
const { execFileSync } = require('child_process');
const web = (...p) => path.join(__dirname, '../web', ...p);
const dado = (tipo, ...p) => `data:${tipo};base64,${fs.readFileSync(web(...p)).toString('base64')}`;
const SAI = web('public/correio');
const L = 600, A = 300;

const gota = (t) => `<svg width="${t}" height="${t}" viewBox="3 6.4 40 40" style="display:block;flex:none"><g transform="rotate(42 24 26)"><path fill="#F9B52B" d="M24 2C24 2 41 17.5 41 29.5A17 17 0 0 1 7 29.5C7 17.5 24 2 24 2Z"/><path d="M24 0C24 11 14.5 14 16 22.5S31 29 31.5 37C31.8 41.5 28 45 25 48" fill="none" stroke="#fff" stroke-width="4.4"/></g></svg>`;
const certo = (t) => `<div class="v" style="width:${t}px;height:${t}px"><svg width="${t * 0.56}" height="${t * 0.56}" viewBox="0 0 20 20"><path d="M4.5 10.5l3.7 3.8 7.4-8.2" fill="none" stroke="#1D1608" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg></div>`;
const janela = (x, y, w, h, meio, mais = '') => `<div class="j" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px;${mais}">${meio}</div>`;
const topo = (t, d = gota(28)) => `<div class="l e" style="margin-bottom:13px"><b style="font-size:20px">${t}</b>${d}</div>`;
const barra = (w, cor = '#DCDCD9', h = 9) => `<i style="display:block;width:${w}px;height:${h}px;border-radius:9px;background:${cor}"></i>`;
const barras = (...l) => l.map((w) => barra(w)).join('');
const selo = (t) => `<span class="t am">${t}</span>`;
const linhas = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('');

const senha = (n) => janela(120, 96, 360, 260, `${topo('Senha nova')}<div class="c l on" style="gap:7px">${'<i class="pt"></i>'.repeat(n)}<i style="width:2px;height:22px;background:#F2A60F"></i></div>
  <div class="l" style="gap:7px;margin-top:14px">${[2, 4, 6, 8].map((q) => `<i style="width:73.7px;height:7px;border-radius:9px;background:${n >= q ? '#F9B52B' : '#ECECEA'}"></i>`).join('')}</div><div class="s" style="margin-top:12px">${n > 7 ? 'Senha forte' : 'Continue'}</div>`);
const codigo = () => janela(105, 96, 390, 260, `${topo('Confirme o seu e-mail')}<div class="l" style="gap:7px;margin:6px 0 16px">${['•', '•', '•', '', '', ''].map((d, i) => `<div class="c ${i === 3 ? 'on' : ''}" style="width:52px;height:64px;padding:0;display:grid;place-items:center;font-size:30px">${d}</div>`).join('')}</div><div class="s">Seis números, uma vez só</div>`);
const teste = () => `${janela(60, 60, 206, 112, `<div class="l">${gota(36)}<b style="font-size:21px">Silvea</b></div><div class="s" style="margin-top:12px">Saiu daqui</div>`)}${janela(334, 130, 206, 112, `<div class="l">${certo(36)}<b style="font-size:21px">Chegou</b></div><div class="s" style="margin-top:12px">Na sua caixa</div>`)}
  <svg style="position:absolute;left:0;top:0" width="600" height="300"><path d="M276 104C342 96 274 194 322 190" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-dasharray="1 11"/></svg>`;

// Da conta e da clínica.
const boas = () => janela(105, 58, 390, 290, topo('Primeiros passos') + ['Clínica aberta', 'Horários e serviços', 'Primeiro horário marcado'].map((t, i) => `<div class="l ${i ? 'r' : ''}" style="height:56px;gap:14px;${i ? 'color:#54565A' : 'font-weight:650'}">${i ? '<div style="width:32px;height:32px;border-radius:99px;border:2px solid #DCDCD9"></div>' : certo(32)}<span>${t}</span></div>`).join(''));
// Os primeiros dias: o passo que falta, a consulta de ensaio e o calendário enchendo.
const continuar = () => janela(90, 62, 420, 286, topo('Primeiro dia', selo('Falta pouco')) + [1, 1, 0].map((ok, i) => `<div class="l ${i ? 'r' : ''}" style="height:58px;gap:14px">${ok ? certo(32) : '<div style="width:32px;height:32px;border-radius:99px;border:3px solid #F9B52B;box-shadow:0 0 0 5px rgb(249 181 43/.25)"></div>'}${barra([190, 150, 220][i], ok ? '#DCDCD9' : '#17181A', 11)}${ok ? '' : '<span class="cont">Continuar</span>'}</div>`).join(''));
const ensaio = () => janela(70, 60, 460, 288, `${topo('Consulta de ensaio', selo('Ensaio'))}<div class="l" style="gap:0;margin:4px 0 20px">${['Chegar', 'Escrever', 'Receitar', 'Receber'].map((t, i) => `<div style="flex:1;display:grid;justify-items:center;gap:8px;position:relative">${i ? `<i style="position:absolute;right:50%;top:15px;width:100%;height:3px;background:${i < 3 ? '#F9B52B' : '#DCDCD9'}"></i>` : ''}<span style="position:relative;z-index:1">${i < 2 ? certo(32) : `<div style="width:32px;height:32px;border-radius:99px;background:#fff;border:3px solid ${i === 2 ? '#F9B52B' : '#DCDCD9'}"></div>`}</span><span class="s" style="font-size:15px">${t}</span></div>`).join('')}</div>${[300, 360, 240].map((w) => `<div style="margin-top:14px">${barra(w)}</div>`).join('')}`);
const dias = (titulo, tag, n, cheios) => janela(110, 60, 380, 296, `${topo(titulo, selo(tag))}<div style="display:grid;grid-template-columns:repeat(7,1fr);gap:8px;margin-top:4px">${linhas(n, (i) => `<div style="height:${n > 7 ? 38 : 150}px;border-radius:9px;background:#F5F5F4;padding:${n > 7 ? 0 : 6}px;display:grid;gap:5px;align-content:end">${n > 7 ? (cheios(i) ? '<i style="height:38px;border-radius:9px;background:#F9B52B"></i>' : '') : linhas(cheios(i), (k) => `<i style="height:${18 + ((i + k) % 3) * 6}px;border-radius:6px;background:${k % 3 ? '#FFE2A3' : '#F9B52B'}"></i>`)}</div>`)}</div>`);
const equipe = () => janela(120, 76, 360, 162, `${topo('Equipe', selo('Convite'))}<div class="l" style="gap:0">${['#2F6BD0', '#C0366F', '#6A55C8'].map((c) => `<div style="width:74px;height:74px;border-radius:99px;background:color-mix(in srgb,${c} 16%,#fff);border:4px solid #fff;margin-right:-12px;display:grid;place-items:center"><svg width="38" height="38" viewBox="-12 -12 24 24" fill="${c}"><circle cy="-5" r="6"/><path d="M-11 11a11 9.5 0 0 1 22 0z"/></svg></div>`).join('')}
  <div style="width:86px;height:86px;border-radius:99px;background:#F9B52B;border:4px solid #fff;display:grid;place-items:center;font-weight:680;font-size:19px;color:#1D1608">Você</div></div>`);
const trocada = () => janela(120, 84, 360, 260, `<div class="l" style="gap:16px;margin-bottom:18px">${certo(52)}<div><b style="font-size:21px">Senha trocada</b><div class="s">A de antes não abre mais</div></div></div><div class="c l" style="gap:7px">${'<i class="pt"></i>'.repeat(10)}</div><div class="c" style="margin-top:14px;background:#F5F5F4;border-color:#F5F5F4"></div>`);
const email = () => janela(110, 66, 380, 280, `${topo('E-mail da conta')}<div class="c l" style="color:#6C6E72;background:#F5F5F4;border-color:#F5F5F4;text-decoration:line-through">antes@exemplo.com.br</div><div class="c l on" style="margin-top:12px">agora@exemplo.com.br</div><div class="s" style="margin-top:14px">Já vale para entrar</div>`);
const aparelho = () => `<div class="j" style="left:96px;top:56px;width:300px;height:190px;padding:0;border-radius:14px 14px 0 0;border:9px solid #17181A;border-bottom-width:12px;display:grid;place-items:center">${gota(64)}</div><div style="position:absolute;left:66px;top:246px;width:360px;height:13px;border-radius:3px 3px 14px 14px;background:#DCDCD9;box-shadow:0 18px 26px -6px rgb(20 20 22/.4)"></div>
  ${janela(330, 108, 214, 118, `${selo('Entrou agora')}<div style="margin-top:15px"><b style="font-size:22px">Aparelho novo</b></div>`)}`;
const fator = (on) => {
  const cor = on ? '#F9B52B' : '#DCDCD9';
  return `<div class="j" style="left:112px;top:36px;width:172px;height:300px;border-radius:32px;border:8px solid #17181A;padding:48px 14px 0;text-align:center"><div class="s">Seu código</div><div style="font-size:29px;font-weight:650;margin:6px 0 16px;letter-spacing:.02em">••• •••</div>${barra(128, '#ECECEA', 8)}<div style="margin-top:-8px">${barra(84, cor, 8)}</div></div>
  ${janela(312, 86, 200, 128, `<b style="font-size:21px">Dois passos</b><div class="l e" style="margin-top:14px"><span style="color:#6C6E72">${on ? 'Ligado' : 'Desligado'}</span><div style="width:62px;height:36px;border-radius:99px;background:${cor};padding:4px"><i style="display:block;width:28px;height:28px;border-radius:99px;background:#fff;margin-left:${on ? 26 : 0}px"></i></div></div>`)}`;
};
const abrir = () => janela(70, 72, 460, 280, `${topo('Qual é a sua profissão?')}<div style="display:grid;grid-template-columns:1fr 1fr 1fr;gap:10px">${['Odontologia', 'Psicologia', 'Nutrição', 'Veterinária', 'Estética', 'Medicina', 'Fisioterapia', 'Fono', 'Podologia'].map((t, i) => `<div class="c" style="height:50px;padding:0;display:grid;place-items:center;${i === 1 ? 'background:#F9B52B;border-color:#F9B52B;color:#1D1608;font-weight:650' : ''}">${t}</div>`).join('')}</div>`);
// Clínica montada, com uma peça só por encaixar. Nada aqui diz que já foi pago.
const falta = () => `${janela(80, 48, 440, 206, `${topo('Sua clínica')}<div style="display:grid;grid-template-columns:1fr 1fr;gap:10px">${['Clínica criada', 'Endereço', 'Seu acesso'].map((t) => `<div class="l" style="height:56px;padding:0 12px;border-radius:12px;background:#F5F5F4">${certo(28)}<span>${t}</span></div>`).join('')}<div style="height:56px;border-radius:12px;border:2px dashed #B9B9B5"></div></div>`)}
  <div class="j l" style="left:318px;top:190px;width:216px;height:66px;padding:0 16px;border-radius:14px;transform:rotate(-4deg);border:2.5px solid #F9B52B"><div style="width:28px;height:28px;border-radius:99px;border:2px solid #DCDCD9;flex:none"></div><div><b style="font-size:19px">Pagamento</b><div class="s" style="font-size:15px">Só falta este</div></div></div>`;
// O endereço no alto do navegador e, atrás dele, a porta da clínica aberta.
const porta = () => janela(80, 44, 440, 300, `<div class="l" style="height:62px;padding:0 16px;gap:10px;border-bottom:1px solid #ECECEA">${'<i style="width:11px;height:11px;border-radius:99px;background:#DCDCD9"></i>'.repeat(3)}<div class="c l on" style="flex:1;height:40px;margin-left:6px;gap:9px;border-radius:99px">${gota(20)}<b style="font-size:18px">sua-clinica</b>${barra(84, '#DCDCD9', 8)}</div></div>
  <div style="position:absolute;left:0;right:0;top:62px;bottom:0;background:#F8F8F7"><div style="position:absolute;left:0;right:0;top:176px;bottom:0;background:#ECECEA"></div>
  <svg style="position:absolute;left:0;top:0" width="440" height="238" viewBox="0 0 440 238"><path d="M166 176H274L330 238H110Z" fill="#FFE3A3"/><path d="M158 176V84a62 62 0 0 1 124 0V176Z" fill="#fff" stroke="#DCDCD9" stroke-width="2"/><path d="M168 176V84a52 52 0 0 1 104 0V176Z" fill="#F9B52B"/><path d="M168 176V84C168 58 186 34 214 33L142 46C126 52 118 74 118 98V200Z" fill="#fff" stroke="#DCDCD9" stroke-width="2" stroke-linejoin="round"/><circle cx="156" cy="124" r="5" fill="#17181A"/></svg></div>`, 'padding:0;overflow:hidden');
const ajuda = () => `<div class="j" style="left:266px;top:46px;width:250px;padding:20px;background:#F9B52B;border-radius:18px 18px 5px 18px;display:grid;gap:10px">${barra(204, '#1D1608')}${barra(140, '#1D1608')}</div>
  <div class="j l" style="left:84px;top:132px;width:360px;padding:20px;border-radius:18px 18px 18px 5px;align-items:flex-start;gap:14px">${gota(36)}<div><b style="font-size:20px">Resposta da Silvea</b><div style="display:grid;gap:10px;margin-top:14px">${barras(250, 206, 132)}</div></div></div>`;
const plano = () => {
  const lado = (x) => janela(x, 92, 170, 230, `${barra(84, '#DCDCD9', 13)}<div style="display:grid;gap:14px;margin-top:30px">${[122, 92, 108].map((w) => barra(w, '#ECECEA')).join('')}</div>`);
  return `${lado(54)}${lado(376)}${janela(196, 52, 208, 280, `${selo('Agora')}<div style="margin:14px 0 18px"><b style="font-size:25px">Plano novo</b></div>${[112, 84, 100].map((w) => `<div class="l" style="gap:10px;margin-top:13px">${certo(22)}${barra(w)}</div>`).join('')}`, 'box-shadow:0 0 0 3px #F9B52B,0 24px 44px -8px rgb(20 20 22/.4)')}`;
};
const vence = () => janela(120, 62, 360, 300, `${topo('Mensalidade', selo('Vence em breve'))}<div style="display:grid;grid-template-columns:repeat(7,1fr);gap:7px">${linhas(28, (n) => `<div style="height:36px;border-radius:9px;background:${n === 9 ? '#F9B52B' : '#F5F5F4'}"></div>`)}</div>`);
const situacao = (ok) => janela(80, 78, 440, 144, `${topo('Situação da Silvea', ok ? selo('De volta') : '<span class="t" style="background:#FDF1EA;color:#A5430B">Instável</span>')}<div class="l" style="gap:4px;margin-top:8px">${linhas(32, (n) => `<i style="flex:1;height:52px;border-radius:4px;background:${n >= (ok ? 24 : 29) && n < (ok ? 27 : 32) ? '#A5430B' : '#DCDCD9'}"></i>`)}</div>`);

// Do paciente: a semana, com o horário no lugar. `antes` deixa o vão de onde ele saiu, e `fim` risca.
const agenda = (tag, onde, { antes, fim } = {}) => {
  const vaga = ([c, l]) => `position:absolute;left:${22 + c * 89}px;top:${58 + l * 55}px;width:80px;height:46px;border-radius:9px`;
  const cartao = (q, cor, tinta, mais) => `<div style="${vaga(q)};background:${cor};padding:12px 11px;display:grid;gap:6px;align-content:start;${mais}">${barra(50, tinta, 8)}${barra(32, tinta, 7)}</div>`;
  return janela(58, 60, 484, 300, `${topo('Agenda', tag)}${linhas(20, (n) => `<i style="${vaga([n % 5, Math.floor(n / 5)])};background:#F5F5F4"></i>`)}
    ${antes ? cartao(antes, '#fff', '#DCDCD9', 'border:2px dashed #C9C9C5;padding:10px 9px') : ''}${fim ? cartao(onde, '#E4E4E1', '#A9A9A5', '') : cartao(onde, '#F9B52B', '#1D1608', 'box-shadow:0 6px 14px rgb(20 20 22/.22)')}
    ${fim ? `<svg style="${vaga(onde)}" width="80" height="46"><path d="M8 38L72 8" stroke="#54565A" stroke-width="3" stroke-linecap="round"/></svg>` : ''}`, fim ? 'box-shadow:0 10px 24px -10px rgb(20 20 22/.22)' : '');
};
const papel = () => `${[-8, 8].map((g) => janela(190, 46, 220, 290, '', `border-radius:12px;transform:rotate(${g}deg);transform-origin:50% 100%;background:#F1F1EF`)).join('')}
  ${janela(190, 42, 220, 290, `<div class="l e" style="margin-bottom:12px">${barra(96, '#17181A', 12)}${gota(28)}</div>${[176, 160, 176, 110].map((w) => `<div style="margin-top:14px">${barra(w)}</div>`).join('')}`)}<div style="position:absolute;left:374px;top:172px;border-radius:99px;box-shadow:0 0 0 5px #fff,0 12px 24px rgb(20 20 22/.3)">${certo(62)}</div>`;
const recibo = () => `<div style="position:absolute;left:150px;top:44px;width:300px;height:212px;filter:drop-shadow(0 18px 24px rgb(20 20 22/.32))"><div style="height:100%;border-radius:18px 18px 0 0;background:radial-gradient(circle at 10px 100%,transparent 6.5px,#fff 7px) 0 0/20px 100%;padding:22px 24px">${topo('Recibo', certo(36))}<div class="l" style="margin:12px 0 22px"><b style="font-size:26px;color:#6C6E72">R$</b>${barra(150, '#17181A', 24)}</div><div class="l e r" style="padding-top:18px">${barra(80)}${barra(56)}</div></div></div>`;

// Arquivo: a luz, de web/src/assistente/fundos, e a cena. Assunto sério não leva foto, como manda a IDENTIDADE: fica o cinza. No GIF, cada quadro com o tempo dele em segundos.
const CAPAS = {
  'senha.gif': ['luz', [[senha(9), 1.6], ...Array.from({ length: 9 }, (_, n) => [senha(n), 0.16]), [senha(9), 3]]],
  'codigo.jpg': ['luz', codigo()],
  'teste.jpg': ['nuvem', teste()],
  'boas-vindas.jpg': ['mar', boas()],
  'continuar.jpg': ['mar', continuar()],
  'ensaio.jpg': ['nuvem', ensaio()],
  'semana.jpg': ['serra', dias('A semana', 'Sete dias', 7, (i) => [2, 3, 2, 4, 3, 1, 0][i])],
  'mes.jpg': ['praia', dias('O mês', 'Trinta dias', 28, (i) => i % 7 < 5 && i % 9 !== 4)],
  'equipe.jpg': ['lago', equipe()],
  'senha-trocada.jpg': ['luz', trocada()],
  'email-trocado.jpg': ['nuvem', email()],
  'aparelho.jpg': ['nuvem', aparelho()],
  'dois-passos.jpg': ['nuvem', fator(true)],
  'um-passo.jpg': [null, fator(false)],
  'abrir.jpg': ['mar', abrir()],
  'falta-pagar.jpg': ['mar', falta()],
  'endereco.jpg': ['lago', porta()],
  'ajuda.jpg': ['lago', ajuda()],
  'plano.jpg': ['serra', plano()],
  'vencimento.jpg': ['praia', vence()],
  'instavel.jpg': [null, situacao(false)],
  'de-volta.jpg': ['serra', situacao(true)],
  'marcada.jpg': ['mar', agenda(selo('Marcado'), [2, 1])],
  'lembrete.jpg': ['mar', agenda(selo('Está chegando'), [1, 1])],
  'remarcada.jpg': ['mar', agenda(selo('Mudou'), [3, 2], { antes: [1, 0] })],
  'cancelada.jpg': [null, agenda('<span class="t">Cancelado</span>', [2, 1], { fim: true })],
  'documento.jpg': ['luz', papel()],
  'recibo.jpg': ['praia', recibo()],
};

const pagina = (luz, meio) => `<!doctype html><meta charset="utf-8"><style>
  @font-face{font-family:Inter;src:url(${dado('font/woff2', 'src/fontes/inter.woff2')});font-weight:400 700}
  *{box-sizing:border-box;margin:0}body{position:relative;width:${L}px;height:${A}px;overflow:hidden;font:500 17px/1.3 Inter;color:#17181A;-webkit-font-smoothing:antialiased;background:${luz ? `url(${dado('image/avif', `src/assistente/fundos/${luz}.avif`)}) 50% 60%/cover` : '#ECECEA'}}
  .j{position:absolute;padding:20px 22px;background:#fff;border-radius:18px;box-shadow:0 22px 44px -10px rgb(20 20 22/.34),0 3px 10px rgb(20 20 22/.10)}
  b{font-weight:650;letter-spacing:-.02em}.s{color:#6C6E72;font-size:16px}.l{display:flex;align-items:center;gap:12px}.e{justify-content:space-between}
  .c{border:1.5px solid #DCDCD9;border-radius:10px;height:46px;padding:0 14px}.on{border-color:#17181A;box-shadow:0 0 0 4px rgb(249 181 43/.38)}
  .t{background:#F5F5F4;border-radius:8px;padding:4px 10px;font-size:15px;color:#45474B;font-weight:600;white-space:nowrap}.am{background:#FFF1CF;color:#1D1608}.r{border-top:1px solid #ECECEA}
  .cont{margin-left:auto;background:#F9B52B;border-radius:10px;padding:8px 14px;font-weight:650;font-size:16px}
  .pt{width:10px;height:10px;border-radius:9px;background:#17181A}.v{border-radius:99px;background:#F9B52B;display:grid;place-items:center;flex:none}
</style>${meio}`;

(async () => {
  const quais = process.argv.length > 2 ? process.argv.slice(2) : ['gota.png', ...Object.keys(CAPAS)];
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'correio-'));
  const b = await chromium.launch({ executablePath: process.env.NAVEGADOR || undefined });
  const foto = async (html, dpr, w, h, mais) => {
    const p = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: dpr });
    await p.setContent(html); await p.evaluate(() => document.fonts.ready); await p.waitForTimeout(120);
    await p.screenshot(mais); await p.close();
  };
  fs.mkdirSync(SAI, { recursive: true });
  for (const nome of quais) {
    const saida = path.join(SAI, nome);
    if (nome === 'gota.png') {
      await foto(`<style>body{margin:0}</style>${gota(96)}`, 1.5, 96, 96, { path: saida, omitBackground: true });
      continue;
    }
    const [luz, cena] = CAPAS[nome];
    if (!nome.endsWith('.gif')) {
      await foto(pagina(luz, cena), 2, L, A, { path: saida, type: 'jpeg', quality: 72 });
      continue;
    }
    let lista = '';
    for (const [i, [quadro, tempo]] of cena.entries()) {
      const f = path.join(tmp, `${i}.png`);
      await foto(pagina(luz, quadro), 1.5, L, A, { path: f });
      lista += `file '${f}'\nduration ${tempo}\n`;
    }
    fs.writeFileSync(path.join(tmp, 'lista.txt'), lista);
    execFileSync('ffmpeg', ['-loglevel', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', path.join(tmp, 'lista.txt'), '-vf', 'split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle', '-fps_mode', 'passthrough', '-loop', '-1', saida]);
  }
  await b.close(); fs.rmSync(tmp, { recursive: true, force: true });
  for (const n of quais) console.log(n, Math.round(fs.statSync(path.join(SAI, n)).size / 1024), 'KB');
})();
