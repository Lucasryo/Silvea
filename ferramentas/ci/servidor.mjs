// O servidor, lido como texto. Quem pode o quê e o que volta atrás têm teste em Rust (`silvea/src/muros.rs`,
// `silvea/src/cobertura.rs`, `nucleo/tests/isolamento.rs`); aqui fica o que nenhum teste vê.
import { linhaDe, menos, semComentario, semTestes } from './arvore.mjs';

const EU = 'ferramentas/ci/servidor.mjs';
const FONTE = /^servidor\/(?:crates\/([a-z]+)|(silvea))\/src\/.+\.rs$/;
/** Os fontes que vão para o ar: módulo que só existe em teste não conta. */
const fontes = (a) => {
  const deTeste = new Set();
  for (const f of a.acha(FONTE)) {
    for (const m of a.le(f).matchAll(/#\[cfg\(test\)\]\s*mod (\w+);/g)) {
      const pasta = /\/(lib|main|mod)\.rs$/.test(f) ? f.replace(/\/\w+\.rs$/, '') : f.replace(/\.rs$/, '');
      deTeste.add(`${pasta}/${m[1]}.rs`);
    }
  }
  return a.acha(FONTE).filter((f) => !deTeste.has(f));
};
const fecha = (t, i, abre = '(', fim = ')') => {
  for (let n = 0; i < t.length; i++) {
    if (t[i] === abre) n++;
    else if (t[i] === fim && --n === 0) return i;
  }
  return t.length;
};

/** Cada `.route("...", get(a).post(b))` do servidor. */
function rotas(a) {
  const l = [];
  for (const f of fontes(a)) {
    const t = semComentario(semTestes(a.le(f)));
    for (const m of t.matchAll(/\.route\(\s*"([^"]+)"/g)) {
      const dentro = t.slice(m.index, fecha(t, m.index + 6));
      const quem = [...dentro.matchAll(/\b(get|post|put|patch|delete)\(\s*([\w:]+)/g)].map((h) => ({ verbo: h[1].toUpperCase(), funcao: h[2] }));
      l.push({ arquivo: f, linha: linhaDe(t, m.index), area: f.match(FONTE)[1] ?? 'silvea', caminho: m[1], quem });
    }
  }
  return l;
}

const FORA_DO_CONTRATO = {
  '/atende': 'só o Caddy pergunta, de dentro da rede; está em entrega/LEIAME.md',
  '/saude': 'só diz que está de pé, para o balanceador',
  '/pronto': 'só de dentro da rede; está em entrega/LEIAME.md',
};
export const contrato = {
  nome: 'Rota no contrato',
  conserta: 'escreva a rota em docs/API.md, API-GESTAO.md, API-AREAS.md, API-IMAGENS.md ou API-LIGACOES.md, no mesmo envio',
  roda(a) {
    const liso = (t) => t.replace(/\{[^{}\s]*\}/g, '{}');
    const linhas = a.acha(/^docs\/API[\w-]*\.md$/).flatMap((f) => liso(a.le(f)).split('\n'));
    const inteiro = linhas.join('\n');
    const tem = (caminho) => {
      const c = liso(caminho);
      if (new RegExp(`(?<![\\w}])${c.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\w/{-])`).test(inteiro)) return true;
      // O contrato junta irmãs numa linha só: "`POST /mensagens/{id}/ligou`, `/enviada`" e "`PATCH` e `DELETE /{id}`".
      const partes = c.split('/');
      for (let i = partes.length - 1; i > 1; i--) {
        const [pai, resto] = [partes.slice(0, i).join('/'), `/${partes.slice(i).join('/')}`];
        if (linhas.some((l) => l.includes(pai) && (l.replaceAll(pai, '').includes(resto) || (resto === '/{}' && /\b(PUT|PATCH|DELETE)\b/.test(l))))) return true;
      }
      return false;
    };
    const achados = rotas(a).filter((r) => !tem(r.caminho)).map((r) => ({ ...r, chave: r.caminho, texto: `\`${r.caminho}\` não está no contrato` }));
    return menos(achados, FORA_DO_CONTRATO, EU);
  },
};

// As rotas da clínica têm teste de verdade em `silvea/src/muros.rs`, pedido por pedido. O painel ficou de fora de lá:
// ali o papel está no tipo que a função pede, e dá para ler.
const PAINEL_SEM_PAPEL = {
  'POST /plataforma/entrar': 'é aqui que se entra no painel; tem freio',
  'POST /plataforma/entrar/ligar': 'segundo passo de entrar no painel',
  'POST /plataforma/entrar/codigo': 'segundo passo de entrar no painel',
  'POST /plataforma/tropeco': 'a tela conta que quebrou, sem dado de ninguém; tem freio',
  'POST /plataforma/sair': 'a própria sessão',
  'POST /plataforma/exportar': 'o que cada papel já lê, em arquivo, e fica no histórico',
  'DELETE /plataforma/sessoes/outras': 'as próprias sessões',
  'DELETE /plataforma/sessoes/{id}': 'a própria sessão, ou o dono',
};
const DA_CASA = /\b(Quem|Chave|Manda|Opera|Atende|Cobra|AtendeOuCobra|AtendeOuOpera|Equipe)\b/;
const PAPEL = /\b(Manda|Opera|Atende|Cobra|AtendeOuCobra|AtendeOuOpera|Equipe)\b/;
export const painel = {
  nome: 'Rota do painel com papel',
  conserta: 'peça o papel na função: `Manda`, `Opera`, `Atende`, `Cobra`. `Quem` sozinho só serve para ler. Se é aberta de propósito, escreva o motivo em ferramentas/ci/servidor.mjs',
  roda(a) {
    const pedem = new Map();
    for (const f of fontes(a).filter((x) => x.includes('/plataforma/'))) {
      const t = semTestes(a.le(f));
      for (const m of t.matchAll(/\bfn (\w+)/g)) {
        const abre = fecha(t, t.indexOf('(', m.index));
        pedem.set(`${f.replace(/^.*\/src\/|(?:\/mod)?\.rs$/g, '').split('/').at(-1)}::${m[1]}`, t.slice(m.index, abre));
      }
    }
    const achados = [];
    for (const r of rotas(a).filter((x) => x.area === 'plataforma' && x.caminho.startsWith('/plataforma'))) {
      for (const { verbo, funcao } of r.quem) {
        const pede = pedem.get(funcao.split('::').slice(-2).join('::'));
        const achado = { arquivo: r.arquivo, linha: r.linha, chave: `${verbo} ${r.caminho}` };
        if (pede === undefined) achados.push({ ...achado, texto: `não achei \`${funcao}\`, que atende \`${verbo} ${r.caminho}\`` });
        else if (!DA_CASA.test(pede)) achados.push({ ...achado, texto: `\`${verbo} ${r.caminho}\` atende qualquer um, sem entrar` });
        else if (verbo !== 'GET' && !PAPEL.test(pede)) achados.push({ ...achado, texto: `\`${verbo} ${r.caminho}\` grava sem pedir papel` });
      }
    }
    return menos(achados, PAINEL_SEM_PAPEL, EU);
  },
};

// Lugar que fala com o banco sem dizer a clínica: ali a trava por linha não devolve nada, a não ser por função própria.
const BANCO_DIRETO = {
  'servidor/crates/ia/src/lib.rs': 'limpeza da noite, por função do banco',
  'servidor/crates/financeiro/src/banco/mod.rs': 'a ronda do Pix pergunta de quem é a vez, por função do banco',
  'servidor/crates/ligacoes/src/envio.rs': 'a fila pergunta quais clínicas têm o que mandar, por função do banco',
  'servidor/crates/ligacoes/src/botao.rs': 'acha a clínica antes de haver sessão',
  'servidor/crates/ligacoes/src/aberta/mod.rs': 'acha a chave antes de haver clínica',
  'servidor/crates/operacao/src/rotinas/relogio.rs': 'o relógio pergunta quais clínicas têm rotina, por função do banco',
  'servidor/crates/recibos/src/fila.rs': 'a fila pergunta quais clínicas têm nota, por função do banco',
  'servidor/crates/relatorios/src/rdo.rs': 'o fechamento pergunta quais clínicas viraram o dia, por função do banco',
  'servidor/crates/video/src/lib.rs': 'limpeza da noite, por função do banco',
  'servidor/silvea/src/rotas.rs': 'só pergunta se o banco responde',
};
export const bancoDireto = {
  nome: 'Banco pela clínica',
  conserta: 'abra com `app.tx(&s)` ou `app.tx_da_clinica(id)`, que dizem ao banco de quem é o pedido',
  roda(a) {
    const vistos = new Map();
    for (const f of fontes(a)) {
      if (/crates\/(nucleo|plataforma|apoio)\//.test(f)) continue;
      const t = semTestes(a.le(f));
      const m = /\bapp\.banco\b/.exec(t);
      if (m) vistos.set(f, { arquivo: f, linha: linhaDe(t, m.index), chave: f, texto: 'fala com o banco sem dizer a clínica' });
    }
    return menos([...vistos.values()], BANCO_DIRETO, EU);
  },
};

export const paraFora = {
  nome: 'Conversa com serviço de fora',
  conserta: 'use `nucleo::saida`, que tem prazo, não segue desvio e não alcança a rede de dentro',
  roda(a) {
    const DONOS = ['servidor/crates/nucleo/src/saida.rs', 'servidor/crates/ia/src/ouvido.rs', 'servidor/crates/ia/src/aberto.rs'];
    const achados = [];
    for (const f of fontes(a)) {
      const t = semTestes(a.le(f));
      for (const m of t.matchAll(/reqwest::(?:Client::(?:builder|new)|get)\(|\bClient::(?:builder|new)\(\)/g)) {
        const ate = t.indexOf('.build()', m.index);
        if (!DONOS.includes(f)) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: 'faz o próprio cliente de rede' });
        else if (ate < 0 || !/\.timeout\(/.test(t.slice(m.index, ate))) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: 'cliente de rede sem prazo' });
      }
    }
    return achados;
  },
};

export const consulta = {
  nome: 'Consulta que engana',
  conserta: 'página segue por cursor, nunca por `offset`; o dia é `(now() at time zone fuso)::date`, com o fuso da clínica',
  roda(a) {
    const achados = [];
    for (const f of fontes(a)) {
      if (f.includes('/apoio/')) continue;
      const t = semTestes(a.le(f)).replace(/\/\/[^\n]*/g, (c) => ' '.repeat(c.length));
      for (const m of t.matchAll(/\boffset\s+(\$\d+|[1-9]\d*|\{)/gi)) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: 'página por `offset` repete e pula linha quando alguém grava no meio' });
      // O painel da Silvea não é de clínica nenhuma e tem o fuso dele.
      if (f.includes('/plataforma/')) continue;
      for (const m of t.matchAll(/\bcurrent_date\b|\bnow\(\)::date|\blocaltimestamp\b/gi)) achados.push({ arquivo: f, linha: linhaDe(t, m.index), texto: `\`${m[0]}\` é o dia do servidor, e à noite já é amanhã` });
    }
    return achados;
  },
};
